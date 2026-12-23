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
/// R = board-formed concrete grain + micro aggregate height
/// G = formwork panel seams + tie-rod holes + weathered rain-streak AO
/// B = Voronoi fracture edge distance (0 = crack center)
/// A = surface roughness
pub fn gen_concrete_pack_tex(size: u32, seed: u64) -> TextureRgba8 {
    let s32 = (seed ^ (seed >> 32)) as u32;
    let mut rng = Rng::from_seed(seed);
    const CELLS: i32 = 8;
    let mut pts = [(0.0f32, 0.0f32); (CELLS * CELLS) as usize];
    for cy in 0..CELLS {
        for cx in 0..CELLS {
            let idx = (cy * CELLS + cx) as usize;
            pts[idx] = (
                cx as f32 + 0.15 + rng.f32_01() * 0.70,
                cy as f32 + 0.15 + rng.f32_01() * 0.70,
            );
        }
    }

    let mut pixels = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;

            // Clean architectural board-formed concrete: smooth organic grain + formwork planks (no noisy TV speckle)
            let grain = fbm_tile(u, v, s32);
            let board = value_noise_tile(u * 0.25, v, 10, s32.wrapping_add(555));
            let fine = value_noise_tile(u, v, 24, s32.wrapping_add(777));
            let micro = hash2(x as i32, y as i32, s32.wrapping_add(999));
            let r_val = (grain * 0.62 + board * 0.22 + fine * 0.13 + micro * 0.03).clamp(0.0, 1.0);

            // Formwork panel seams (2x2 panels per tile) + beveled seam groove + tie-rod dimples
            let pu = (u * 2.0).fract();
            let pv = (v * 2.0).fract();
            let seam_u = pu.min(1.0 - pu);
            let seam_v = pv.min(1.0 - pv);
            let seam = (seam_u.min(seam_v) / 0.026).clamp(0.0, 1.0);
            let mut ao = 0.34 + 0.66 * seam;

            // Recessed industrial tie-rod sockets
            for &(hx, hy) in &[(0.18f32, 0.22f32), (0.82, 0.22), (0.18, 0.78), (0.82, 0.78)] {
                let d = ((pu - hx).powi(2) + (pv - hy).powi(2)).sqrt();
                if d < 0.038 {
                    ao *= 0.28 + (d / 0.038) * 0.72;
                }
            }
            // Subtle weathered moisture streaks below tie-rods
            for &hx in &[0.18f32, 0.82] {
                if (pu - hx).abs() < 0.030 && pv < 0.24 {
                    let s_fade = 1.0 - ((pu - hx).abs() / 0.030);
                    ao *= 1.0 - 0.18 * s_fade * (1.0 - pv / 0.24);
                }
            }

            // Tileable Voronoi crack edge distance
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
            let edge = ((f2 - f1) * 1.45 + (grain - 0.5) * 0.09).clamp(0.0, 1.0);
            let rough = (0.56 + (1.0 - r_val) * 0.30 + (1.0 - seam) * 0.14).clamp(0.18, 0.96);

            let i = ((y * size + x) * 4) as usize;
            pixels[i] = (r_val * 255.0) as u8;
            pixels[i + 1] = (ao.clamp(0.0, 1.0) * 255.0) as u8;
            pixels[i + 2] = (edge * 255.0) as u8;
            pixels[i + 3] = (rough * 255.0) as u8;
        }
    }
    TextureRgba8 { width: size, height: size, pixels }
}

// =========================================================================
// HIGH-RESOLUTION SIGNED-DISTANCE-FIELD (SDF) GEOMETRIC SANS FONT ENGINE
// Zero external dependencies — razor-sharp anti-aliased industrial grotesque
// typography at ANY scale with optical bloom/glow & proportional metrics.
// =========================================================================

pub const FONT_GLYPH_W: u32 = 48;
pub const FONT_GLYPH_H: u32 = 64;
pub const FONT_COLS: u32 = 16;
pub const FONT_ROWS: u32 = 6; // ASCII 32..=127

#[derive(Copy, Clone)]
enum Stroke {
    /// Line segment from (x0,y0) to (x1,y1) in uniform cell space x in [0..0.75], y in [0..1.0].
    Seg(f32, f32, f32, f32),
    /// Elliptical arc centered at (cx,cy) with radii (rx,ry), angles in degrees (0=+X, 90=+Y down).
    Arc(f32, f32, f32, f32, f32, f32),
    /// Solid round dot centered at (cx,cy) with extra radius.
    Dot(f32, f32, f32),
}

use Stroke::{Arc, Dot, Seg};

#[inline]
fn dist_seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let denom = bax * bax + bay * bay;
    let h = if denom > 1e-6 {
        ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = pax - bax * h;
    let dy = pay - bay * h;
    (dx * dx + dy * dy).sqrt()
}

fn expand_strokes(strokes: &[Stroke], segs: &mut Vec<(f32, f32, f32, f32)>, dots: &mut Vec<(f32, f32, f32)>) {
    segs.clear();
    dots.clear();
    for &s in strokes {
        match s {
            Seg(x0, y0, x1, y1) => segs.push((x0, y0, x1, y1)),
            Dot(cx, cy, r) => dots.push((cx, cy, r)),
            Arc(cx, cy, rx, ry, a0_deg, a1_deg) => {
                let steps = 12;
                let a0 = a0_deg.to_radians();
                let a1 = a1_deg.to_radians();
                let mut px = cx + rx * a0.cos();
                let mut py = cy + ry * a0.sin();
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    let ang = a0 + (a1 - a0) * t;
                    let nx = cx + rx * ang.cos();
                    let ny = cy + ry * ang.sin();
                    segs.push((px, py, nx, ny));
                    px = nx;
                    py = ny;
                }
            }
        }
    }
}

/// Proportional advance width (fraction of glyph cell height `ch`, where cell width is `0.75 * ch`).
pub fn glyph_advance(ch: u8) -> f32 {
    match ch {
        b' ' => 0.30,
        b'I' | b'i' | b'l' | b'|' | b'!' | b'.' | b',' | b':' | b';' | b'\'' => 0.28,
        b'1' | b'j' | b't' | b'f' | b'r' | b'(' | b')' | b'[' | b']' => 0.36,
        b'M' | b'W' | b'm' | b'w' | b'%' | b'#' | b'@' | b'&' => 0.62,
        b'a'..=b'z' => 0.45,
        b'-' | b'+' | b'=' | b'/' | b'_' | b'<' | b'>' | b'*' => 0.46,
        _ => 0.52,
    }
}

/// Measures rendered text width in pixels for a given font height `px_h` and extra letter tracking.
pub fn measure_text_px(text: &str, px_h: f32, tracking: f32) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let mut w = 0.0f32;
    let bytes = text.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        w += glyph_advance(b) * px_h;
        if i + 1 < bytes.len() {
            w += tracking * px_h;
        }
    }
    w
}

/// Generates a 768x384 RGBA8 Signed-Distance-Field geometric industrial grotesque font atlas.
/// Alpha channel encodes SDF: 0.5 = exact glyph contour, >0.5 = inside, <0.5 = outside.
pub fn gen_stencil_font_atlas() -> TextureRgba8 {
    let w = FONT_COLS * FONT_GLYPH_W;
    let h = FONT_ROWS * FONT_GLYPH_H;
    let mut pixels = vec![0u8; (w * h * 4) as usize];

    let stroke_r = 0.044f32; // Crisp geometric stroke half-width
    let spread = 0.095f32;   // SDF spread in cell-height units (fits inside padding!)
    let mut segs = Vec::with_capacity(64);
    let mut dots = Vec::with_capacity(4);

    for ch in 32u8..=127u8 {
        let idx = (ch - 32) as u32;
        let gx = (idx % FONT_COLS) * FONT_GLYPH_W;
        let gy = (idx / FONT_COLS) * FONT_GLYPH_H;

        let strokes = glyph_strokes(ch);
        if strokes.is_empty() {
            continue;
        }
        expand_strokes(strokes, &mut segs, &mut dots);

        for py in 0..FONT_GLYPH_H {
            let y = (py as f32 + 0.5) / FONT_GLYPH_H as f32;
            for px in 0..FONT_GLYPH_W {
                // Uniform aspect space: x in [0.0..0.75], y in [0.0..1.0]
                let x = (px as f32 + 0.5) / FONT_GLYPH_H as f32;
                let mut best = 10.0f32;
                for &(ax, ay, bx, by) in &segs {
                    let d = dist_seg(x, y, ax, ay, bx, by) - stroke_r;
                    if d < best {
                        best = d;
                    }
                }
                for &(cx, cy, r) in &dots {
                    let dx = x - cx;
                    let dy = y - cy;
                    let d = (dx * dx + dy * dy).sqrt() - r;
                    if d < best {
                        best = d;
                    }
                }
                let sdf = (0.5 - (best / spread) * 0.5).clamp(0.0, 1.0);
                let a = (sdf * 255.0 + 0.5) as u8;
                let i = (((gy + py) * w + (gx + px)) * 4) as usize;
                pixels[i] = 255;
                pixels[i + 1] = 255;
                pixels[i + 2] = 255;
                pixels[i + 3] = a;
            }
        }
    }
    TextureRgba8 { width: w, height: h, pixels }
}

/// Vector stroke definitions in uniform space: x in [0.10..0.65], y in [0.16..0.84] (descenders to 0.92).
/// Left-aligned near x=0.14 so proportional `glyph_advance(ch)` sits flush and crisp.
fn glyph_strokes(ch: u8) -> &'static [Stroke] {
    // Cap top = 0.18, cap mid = 0.50, baseline = 0.82
    // Lowercase x-height top = 0.39, mid = 0.60, baseline = 0.82, descender = 0.91
    match ch {
        // ---- UPPERCASE A-Z ----
        b'A' => &[
            Seg(0.14, 0.82, 0.34, 0.18),
            Seg(0.34, 0.18, 0.54, 0.82),
            Seg(0.21, 0.60, 0.47, 0.60),
        ],
        b'B' => &[
            Seg(0.15, 0.18, 0.15, 0.82),
            Seg(0.15, 0.18, 0.37, 0.18),
            Arc(0.37, 0.33, 0.15, 0.15, -90.0, 90.0),
            Seg(0.15, 0.48, 0.38, 0.48),
            Arc(0.38, 0.65, 0.16, 0.17, -90.0, 90.0),
            Seg(0.15, 0.82, 0.38, 0.82),
        ],
        b'C' => &[
            Arc(0.36, 0.50, 0.21, 0.32, 34.0, 326.0),
        ],
        b'D' => &[
            Seg(0.15, 0.18, 0.15, 0.82),
            Seg(0.15, 0.18, 0.32, 0.18),
            Seg(0.15, 0.82, 0.32, 0.82),
            Arc(0.32, 0.50, 0.22, 0.32, -90.0, 90.0),
        ],
        b'E' => &[
            Seg(0.15, 0.18, 0.15, 0.82),
            Seg(0.15, 0.18, 0.51, 0.18),
            Seg(0.15, 0.49, 0.45, 0.49),
            Seg(0.15, 0.82, 0.51, 0.82),
        ],
        b'F' => &[
            Seg(0.15, 0.18, 0.15, 0.82),
            Seg(0.15, 0.18, 0.51, 0.18),
            Seg(0.15, 0.49, 0.44, 0.49),
        ],
        b'G' => &[
            Arc(0.36, 0.50, 0.21, 0.32, 0.0, 325.0),
            Seg(0.57, 0.52, 0.37, 0.52),
            Seg(0.57, 0.52, 0.57, 0.82),
        ],
        b'H' => &[
            Seg(0.15, 0.18, 0.15, 0.82),
            Seg(0.53, 0.18, 0.53, 0.82),
            Seg(0.15, 0.49, 0.53, 0.49),
        ],
        b'I' => &[
            Seg(0.22, 0.18, 0.22, 0.82),
        ],
        b'J' => &[
            Seg(0.47, 0.18, 0.47, 0.64),
            Arc(0.31, 0.64, 0.16, 0.18, 0.0, 170.0),
        ],
        b'K' => &[
            Seg(0.15, 0.18, 0.15, 0.82),
            Seg(0.52, 0.18, 0.16, 0.54),
            Seg(0.27, 0.44, 0.53, 0.82),
        ],
        b'L' => &[
            Seg(0.16, 0.18, 0.16, 0.82),
            Seg(0.16, 0.82, 0.50, 0.82),
        ],
        b'M' => &[
            Seg(0.13, 0.82, 0.13, 0.18),
            Seg(0.13, 0.18, 0.37, 0.58),
            Seg(0.37, 0.58, 0.61, 0.18),
            Seg(0.61, 0.18, 0.61, 0.82),
        ],
        b'N' => &[
            Seg(0.15, 0.82, 0.15, 0.18),
            Seg(0.15, 0.18, 0.53, 0.82),
            Seg(0.53, 0.82, 0.53, 0.18),
        ],
        b'O' => &[
            Arc(0.35, 0.50, 0.20, 0.32, 0.0, 360.0),
        ],
        b'P' => &[
            Seg(0.15, 0.18, 0.15, 0.82),
            Seg(0.15, 0.18, 0.37, 0.18),
            Arc(0.37, 0.35, 0.16, 0.17, -90.0, 90.0),
            Seg(0.15, 0.52, 0.37, 0.52),
        ],
        b'Q' => &[
            Arc(0.35, 0.50, 0.20, 0.32, 0.0, 360.0),
            Seg(0.41, 0.67, 0.57, 0.85),
        ],
        b'R' => &[
            Seg(0.15, 0.18, 0.15, 0.82),
            Seg(0.15, 0.18, 0.36, 0.18),
            Arc(0.36, 0.34, 0.16, 0.16, -90.0, 90.0),
            Seg(0.15, 0.50, 0.36, 0.50),
            Seg(0.35, 0.50, 0.53, 0.82),
        ],
        b'S' => &[
            Arc(0.35, 0.34, 0.18, 0.16, 110.0, 345.0),
            Arc(0.35, 0.66, 0.18, 0.16, -70.0, 165.0),
        ],
        b'T' => &[
            Seg(0.13, 0.18, 0.55, 0.18),
            Seg(0.34, 0.18, 0.34, 0.82),
        ],
        b'U' => &[
            Seg(0.15, 0.18, 0.15, 0.62),
            Arc(0.34, 0.62, 0.19, 0.20, 0.0, 180.0),
            Seg(0.53, 0.18, 0.53, 0.62),
        ],
        b'V' => &[
            Seg(0.14, 0.18, 0.34, 0.82),
            Seg(0.34, 0.82, 0.54, 0.18),
        ],
        b'W' => &[
            Seg(0.12, 0.18, 0.23, 0.82),
            Seg(0.23, 0.82, 0.37, 0.40),
            Seg(0.37, 0.40, 0.51, 0.82),
            Seg(0.51, 0.82, 0.62, 0.18),
        ],
        b'X' => &[
            Seg(0.15, 0.18, 0.53, 0.82),
            Seg(0.53, 0.18, 0.15, 0.82),
        ],
        b'Y' => &[
            Seg(0.14, 0.18, 0.34, 0.51),
            Seg(0.54, 0.18, 0.34, 0.51),
            Seg(0.34, 0.51, 0.34, 0.82),
        ],
        b'Z' => &[
            Seg(0.15, 0.18, 0.53, 0.18),
            Seg(0.53, 0.18, 0.15, 0.82),
            Seg(0.15, 0.82, 0.53, 0.82),
        ],

        // ---- LOWERCASE a-z (clean geometric grotesque) ----
        b'a' => &[
            Arc(0.31, 0.49, 0.15, 0.10, 200.0, 360.0),
            Seg(0.46, 0.49, 0.46, 0.82),
            Arc(0.31, 0.70, 0.15, 0.12, 0.0, 360.0),
        ],
        b'b' => &[
            Seg(0.15, 0.17, 0.15, 0.82),
            Arc(0.31, 0.61, 0.16, 0.21, 0.0, 360.0),
        ],
        b'c' => &[
            Arc(0.32, 0.61, 0.16, 0.21, 38.0, 322.0),
        ],
        b'd' => &[
            Seg(0.47, 0.17, 0.47, 0.82),
            Arc(0.31, 0.61, 0.16, 0.21, 0.0, 360.0),
        ],
        b'e' => &[
            Arc(0.31, 0.61, 0.16, 0.21, 35.0, 355.0),
            Seg(0.15, 0.60, 0.47, 0.60),
        ],
        b'f' => &[
            Arc(0.32, 0.28, 0.11, 0.11, 180.0, 330.0),
            Seg(0.21, 0.28, 0.21, 0.82),
            Seg(0.13, 0.44, 0.36, 0.44),
        ],
        b'g' => &[
            Arc(0.31, 0.58, 0.16, 0.18, 0.0, 360.0),
            Seg(0.47, 0.40, 0.47, 0.81),
            Arc(0.31, 0.80, 0.16, 0.12, 0.0, 155.0),
        ],
        b'h' => &[
            Seg(0.15, 0.17, 0.15, 0.82),
            Arc(0.31, 0.54, 0.16, 0.15, 180.0, 360.0),
            Seg(0.47, 0.54, 0.47, 0.82),
        ],
        b'i' => &[
            Seg(0.22, 0.41, 0.22, 0.82),
            Dot(0.22, 0.24, 0.048),
        ],
        b'j' => &[
            Seg(0.28, 0.41, 0.28, 0.81),
            Arc(0.18, 0.81, 0.10, 0.10, 0.0, 155.0),
            Dot(0.28, 0.24, 0.048),
        ],
        b'k' => &[
            Seg(0.15, 0.17, 0.15, 0.82),
            Seg(0.45, 0.41, 0.17, 0.63),
            Seg(0.26, 0.57, 0.47, 0.82),
        ],
        b'l' => &[
            Seg(0.22, 0.17, 0.22, 0.82),
        ],
        b'm' => &[
            Seg(0.13, 0.40, 0.13, 0.82),
            Arc(0.25, 0.52, 0.12, 0.12, 180.0, 360.0),
            Seg(0.37, 0.52, 0.37, 0.82),
            Arc(0.49, 0.52, 0.12, 0.12, 180.0, 360.0),
            Seg(0.61, 0.52, 0.61, 0.82),
        ],
        b'n' => &[
            Seg(0.15, 0.40, 0.15, 0.82),
            Arc(0.31, 0.54, 0.16, 0.14, 180.0, 360.0),
            Seg(0.47, 0.54, 0.47, 0.82),
        ],
        b'o' => &[
            Arc(0.31, 0.61, 0.16, 0.21, 0.0, 360.0),
        ],
        b'p' => &[
            Seg(0.15, 0.40, 0.15, 0.92),
            Arc(0.31, 0.61, 0.16, 0.20, 0.0, 360.0),
        ],
        b'q' => &[
            Seg(0.47, 0.40, 0.47, 0.92),
            Arc(0.31, 0.61, 0.16, 0.20, 0.0, 360.0),
        ],
        b'r' => &[
            Seg(0.17, 0.40, 0.17, 0.82),
            Arc(0.30, 0.53, 0.13, 0.13, 180.0, 310.0),
        ],
        b's' => &[
            Arc(0.31, 0.50, 0.14, 0.11, 110.0, 345.0),
            Arc(0.31, 0.71, 0.14, 0.11, -70.0, 165.0),
        ],
        b't' => &[
            Seg(0.24, 0.24, 0.24, 0.72),
            Arc(0.33, 0.72, 0.09, 0.10, 90.0, 180.0),
            Seg(0.14, 0.42, 0.37, 0.42),
        ],
        b'u' => &[
            Seg(0.15, 0.40, 0.15, 0.68),
            Arc(0.31, 0.68, 0.16, 0.14, 0.0, 180.0),
            Seg(0.47, 0.40, 0.47, 0.82),
        ],
        b'v' => &[
            Seg(0.14, 0.40, 0.31, 0.82),
            Seg(0.31, 0.82, 0.48, 0.40),
        ],
        b'w' => &[
            Seg(0.12, 0.40, 0.22, 0.82),
            Seg(0.22, 0.82, 0.37, 0.52),
            Seg(0.37, 0.52, 0.52, 0.82),
            Seg(0.52, 0.82, 0.62, 0.40),
        ],
        b'x' => &[
            Seg(0.15, 0.40, 0.47, 0.82),
            Seg(0.47, 0.40, 0.15, 0.82),
        ],
        b'y' => &[
            Seg(0.14, 0.40, 0.31, 0.78),
            Seg(0.48, 0.40, 0.24, 0.92),
        ],
        b'z' => &[
            Seg(0.15, 0.41, 0.47, 0.41),
            Seg(0.47, 0.41, 0.15, 0.82),
            Seg(0.15, 0.82, 0.47, 0.82),
        ],

        // ---- DIGITS 0-9 (unmistakable hex legibility) ----
        b'0' => &[
            Arc(0.34, 0.50, 0.18, 0.32, 0.0, 360.0),
            Seg(0.25, 0.66, 0.43, 0.34),
        ],
        b'1' => &[
            Seg(0.18, 0.29, 0.29, 0.18),
            Seg(0.29, 0.18, 0.29, 0.82),
            Seg(0.17, 0.82, 0.41, 0.82),
        ],
        b'2' => &[
            Arc(0.34, 0.34, 0.18, 0.16, 195.0, 385.0),
            Seg(0.50, 0.41, 0.16, 0.82),
            Seg(0.16, 0.82, 0.52, 0.82),
        ],
        b'3' => &[
            Arc(0.33, 0.33, 0.18, 0.15, 200.0, 450.0),
            Arc(0.33, 0.65, 0.19, 0.17, -90.0, 165.0),
        ],
        b'4' => &[
            Seg(0.44, 0.82, 0.44, 0.18),
            Seg(0.44, 0.18, 0.14, 0.62),
            Seg(0.14, 0.62, 0.53, 0.62),
        ],
        b'5' => &[
            Seg(0.50, 0.18, 0.18, 0.18),
            Seg(0.18, 0.18, 0.16, 0.47),
            Arc(0.33, 0.63, 0.19, 0.19, -125.0, 155.0),
        ],
        b'6' => &[
            Arc(0.35, 0.50, 0.19, 0.32, 160.0, 330.0),
            Arc(0.34, 0.64, 0.18, 0.18, 0.0, 360.0),
        ],
        b'7' => &[
            Seg(0.15, 0.18, 0.52, 0.18),
            Seg(0.52, 0.18, 0.26, 0.82),
        ],
        b'8' => &[
            Arc(0.34, 0.33, 0.16, 0.15, 0.0, 360.0),
            Arc(0.34, 0.65, 0.18, 0.17, 0.0, 360.0),
        ],
        b'9' => &[
            Arc(0.34, 0.36, 0.18, 0.18, 0.0, 360.0),
            Arc(0.33, 0.50, 0.19, 0.32, -20.0, 150.0),
        ],

        // ---- PUNCTUATION & UI SYMBOLS ----
        b'-' => &[Seg(0.16, 0.53, 0.46, 0.53)],
        b'+' => &[Seg(0.16, 0.53, 0.48, 0.53), Seg(0.32, 0.37, 0.32, 0.69)],
        b':' => &[Dot(0.22, 0.40, 0.048), Dot(0.22, 0.74, 0.048)],
        b';' => &[Dot(0.22, 0.40, 0.048), Seg(0.23, 0.72, 0.18, 0.84)],
        b'.' => &[Dot(0.22, 0.79, 0.052)],
        b',' => &[Seg(0.23, 0.75, 0.18, 0.87)],
        b'/' => &[Seg(0.46, 0.17, 0.16, 0.85)],
        b'!' => &[Seg(0.22, 0.18, 0.22, 0.61), Dot(0.22, 0.79, 0.050)],
        b'?' => &[
            Arc(0.32, 0.32, 0.15, 0.14, 190.0, 415.0),
            Seg(0.42, 0.42, 0.31, 0.54),
            Seg(0.31, 0.54, 0.31, 0.63),
            Dot(0.31, 0.79, 0.050),
        ],
        b'[' => &[
            Seg(0.34, 0.15, 0.19, 0.15),
            Seg(0.19, 0.15, 0.19, 0.86),
            Seg(0.19, 0.86, 0.34, 0.86),
        ],
        b']' => &[
            Seg(0.16, 0.15, 0.31, 0.15),
            Seg(0.31, 0.15, 0.31, 0.86),
            Seg(0.31, 0.86, 0.16, 0.86),
        ],
        b'(' => &[Arc(0.38, 0.50, 0.18, 0.36, 120.0, 240.0)],
        b')' => &[Arc(0.16, 0.50, 0.18, 0.36, -60.0, 60.0)],
        b'%' => &[
            Arc(0.22, 0.30, 0.09, 0.10, 0.0, 360.0),
            Seg(0.54, 0.20, 0.18, 0.82),
            Arc(0.50, 0.72, 0.09, 0.10, 0.0, 360.0),
        ],
        b'<' => &[Seg(0.45, 0.30, 0.17, 0.52), Seg(0.17, 0.52, 0.45, 0.74)],
        b'>' => &[Seg(0.17, 0.30, 0.45, 0.52), Seg(0.45, 0.52, 0.17, 0.74)],
        b'_' => &[Seg(0.14, 0.85, 0.50, 0.85)],
        b'=' => &[Seg(0.15, 0.43, 0.49, 0.43), Seg(0.15, 0.62, 0.49, 0.62)],
        b'#' => &[
            Seg(0.25, 0.20, 0.19, 0.82),
            Seg(0.47, 0.20, 0.41, 0.82),
            Seg(0.12, 0.40, 0.56, 0.40),
            Seg(0.10, 0.62, 0.54, 0.62),
        ],
        b'*' => &[
            Seg(0.32, 0.24, 0.32, 0.56),
            Seg(0.18, 0.32, 0.46, 0.48),
            Seg(0.46, 0.32, 0.18, 0.48),
        ],
        b'\'' => &[Seg(0.22, 0.18, 0.20, 0.33)],
        b'|' => &[Seg(0.22, 0.14, 0.22, 0.86)],
        b'&' => &[
            Arc(0.31, 0.31, 0.12, 0.12, 0.0, 360.0),
            Arc(0.29, 0.66, 0.15, 0.16, 45.0, 305.0),
            Seg(0.21, 0.39, 0.54, 0.82),
            Seg(0.48, 0.56, 0.33, 0.80),
        ],
        b'^' => &[Seg(0.17, 0.48, 0.32, 0.22), Seg(0.32, 0.22, 0.47, 0.48)],
        b'~' => &[
            Arc(0.24, 0.53, 0.10, 0.08, 180.0, 360.0),
            Arc(0.44, 0.53, 0.10, 0.08, 0.0, 180.0),
        ],
        _ => &[],
    }
}
