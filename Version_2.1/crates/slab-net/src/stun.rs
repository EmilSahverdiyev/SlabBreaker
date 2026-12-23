use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

pub const STUN_SERVERS: &[(&str, u16)] = &[
    ("stun.l.google.com", 19302),
    ("stun1.l.google.com", 19302),
    ("stun.cloudflare.com", 3478),
];

pub const STUN_MAGIC_COOKIE: [u8; 4] = [0x21, 0x12, 0xA4, 0x42];

/// Builds a 20-byte RFC 5389 STUN Binding Request.
pub fn build_binding_request(tx_id: [u8; 12]) -> [u8; 20] {
    let mut pkt = [0u8; 20];
    pkt[0] = 0x00;
    pkt[1] = 0x01; // Binding Request
    pkt[2] = 0x00;
    pkt[3] = 0x00; // Length = 0
    pkt[4..8].copy_from_slice(&STUN_MAGIC_COOKIE);
    pkt[8..20].copy_from_slice(&tx_id);
    pkt
}

#[inline]
pub fn is_stun_packet(buf: &[u8]) -> bool {
    buf.len() >= 20 && buf[4..8] == STUN_MAGIC_COOKIE
}

/// Parses an RFC 5389 STUN Binding Response (`XOR-MAPPED-ADDRESS` or `MAPPED-ADDRESS`).
pub fn parse_binding_response(buf: &[u8], expected_tx: Option<[u8; 12]>) -> Option<SocketAddr> {
    if buf.len() < 20 {
        return None;
    }
    // 0x0101 = Binding Success Response
    if buf[0] != 0x01 || buf[1] != 0x01 || buf[4..8] != STUN_MAGIC_COOKIE {
        return None;
    }
    if let Some(tx) = expected_tx {
        if buf[8..20] != tx {
            return None;
        }
    }
    let msg_len = u16::from_be_bytes([buf[2], buf[3]]) as usize;
    let end = (20 + msg_len).min(buf.len());
    let mut off = 20;
    let mut fallback_mapped: Option<SocketAddr> = None;

    while off + 4 <= end {
        let attr_type = u16::from_be_bytes([buf[off], buf[off + 1]]);
        let attr_len = u16::from_be_bytes([buf[off + 2], buf[off + 3]]) as usize;
        off += 4;
        if off + attr_len > end {
            break;
        }
        let val = &buf[off..off + attr_len];
        if attr_type == 0x0020 && val.len() >= 8 && val[1] == 0x01 {
            // XOR-MAPPED-ADDRESS (IPv4)
            let xport = u16::from_be_bytes([val[2], val[3]]) ^ 0x2112;
            let xip = [
                val[4] ^ STUN_MAGIC_COOKIE[0],
                val[5] ^ STUN_MAGIC_COOKIE[1],
                val[6] ^ STUN_MAGIC_COOKIE[2],
                val[7] ^ STUN_MAGIC_COOKIE[3],
            ];
            return Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::from(xip)), xport));
        } else if attr_type == 0x0001 && val.len() >= 8 && val[1] == 0x01 {
            // MAPPED-ADDRESS (IPv4)
            let port = u16::from_be_bytes([val[2], val[3]]);
            let ip = [val[4], val[5], val[6], val[7]];
            fallback_mapped = Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::from(ip)), port));
        }
        // Attributes are 4-byte aligned
        off += (attr_len + 3) & !3;
    }
    fallback_mapped
}

/// Discovers the local LAN IPv4 address via OS routing table lookup (no packet sent).
pub fn discover_local_lan_ip() -> [u8; 4] {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(SocketAddr::V4(v4)) = sock.local_addr() {
                let oct = v4.ip().octets();
                if oct != [0, 0, 0, 0] {
                    return oct;
                }
            }
        }
    }
    [127, 0, 0, 1]
}

/// Queries public STUN servers on the ALREADY-BOUND game UDP socket so NAT keeps the same external port.
pub fn query_stun_on_socket(socket: &UdpSocket, tx_id: [u8; 12]) -> Option<SocketAddr> {
    let req = build_binding_request(tx_id);
    let mut sent_any = false;
    for &(host, port) in STUN_SERVERS {
        if let Ok(addrs) = (host, port).to_socket_addrs() {
            for addr in addrs {
                if addr.is_ipv4() {
                    if socket.send_to(&req, addr).is_ok() {
                        sent_any = true;
                        break;
                    }
                }
            }
        }
    }
    if !sent_any {
        return None;
    }
    let start = Instant::now();
    let mut buf = [0u8; 512];
    while start.elapsed() < Duration::from_millis(900) {
        match socket.recv_from(&mut buf) {
            Ok((n, _)) => {
                if let Some(mapped) = parse_binding_response(&buf[..n], Some(tx_id)) {
                    return Some(mapped);
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(12));
            }
            Err(_) => {
                std::thread::sleep(Duration::from_millis(12));
            }
        }
    }
    None
}
