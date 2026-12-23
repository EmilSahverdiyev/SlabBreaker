use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::code::RoomCode;
use crate::mqtt::MqttClient;
use crate::packet::{PacketHeader, PacketKind, FLAG_RELIABLE, HEADER_SIZE};
use crate::stun::{discover_local_lan_ip, is_stun_packet, query_stun_on_socket};

#[derive(Copy, Clone, Debug, Default)]
pub struct NetInputFrame {
    pub tick: u32,
    pub move_x: i8,
    pub move_z: i8,
    pub yaw_u16: u16,
    pub pitch_i16: i16,
    pub buttons: u8,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct DuelSnapshot {
    pub pos_cm: [i16; 3],
    pub vel_cms: [i16; 3],
    pub yaw_u16: u16,
    pub pitch_i16: i16,
    pub hp: u8,
    pub chambers: u8,
    pub heat_q: u8,
    pub relay_mask: u8,
    pub flags: u8,
}

#[derive(Copy, Clone, Debug)]
pub enum ReliableEvent {
    SlabDamaged { slab_id: u32, dmg_q: u16 },
    SlabCollapsed { slab_id: u32 },
    ParrySuccess { tick: u32 },
    RelayShattered { relay_idx: u8, attacker: u8 },
    RoundEnd { winner: u8, score: u16 },
    PlayerHit { dmg: u8, kb_x: i8, kb_y: i8, kb_z: i8 },
    RemoteShot { ox: i16, oy: i16, oz: i16, ex: i16, ey: i16, ez: i16 },
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum SessionRole {
    Host,
    Client,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum TransportMode {
    Connecting,
    InternetRelay,
    DirectP2p,
    LanDirect,
}

impl TransportMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Connecting => "SYNCING",
            Self::InternetRelay => "INET RELAY",
            Self::DirectP2p => "DIRECT P2P",
            Self::LanDirect => "LAN P2P",
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum NetState {
    Idle,
    Connecting,
    WaitingForPeer,
    Connected,
    Error,
}

#[derive(Clone, Debug)]
pub struct SessionInfo {
    pub role: SessionRole,
    pub code: RoomCode,
    pub state: NetState,
    pub transport: TransportMode,
    pub broker: String,
    pub public_addr: Option<SocketAddr>,
    pub peer_addr: Option<SocketAddr>,
    pub rtt_ms: f32,
    pub status_line: String,
    pub floor_seed: u64,
}

#[derive(Copy, Clone, Debug)]
pub enum NetEvent {
    PeerConnected(SocketAddr),
    MatchReady { floor_seed: u64, is_host: bool, transport: TransportMode },
    TransportChanged(TransportMode),
    Snapshot(u32, DuelSnapshot),
    Input(NetInputFrame),
    Reliable(ReliableEvent),
    Disconnected,
}

const MAX_RELIABLE_PAYLOAD: usize = 20;

struct PendingEvent {
    seq: u16,
    sim_tick: u32,
    payload: [u8; MAX_RELIABLE_PAYLOAD],
    payload_len: usize,
    last_sent: Instant,
    retries: u8,
}

fn encode_snapshot(s: &DuelSnapshot) -> [u8; 21] {
    let mut p = [0u8; 21];
    p[0..2].copy_from_slice(&s.pos_cm[0].to_le_bytes());
    p[2..4].copy_from_slice(&s.pos_cm[1].to_le_bytes());
    p[4..6].copy_from_slice(&s.pos_cm[2].to_le_bytes());
    p[6..8].copy_from_slice(&s.vel_cms[0].to_le_bytes());
    p[8..10].copy_from_slice(&s.vel_cms[1].to_le_bytes());
    p[10..12].copy_from_slice(&s.vel_cms[2].to_le_bytes());
    p[12..14].copy_from_slice(&s.yaw_u16.to_le_bytes());
    p[14..16].copy_from_slice(&s.pitch_i16.to_le_bytes());
    p[16] = s.hp;
    p[17] = s.chambers;
    p[18] = s.heat_q;
    p[19] = s.relay_mask;
    p[20] = s.flags;
    p
}

fn decode_snapshot(payload: &[u8]) -> Option<DuelSnapshot> {
    if payload.len() < 21 {
        return None;
    }
    Some(DuelSnapshot {
        pos_cm: [
            i16::from_le_bytes([payload[0], payload[1]]),
            i16::from_le_bytes([payload[2], payload[3]]),
            i16::from_le_bytes([payload[4], payload[5]]),
        ],
        vel_cms: [
            i16::from_le_bytes([payload[6], payload[7]]),
            i16::from_le_bytes([payload[8], payload[9]]),
            i16::from_le_bytes([payload[10], payload[11]]),
        ],
        yaw_u16: u16::from_le_bytes([payload[12], payload[13]]),
        pitch_i16: i16::from_le_bytes([payload[14], payload[15]]),
        hp: payload[16],
        chambers: payload[17],
        heat_q: payload[18],
        relay_mask: payload[19],
        flags: payload[20],
    })
}

fn encode_reliable(ev_id: u32, ev: ReliableEvent) -> ([u8; MAX_RELIABLE_PAYLOAD], usize) {
    let mut p = [0u8; MAX_RELIABLE_PAYLOAD];
    p[0..4].copy_from_slice(&ev_id.to_le_bytes());
    let len = match ev {
        ReliableEvent::SlabDamaged { slab_id, dmg_q } => {
            p[4] = 1;
            p[5..9].copy_from_slice(&slab_id.to_le_bytes());
            p[9..11].copy_from_slice(&dmg_q.to_le_bytes());
            13
        }
        ReliableEvent::SlabCollapsed { slab_id } => {
            p[4] = 2;
            p[5..9].copy_from_slice(&slab_id.to_le_bytes());
            13
        }
        ReliableEvent::ParrySuccess { tick } => {
            p[4] = 3;
            p[5..9].copy_from_slice(&tick.to_le_bytes());
            13
        }
        ReliableEvent::RelayShattered { relay_idx, attacker } => {
            p[4] = 4;
            p[5] = relay_idx;
            p[6] = attacker;
            13
        }
        ReliableEvent::RoundEnd { winner, score } => {
            p[4] = 5;
            p[5] = winner;
            p[6..8].copy_from_slice(&score.to_le_bytes());
            13
        }
        ReliableEvent::PlayerHit { dmg, kb_x, kb_y, kb_z } => {
            p[4] = 6;
            p[5] = dmg;
            p[6] = kb_x as u8;
            p[7] = kb_y as u8;
            p[8] = kb_z as u8;
            13
        }
        ReliableEvent::RemoteShot { ox, oy, oz, ex, ey, ez } => {
            p[4] = 7;
            p[5..7].copy_from_slice(&ox.to_le_bytes());
            p[7..9].copy_from_slice(&oy.to_le_bytes());
            p[9..11].copy_from_slice(&oz.to_le_bytes());
            p[11..13].copy_from_slice(&ex.to_le_bytes());
            p[13..15].copy_from_slice(&ey.to_le_bytes());
            p[15..17].copy_from_slice(&ez.to_le_bytes());
            17
        }
    };
    (p, len)
}

fn decode_reliable(payload: &[u8]) -> Option<(u32, ReliableEvent)> {
    if payload.len() < 13 {
        return None;
    }
    let ev_id = u32::from_le_bytes(payload[0..4].try_into().ok()?);
    let ev = match payload[4] {
        1 => ReliableEvent::SlabDamaged {
            slab_id: u32::from_le_bytes(payload[5..9].try_into().ok()?),
            dmg_q: u16::from_le_bytes([payload[9], payload[10]]),
        },
        2 => ReliableEvent::SlabCollapsed {
            slab_id: u32::from_le_bytes(payload[5..9].try_into().ok()?),
        },
        3 => ReliableEvent::ParrySuccess {
            tick: u32::from_le_bytes(payload[5..9].try_into().ok()?),
        },
        4 => ReliableEvent::RelayShattered {
            relay_idx: payload[5],
            attacker: payload[6],
        },
        5 => ReliableEvent::RoundEnd {
            winner: payload[5],
            score: u16::from_le_bytes([payload[6], payload[7]]),
        },
        6 => ReliableEvent::PlayerHit {
            dmg: payload[5],
            kb_x: payload[6] as i8,
            kb_y: payload[7] as i8,
            kb_z: payload[8] as i8,
        },
        7 if payload.len() >= 17 => ReliableEvent::RemoteShot {
            ox: i16::from_le_bytes([payload[5], payload[6]]),
            oy: i16::from_le_bytes([payload[7], payload[8]]),
            oz: i16::from_le_bytes([payload[9], payload[10]]),
            ex: i16::from_le_bytes([payload[11], payload[12]]),
            ey: i16::from_le_bytes([payload[13], payload[14]]),
            ez: i16::from_le_bytes([payload[15], payload[16]]),
        },
        _ => return None,
    };
    Some((ev_id, ev))
}

/// Pure-Rust non-blocking direct UDP peer (used for unit tests and direct sockets).
pub struct DuelPeer {
    socket: UdpSocket,
    remote: Option<SocketAddr>,
    local_seq: u16,
    remote_seq: u16,
    has_remote_seq: bool,
    ack_bits: u32,
    rtt_ms: f32,
    next_ev_id: u32,
    seen_ev_ids: [u32; 64],
    seen_ev_cursor: usize,
    tx_buf: Vec<u8>,
    rx_buf: [u8; 1500],
    pending: Vec<PendingEvent>,
}

impl DuelPeer {
    pub fn bind(port: u16) -> std::io::Result<Self> {
        let socket = UdpSocket::bind(("0.0.0.0", port))?;
        socket.set_nonblocking(true)?;
        let _ = socket.set_broadcast(true);
        Ok(Self {
            socket,
            remote: None,
            local_seq: 0,
            remote_seq: 0,
            has_remote_seq: false,
            ack_bits: 0,
            rtt_ms: 16.0,
            next_ev_id: 1,
            seen_ev_ids: [0; 64],
            seen_ev_cursor: 0,
            tx_buf: Vec::with_capacity(256),
            rx_buf: [0u8; 1500],
            pending: Vec::new(),
        })
    }

    pub fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    pub fn connect(&mut self, addr: SocketAddr) {
        self.remote = Some(addr);
        self.send_raw(PacketKind::Handshake, 0, 0, &[]);
    }

    pub fn broadcast_discovery(&mut self, port: u16, floor_seed: u64) {
        let payload = floor_seed.to_le_bytes();
        let mut hdr = PacketHeader::new(
            PacketKind::Discovery,
            0,
            self.next_seq(),
            self.remote_seq,
            self.ack_bits,
            0,
            payload.len() as u16,
        );
        PacketHeader::seal_datagram(&mut hdr, &payload, &mut self.tx_buf);
        let _ = self.socket.send_to(&self.tx_buf, SocketAddr::from(([255, 255, 255, 255], port)));
    }

    pub fn send_snapshot(&mut self, sim_tick: u32, s: &DuelSnapshot) {
        let p = encode_snapshot(s);
        self.send_raw(PacketKind::WorldSnapshot, 0, sim_tick, &p);
    }

    pub fn send_inputs(&mut self, sim_tick: u32, frames: &[NetInputFrame]) {
        let count = frames.len().min(3);
        let mut p = Vec::with_capacity(1 + count * 11);
        p.push(count as u8);
        for f in &frames[..count] {
            p.extend_from_slice(&f.tick.to_le_bytes());
            p.push(f.move_x as u8);
            p.push(f.move_z as u8);
            p.extend_from_slice(&f.yaw_u16.to_le_bytes());
            p.extend_from_slice(&f.pitch_i16.to_le_bytes());
            p.push(f.buttons);
        }
        self.send_raw(PacketKind::InputBundle, 0, sim_tick, &p);
    }

    pub fn send_reliable(&mut self, sim_tick: u32, ev: ReliableEvent) {
        let Some(addr) = self.remote else { return; };
        let ev_id = self.next_ev_id;
        self.next_ev_id = self.next_ev_id.wrapping_add(1).max(1);
        let (p, plen) = encode_reliable(ev_id, ev);
        let seq = self.next_seq();
        let mut hdr = PacketHeader::new(
            PacketKind::SlabEvent,
            FLAG_RELIABLE,
            seq,
            self.remote_seq,
            self.ack_bits,
            sim_tick,
            plen as u16,
        );
        PacketHeader::seal_datagram(&mut hdr, &p[..plen], &mut self.tx_buf);
        let _ = self.socket.send_to(&self.tx_buf, addr);
        self.pending.push(PendingEvent {
            seq,
            sim_tick,
            payload: p,
            payload_len: plen,
            last_sent: Instant::now(),
            retries: 0,
        });
    }

    pub fn poll(&mut self, out: &mut Vec<NetEvent>) {
        if let Some(addr) = self.remote {
            let now = Instant::now();
            self.pending.retain(|e| e.retries < 8);
            let mut to_resend = Vec::new();
            for (i, e) in self.pending.iter().enumerate() {
                if now.duration_since(e.last_sent).as_millis() >= 250 {
                    to_resend.push(i);
                }
            }
            for i in to_resend {
                let seq = self.next_seq();
                let (sim_tick, payload, plen) =
                    (self.pending[i].sim_tick, self.pending[i].payload, self.pending[i].payload_len);
                self.pending[i].seq = seq;
                self.pending[i].last_sent = now;
                self.pending[i].retries += 1;
                let mut hdr = PacketHeader::new(
                    PacketKind::SlabEvent,
                    FLAG_RELIABLE,
                    seq,
                    self.remote_seq,
                    self.ack_bits,
                    sim_tick,
                    plen as u16,
                );
                PacketHeader::seal_datagram(&mut hdr, &payload[..plen], &mut self.tx_buf);
                let _ = self.socket.send_to(&self.tx_buf, addr);
            }
        }

        loop {
            match self.socket.recv_from(&mut self.rx_buf) {
                Ok((len, src)) => {
                    if len < HEADER_SIZE {
                        continue;
                    }
                    let Some((hdr, payload_ref)) = PacketHeader::verify_and_parse(&self.rx_buf[..len]) else {
                        continue;
                    };
                    let Some(kind) = PacketKind::from_u8(hdr.kind) else { continue };
                    let payload = payload_ref.to_vec();

                    if let Some(expected) = self.remote {
                        if src != expected && kind != PacketKind::Discovery && kind != PacketKind::Handshake {
                            continue;
                        }
                    }
                    if self.remote == Some(src) {
                        self.record_seq(hdr.seq);
                        self.process_acks(hdr.ack, hdr.ack_bits);
                    }

                    match kind {
                        PacketKind::Discovery | PacketKind::Handshake => {
                            if self.remote.is_none() {
                                self.remote = Some(src);
                                self.record_seq(hdr.seq);
                                out.push(NetEvent::PeerConnected(src));
                                if kind == PacketKind::Discovery {
                                    self.send_raw(PacketKind::Handshake, 0, 0, &[]);
                                }
                            } else if kind == PacketKind::Handshake && self.remote == Some(src) {
                                out.push(NetEvent::PeerConnected(src));
                            }
                        }
                        PacketKind::WorldSnapshot => {
                            if let Some(s) = decode_snapshot(&payload) {
                                out.push(NetEvent::Snapshot(hdr.sim_tick, s));
                            }
                        }
                        PacketKind::InputBundle if !payload.is_empty() => {
                            let count = payload[0] as usize;
                            let mut off = 1;
                            for _ in 0..count {
                                if off + 11 > payload.len() { break; }
                                let f = NetInputFrame {
                                    tick: u32::from_le_bytes(payload[off..off + 4].try_into().unwrap()),
                                    move_x: payload[off + 4] as i8,
                                    move_z: payload[off + 5] as i8,
                                    yaw_u16: u16::from_le_bytes([payload[off + 6], payload[off + 7]]),
                                    pitch_i16: i16::from_le_bytes([payload[off + 8], payload[off + 9]]),
                                    buttons: payload[off + 10],
                                };
                                out.push(NetEvent::Input(f));
                                off += 11;
                            }
                        }
                        PacketKind::SlabEvent => {
                            if let Some((ev_id, ev)) = decode_reliable(&payload) {
                                if !self.seen_ev_ids.contains(&ev_id) {
                                    self.seen_ev_ids[self.seen_ev_cursor] = ev_id;
                                    self.seen_ev_cursor = (self.seen_ev_cursor + 1) % self.seen_ev_ids.len();
                                    out.push(NetEvent::Reliable(ev));
                                }
                            }
                        }
                        PacketKind::Disconnect => {
                            self.remote = None;
                            self.has_remote_seq = false;
                            self.ack_bits = 0;
                            self.pending.clear();
                            out.push(NetEvent::Disconnected);
                        }
                        _ => {}
                    }
                }
                Err(_) => break,
            }
        }
    }

    pub fn is_connected(&self) -> bool {
        self.remote.is_some()
    }

    pub fn rtt_ms(&self) -> f32 {
        self.rtt_ms
    }

    fn next_seq(&mut self) -> u16 {
        let s = self.local_seq;
        self.local_seq = self.local_seq.wrapping_add(1);
        s
    }

    fn send_raw(&mut self, kind: PacketKind, flags: u8, sim_tick: u32, payload: &[u8]) {
        if let Some(addr) = self.remote {
            let seq = self.next_seq();
            let mut hdr = PacketHeader::new(kind, flags, seq, self.remote_seq, self.ack_bits, sim_tick, payload.len() as u16);
            PacketHeader::seal_datagram(&mut hdr, payload, &mut self.tx_buf);
            let _ = self.socket.send_to(&self.tx_buf, addr);
        }
    }

    fn record_seq(&mut self, seq: u16) {
        record_seq_state(&mut self.has_remote_seq, &mut self.remote_seq, &mut self.ack_bits, seq);
    }

    fn process_acks(&mut self, ack: u16, bits: u32) {
        process_ack_list(&mut self.pending, ack, bits);
    }
}

fn record_seq_state(has_remote: &mut bool, remote_seq: &mut u16, ack_bits: &mut u32, seq: u16) {
    if !*has_remote {
        *has_remote = true;
        *remote_seq = seq;
        *ack_bits = 0;
        return;
    }
    let raw_diff = seq.wrapping_sub(*remote_seq);
    if raw_diff == 0 || raw_diff == 0x8000 {
        return;
    }
    if raw_diff < 0x8000 {
        let shift = raw_diff as u32;
        if shift <= 32 {
            let shifted = if shift == 32 { 0 } else { *ack_bits << shift };
            *ack_bits = shifted | (1u32 << (shift - 1));
        } else {
            *ack_bits = 0;
        }
        *remote_seq = seq;
    } else {
        let back = raw_diff.wrapping_neg() as u32;
        if back <= 32 {
            *ack_bits |= 1u32 << (back - 1);
        }
    }
}

fn process_ack_list(pending: &mut Vec<PendingEvent>, ack: u16, bits: u32) {
    pending.retain(|p| {
        let seq = p.seq;
        if seq == ack {
            return false;
        }
        let raw_diff = ack.wrapping_sub(seq);
        if raw_diff > 0 && raw_diff <= 32 {
            let mask = 1u32 << (raw_diff as u32 - 1);
            return (bits & mask) == 0;
        }
        true
    });
}

// =========================================================================
// ONLINE WAN MULTIPLAYER ENGINE
// 4-part Hex Room Code (00-FF x 4) + STUN NAT Discovery + Simultaneous UDP
// Hole Punching + Automatic Internet Relay Tunnel + Offline LAN Fallback
// =========================================================================

const SBRV_MAGIC: [u8; 4] = *b"SBRV";
const MSG_HOST_OFFER: u8 = 1;
const MSG_JOIN_OFFER: u8 = 2;
const MSG_HOST_ACK: u8 = 3;
const MSG_GAME_DATA: u8 = 4;
const MSG_BYE: u8 = 5;

enum NetCmd {
    SendSnapshot(u32, DuelSnapshot),
    SendReliable(u32, ReliableEvent),
    Shutdown,
}

/// Full Internet-capable 1v1 Multiplayer Session running asynchronously on a background worker thread.
/// Never blocks the 60fps render loop.
pub struct OnlineSession {
    cmd_tx: Sender<NetCmd>,
    ev_rx: Receiver<NetEvent>,
    info: Arc<Mutex<SessionInfo>>,
    stop_flag: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl OnlineSession {
    pub fn host(code: RoomCode, floor_seed: u64) -> Self {
        Self::spawn(SessionRole::Host, code, floor_seed)
    }

    pub fn join(code: RoomCode) -> Self {
        Self::spawn(SessionRole::Client, code, 0)
    }

    fn spawn(role: SessionRole, code: RoomCode, floor_seed: u64) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<NetCmd>();
        let (ev_tx, ev_rx) = mpsc::channel::<NetEvent>();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let info = Arc::new(Mutex::new(SessionInfo {
            role,
            code,
            state: NetState::Connecting,
            transport: TransportMode::Connecting,
            broker: String::new(),
            public_addr: None,
            peer_addr: None,
            rtt_ms: 0.0,
            status_line: match role {
                SessionRole::Host => "INITIALIZING INTERNET NODE...".to_string(),
                SessionRole::Client => format!("LOCATING ROOM {}...", code.format()),
            },
            floor_seed,
        }));

        let info_w = Arc::clone(&info);
        let stop_w = Arc::clone(&stop_flag);
        let worker = thread::spawn(move || {
            run_online_worker(role, code, floor_seed, cmd_rx, ev_tx, info_w, stop_w);
        });

        Self {
            cmd_tx,
            ev_rx,
            info,
            stop_flag,
            worker: Some(worker),
        }
    }

    pub fn info(&self) -> SessionInfo {
        self.info.lock().map(|g| g.clone()).unwrap_or_else(|_| SessionInfo {
            role: SessionRole::Host,
            code: RoomCode::default(),
            state: NetState::Error,
            transport: TransportMode::Connecting,
            broker: String::new(),
            public_addr: None,
            peer_addr: None,
            rtt_ms: 0.0,
            status_line: "SESSION LOCK ERROR".to_string(),
            floor_seed: 0,
        })
    }

    pub fn send_snapshot(&self, sim_tick: u32, snap: DuelSnapshot) {
        let _ = self.cmd_tx.send(NetCmd::SendSnapshot(sim_tick, snap));
    }

    pub fn send_reliable(&self, sim_tick: u32, ev: ReliableEvent) {
        let _ = self.cmd_tx.send(NetCmd::SendReliable(sim_tick, ev));
    }

    pub fn poll(&self, out: &mut Vec<NetEvent>) {
        while let Ok(ev) = self.ev_rx.try_recv() {
            out.push(ev);
        }
    }

    pub fn shutdown(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        let _ = self.cmd_tx.send(NetCmd::Shutdown);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}

impl Drop for OnlineSession {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn gen_nonce(code: RoomCode, role: SessionRole) -> u64 {
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    let mut x = t ^ (code.topic_hash().rotate_left(13)) ^ if role == SessionRole::Host { 0xA5A5_1111 } else { 0x5A5A_2222 };
    let ptr = (&x as *const u64 as usize) as u64;
    x ^= ptr.rotate_left(29);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (x ^ (x >> 31)).max(1)
}

fn run_online_worker(
    role: SessionRole,
    code: RoomCode,
    initial_seed: u64,
    cmd_rx: Receiver<NetCmd>,
    ev_tx: Sender<NetEvent>,
    info: Arc<Mutex<SessionInfo>>,
    stop_flag: Arc<AtomicBool>,
) {
    let start_time = Instant::now();
    let token = code.session_token();
    let local_nonce = gen_nonce(code, role);
    let mut floor_seed = initial_seed;

    // 1. Bind primary game UDP socket on an ephemeral port (allows 2 instances on same PC too!)
    let udp = match UdpSocket::bind("0.0.0.0:0") {
        Ok(s) => s,
        Err(e) => {
            update_info(&info, |i| {
                i.state = NetState::Error;
                i.status_line = format!("UDP BIND FAILED: {e}");
            });
            return;
        }
    };
    let _ = udp.set_nonblocking(true);
    let _ = udp.set_broadcast(true);
    let local_udp_port = udp.local_addr().map(|a| a.port()).unwrap_or(0);
    let lan_ip = discover_local_lan_ip();

    // Optional LAN discovery socket on 47909 or 47910 for offline same-LAN matchmaking
    let lan_disc_sock = UdpSocket::bind("0.0.0.0:47909")
        .or_else(|_| UdpSocket::bind("0.0.0.0:47910"))
        .ok()
        .map(|s| {
            let _ = s.set_nonblocking(true);
            let _ = s.set_broadcast(true);
            s
        });

    if stop_flag.load(Ordering::Relaxed) {
        return;
    }

    // 2. STUN public NAT endpoint discovery on the EXACT game UDP socket
    update_info(&info, |i| {
        i.status_line = "PROBING NAT VIA STUN...".to_string();
    });
    let mut tx_id = [0u8; 12];
    tx_id[0..8].copy_from_slice(&local_nonce.to_le_bytes());
    tx_id[8..12].copy_from_slice(&token.to_le_bytes());
    let pub_addr = query_stun_on_socket(&udp, tx_id);
    let (pub_ip, pub_port) = match pub_addr {
        Some(SocketAddr::V4(v4)) => (v4.ip().octets(), v4.port()),
        _ => ([0, 0, 0, 0], 0),
    };
    update_info(&info, |i| {
        i.public_addr = pub_addr;
        i.status_line = if pub_addr.is_some() {
            "CONNECTING TO INTERNET RELAY...".to_string()
        } else {
            "STRICT NAT // CONNECTING RELAY...".to_string()
        };
    });

    if stop_flag.load(Ordering::Relaxed) {
        return;
    }

    // 3. Connect to Internet Rendezvous / Relay Broker (MQTT 3.1.1 over TCP)
    let topic_base = format!("sb11/{:016x}", code.topic_hash());
    let topic_h2c = format!("{topic_base}/h2c");
    let topic_c2h = format!("{topic_base}/c2h");
    let (tx_topic, rx_topic) = match role {
        SessionRole::Host => (topic_h2c.clone(), topic_c2h.clone()),
        SessionRole::Client => (topic_c2h.clone(), topic_h2c.clone()),
    };
    let client_id = format!("sb_{:016x}", local_nonce);
    let mut mqtt = match MqttClient::connect_any(&client_id) {
        Ok(mut c) => {
            let broker = c.broker_name().to_string();
            c.subscribe(&rx_topic);
            update_info(&info, |i| {
                i.broker = broker.clone();
                i.state = if role == SessionRole::Host {
                    NetState::WaitingForPeer
                } else {
                    NetState::Connecting
                };
                i.status_line = match role {
                    SessionRole::Host => format!("ONLINE ({broker}) // WAITING FOR RIVAL"),
                    SessionRole::Client => format!("ONLINE ({broker}) // SEEKING HOST..."),
                };
            });
            Some(c)
        }
        Err(_) => {
            update_info(&info, |i| {
                i.state = if role == SessionRole::Host {
                    NetState::WaitingForPeer
                } else {
                    NetState::Connecting
                };
                i.status_line = "OFFLINE // SCANNING LAN + DIRECT...".to_string();
            });
            None
        }
    };

    // Session runtime state
    let mut matched = false;
    let mut peer_nonce: Option<u64> = None;
    let mut transport = TransportMode::Connecting;
    let mut direct_peer: Option<SocketAddr> = None;
    let mut candidates: Vec<SocketAddr> = Vec::new();
    let mut last_direct_rx = Instant::now();
    let mut last_any_rx = Instant::now();
    let mut last_offer_tx = Instant::now() - Duration::from_secs(10);
    let mut last_punch_tx = Instant::now() - Duration::from_secs(10);
    let mut last_lan_tx = Instant::now() - Duration::from_secs(10);
    let mut last_relay_snap_tx = Instant::now() - Duration::from_secs(10);
    let mut last_ping_tx = Instant::now();
    let mut rtt_ms = 0.0f32;

    // Protocol sequence/reliability state
    let mut local_seq = 0u16;
    let mut remote_seq = 0u16;
    let mut has_remote_seq = false;
    let mut ack_bits = 0u32;
    let mut next_ev_id = 1u32;
    let mut seen_ev_ids = [0u32; 64];
    let mut seen_ev_cursor = 0usize;
    let mut pending: Vec<PendingEvent> = Vec::new();
    let mut tx_buf = Vec::with_capacity(256);
    let mut rx_buf = [0u8; 1500];
    let mut mqtt_inbox: Vec<(String, Vec<u8>)> = Vec::new();

    // If client has a direct IPv4-compatible code, add direct fallback candidate
    if role == SessionRole::Client {
        if let Some(ip) = code.as_direct_ipv4() {
            candidates.push(SocketAddr::new(IpAddr::V4(Ipv4Addr::from(ip)), 47909));
        }
    }

    let send_datagram = |datagram: &[u8],
                         transport: TransportMode,
                         direct_peer: Option<SocketAddr>,
                         mqtt: &mut Option<MqttClient>,
                         tx_topic: &str,
                         token: u32,
                         local_nonce: u64,
                         udp: &UdpSocket| {
        if matches!(transport, TransportMode::DirectP2p | TransportMode::LanDirect) {
            if let Some(addr) = direct_peer {
                let _ = udp.send_to(datagram, addr);
                return;
            }
        }
        if let Some(c) = mqtt.as_mut() {
            let mut env = Vec::with_capacity(17 + datagram.len());
            env.extend_from_slice(&SBRV_MAGIC);
            env.extend_from_slice(&token.to_le_bytes());
            env.push(MSG_GAME_DATA);
            env.extend_from_slice(&local_nonce.to_le_bytes());
            env.extend_from_slice(datagram);
            c.publish(tx_topic, &env, false);
        }
    };

    // Main worker loop (~200 Hz responsiveness, tiny CPU usage)
    loop {
        if stop_flag.load(Ordering::Relaxed) {
            break;
        }

        // A. Drain outgoing game commands
        let mut should_exit = false;
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                NetCmd::Shutdown => {
                    should_exit = true;
                    break;
                }
                NetCmd::SendSnapshot(sim_tick, snap) => {
                    if !matched {
                        continue;
                    }
                    // Rate-limit snapshots over public MQTT relay to ~22 Hz; full rate on direct P2P!
                    if transport == TransportMode::InternetRelay
                        && last_relay_snap_tx.elapsed() < Duration::from_millis(44)
                    {
                        continue;
                    }
                    last_relay_snap_tx = Instant::now();
                    let payload = encode_snapshot(&snap);
                    let seq = local_seq;
                    local_seq = local_seq.wrapping_add(1);
                    let mut hdr = PacketHeader::new(
                        PacketKind::WorldSnapshot,
                        0,
                        seq,
                        remote_seq,
                        ack_bits,
                        sim_tick,
                        payload.len() as u16,
                    );
                    PacketHeader::seal_datagram(&mut hdr, &payload, &mut tx_buf);
                    send_datagram(&tx_buf, transport, direct_peer, &mut mqtt, &tx_topic, token, local_nonce, &udp);
                }
                NetCmd::SendReliable(sim_tick, ev) => {
                    if !matched {
                        continue;
                    }
                    let ev_id = next_ev_id;
                    next_ev_id = next_ev_id.wrapping_add(1).max(1);
                    let (payload, plen) = encode_reliable(ev_id, ev);
                    let seq = local_seq;
                    local_seq = local_seq.wrapping_add(1);
                    let mut hdr = PacketHeader::new(
                        PacketKind::SlabEvent,
                        FLAG_RELIABLE,
                        seq,
                        remote_seq,
                        ack_bits,
                        sim_tick,
                        plen as u16,
                    );
                    PacketHeader::seal_datagram(&mut hdr, &payload[..plen], &mut tx_buf);
                    send_datagram(&tx_buf, transport, direct_peer, &mut mqtt, &tx_topic, token, local_nonce, &udp);
                    pending.push(PendingEvent {
                        seq,
                        sim_tick,
                        payload,
                        payload_len: plen,
                        last_sent: Instant::now(),
                        retries: 0,
                    });
                }
            }
        }
        if should_exit {
            break;
        }

        // B. Periodic rendezvous signaling (Host offer / Client join offer)
        if let Some(c) = mqtt.as_mut() {
            if !c.maybe_ping() {
                mqtt = None;
            }
        }
        if let Some(c) = mqtt.as_mut() {
            let interval = if matched { Duration::from_secs(60) } else if role == SessionRole::Host { Duration::from_millis(2400) } else { Duration::from_millis(1100) };
            if !matched && last_offer_tx.elapsed() >= interval {
                last_offer_tx = Instant::now();
                match role {
                    SessionRole::Host => {
                        let pkt = build_host_offer(token, local_nonce, floor_seed, pub_ip, pub_port, lan_ip, local_udp_port);
                        // Retain so joiner gets it immediately even before next tick
                        c.publish(&tx_topic, &pkt, true);
                    }
                    SessionRole::Client => {
                        let pkt = build_join_offer(token, local_nonce, pub_ip, pub_port, lan_ip, local_udp_port);
                        c.publish(&tx_topic, &pkt, false);
                    }
                }
            }
        }

        // C. Offline / Same-LAN Discovery Broadcasts (until matched)
        if !matched && last_lan_tx.elapsed() >= Duration::from_millis(700) {
            last_lan_tx = Instant::now();
            let mut disc = [0u8; 24];
            disc[0..4].copy_from_slice(&code.0);
            disc[4] = if role == SessionRole::Host { 1 } else { 0 };
            disc[6..8].copy_from_slice(&local_udp_port.to_le_bytes());
            disc[8..16].copy_from_slice(&local_nonce.to_le_bytes());
            disc[16..24].copy_from_slice(&floor_seed.to_le_bytes());
            let mut hdr = PacketHeader::new(PacketKind::Discovery, 0, local_seq, remote_seq, ack_bits, 0, disc.len() as u16);
            local_seq = local_seq.wrapping_add(1);
            PacketHeader::seal_datagram(&mut hdr, &disc, &mut tx_buf);
            for p in [47909u16, 47910u16] {
                let _ = udp.send_to(&tx_buf, SocketAddr::from(([255, 255, 255, 255], p)));
                let _ = udp.send_to(&tx_buf, SocketAddr::from(([127, 0, 0, 1], p)));
            }
        }

        // D. Poll MQTT Rendezvous / Relay Inbox
        mqtt_inbox.clear();
        let mqtt_alive = if let Some(c) = mqtt.as_mut() {
            c.poll(&mut mqtt_inbox)
        } else {
            false
        };
        if !mqtt_alive && mqtt.is_some() {
            mqtt = None;
        }
        for (_topic, msg) in mqtt_inbox.drain(..) {
            if msg.len() < 9 || msg[0..4] != SBRV_MAGIC {
                continue;
            }
            let msg_tok = u32::from_le_bytes(msg[4..8].try_into().unwrap());
            if msg_tok != token {
                continue;
            }
            let mtype = msg[8];
            let body = &msg[9..];
            match mtype {
                MSG_JOIN_OFFER if role == SessionRole::Host && body.len() >= 20 => {
                    let j_nonce = u64::from_le_bytes(body[0..8].try_into().unwrap());
                    if j_nonce == local_nonce {
                        continue;
                    }
                    let j_pub_ip: [u8; 4] = body[8..12].try_into().unwrap();
                    let j_pub_port = u16::from_le_bytes([body[12], body[13]]);
                    let j_lan_ip: [u8; 4] = body[14..18].try_into().unwrap();
                    let j_lan_port = u16::from_le_bytes([body[18], body[19]]);

                    push_peer_candidates(&mut candidates, j_pub_ip, j_pub_port, j_lan_ip, j_lan_port, pub_ip, lan_ip);
                    // Reply with HOST_ACK echoing joiner's exact nonce!
                    if let Some(c) = mqtt.as_mut() {
                        let ack = build_host_ack(token, local_nonce, j_nonce, floor_seed, pub_ip, pub_port, lan_ip, local_udp_port);
                        c.publish(&tx_topic, &ack, false);
                    }
                    if !matched || peer_nonce == Some(j_nonce) {
                        let first_time = !matched;
                        matched = true;
                        peer_nonce = Some(j_nonce);
                        last_any_rx = Instant::now();
                        if transport == TransportMode::Connecting {
                            transport = TransportMode::InternetRelay;
                        }
                        update_info(&info, |i| {
                            i.state = NetState::Connected;
                            i.transport = transport;
                            i.floor_seed = floor_seed;
                            i.status_line = format!("RIVAL LINKED // {}", transport.label());
                        });
                        if first_time {
                            let _ = ev_tx.send(NetEvent::MatchReady {
                                floor_seed,
                                is_host: true,
                                transport,
                            });
                        }
                    }
                }
                MSG_HOST_OFFER if role == SessionRole::Client && body.len() >= 28 => {
                    let h_nonce = u64::from_le_bytes(body[0..8].try_into().unwrap());
                    if h_nonce == local_nonce {
                        continue;
                    }
                    let h_pub_ip: [u8; 4] = body[16..20].try_into().unwrap();
                    let h_pub_port = u16::from_le_bytes([body[20], body[21]]);
                    let h_lan_ip: [u8; 4] = body[22..26].try_into().unwrap();
                    let h_lan_port = u16::from_le_bytes([body[26], body[27]]);
                    push_peer_candidates(&mut candidates, h_pub_ip, h_pub_port, h_lan_ip, h_lan_port, pub_ip, lan_ip);
                    if !matched {
                        // Promptly send JOIN_OFFER so live host replies with HOST_ACK
                        if let Some(c) = mqtt.as_mut() {
                            let pkt = build_join_offer(token, local_nonce, pub_ip, pub_port, lan_ip, local_udp_port);
                            c.publish(&tx_topic, &pkt, false);
                            last_offer_tx = Instant::now();
                        }
                    }
                }
                MSG_HOST_ACK if role == SessionRole::Client && body.len() >= 36 => {
                    let h_nonce = u64::from_le_bytes(body[0..8].try_into().unwrap());
                    let echoed_join = u64::from_le_bytes(body[8..16].try_into().unwrap());
                    if echoed_join != local_nonce {
                        continue;
                    }
                    floor_seed = u64::from_le_bytes(body[16..24].try_into().unwrap());
                    let h_pub_ip: [u8; 4] = body[24..28].try_into().unwrap();
                    let h_pub_port = u16::from_le_bytes([body[28], body[29]]);
                    let h_lan_ip: [u8; 4] = body[30..34].try_into().unwrap();
                    let h_lan_port = u16::from_le_bytes([body[34], body[35]]);
                    push_peer_candidates(&mut candidates, h_pub_ip, h_pub_port, h_lan_ip, h_lan_port, pub_ip, lan_ip);

                    if !matched {
                        matched = true;
                        peer_nonce = Some(h_nonce);
                        last_any_rx = Instant::now();
                        if transport == TransportMode::Connecting {
                            transport = TransportMode::InternetRelay;
                        }
                        update_info(&info, |i| {
                            i.state = NetState::Connected;
                            i.transport = transport;
                            i.floor_seed = floor_seed;
                            i.status_line = format!("CONNECTED // {}", transport.label());
                        });
                        let _ = ev_tx.send(NetEvent::MatchReady {
                            floor_seed,
                            is_host: false,
                            transport,
                        });
                    }
                }
                MSG_GAME_DATA if body.len() >= 8 + HEADER_SIZE => {
                    let s_nonce = u64::from_le_bytes(body[0..8].try_into().unwrap());
                    if s_nonce == local_nonce {
                        continue;
                    }
                    last_any_rx = Instant::now();
                    handle_game_datagram(
                        &body[8..],
                        None,
                        start_time,
                        &mut has_remote_seq,
                        &mut remote_seq,
                        &mut ack_bits,
                        &mut local_seq,
                        &mut pending,
                        &mut seen_ev_ids,
                        &mut seen_ev_cursor,
                        &mut rtt_ms,
                        &mut tx_buf,
                        transport,
                        direct_peer,
                        &mut mqtt,
                        &tx_topic,
                        token,
                        local_nonce,
                        &udp,
                        &ev_tx,
                        &info,
                    );
                }
                MSG_BYE if body.len() >= 8 => {
                    let s_nonce = u64::from_le_bytes(body[0..8].try_into().unwrap());
                    if peer_nonce == Some(s_nonce) {
                        matched = false;
                        direct_peer = None;
                        let _ = ev_tx.send(NetEvent::Disconnected);
                        update_info(&info, |i| {
                            i.state = NetState::WaitingForPeer;
                            i.status_line = "RIVAL DISCONNECTED".to_string();
                        });
                    }
                }
                _ => {}
            }
        }

        // E. Simultaneous UDP Hole Punching probes (upgrade InternetRelay -> DirectP2p!)
        if !candidates.is_empty() && direct_peer.is_none() && last_punch_tx.elapsed() >= Duration::from_millis(140) {
            last_punch_tx = Instant::now();
            let mut hp_payload = [0u8; 12];
            hp_payload[0..4].copy_from_slice(&token.to_le_bytes());
            hp_payload[4..12].copy_from_slice(&local_nonce.to_le_bytes());
            let mut hdr = PacketHeader::new(PacketKind::Handshake, 0, local_seq, remote_seq, ack_bits, 0, 12);
            local_seq = local_seq.wrapping_add(1);
            PacketHeader::seal_datagram(&mut hdr, &hp_payload, &mut tx_buf);
            for &cand in &candidates {
                let _ = udp.send_to(&tx_buf, cand);
            }
        }

        // F. Poll LAN Discovery listener socket (offline fallback)
        if let Some(ref ds) = lan_disc_sock {
            let mut dbuf = [0u8; 256];
            while let Ok((n, src)) = ds.recv_from(&mut dbuf) {
                if let Some((hdr, p)) = PacketHeader::verify_and_parse(&dbuf[..n]) {
                    if PacketKind::from_u8(hdr.kind) == Some(PacketKind::Discovery) && p.len() >= 24 {
                        let p_code: [u8; 4] = p[0..4].try_into().unwrap();
                        let p_is_host = p[4] == 1;
                        let p_game_port = u16::from_le_bytes([p[6], p[7]]);
                        let p_nonce = u64::from_le_bytes(p[8..16].try_into().unwrap());
                        let p_seed = u64::from_le_bytes(p[16..24].try_into().unwrap());
                        if p_code == code.0 && p_nonce != local_nonce && p_game_port != 0 {
                            let peer_game_addr = SocketAddr::new(src.ip(), p_game_port);
                            if !candidates.contains(&peer_game_addr) {
                                candidates.push(peer_game_addr);
                            }
                            if role == SessionRole::Client && p_is_host && !matched {
                                floor_seed = p_seed;
                            }
                            // Send immediate direct UDP handshake from our game socket!
                            let mut hp = [0u8; 12];
                            hp[0..4].copy_from_slice(&token.to_le_bytes());
                            hp[4..12].copy_from_slice(&local_nonce.to_le_bytes());
                            let mut h = PacketHeader::new(PacketKind::Handshake, 0, local_seq, remote_seq, ack_bits, 0, 12);
                            local_seq = local_seq.wrapping_add(1);
                            PacketHeader::seal_datagram(&mut h, &hp, &mut tx_buf);
                            let _ = udp.send_to(&tx_buf, peer_game_addr);
                        }
                    }
                }
            }
        }

        // G. Poll Direct Game UDP Socket
        loop {
            match udp.recv_from(&mut rx_buf) {
                Ok((len, src)) => {
                    if is_stun_packet(&rx_buf[..len]) {
                        continue;
                    }
                    let Some((hdr, payload)) = PacketHeader::verify_and_parse(&rx_buf[..len]) else {
                        continue;
                    };
                    let Some(kind) = PacketKind::from_u8(hdr.kind) else { continue };
                    if kind == PacketKind::Handshake && payload.len() >= 12 {
                        let p_tok = u32::from_le_bytes(payload[0..4].try_into().unwrap());
                        let p_nonce = u64::from_le_bytes(payload[4..12].try_into().unwrap());
                        if p_tok == token && p_nonce != local_nonce {
                            last_direct_rx = Instant::now();
                            last_any_rx = Instant::now();
                            let was_direct = direct_peer.is_some();
                            direct_peer = Some(src);
                            let new_tr = if mqtt.is_none() {
                                TransportMode::LanDirect
                            } else {
                                TransportMode::DirectP2p
                            };
                            if !was_direct {
                                // Echo handshake once so peer also latches our exact NAT port
                                let mut hp = [0u8; 12];
                                hp[0..4].copy_from_slice(&token.to_le_bytes());
                                hp[4..12].copy_from_slice(&local_nonce.to_le_bytes());
                                let mut h = PacketHeader::new(PacketKind::Handshake, 0, local_seq, remote_seq, ack_bits, 0, 12);
                                local_seq = local_seq.wrapping_add(1);
                                PacketHeader::seal_datagram(&mut h, &hp, &mut tx_buf);
                                let _ = udp.send_to(&tx_buf, src);
                            }
                            if transport != new_tr {
                                transport = new_tr;
                                update_info(&info, |i| {
                                    i.state = NetState::Connected;
                                    i.transport = transport;
                                    i.peer_addr = Some(src);
                                    i.status_line = format!("CONNECTED // {}", transport.label());
                                });
                                if !matched {
                                    matched = true;
                                    peer_nonce = Some(p_nonce);
                                    let _ = ev_tx.send(NetEvent::MatchReady {
                                        floor_seed,
                                        is_host: role == SessionRole::Host,
                                        transport,
                                    });
                                } else {
                                    let _ = ev_tx.send(NetEvent::TransportChanged(transport));
                                }
                            }
                        }
                        continue;
                    }
                    if direct_peer == Some(src) {
                        last_direct_rx = Instant::now();
                        last_any_rx = Instant::now();
                        let copy = rx_buf[..len].to_vec();
                        handle_game_datagram(
                            &copy,
                            Some(src),
                            start_time,
                            &mut has_remote_seq,
                            &mut remote_seq,
                            &mut ack_bits,
                            &mut local_seq,
                            &mut pending,
                            &mut seen_ev_ids,
                            &mut seen_ev_cursor,
                            &mut rtt_ms,
                            &mut tx_buf,
                            transport,
                            direct_peer,
                            &mut mqtt,
                            &tx_topic,
                            token,
                            local_nonce,
                            &udp,
                            &ev_tx,
                            &info,
                        );
                    }
                }
                Err(_) => break,
            }
        }

        // H. Direct P2P health watchdog -> auto-fallback to Internet Relay if direct UDP drops!
        if matches!(transport, TransportMode::DirectP2p)
            && mqtt.is_some()
            && last_direct_rx.elapsed() > Duration::from_millis(3200)
        {
            direct_peer = None;
            transport = TransportMode::InternetRelay;
            update_info(&info, |i| {
                i.transport = transport;
                i.status_line = "CONNECTED // INET RELAY".to_string();
            });
            let _ = ev_tx.send(NetEvent::TransportChanged(transport));
        }

        // I. Retransmit unacked reliable events every 250ms
        if matched && !pending.is_empty() {
            let now = Instant::now();
            pending.retain(|e| e.retries < 8);
            for i in 0..pending.len() {
                if now.duration_since(pending[i].last_sent).as_millis() >= 250 {
                    let seq = local_seq;
                    local_seq = local_seq.wrapping_add(1);
                    pending[i].seq = seq;
                    pending[i].last_sent = now;
                    pending[i].retries += 1;
                    let plen = pending[i].payload_len;
                    let mut hdr = PacketHeader::new(
                        PacketKind::SlabEvent,
                        FLAG_RELIABLE,
                        seq,
                        remote_seq,
                        ack_bits,
                        pending[i].sim_tick,
                        plen as u16,
                    );
                    PacketHeader::seal_datagram(&mut hdr, &pending[i].payload[..plen], &mut tx_buf);
                    send_datagram(&tx_buf, transport, direct_peer, &mut mqtt, &tx_topic, token, local_nonce, &udp);
                }
            }
        }

        // J. Periodic RTT Ping (every 1.2s while matched)
        if matched && last_ping_tx.elapsed() >= Duration::from_millis(1200) {
            last_ping_tx = Instant::now();
            let now_ms = start_time.elapsed().as_millis() as u64;
            let seq = local_seq;
            local_seq = local_seq.wrapping_add(1);
            let mut hdr = PacketHeader::new(PacketKind::Ping, 0, seq, remote_seq, ack_bits, 0, 8);
            PacketHeader::seal_datagram(&mut hdr, &now_ms.to_le_bytes(), &mut tx_buf);
            send_datagram(&tx_buf, transport, direct_peer, &mut mqtt, &tx_topic, token, local_nonce, &udp);
        }

        // Keep CPU usage negligible (~200 Hz poll cadence)
        let _ = last_any_rx;
        thread::sleep(Duration::from_millis(5));
    }

    // Clean shutdown: notify peer & clear retained host room offer
    if let Some(mut c) = mqtt {
        let mut bye = Vec::with_capacity(17);
        bye.extend_from_slice(&SBRV_MAGIC);
        bye.extend_from_slice(&token.to_le_bytes());
        bye.push(MSG_BYE);
        bye.extend_from_slice(&local_nonce.to_le_bytes());
        c.publish(&tx_topic, &bye, false);
        if role == SessionRole::Host {
            // Empty retained payload clears stale room offer from broker
            c.publish(&tx_topic, &[], true);
        }
        c.disconnect();
    }
    if let Some(addr) = direct_peer {
        let mut hdr = PacketHeader::new(PacketKind::Disconnect, 0, local_seq, remote_seq, ack_bits, 0, 0);
        PacketHeader::seal_datagram(&mut hdr, &[], &mut tx_buf);
        let _ = udp.send_to(&tx_buf, addr);
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_game_datagram(
    datagram: &[u8],
    _src: Option<SocketAddr>,
    start_time: Instant,
    has_remote_seq: &mut bool,
    remote_seq: &mut u16,
    ack_bits: &mut u32,
    local_seq: &mut u16,
    pending: &mut Vec<PendingEvent>,
    seen_ev_ids: &mut [u32; 64],
    seen_ev_cursor: &mut usize,
    rtt_ms: &mut f32,
    tx_buf: &mut Vec<u8>,
    transport: TransportMode,
    direct_peer: Option<SocketAddr>,
    mqtt: &mut Option<MqttClient>,
    tx_topic: &str,
    token: u32,
    local_nonce: u64,
    udp: &UdpSocket,
    ev_tx: &Sender<NetEvent>,
    info: &Arc<Mutex<SessionInfo>>,
) {
    let Some((hdr, payload)) = PacketHeader::verify_and_parse(datagram) else {
        return;
    };
    let Some(kind) = PacketKind::from_u8(hdr.kind) else { return };
    record_seq_state(has_remote_seq, remote_seq, ack_bits, hdr.seq);
    process_ack_list(pending, hdr.ack, hdr.ack_bits);

    match kind {
        PacketKind::WorldSnapshot => {
            if let Some(s) = decode_snapshot(payload) {
                let _ = ev_tx.send(NetEvent::Snapshot(hdr.sim_tick, s));
            }
        }
        PacketKind::SlabEvent => {
            if let Some((ev_id, ev)) = decode_reliable(payload) {
                if !seen_ev_ids.contains(&ev_id) {
                    seen_ev_ids[*seen_ev_cursor] = ev_id;
                    *seen_ev_cursor = (*seen_ev_cursor + 1) % seen_ev_ids.len();
                    let _ = ev_tx.send(NetEvent::Reliable(ev));
                }
            }
        }
        PacketKind::Ping if payload.len() >= 8 => {
            let seq = *local_seq;
            *local_seq = local_seq.wrapping_add(1);
            let mut rhdr = PacketHeader::new(PacketKind::Pong, 0, seq, *remote_seq, *ack_bits, 0, 8);
            PacketHeader::seal_datagram(&mut rhdr, &payload[0..8], tx_buf);
            if matches!(transport, TransportMode::DirectP2p | TransportMode::LanDirect) {
                if let Some(addr) = direct_peer {
                    let _ = udp.send_to(tx_buf, addr);
                    return;
                }
            }
            if let Some(c) = mqtt.as_mut() {
                let mut env = Vec::with_capacity(17 + tx_buf.len());
                env.extend_from_slice(&SBRV_MAGIC);
                env.extend_from_slice(&token.to_le_bytes());
                env.push(MSG_GAME_DATA);
                env.extend_from_slice(&local_nonce.to_le_bytes());
                env.extend_from_slice(tx_buf);
                c.publish(tx_topic, &env, false);
            }
        }
        PacketKind::Pong if payload.len() >= 8 => {
            let sent_ms = u64::from_le_bytes(payload[0..8].try_into().unwrap());
            let now_ms = start_time.elapsed().as_millis() as u64;
            let sample = now_ms.saturating_sub(sent_ms).min(2000) as f32;
            *rtt_ms = if *rtt_ms <= 0.1 { sample } else { *rtt_ms * 0.7 + sample * 0.3 };
            let r = *rtt_ms;
            update_info(info, |i| {
                i.rtt_ms = r;
            });
        }
        PacketKind::Disconnect => {
            let _ = ev_tx.send(NetEvent::Disconnected);
        }
        _ => {}
    }
}

fn push_peer_candidates(
    out: &mut Vec<SocketAddr>,
    peer_pub_ip: [u8; 4],
    peer_pub_port: u16,
    peer_lan_ip: [u8; 4],
    peer_lan_port: u16,
    my_pub_ip: [u8; 4],
    my_lan_ip: [u8; 4],
) {
    let mut add = |ip: [u8; 4], port: u16| {
        if port == 0 || ip == [0, 0, 0, 0] {
            return;
        }
        let a = SocketAddr::new(IpAddr::V4(Ipv4Addr::from(ip)), port);
        if !out.contains(&a) {
            out.push(a);
        }
    };
    add(peer_pub_ip, peer_pub_port);
    // Same NAT / LAN or same PC fast-path candidates
    if peer_lan_port != 0 {
        add(peer_lan_ip, peer_lan_port);
        if peer_lan_ip == my_lan_ip || (peer_pub_ip != [0, 0, 0, 0] && peer_pub_ip == my_pub_ip) {
            add([127, 0, 0, 1], peer_lan_port);
        }
    }
}

fn build_host_offer(
    token: u32,
    host_nonce: u64,
    floor_seed: u64,
    pub_ip: [u8; 4],
    pub_port: u16,
    lan_ip: [u8; 4],
    lan_port: u16,
) -> Vec<u8> {
    let mut b = Vec::with_capacity(41);
    b.extend_from_slice(&SBRV_MAGIC);
    b.extend_from_slice(&token.to_le_bytes());
    b.push(MSG_HOST_OFFER);
    b.extend_from_slice(&host_nonce.to_le_bytes());
    b.extend_from_slice(&floor_seed.to_le_bytes());
    b.extend_from_slice(&pub_ip);
    b.extend_from_slice(&pub_port.to_le_bytes());
    b.extend_from_slice(&lan_ip);
    b.extend_from_slice(&lan_port.to_le_bytes());
    b.extend_from_slice(&[0u8; 4]);
    b
}

fn build_join_offer(
    token: u32,
    join_nonce: u64,
    pub_ip: [u8; 4],
    pub_port: u16,
    lan_ip: [u8; 4],
    lan_port: u16,
) -> Vec<u8> {
    let mut b = Vec::with_capacity(33);
    b.extend_from_slice(&SBRV_MAGIC);
    b.extend_from_slice(&token.to_le_bytes());
    b.push(MSG_JOIN_OFFER);
    b.extend_from_slice(&join_nonce.to_le_bytes());
    b.extend_from_slice(&pub_ip);
    b.extend_from_slice(&pub_port.to_le_bytes());
    b.extend_from_slice(&lan_ip);
    b.extend_from_slice(&lan_port.to_le_bytes());
    b.extend_from_slice(&[0u8; 4]);
    b
}

fn build_host_ack(
    token: u32,
    host_nonce: u64,
    join_nonce: u64,
    floor_seed: u64,
    pub_ip: [u8; 4],
    pub_port: u16,
    lan_ip: [u8; 4],
    lan_port: u16,
) -> Vec<u8> {
    let mut b = Vec::with_capacity(49);
    b.extend_from_slice(&SBRV_MAGIC);
    b.extend_from_slice(&token.to_le_bytes());
    b.push(MSG_HOST_ACK);
    b.extend_from_slice(&host_nonce.to_le_bytes());
    b.extend_from_slice(&join_nonce.to_le_bytes());
    b.extend_from_slice(&floor_seed.to_le_bytes());
    b.extend_from_slice(&pub_ip);
    b.extend_from_slice(&pub_port.to_le_bytes());
    b.extend_from_slice(&lan_ip);
    b.extend_from_slice(&lan_port.to_le_bytes());
    b.extend_from_slice(&[0u8; 4]);
    b
}

fn update_info<F: FnOnce(&mut SessionInfo)>(info: &Arc<Mutex<SessionInfo>>, f: F) {
    if let Ok(mut g) = info.lock() {
        f(&mut g);
    }
}
