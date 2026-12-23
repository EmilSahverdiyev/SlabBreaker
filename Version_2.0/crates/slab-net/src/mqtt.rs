use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

/// Free, public, zero-auth MQTT 3.1.1 brokers used in deterministic failover order
/// for Internet room rendezvous, UDP hole-punch signaling, and strict-NAT relay fallback.
pub const RENDEZVOUS_BROKERS: &[(&str, u16)] = &[
    ("broker.emqx.io", 1883),
    ("broker.hivemq.com", 1883),
    ("test.mosquitto.org", 1883),
];

/// Minimal zero-dependency non-blocking MQTT 3.1.1 client over pure-Rust `TcpStream`.
pub struct MqttClient {
    stream: TcpStream,
    rx_buf: Vec<u8>,
    tx_buf: Vec<u8>,
    next_pkt_id: u16,
    last_ping: Instant,
    broker_name: &'static str,
}

impl MqttClient {
    /// Connects to the first reachable public rendezvous broker in deterministic priority order.
    pub fn connect_any(client_id: &str) -> Result<Self, String> {
        let mut last_err = String::from("No broker reachable");
        for &(host, port) in RENDEZVOUS_BROKERS {
            match Self::connect_one(host, port, client_id) {
                Ok(client) => return Ok(client),
                Err(e) => last_err = format!("{host}: {e}"),
            }
        }
        Err(last_err)
    }

    fn connect_one(host: &'static str, port: u16, client_id: &str) -> Result<Self, String> {
        let mut v4_addr: Option<SocketAddr> = None;
        let addrs = (host, port).to_socket_addrs().map_err(|e| format!("DNS: {e}"))?;
        for a in addrs {
            if a.is_ipv4() {
                v4_addr = Some(a);
                break;
            }
        }
        let addr = v4_addr.ok_or_else(|| "no IPv4".to_string())?;
        let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(2400))
            .map_err(|e| format!("TCP: {e}"))?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_millis(2200)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(2200)));

        // Build MQTT 3.1.1 CONNECT packet
        let cid = client_id.as_bytes();
        let mut body = Vec::with_capacity(12 + cid.len());
        body.extend_from_slice(&[0x00, 0x04, b'M', b'Q', b'T', b'T']); // Protocol Name
        body.push(0x04); // Protocol Level 4 (MQTT 3.1.1)
        body.push(0x02); // Clean Session
        body.extend_from_slice(&30u16.to_be_bytes()); // KeepAlive = 30s
        body.extend_from_slice(&(cid.len() as u16).to_be_bytes());
        body.extend_from_slice(cid);

        let mut pkt = Vec::with_capacity(2 + body.len());
        pkt.push(0x10); // CONNECT
        encode_rem_len(body.len(), &mut pkt);
        pkt.extend_from_slice(&body);
        stream.write_all(&pkt).map_err(|e| format!("send CONNECT: {e}"))?;

        let mut ack = [0u8; 4];
        stream.read_exact(&mut ack).map_err(|e| format!("read CONNACK: {e}"))?;
        if ack[0] != 0x20 || ack[1] != 0x02 || ack[3] != 0x00 {
            return Err(format!("CONNACK rejected: {:02X?}", ack));
        }

        stream.set_nonblocking(true).map_err(|e| format!("nonblocking: {e}"))?;
        Ok(Self {
            stream,
            rx_buf: Vec::with_capacity(4096),
            tx_buf: Vec::with_capacity(4096),
            next_pkt_id: 1,
            last_ping: Instant::now(),
            broker_name: host,
        })
    }

    pub fn broker_name(&self) -> &'static str {
        self.broker_name
    }

    pub fn subscribe(&mut self, topic: &str) -> bool {
        let tb = topic.as_bytes();
        let pid = self.next_pkt_id;
        self.next_pkt_id = self.next_pkt_id.wrapping_add(1).max(1);
        let rem = 2 + 2 + tb.len() + 1;
        self.tx_buf.push(0x82); // SUBSCRIBE (required flags 0010)
        encode_rem_len(rem, &mut self.tx_buf);
        self.tx_buf.extend_from_slice(&pid.to_be_bytes());
        self.tx_buf.extend_from_slice(&(tb.len() as u16).to_be_bytes());
        self.tx_buf.extend_from_slice(tb);
        self.tx_buf.push(0x00); // QoS 0
        self.flush_tx()
    }

    pub fn publish(&mut self, topic: &str, payload: &[u8], retain: bool) -> bool {
        let tb = topic.as_bytes();
        let rem = 2 + tb.len() + payload.len();
        self.tx_buf.push(if retain { 0x31 } else { 0x30 }); // PUBLISH QoS 0
        encode_rem_len(rem, &mut self.tx_buf);
        self.tx_buf.extend_from_slice(&(tb.len() as u16).to_be_bytes());
        self.tx_buf.extend_from_slice(tb);
        self.tx_buf.extend_from_slice(payload);
        self.flush_tx()
    }

    pub fn maybe_ping(&mut self) -> bool {
        if self.last_ping.elapsed() >= Duration::from_secs(14) {
            self.last_ping = Instant::now();
            self.tx_buf.extend_from_slice(&[0xC0, 0x00]); // PINGREQ
            return self.flush_tx();
        }
        true
    }

    pub fn disconnect(&mut self) {
        self.tx_buf.extend_from_slice(&[0xE0, 0x00]); // DISCONNECT
        let _ = self.flush_tx();
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }

    fn flush_tx(&mut self) -> bool {
        while !self.tx_buf.is_empty() {
            match self.stream.write(&self.tx_buf) {
                Ok(0) => return false,
                Ok(n) => {
                    self.tx_buf.drain(0..n);
                }
                Err(ref e) if e.kind() == ErrorKind::WouldBlock => {
                    // Prevent unbounded growth if TCP stalls
                    if self.tx_buf.len() > 65_536 {
                        return false;
                    }
                    return true;
                }
                Err(_) => return false,
            }
        }
        true
    }

    /// Reads incoming TCP bytes and extracts all complete MQTT PUBLISH messages.
    /// Returns `false` if the broker connection dropped.
    pub fn poll(&mut self, out: &mut Vec<(String, Vec<u8>)>) -> bool {
        if !self.flush_tx() {
            return false;
        }
        let mut tmp = [0u8; 2048];
        loop {
            match self.stream.read(&mut tmp) {
                Ok(0) => return false,
                Ok(n) => {
                    self.rx_buf.extend_from_slice(&tmp[..n]);
                    if self.rx_buf.len() > 131_072 {
                        self.rx_buf.clear();
                        return false;
                    }
                }
                Err(ref e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(_) => return false,
            }
        }

        loop {
            if self.rx_buf.len() < 2 {
                break;
            }
            let header = self.rx_buf[0];
            let Some((rem_len, hdr_bytes)) = decode_rem_len(&self.rx_buf[1..]) else {
                break;
            };
            let total = 1 + hdr_bytes + rem_len;
            if self.rx_buf.len() < total {
                break;
            }
            let pkt_type = header >> 4;
            let body = &self.rx_buf[1 + hdr_bytes..total];

            if pkt_type == 3 && body.len() >= 2 {
                // PUBLISH
                let qos = (header >> 1) & 0x03;
                let tlen = u16::from_be_bytes([body[0], body[1]]) as usize;
                let mut pos = 2 + tlen;
                if pos <= body.len() {
                    let topic = String::from_utf8_lossy(&body[2..2 + tlen]).into_owned();
                    if qos > 0 {
                        pos += 2; // Skip Packet Identifier if broker sent QoS > 0
                    }
                    if pos <= body.len() {
                        out.push((topic, body[pos..].to_vec()));
                    }
                }
            }
            self.rx_buf.drain(0..total);
        }
        true
    }
}

fn encode_rem_len(mut len: usize, out: &mut Vec<u8>) {
    loop {
        let mut byte = (len % 128) as u8;
        len /= 128;
        if len > 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if len == 0 {
            break;
        }
    }
}

fn decode_rem_len(buf: &[u8]) -> Option<(usize, usize)> {
    let mut mult = 1usize;
    let mut val = 0usize;
    for (i, &b) in buf.iter().take(4).enumerate() {
        val += ((b & 0x7F) as usize) * mult;
        if (b & 0x80) == 0 {
            return Some((val, i + 1));
        }
        mult *= 128;
    }
    None
}
