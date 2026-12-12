//! A small in-place radix-2 FFT (docs/PLAN2.md I2), for the frozen pad.
//! The twiddles are computed once, so a transform allocates nothing.

use std::f32::consts::TAU;

pub struct Fft {
    n: usize,
    cos: Vec<f32>,
    sin: Vec<f32>,
}

impl Fft {
    /// A transform of `n` points (a power of two).
    pub fn new(n: usize) -> Self {
        assert!(n.is_power_of_two() && n >= 2);
        let (cos, sin) = (0..n / 2)
            .map(|k| {
                let a = TAU * k as f32 / n as f32;
                (a.cos(), a.sin())
            })
            .unzip();
        Self { n, cos, sin }
    }

    pub fn len(&self) -> usize {
        self.n
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// Transform `re`, `im` in place; `inverse` uses the conjugate
    /// twiddles and divides by `n`.
    pub fn run(&self, re: &mut [f32], im: &mut [f32], inverse: bool) {
        let n = self.n;
        debug_assert!(re.len() == n && im.len() == n);
        // Bit-reversal permutation.
        let mut j = 0;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j |= bit;
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let sign = if inverse { 1.0 } else { -1.0 };
        let mut len = 2;
        while len <= n {
            let step = n / len;
            for start in (0..n).step_by(len) {
                for k in 0..len / 2 {
                    let (c, s) = (self.cos[k * step], sign * self.sin[k * step]);
                    let (a, b) = (start + k, start + k + len / 2);
                    let tr = re[b] * c - im[b] * s;
                    let ti = re[b] * s + im[b] * c;
                    re[b] = re[a] - tr;
                    im[b] = im[a] - ti;
                    re[a] += tr;
                    im[a] += ti;
                }
            }
            len <<= 1;
        }
        if inverse {
            let k = 1.0 / n as f32;
            for (r, i) in re.iter_mut().zip(im.iter_mut()) {
                *r *= k;
                *i *= k;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sine lands in its bin, and the inverse gives it back.
    #[test]
    fn transforms_and_inverts() {
        let n = 64;
        let f = Fft::new(n);
        let x: Vec<f32> = (0..n)
            .map(|i| (TAU * 5.0 * i as f32 / n as f32).sin())
            .collect();
        let (mut re, mut im) = (x.clone(), vec![0.0; n]);
        f.run(&mut re, &mut im, false);
        let mag = |k: usize| (re[k] * re[k] + im[k] * im[k]).sqrt();
        assert!((mag(5) - n as f32 / 2.0).abs() < 1e-3);
        assert!(mag(4) < 1e-3 && mag(6) < 1e-3);
        f.run(&mut re, &mut im, true);
        for (a, b) in re.iter().zip(&x) {
            assert!((a - b).abs() < 1e-4);
        }
    }
}
