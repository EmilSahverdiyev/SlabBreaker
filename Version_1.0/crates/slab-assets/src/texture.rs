use slab_math::Rng;

pub struct TextureRgba8 {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(1_274_126_177);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0x00FF_FFFF) as f32 / 16_777_216.0
}

fn value_noise_tile(u: f32, v: f32, freq: i32, seed: u32) -> f32 {
    let x = u * freq as f32;
    let y = v * freq as f32;
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let xf = x - xi as f32;
    let yf = y - yi as f32;
    let sx = xf * xf * (3.0 - 2.0 * xf);
    let sy = yf * yf * (3.0 - 2.0 * yf);
    let x0 = xi.rem_euclid(freq);
    let x1 = (xi + 1).rem_euclid(freq);
    let y0 = yi.rem_euclid(freq);
    let y1 = (yi + 1).rem_euclid(freq);
    let n00 = hash2(x0, y0, seed);
    let n10 = hash2(x1, y0, seed);
    let n01 = hash2(x0, y1, seed);
    let n11 = hash2(x1, y1, seed);
    let nx0 = n00 + (n10 - n00) * sx;
    let nx1 = n01 + (n11 - n01) * sx;
    nx0 + (nx1 - nx0) * sy
}

fn fbm_tile(u: f32, v: f32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 8;
    for i in 0..4 {
        sum += value_noise_tile(u, v, freq, seed.wrapping_add(i * 97)) * amp;
        freq *= 2;
        amp *= 0.5;
    }
    sum
}

/// Packed tileable brutalist concrete RGBA8 texture:
/// R = board-formed concrete grain
/// G = formwork panel seams + tie-rod holes AO
/// B = Voronoi fracture edge distance (0 = crack center)
/// A = surface roughness
pub fn gen_concrete_pack_tex(size: u32, seed: u64) -> TextureRgba8 {
    let s32 = (seed ^ (seed >> 32)) as u32;
    let mut rng = Rng::from_seed(seed);
    // 10 tileable Voronoi cells for sharp brutalist fracture lines
    const CELLS: i32 = 8;
    let mut pts = [(0.0f32, 0.0f32); (CELLS * CELLS) as usize];
    for cy in 0..CELLS {
        for cx in 0..CELLS {
            let idx = (cy * CELLS + cx) as usize;
            pts[idx] = (cx as f32 + 0.15 + rng.f32_01() * 0.70, cy as f32 + 0.15 + rng.f32_01() * 0.70);
        }
    }

    let mut pixels = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;

            // Grain + subtle horizontal board-formwork variation
            let grain = fbm_tile(u, v, s32);
            let board = value_noise_tile(u * 0.25, v, 8, s32.wrapping_add(555));
            let micro = hash2(x as i32, y as i32, s32.wrapping_add(999));
            let r_val = (grain * 0.65 + board * 0.22 + micro * 0.13).clamp(0.0, 1.0);

            // Formwork panel seams (2x2 panels per tile) + subtle tie-rod dimples
            let pu = (u * 2.0).fract();
            let pv = (v * 2.0).fract();
            let seam_u = pu.min(1.0 - pu);
            let seam_v = pv.min(1.0 - pv);
            let seam = (seam_u.min(seam_v) / 0.028).clamp(0.0, 1.0);
            let mut ao = 0.42 + 0.58 * seam;

            // Tie-rod holes at panel corners offset
            for &(hx, hy) in &[(0.18f32, 0.22f32), (0.82, 0.22), (0.18, 0.78), (0.82, 0.78)] {
                let d = ((pu - hx).powi(2) + (pv - hy).powi(2)).sqrt();
                if d < 0.036 {
                    ao *= 0.35 + (d / 0.036) * 0.65;
                }
            }
            // Faint drip streaking below tie-rods
            for &hx in &[0.18f32, 0.82] {
                if (pu - hx).abs() < 0.025 && pv < 0.22 {
                    ao *= 0.88 + 0.12 * (1.0 - pv / 0.22);
                }
            }

            // Voronoi crack edge distance (tileable)
            let vx = u * CELLS as f32;
            let vy = v * CELLS as f32;
            let cx = vx.floor() as i32;
            let cy = vy.floor() as i32;
            let mut f1 = 10.0f32;
            let mut f2 = 10.0f32;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let nx = (cx + dx).rem_euclid(CELLS);
                    let ny = (cy + dy).rem_euclid(CELLS);
                    let (px, py) = pts[(ny * CELLS + nx) as usize];
                    let wx = px + ((cx + dx) - nx) as f32;
                    let wy = py + ((cy + dy) - ny) as f32;
                    let dist = ((vx - wx).powi(2) + (vy - wy).powi(2)).sqrt();
                    if dist < f1 {
                        f2 = f1;
                        f1 = dist;
                    } else if dist < f2 {
                        f2 = dist;
                    }
                }
            }
            let edge = ((f2 - f1) * 1.45 + (grain - 0.5) * 0.08).clamp(0.0, 1.0);
            let rough = (0.64 + (1.0 - r_val) * 0.26 + (1.0 - seam) * 0.12).clamp(0.2, 0.98);

            let i = ((y * size + x) * 4) as usize;
            pixels[i] = (r_val * 255.0) as u8;
            pixels[i + 1] = (ao.clamp(0.0, 1.0) * 255.0) as u8;
            pixels[i + 2] = (edge * 255.0) as u8;
            pixels[i + 3] = (rough * 255.0) as u8;
        }
    }
    TextureRgba8 { width: size, height: size, pixels }
}

pub const FONT_GLYPH_W: u32 = 8;
pub const FONT_GLYPH_H: u32 = 10;
pub const FONT_COLS: u32 = 16;
pub const FONT_ROWS: u32 = 6; // ASCII 32..=127

/// Crisp procedural brutalist geometric monospace bitmap font (ASCII 32..=127).
pub fn gen_stencil_font_atlas() -> TextureRgba8 {
    let w = FONT_COLS * FONT_GLYPH_W;
    let h = FONT_ROWS * FONT_GLYPH_H;
    let mut pixels = vec![0u8; (w * h * 4) as usize];

    for ch in 32u8..=127u8 {
        let idx = (ch - 32) as u32;
        let gx = (idx % FONT_COLS) * FONT_GLYPH_W;
        let gy = (idx / FONT_COLS) * FONT_GLYPH_H;
        let rows = glyph_bitmap(ch);
        for (ry, &mask) in rows.iter().enumerate() {
            for rx in 0..5u32 {
                if (mask >> (4 - rx)) & 1 == 1 {
                    let px = gx + 1 + rx;
                    let py = gy + 1 + ry as u32;
                    let i = ((py * w + px) * 4) as usize;
                    pixels[i] = 255;
                    pixels[i + 1] = 255;
                    pixels[i + 2] = 255;
                    pixels[i + 3] = 255;
                }
            }
        }
    }
    TextureRgba8 { width: w, height: h, pixels }
}

fn glyph_bitmap(ch: u8) -> [u8; 7] {
    let c = if ch >= b'a' && ch <= b'z' { ch - 32 } else { ch };
    match c {
        b'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        b'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        b'C' => [0b01111, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b01111],
        b'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        b'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        b'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        b'G' => [0b01111, 0b10000, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        b'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        b'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        b'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        b'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        b'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        b'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        b'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        b'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        b'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        b'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        b'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        b'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        b'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        b'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        b'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b01010, 0b00100],
        b'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        b'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        b'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        b'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        b'0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        b'1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        b'2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        b'3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        b'4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        b'5' => [0b11111, 0b10000, 0b10000, 0b11110, 0b00001, 0b00001, 0b11110],
        b'6' => [0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        b'7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        b'8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        b'9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        b'-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        b'+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        b':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        b'.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        b',' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100, 0b01000],
        b'/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        b'!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        b'?' => [0b01110, 0b10001, 0b00010, 0b00100, 0b00100, 0b00000, 0b00100],
        b'[' => [0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110],
        b']' => [0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110],
        b'(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        b')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        b'%' => [0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011],
        b'<' => [0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010],
        b'>' => [0b01000, 0b00100, 0b00010, 0b00001, 0b00010, 0b00100, 0b01000],
        b'_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        b'=' => [0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000],
        b'#' => [0b01010, 0b11111, 0b01010, 0b01010, 0b11111, 0b01010, 0b00000],
        b'*' => [0b00000, 0b10101, 0b01110, 0b11111, 0b01110, 0b10101, 0b00000],
        b'\'' => [0b00100, 0b00100, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000],
        b'|' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        _ => [0; 7],
    }
}
