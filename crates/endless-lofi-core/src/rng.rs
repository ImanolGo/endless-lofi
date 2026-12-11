//! Small, fast, deterministic PRNG (xorshift64*). Same seed => same music.

#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // SplitMix64 finalizer, so neighbouring seeds get unrelated states.
        // (Forcing the low bit on used to make seeds 2n and 2n+1 identical.)
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        // xorshift must not start from zero.
        Self(if z == 0 { 0x2545_F491_4F6C_DD1D } else { z })
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in [0, 1).
    pub fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Uniform in [lo, hi).
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }

    /// Uniform integer in [0, n).
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.f32() < p
    }

    /// Uniform in [-1, 1).
    pub fn bipolar(&mut self) -> f32 {
        self.f32() * 2.0 - 1.0
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

/// Pink (1/f) noise, Voss-McCartney: `ROWS` random values, row `k`
/// renewed every 2^k steps, summed. Each octave of time scale carries
/// about the same power, as in the timing drift of human players (Hennig
/// et al. 2011), where white noise sounds nervous and a sine mechanical.
/// The output has a mean of 0 and a standard deviation of about 1.
#[derive(Clone, Debug)]
pub struct Pink {
    rng: Rng,
    rows: [f32; Pink::ROWS],
    sum: f32,
    count: u32,
}

impl Pink {
    const ROWS: usize = 8;

    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            rows: [0.0; Self::ROWS],
            sum: 0.0,
            count: 0,
        }
    }

    /// The next value: one row renewed (the lowest set bit of the step
    /// count says which), plus a fresh white value.
    pub fn sample(&mut self) -> f32 {
        self.count = self.count.wrapping_add(1);
        let k = (self.count.trailing_zeros() as usize).min(Self::ROWS - 1);
        let v = self.rng.bipolar();
        self.sum += v - self.rows[k];
        self.rows[k] = v;
        // Rows and the white value are uniform in [-1, 1) (variance 1/3).
        let white = self.rng.bipolar();
        (self.sum + white) / ((Self::ROWS + 1) as f32 / 3.0).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pink_noise_is_centred_and_correlated_over_time() {
        let mut p = Pink::new(3);
        let x: Vec<f32> = (0..20_000).map(|_| p.sample()).collect();
        let n = x.len() as f32;
        let mean = x.iter().sum::<f32>() / n;
        let var = x.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n;
        assert!(mean.abs() < 0.15, "{mean}");
        assert!((0.5..1.5).contains(&var.sqrt()), "{var}");
        // Neighbours are alike (white noise would give about 0).
        let lag1 = x
            .windows(2)
            .map(|w| (w[0] - mean) * (w[1] - mean))
            .sum::<f32>()
            / n
            / var;
        assert!(lag1 > 0.5, "{lag1}");
    }

    #[test]
    fn every_seed_has_its_own_stream() {
        let mut firsts: Vec<u64> = (0..1000).map(|s| Rng::new(s).next_u64()).collect();
        firsts.sort_unstable();
        firsts.dedup();
        assert_eq!(firsts.len(), 1000);
    }
}
