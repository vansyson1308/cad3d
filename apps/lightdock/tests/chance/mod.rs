//! Figures by chance, the same in every run. The tests that want them take this in by its path.

/// SplitMix64 (Steele, Lea, Flood, Fast splittable pseudorandom number generators, OOPSLA 2014).
pub struct Chance(pub u64);

impl Chance {
    /// From 0 up to `end`, and never that.
    pub fn below(&mut self, end: f64) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64 * end
    }

    /// Another figure than `v`, not far off. A round one brings faces in line with others, one of
    /// many digits does not.
    pub fn near(&mut self, v: f64) -> f64 {
        let to = v * (0.7 + self.below(0.8));
        match self.below(3.0) as u8 {
            0 => to.round(),
            1 => (to * 10.0).round() / 10.0,
            _ => to,
        }
    }
}
