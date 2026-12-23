/// Minimal procedural DSP primitives (oscillators, hash noise, 1-pole filters).
pub struct NoiseGen {
    state: u32,
}

impl NoiseGen {
    pub fn new(seed: u32) -> Self {
        Self { state: seed.max(1) }
    }
    #[inline]
    pub fn next(&mut self) -> f32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        ((x & 0xFFFF) as f32 / 32_768.0) - 1.0
    }
}

#[inline]
pub fn soft_clip(x: f32) -> f32 {
    x / (1.0 + x.abs() * 0.45)
}

#[inline]
pub fn lowpass_step(prev: &mut f32, input: f32, cutoff: f32) -> f32 {
    *prev += (input - *prev) * cutoff.clamp(0.001, 1.0);
    *prev
}
