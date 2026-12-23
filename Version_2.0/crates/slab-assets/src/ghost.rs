#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct GhostSample {
    pub tick: u32,
    pub pos_cm: [i16; 3],
    pub yaw_q: u8,
    pub pitch_q: i8,
    pub flags: u8,
}

const GHOST_MAGIC: &[u8; 4] = b"SLBG";

pub fn encode_ghost(seed: u64, time_ms: u32, samples: &[GhostSample]) -> Vec<u8> {
    let mut out = Vec::with_capacity(20 + samples.len() * 13);
    out.extend_from_slice(GHOST_MAGIC);
    out.extend_from_slice(&seed.to_le_bytes());
    out.extend_from_slice(&time_ms.to_le_bytes());
    out.extend_from_slice(&(samples.len() as u32).to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.tick.to_le_bytes());
        for c in s.pos_cm {
            out.extend_from_slice(&c.to_le_bytes());
        }
        out.push(s.yaw_q);
        out.push(s.pitch_q as u8);
        out.push(s.flags);
    }
    out
}

pub fn decode_ghost(bytes: &[u8]) -> Option<(u64, u32, Vec<GhostSample>)> {
    if bytes.len() < 20 || &bytes[0..4] != GHOST_MAGIC {
        return None;
    }
    let seed = u64::from_le_bytes(bytes[4..12].try_into().ok()?);
    let time_ms = u32::from_le_bytes(bytes[12..16].try_into().ok()?);
    let count = u32::from_le_bytes(bytes[16..20].try_into().ok()?) as usize;
    if bytes.len() < 20 + count * 13 {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    let mut off = 20;
    for _ in 0..count {
        let tick = u32::from_le_bytes(bytes[off..off + 4].try_into().ok()?);
        let px = i16::from_le_bytes(bytes[off + 4..off + 6].try_into().ok()?);
        let py = i16::from_le_bytes(bytes[off + 6..off + 8].try_into().ok()?);
        let pz = i16::from_le_bytes(bytes[off + 8..off + 10].try_into().ok()?);
        let yaw_q = bytes[off + 10];
        let pitch_q = bytes[off + 11] as i8;
        let flags = bytes[off + 12];
        out.push(GhostSample { tick, pos_cm: [px, py, pz], yaw_q, pitch_q, flags });
        off += 13;
    }
    Some((seed, time_ms, out))
}
