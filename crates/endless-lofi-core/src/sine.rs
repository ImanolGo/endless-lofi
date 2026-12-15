//! One sine for the whole core (docs/PLAN3.md Q5): a phase is a `u32`, one
//! turn being 2^32, advanced by a whole number each sample, so it never
//! loses precision however long an oscillator runs; and the sine of it is
//! one polynomial, the same on every target, never the platform's `sin`
//! (whose last bits differ between maths libraries, R2).

use std::f32::consts::{FRAC_PI_2, TAU};

/// The phase step of something turning `hz` times a second (negative
/// turns backwards).
#[inline]
pub fn inc(hz: f32, sr: f32) -> u32 {
    // In `f32` (exact the same on every target, and cheap on the audio
    // thread): the step to 24 bits, so the pitch to a millionth of a cent.
    // Rounded half away from zero, as `round` does, without its library
    // call (no rounding instruction on baseline x86-64).
    let x = hz / sr * 4_294_967_296.0;
    let r = if x >= 0.0 { x + 0.5 } else { x - 0.5 };
    r as i64 as u32
}

/// A phase as turns, 0..1 (to 2^-24 of a turn).
#[inline]
pub fn turns(p: u32) -> f32 {
    (p >> 8) as f32 * (1.0 / 16_777_216.0)
}

/// The phase of `t` turns (any real number; only its fraction counts).
#[inline]
pub fn phase(t: f32) -> u32 {
    // Whole turns fall off the top of the `u32` (|t| < 2^31).
    (t * 4_294_967_296.0) as i64 as u32
}

/// sin(2π·p/2^32): folded to a quarter turn either side of zero, then an
/// odd polynomial of degree 9 for sin(π/2·x), x in [-1, 1], within 1e-8
/// of the sine before the `f32` rounding (3.1e-7, −130 dB, after it).
#[inline]
// The coefficients are fitted (Chebyshev-weighted least squares); the
// first rounds to π/2 in `f32`.
pub fn sine(p: u32) -> f32 {
    const Q: i64 = 1 << 30;
    // The signed phase, -1/2..1/2 of a turn; sin(π − x) = sin(x).
    let t = i64::from(p as i32);
    let t = if t > Q {
        2 * Q - t
    } else if t < -Q {
        -2 * Q - t
    } else {
        t
    };
    let x = t as f32 * (1.0 / Q as f32);
    let x2 = x * x;
    let y = FRAC_PI_2
        + x2 * (-0.645_962_9 + x2 * (0.079_687_07 + x2 * (-0.004_670_456 + x2 * 0.000_150_061_16)));
    // At the peak it reaches 1 + 1e-7: never past ±1.
    (x * y).clamp(-1.0, 1.0)
}

/// cos(2π·p/2^32).
#[inline]
pub fn cosine(p: u32) -> f32 {
    sine(p.wrapping_add(1 << 30))
}

/// sin(2π·t), `t` in turns.
#[inline]
pub fn sin_turns(t: f32) -> f32 {
    sine(phase(t))
}

/// cos(2π·t), `t` in turns.
#[inline]
pub fn cos_turns(t: f32) -> f32 {
    cosine(phase(t))
}

/// sin(x), `x` in radians, for phase modulation (an FM operator's output
/// added to a carrier's phase).
#[inline]
pub fn radians(x: f32) -> u32 {
    phase(x * (1.0 / TAU))
}

/// An oscillator's phase: advance it by `hz` and read it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Phase(pub u32);

impl Phase {
    /// Starting `t` turns in.
    pub fn at(t: f32) -> Self {
        Phase(phase(t))
    }

    /// Move on one sample at `hz`.
    #[inline]
    pub fn step(&mut self, hz: f32, sr: f32) {
        self.0 = self.0.wrapping_add(inc(hz, sr));
    }

    /// The phase as turns, 0..1.
    #[inline]
    pub fn turns(self) -> f32 {
        turns(self.0)
    }

    #[inline]
    pub fn sin(self) -> f32 {
        sine(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One turn of a phase.
    const TURN: f64 = 4_294_967_296.0;

    #[test]
    fn the_sine_is_the_sine() {
        let mut worst = 0.0f64;
        for i in 0..1_000_000u64 {
            let p = (i * 4294) as u32;
            let want = (std::f64::consts::TAU * f64::from(p) / TURN).sin();
            worst = worst.max((f64::from(sine(p)) - want).abs());
            let want_c = (std::f64::consts::TAU * f64::from(p) / TURN).cos();
            worst = worst.max((f64::from(cosine(p)) - want_c).abs());
        }
        assert!(worst < 3.5e-7, "{worst}");
        // The quarter turns, exactly, and never past ±1.
        assert_eq!(sine(0), 0.0);
        assert_eq!(sine(1 << 31), 0.0);
        for p in [1u32 << 30, 3 << 30, (1 << 30) - 1, (1 << 30) + 1] {
            assert!(sine(p).abs() <= 1.0 && sine(p).abs() > 0.999_999, "{p}");
        }
    }

    #[test]
    fn turns_and_radians_round_trip() {
        for t in [-2.75f32, -0.25, 0.0, 0.125, 0.5, 0.999, 3.3] {
            let x = std::f64::consts::TAU * f64::from(t);
            let close = |a: f32, b: f64, tol: f64| (f64::from(a) - b).abs() < tol;
            assert!(close(sin_turns(t), x.sin(), 1e-6), "{t}");
            assert!(close(cos_turns(t), x.cos(), 1e-6), "{t}");
            // Through radians in `f32`: within its rounding.
            assert!(close(sine(radians(TAU * t)), x.sin(), 4e-6), "{t}");
        }
    }

    /// Q5's test: eight hours in, an oscillator's phase is exactly where
    /// counting says it is (whole steps never lose a bit).
    #[test]
    fn eight_hours_in_the_phase_is_exact() {
        let sr = 8_000.0;
        let hz = 440.0;
        let mut p = Phase::default();
        let n = 8 * 3600 * 8_000u64;
        for _ in 0..n {
            p.step(hz, sr);
        }
        let want = inc(hz, sr).wrapping_mul(n as u32);
        assert_eq!(p.0, want);
        // And it is still at 440 Hz, to a ten-millionth (0.0002 cents).
        let exact = f64::from(hz) / f64::from(sr) * TURN;
        assert!((f64::from(inc(hz, sr)) / exact - 1.0).abs() < 1e-7);
    }
}
