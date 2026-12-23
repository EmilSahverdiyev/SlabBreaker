pub const PACKET_MAGIC: u16 = 0x5342; // "SB"
pub const PROTO_VERSION: u8 = 1;
pub const HEADER_SIZE: usize = 20;
pub const MAX_PAYLOAD: usize = 1180;

pub const FLAG_RELIABLE: u8 = 1 << 4;
pub const FLAG_HAS_EVENTS: u8 = 1 << 5;
pub const FLAG_DUEL_HOST: u8 = 1 << 6;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(u8)]
pub enum PacketKind {
    Discovery = 1,
    Handshake = 2,
    InputBundle = 3,
    WorldSnapshot = 4,
    SlabEvent = 5,
    Ping = 6,
    Pong = 7,
    Disconnect = 8,
}

impl PacketKind {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::Discovery),
            2 => Some(Self::Handshake),
            3 => Some(Self::InputBundle),
            4 => Some(Self::WorldSnapshot),
            5 => Some(Self::SlabEvent),
            6 => Some(Self::Ping),
            7 => Some(Self::Pong),
            8 => Some(Self::Disconnect),
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct PacketHeader {
    pub magic: u16,
    pub version_flags: u8,
    pub kind: u8,
    pub seq: u16,
    pub ack: u16,
    pub ack_bits: u32,
    pub sim_tick: u32,
    pub payload_len: u16,
    pub checksum: u16,
}

pub fn crc16_ccitt_two(a: &[u8], b: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &byte in a.iter().chain(b.iter()) {
        crc ^= (byte as u16) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

pub fn crc16_ccitt(data: &[u8]) -> u16 {
    crc16_ccitt_two(data, &[])
}

impl PacketHeader {
    pub fn new(kind: PacketKind, flags: u8, seq: u16, ack: u16, ack_bits: u32, sim_tick: u32, payload_len: u16) -> Self {
        Self {
            magic: PACKET_MAGIC,
            version_flags: (PROTO_VERSION & 0x0F) | (flags & 0xF0),
            kind: kind as u8,
            seq,
            ack,
            ack_bits,
            sim_tick,
            payload_len,
            checksum: 0,
        }
    }

    pub fn write_le(&self, dst: &mut [u8; HEADER_SIZE]) {
        dst[0..2].copy_from_slice(&self.magic.to_le_bytes());
        dst[2] = self.version_flags;
        dst[3] = self.kind;
        dst[4..6].copy_from_slice(&self.seq.to_le_bytes());
        dst[6..8].copy_from_slice(&self.ack.to_le_bytes());
        dst[8..12].copy_from_slice(&self.ack_bits.to_le_bytes());
        dst[12..16].copy_from_slice(&self.sim_tick.to_le_bytes());
        dst[16..18].copy_from_slice(&self.payload_len.to_le_bytes());
        dst[18..20].copy_from_slice(&self.checksum.to_le_bytes());
    }

    pub fn read_le(src: &[u8; HEADER_SIZE]) -> Option<Self> {
        let magic = u16::from_le_bytes([src[0], src[1]]);
        if magic != PACKET_MAGIC {
            return None;
        }
        let version_flags = src[2];
        if (version_flags & 0x0F) != PROTO_VERSION {
            return None;
        }
        let payload_len = u16::from_le_bytes([src[16], src[17]]);
        if payload_len as usize > MAX_PAYLOAD {
            return None;
        }
        Some(Self {
            magic,
            version_flags,
            kind: src[3],
            seq: u16::from_le_bytes([src[4], src[5]]),
            ack: u16::from_le_bytes([src[6], src[7]]),
            ack_bits: u32::from_le_bytes([src[8], src[9], src[10], src[11]]),
            sim_tick: u32::from_le_bytes([src[12], src[13], src[14], src[15]]),
            payload_len,
            checksum: u16::from_le_bytes([src[18], src[19]]),
        })
    }

    pub fn seal_datagram(header: &mut Self, payload: &[u8], out: &mut Vec<u8>) {
        header.payload_len = payload.len() as u16;
        header.checksum = 0;
        let mut hdr = [0u8; HEADER_SIZE];
        header.write_le(&mut hdr);
        out.clear();
        out.extend_from_slice(&hdr);
        out.extend_from_slice(payload);
        let crc = crc16_ccitt_two(&out[0..18], &out[HEADER_SIZE..]);
        header.checksum = crc;
        out[18..20].copy_from_slice(&crc.to_le_bytes());
    }

    pub fn verify_and_parse(datagram: &[u8]) -> Option<(Self, &[u8])> {
        if datagram.len() < HEADER_SIZE {
            return None;
        }
        let hdr_bytes: &[u8; HEADER_SIZE] = datagram[0..HEADER_SIZE].try_into().ok()?;
        let header = Self::read_le(hdr_bytes)?;
        let expected_len = HEADER_SIZE + header.payload_len as usize;
        if datagram.len() < expected_len {
            return None;
        }
        let payload = &datagram[HEADER_SIZE..expected_len];
        if crc16_ccitt_two(&datagram[0..18], payload) != header.checksum {
            return None;
        }
        Some((header, payload))
    }
}
