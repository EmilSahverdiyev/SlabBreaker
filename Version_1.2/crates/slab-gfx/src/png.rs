/// Pure-Rust zero-dependency PNG writer (uncompressed zlib stored blocks + CRC32 + Adler32).
/// Lets `--capture` save real OpenGL frames directly for visual QA inspection.
use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + byte as u32) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn write_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

pub fn save_rgb_png_flipped<P: AsRef<Path>>(path: P, width: u32, height: u32, rgb_bottom_up: &[u8]) -> io::Result<()> {
    let row_bytes = (width * 3) as usize;
    let mut raw = Vec::with_capacity((row_bytes + 1) * height as usize);
    for y in (0..height as usize).rev() {
        raw.push(0); // filter type 0 (None)
        let s = y * row_bytes;
        raw.extend_from_slice(&rgb_bottom_up[s..s + row_bytes]);
    }

    // Wrap raw bytes in zlib stream with uncompressed deflate stored blocks (max 65535 bytes each)
    let mut z = Vec::with_capacity(raw.len() + raw.len() / 65_000 * 5 + 16);
    z.push(0x78); // CMF: deflate, 32K window
    z.push(0x01); // FLG: fastest, valid check bits (0x7801 % 31 == 0)
    let mut off = 0;
    while off < raw.len() {
        let chunk_len = (raw.len() - off).min(65_535);
        let is_last = off + chunk_len == raw.len();
        z.push(if is_last { 1 } else { 0 });
        let len_u16 = chunk_len as u16;
        z.extend_from_slice(&len_u16.to_le_bytes());
        z.extend_from_slice(&(!len_u16).to_le_bytes());
        z.extend_from_slice(&raw[off..off + chunk_len]);
        off += chunk_len;
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(z.len() + 64);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 2; // RGB
    write_chunk(&mut png, b"IHDR", &ihdr);
    write_chunk(&mut png, b"IDAT", &z);
    write_chunk(&mut png, b"IEND", &[]);

    let mut f = File::create(path)?;
    f.write_all(&png)
}
