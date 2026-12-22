use std::net::{SocketAddr, UdpSocket};
use std::time::Instant;
use crate::packet::{PacketHeader, PacketKind, FLAG_RELIABLE, HEADER_SIZE};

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
}

#[derive(Copy, Clone, Debug)]
pub enum NetEvent {
    PeerConnected(SocketAddr),
    Snapshot(u32, DuelSnapshot),
    Input(NetInputFrame),
    Reliable(ReliableEvent),
    Disconnected,
}

struct PendingEvent {
    seq: u16,
    sim_tick: u32,
    payload: [u8; 13],
    last_sent: Instant,
    retries: u8,
}

/// Pure-Rust non-blocking UDP peer for 1v1 LAN Duel mode.
pub struct DuelPeer {
    socket: UdpSocket,
    remote: Option<SocketAddr>,
    local_seq: u16,
    remote_seq: u16,
    has_remote_seq: bool,
    ack_bits: u32,
    rtt_ms: f32,
    next_ev_id: u32,
    seen_ev_ids: [u32; 32],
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
            seen_ev_ids: [0; 32],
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
        let mut hdr = PacketHeader::new(PacketKind::Discovery, 0, self.next_seq(), self.remote_seq, self.ack_bits, 0, payload.len() as u16);
        PacketHeader::seal_datagram(&mut hdr, &payload, &mut self.tx_buf);
        let _ = self.socket.send_to(&self.tx_buf, SocketAddr::from(([255, 255, 255, 255], port)));
    }

    pub fn send_snapshot(&mut self, sim_tick: u32, s: &DuelSnapshot) {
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
        let mut p = [0u8; 13];
        p[0..4].copy_from_slice(&ev_id.to_le_bytes());
        match ev {
            ReliableEvent::SlabDamaged { slab_id, dmg_q } => {
                p[4] = 1;
                p[5..9].copy_from_slice(&slab_id.to_le_bytes());
                p[9..11].copy_from_slice(&dmg_q.to_le_bytes());
            }
            ReliableEvent::SlabCollapsed { slab_id } => {
                p[4] = 2;
                p[5..9].copy_from_slice(&slab_id.to_le_bytes());
            }
            ReliableEvent::ParrySuccess { tick } => {
                p[4] = 3;
                p[5..9].copy_from_slice(&tick.to_le_bytes());
            }
            ReliableEvent::RelayShattered { relay_idx, attacker } => {
                p[4] = 4;
                p[5] = relay_idx;
                p[6] = attacker;
            }
            ReliableEvent::RoundEnd { winner, score } => {
                p[4] = 5;
                p[5] = winner;
                p[6..8].copy_from_slice(&score.to_le_bytes());
            }
        }
        let seq = self.next_seq();
        let mut hdr = PacketHeader::new(PacketKind::SlabEvent, FLAG_RELIABLE, seq, self.remote_seq, self.ack_bits, sim_tick, p.len() as u16);
        PacketHeader::seal_datagram(&mut hdr, &p, &mut self.tx_buf);
        let _ = self.socket.send_to(&self.tx_buf, addr);
        self.pending.push(PendingEvent {
            seq,
            sim_tick,
            payload: p,
            last_sent: Instant::now(),
            retries: 0,
        });
    }

    pub fn poll(&mut self, out: &mut Vec<NetEvent>) {
        // Retransmit unacked reliable events with fresh seq every 250ms (max 8 attempts)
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
                let (sim_tick, payload) = (self.pending[i].sim_tick, self.pending[i].payload);
                self.pending[i].seq = seq;
                self.pending[i].last_sent = now;
                self.pending[i].retries += 1;
                let mut hdr = PacketHeader::new(PacketKind::SlabEvent, FLAG_RELIABLE, seq, self.remote_seq, self.ack_bits, sim_tick, payload.len() as u16);
                PacketHeader::seal_datagram(&mut hdr, &payload, &mut self.tx_buf);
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
                        PacketKind::WorldSnapshot if payload.len() >= 21 => {
                            let s = DuelSnapshot {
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
                            };
                            out.push(NetEvent::Snapshot(hdr.sim_tick, s));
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
                        PacketKind::SlabEvent if payload.len() >= 13 => {
                            let ev_id = u32::from_le_bytes(payload[0..4].try_into().unwrap());
                            if self.seen_ev_ids.contains(&ev_id) {
                                continue;
                            }
                            self.seen_ev_ids[self.seen_ev_cursor] = ev_id;
                            self.seen_ev_cursor = (self.seen_ev_cursor + 1) % self.seen_ev_ids.len();
                            let ev = match payload[4] {
                                1 => Some(ReliableEvent::SlabDamaged {
                                    slab_id: u32::from_le_bytes(payload[5..9].try_into().unwrap()),
                                    dmg_q: u16::from_le_bytes([payload[9], payload[10]]),
                                }),
                                2 => Some(ReliableEvent::SlabCollapsed {
                                    slab_id: u32::from_le_bytes(payload[5..9].try_into().unwrap()),
                                }),
                                3 => Some(ReliableEvent::ParrySuccess {
                                    tick: u32::from_le_bytes(payload[5..9].try_into().unwrap()),
                                }),
                                4 => Some(ReliableEvent::RelayShattered {
                                    relay_idx: payload[5],
                                    attacker: payload[6],
                                }),
                                5 => Some(ReliableEvent::RoundEnd {
                                    winner: payload[5],
                                    score: u16::from_le_bytes([payload[6], payload[7]]),
                                }),
                                _ => None,
                            };
                            if let Some(e) = ev {
                                out.push(NetEvent::Reliable(e));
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
        if !self.has_remote_seq {
            self.has_remote_seq = true;
            self.remote_seq = seq;
            self.ack_bits = 0;
            return;
        }
        let raw_diff = seq.wrapping_sub(self.remote_seq);
        if raw_diff == 0 || raw_diff == 0x8000 {
            return;
        }
        if raw_diff < 0x8000 {
            let shift = raw_diff as u32;
            if shift <= 32 {
                let shifted = if shift == 32 { 0 } else { self.ack_bits << shift };
                self.ack_bits = shifted | (1u32 << (shift - 1));
            } else {
                self.ack_bits = 0;
            }
            self.remote_seq = seq;
        } else {
            let back = raw_diff.wrapping_neg() as u32;
            if back <= 32 {
                self.ack_bits |= 1u32 << (back - 1);
            }
        }
    }

    fn process_acks(&mut self, ack: u16, bits: u32) {
        self.pending.retain(|p| {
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
}
