/// Deterministic SplitMix64 + Xoshiro128++ PRNG for seeded floors and replays.
#[derive(Clone, Debug)]
pub struct Rng {
    s: [u32; 4],
}

fn splitmix64(x: &mut u64) -> u64 {
    *x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Rng {
    pub fn from_seed(seed: u64) -> Self {
        let mut sm = seed ^ 0x51AB_B8EA_4E8F_1009;
        let a = splitmix64(&mut sm);
        let b = splitmix64(&mut sm);
        let mut r = Self {
            s: [a as u32, (a >> 32) as u32, b as u32, (b >> 32) as u32],
        };
        if r.s == [0; 4] {
            r.s[0] = 1;
        }
        r
    }

    pub fn daily_seed(year: u16, month: u8, day: u8) -> u64 {
        let packed = (year as u64) * 10_000 + (month as u64) * 100 + (day as u64);
        let mut sm = packed ^ 0xD411_5EED_2026_0001;
        splitmix64(&mut sm)
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let result = self.s[0]
            .wrapping_add(self.s[3])
            .rotate_left(7)
            .wrapping_add(self.s[0]);
        let t = self.s[1] << 9;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(11);
        result
    }

    #[inline]
    pub fn f32_01(&mut self) -> f32 {
        ((self.next_u32() >> 8) as f32) * (1.0 / 16_777_216.0)
    }

    #[inline]
    pub fn range_f32(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32_01()
    }

    #[inline]
    pub fn range_i32(&mut self, lo: i32, hi_exclusive: i32) -> i32 {
        if hi_exclusive <= lo {
            return lo;
        }
        let span = (hi_exclusive - lo) as u32;
        lo + (self.next_u32() % span) as i32
    }

    #[inline]
    pub fn chance(&mut self, p: f32) -> bool {
        self.f32_01() < p
    }
}
