use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static CODE_SALT: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

/// 4-part room code where each segment is a byte `0..=255` formatted in uppercase hex `00`..`FF` (0-9, A-F).
/// Example: `A7-3F-C0-19`
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
pub struct RoomCode(pub [u8; 4]);

impl RoomCode {
    /// Generates a fresh high-entropy 4-part hex room code (`00..FF` x 4).
    pub fn generate() -> Self {
        let now_ns = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x51AB_2026_1223);
        let salt = CODE_SALT.fetch_add(0xBF58_476D_1CE4_E5B9, Ordering::Relaxed);
        let stack_addr = (&now_ns as *const u64 as usize) as u64;
        let mut x = now_ns ^ salt.rotate_left(17) ^ stack_addr.rotate_left(31);
        // SplitMix64 finalizer
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        let mut bytes = [
            ((x >> 0) & 0xFF) as u8,
            ((x >> 8) & 0xFF) as u8,
            ((x >> 16) & 0xFF) as u8,
            ((x >> 24) & 0xFF) as u8,
        ];
        if bytes == [0, 0, 0, 0] || bytes == [0xFF, 0xFF, 0xFF, 0xFF] {
            bytes = [0xA7, 0x3F, 0x09, 0xC4];
        }
        Self(bytes)
    }

    /// Formats as `XX-XX-XX-XX` where each part is `00`..`FF` (`0-255`, `0-9` / `A-F`).
    pub fn format(&self) -> String {
        format!(
            "{:02X}-{:02X}-{:02X}-{:02X}",
            self.0[0], self.0[1], self.0[2], self.0[3]
        )
    }

    /// Formats as compact 8 uppercase hex chars `XXXXXXXX`.
    pub fn format_compact(&self) -> String {
        format!(
            "{:02X}{:02X}{:02X}{:02X}",
            self.0[0], self.0[1], self.0[2], self.0[3]
        )
    }

    /// Parses either `XX-XX-XX-XX` (with `-`, `:`, `.`, or whitespace separators)
    /// or contiguous 8 hex digits `XXXXXXXX`. Case-insensitive, strictly `0-9`/`A-F` (`0..=255` per part).
    pub fn parse(input: &str) -> Option<Self> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return None;
        }
        let has_sep = trimmed
            .bytes()
            .any(|b| matches!(b, b'-' | b':' | b'.' | b' ' | b'_'));
        if has_sep {
            let parts: Vec<&str> = trimmed
                .split(|c: char| matches!(c, '-' | ':' | '.' | ' ' | '_'))
                .filter(|s| !s.is_empty())
                .collect();
            if parts.len() != 4 {
                return None;
            }
            let mut out = [0u8; 4];
            for (i, p) in parts.iter().enumerate() {
                if p.len() > 2 || !p.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return None;
                }
                out[i] = u8::from_str_radix(p, 16).ok()?;
            }
            return Some(Self(out));
        }

        if trimmed.len() != 8 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let mut out = [0u8; 4];
        for i in 0..4 {
            out[i] = u8::from_str_radix(&trimmed[i * 2..i * 2 + 2], 16).ok()?;
        }
        Some(Self(out))
    }

    /// Deterministic 64-bit room topic hash for Internet Rendezvous isolation.
    pub fn topic_hash(&self) -> u64 {
        let mut h: u64 = 0xCBF2_9CE4_8422_2325;
        for &b in b"SLABBREAKER:V1.1:ROOM:".iter().chain(self.0.iter()) {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01B3);
        }
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^ (h >> 31)
    }

    /// Non-zero 32-bit verification token embedded in rendezvous & hole-punch frames.
    pub fn session_token(&self) -> u32 {
        let h = self.topic_hash();
        let t = ((h ^ (h >> 32)) as u32) ^ u32::from_be_bytes(self.0);
        if t == 0 { 0x51AB_0909 } else { t }
    }

    /// If the 4 bytes represent a valid unicast IPv4 address (offline direct-IP fallback), returns it.
    pub fn as_direct_ipv4(&self) -> Option<[u8; 4]> {
        let a = self.0[0];
        if a == 0 || a >= 224 {
            None
        } else {
            Some(self.0)
        }
    }
}
