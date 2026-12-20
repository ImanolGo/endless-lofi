//! The lo-fi effects chain. All buffers are allocated in constructors,
//! never inside `process` calls (those run on the audio thread).

use crate::memo::{Memo, Memo1};
use crate::mood::Mood;
use crate::rng::Rng;
#[cfg(test)]
use crate::sampler::to_pcm;
use crate::sampler::{pcm, Pcm};
use crate::sine::{cos_turns, sin_turns};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The phase (0..1) of something turning `hz` times a second, `pos`
/// samples into the track (Q4, Q5): a whole number of 2^-32 turns a sample,
/// times the position, so the phase at any position comes straight from
/// it, the same whether the track played up to there or not, and it never
/// loses precision however long the track runs.
pub fn phase_at(hz: f32, sr: f32, pos: u64) -> f32 {
    crate::sine::turns(crate::sine::inc(hz, sr).wrapping_mul(pos as u32))
}

/// Smooth 1/f-like noise (-1..1 or so) at `pos` samples, from a hash of
/// `seed` and the position (Q4): octaves of value noise, each knot a
/// hashed value and smoothly joined, the slowest a knot every 16 s and
/// the fastest every half second, at equal amplitude. Its RMS is about
/// 0.49, as the stepped and smoothed pink noise it replaces.
pub fn drift_at(seed: u64, sr: f32, pos: u64) -> f32 {
    const OCTAVES: u32 = 6;
    let t = pos as f64 / f64::from(sr);
    let mut sum = 0.0f64;
    for o in 0..OCTAVES {
        let span = 0.5 * f64::from(1u32 << o);
        let x = t / span;
        let k = x.floor();
        let f = x - k;
        let knot = |i: f64| {
            let key = seed ^ u64::from(o) << 56 ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            Rng::new(key).f32() as f64 * 2.0 - 1.0
        };
        let (a, b) = (knot(k), knot(k + 1.0));
        let w = f * f * (3.0 - 2.0 * f);
        sum += a + (b - a) * w;
    }
    (sum / f64::from(OCTAVES).sqrt()) as f32
}

/// RBJ biquad low-pass, processed in stereo.
/// Ref: Audio EQ Cookbook, https://www.w3.org/TR/audio-eq-cookbook/
/// Zero for a state that has decayed below 1e-25 (about −500 dB), so it
/// never reaches the subnormal floats under 1.2e-38, which most CPUs
/// handle a hundred times slower (docs/PLAN3.md R0). Added to anything
/// that sounds, a value this small rounds away, so the output is the same.
#[inline]
pub(crate) fn flush(x: f32) -> f32 {
    if x.abs() < 1e-25 {
        0.0
    } else {
        x
    }
}

/// A read `d` samples (0 ≤ d < n − 1) behind the newest sample, at `w`,
/// of a ring of `n`: the newer and the older index and the older one's
/// weight. Split into whole samples and a fraction first, so the weight
/// depends on the delay alone and not on where `w` is (Q4).
#[cfg(test)]
fn behind(w: usize, n: usize, d: f32) -> (usize, usize, f32) {
    let whole = floor(d);
    let newer = wrap_index(w + n - whole as usize, n);
    (newer, wrap_index(newer + n - 1, n), d - whole)
}

/// The half-band's all-pass coefficients (Q1): a polyphase IIR half-band
/// (two chains of first-order all-passes, after Valenzuela and
/// Constantinides, 1983), eight coefficients for a transition band of
/// 0.04 of the oversampled rate, designed as Laurent de Soras's HIIR does:
/// flat to 0.46 of the base rate (22 kHz at 48 kHz), about 100 dB down
/// from 0.54 of it, and about 3.6 base-rate samples of delay at low
/// frequencies, up and down together.
const HALF_BAND: [[f32; 4]; 2] = [
    [0.040_633_462, 0.300_757_05, 0.609_524_3, 0.849_223_8],
    [0.150_505_13, 0.460_774_5, 0.738_503_8, 0.949_742_8],
];

/// One chain of the half-band: four first-order all-passes.
#[derive(Clone, Copy, Debug, Default)]
struct HalfBandPath {
    /// Each stage's last input and output.
    s: [[f32; 2]; 4],
}

impl HalfBandPath {
    #[inline]
    fn run(&mut self, x: f32, c: &[f32; 4]) -> f32 {
        let mut x = x;
        for (st, &c) in self.s.iter_mut().zip(c) {
            let y = flush(c * (x - st[1]) + st[0]);
            st[0] = x;
            st[1] = y;
            x = y;
        }
        x
    }
}

/// Up to twice the rate: two samples for each one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Up2([HalfBandPath; 2]);

impl Up2 {
    #[inline]
    pub fn process(&mut self, x: f32) -> [f32; 2] {
        [
            self.0[0].run(x, &HALF_BAND[0]),
            self.0[1].run(x, &HALF_BAND[1]),
        ]
    }
}

/// Down from twice the rate: one sample for each two.
#[derive(Clone, Copy, Debug, Default)]
pub struct Down2([HalfBandPath; 2]);

impl Down2 {
    #[inline]
    pub fn process(&mut self, x: [f32; 2]) -> f32 {
        0.5 * (self.0[0].run(x[1], &HALF_BAND[0]) + self.0[1].run(x[0], &HALF_BAND[1]))
    }
}

/// A curve run at twice the rate (Q1), so the harmonics it adds above the
/// base rate's Nyquist are filtered out instead of folding back down as
/// aliases. `f` may keep state (it is called twice a sample, in order).
///
/// No stage uses it yet: on the music, none of the engine's curves
/// aliases measurably at the base rate, and running them all at twice
/// the rate cost a fifth of the real-time factor (docs/SOUND.md, Q1). It
/// is here, tested, for a curve that needs it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Oversample {
    up: Up2,
    down: Down2,
}

impl Oversample {
    #[inline]
    pub fn run(&mut self, x: f32, mut f: impl FnMut(f32) -> f32) -> f32 {
        let [a, b] = self.up.process(x);
        let y = [f(a), f(b)];
        self.down.process(y)
    }
}

/// Four points around a read `d` samples behind the newest (at `w`) in a
/// ring of `n` (d < n − 2), for a cubic read (Q3): the one after the
/// newer of the two around `d` (the newer itself when `d` < 1, there being
/// none), the newer, the older and the one before it; and how far from
/// the newer towards the older.
#[inline]
fn behind4(w: usize, n: usize, d: f32) -> ([usize; 4], f32) {
    let whole = floor(d);
    let back = whole as usize;
    let newer = wrap_index(w + n - back, n);
    let after = if back == 0 {
        newer
    } else {
        wrap_index(newer + 1, n)
    };
    let older = wrap_index(newer + n - 1, n);
    (
        [after, newer, older, wrap_index(older + n - 1, n)],
        d - whole,
    )
}

/// The 4-point, third-order Hermite (Catmull-Rom) curve through `p` at
/// `t` (0..1) between `p[1]` and `p[2]`: flat to much higher frequencies
/// than a straight line, which dulls a delay's highs by an amount that
/// moves with the fraction.
#[inline]
fn hermite(p: [f32; 4], t: f32) -> f32 {
    let c1 = 0.5 * (p[2] - p[0]);
    let c2 = p[0] - 2.5 * p[1] + 2.0 * p[2] - 0.5 * p[3];
    let c3 = 0.5 * (p[3] - p[0]) + 1.5 * (p[1] - p[2]);
    ((c3 * t + c2) * t + c1) * t + p[1]
}

/// `i % n`, the same for every input, without the division a remainder
/// by a length known only at run time costs (25 to 40 cycles): a ring
/// buffer's index is below `n`, or below `2n` once an offset is added, so
/// at most a subtraction is needed; anything else takes the remainder
/// (docs/PLAN3.md R0).
#[inline]
pub(crate) fn wrap_index(i: usize, n: usize) -> usize {
    if i < n {
        i
    } else if i - n < n {
        i - n
    } else {
        i % n
    }
}

/// `x.fract()`, bit for bit, without the library call that `fract`
/// (like `floor`, `round` and `trunc`) is on baseline x86-64, where it
/// was most of the cost of advancing an oscillator (docs/PLAN3.md R0). A
/// phase plus an increment under one is in (0, 2), where subtracting 1 is
/// exactly what `fract` does; anything else goes to `fract` itself.
#[inline]
pub(crate) fn fract(x: f32) -> f32 {
    if x > 0.0 && x < 1.0 {
        x
    } else if (1.0..2.0).contains(&x) {
        x - 1.0
    } else {
        x.fract()
    }
}

/// `x.floor()`, bit for bit: truncation for positive `x` under 2^23 (one
/// instruction everywhere), `floor` itself otherwise.
#[inline]
pub(crate) fn floor(x: f32) -> f32 {
    if x > 0.0 && x < 8_388_608.0 {
        x as i32 as f32
    } else {
        x.floor()
    }
}

pub struct Lowpass {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z: [[f32; 2]; 2],
}

impl Lowpass {
    pub fn new(sr: f32, cutoff: f32) -> Self {
        let mut f = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z: [[0.0; 2]; 2],
        };
        f.set(sr, cutoff, 0.707);
        f
    }

    pub fn set(&mut self, sr: f32, cutoff: f32, q: f32) {
        let w = TAU * cutoff.clamp(20.0, sr * 0.45) / sr;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        let a0 = 1.0 + alpha;
        self.b0 = (1.0 - c) / 2.0 / a0;
        self.b1 = (1.0 - c) / a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * c / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    pub fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        let mut out = [0.0; 2];
        for ch in 0..2 {
            // Transposed direct form II.
            let y = self.b0 * x[ch] + self.z[ch][0];
            self.z[ch][0] = flush(self.b1 * x[ch] - self.a1 * y + self.z[ch][1]);
            self.z[ch][1] = flush(self.b2 * x[ch] - self.a2 * y);
            out[ch] = y;
        }
        out
    }
}

/// A topology-preserving state-variable filter (Q2; Simper, Cytomic
/// technical papers, 2013): low-, band- and high-pass from one structure,
/// trapezoidal integrators with the cutoff prewarped, so standing still it
/// is the cookbook biquad, and its state stays meaningful when the cutoff
/// moves (a direct-form biquad's doesn't: moved fast, it rings or jumps).
#[derive(Clone, Copy, Debug)]
pub struct Svf {
    ic: [f32; 2],
    a: [f32; 3],
    k: f32,
}

impl Default for Svf {
    fn default() -> Self {
        let mut f = Self {
            ic: [0.0; 2],
            a: [0.0; 3],
            k: 0.0,
        };
        f.set(48_000.0, 1_000.0, 0.707);
        f
    }
}

impl Svf {
    pub fn new(sr: f32, hz: f32, q: f32) -> Self {
        let mut f = Self::default();
        f.set(sr, hz, q);
        f
    }

    /// Move the cutoff (Hz) and Q; the state carries over.
    pub fn set(&mut self, sr: f32, hz: f32, q: f32) {
        let g = (PI * hz.clamp(10.0, sr * 0.49) / sr).tan();
        self.k = 1.0 / q.max(0.05);
        let a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a = [a1, g * a1, g * g * a1];
    }

    /// One sample: low-, band- and high-pass.
    #[inline]
    pub fn process(&mut self, x: f32) -> [f32; 3] {
        let [a1, a2, a3] = self.a;
        let v3 = x - self.ic[1];
        let v1 = a1 * self.ic[0] + a2 * v3;
        let v2 = self.ic[1] + a2 * self.ic[0] + a3 * v3;
        self.ic = [flush(2.0 * v1 - self.ic[0]), flush(2.0 * v2 - self.ic[1])];
        [v2, v1, x - self.k * v1 - v2]
    }

    #[inline]
    pub fn low(&mut self, x: f32) -> f32 {
        self.process(x)[0]
    }
}

/// A stereo low-pass whose cutoff moves (Q2): `Svf` per channel, with
/// `Lowpass`'s interface, for the master filter and the noise bed's.
#[derive(Clone, Copy, Debug)]
pub struct MovingLowpass([Svf; 2]);

impl MovingLowpass {
    pub fn new(sr: f32, hz: f32) -> Self {
        Self([Svf::new(sr, hz, 0.707); 2])
    }

    pub fn set(&mut self, sr: f32, hz: f32, q: f32) {
        // Clamped as `Lowpass` clamps it.
        let hz = hz.clamp(20.0, sr * 0.45);
        for f in &mut self.0 {
            f.set(sr, hz, q);
        }
    }

    #[inline]
    pub fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        [self.0[0].low(x[0]), self.0[1].low(x[1])]
    }
}

/// Which output a filter gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    Low,
    Band,
    High,
}

/// A multimode filter on `Svf` (Q2): 12 dB/octave (one stage at `q`) or
/// 24 (two, a Butterworth pair scaled by `q`), low-, band- or high-pass,
/// with an optional soft drive in front.
#[derive(Clone, Copy, Debug)]
pub struct Multimode {
    stages: [Svf; 2],
    pub pass: Pass,
    pub poles: u8,
    /// The drive in front (0 = none; see `drive`).
    pub drive: f32,
}

impl Multimode {
    /// The two stages' Q of a fourth-order Butterworth.
    const BUTTERWORTH: [f32; 2] = [0.541_196_1, 1.306_563];

    pub fn new(sr: f32, hz: f32, q: f32, pass: Pass, poles: u8) -> Self {
        let mut m = Self {
            stages: [Svf::default(); 2],
            pass,
            poles,
            drive: 0.0,
        };
        m.set(sr, hz, q);
        m
    }

    /// Move the cutoff and the resonance (0.707 is flat at 12 dB; at 24
    /// it scales the Butterworth pair, 0.707 flat).
    pub fn set(&mut self, sr: f32, hz: f32, q: f32) {
        if self.poles <= 2 {
            self.stages[0].set(sr, hz, q);
        } else {
            let r = q / std::f32::consts::FRAC_1_SQRT_2;
            self.stages[0].set(sr, hz, Self::BUTTERWORTH[0]);
            self.stages[1].set(sr, hz, Self::BUTTERWORTH[1] * r);
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let x = if self.drive > 0.0 {
            drive(x, self.drive)
        } else {
            x
        };
        let i = match self.pass {
            Pass::Low => 0,
            Pass::Band => 1,
            Pass::High => 2,
        };
        let y = self.stages[0].process(x)[i];
        if self.poles <= 2 {
            y
        } else {
            self.stages[1].process(y)[i]
        }
    }
}

/// Unity-gain soft clipper: transparent for small signals (slope 1 at 0),
/// approaching ±1/`drive`. More drive means an earlier, harder bend.
pub fn drive(x: f32, drive: f32) -> f32 {
    (x * drive).tanh() / drive
}

/// A mono RBJ biquad, low-pass or high-pass (Audio EQ Cookbook).
#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Biquad {
    pub fn lowpass(sr: f32, cutoff: f32, q: f32) -> Self {
        let (s, c) = (TAU * cutoff.clamp(10.0, sr * 0.45) / sr).sin_cos();
        let alpha = s / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b1 = (1.0 - c) / a0;
        Self::with(
            [b1 / 2.0, b1, b1 / 2.0],
            [-2.0 * c / a0, (1.0 - alpha) / a0],
        )
    }

    pub fn highpass(sr: f32, cutoff: f32, q: f32) -> Self {
        let (s, c) = (TAU * cutoff.clamp(10.0, sr * 0.45) / sr).sin_cos();
        let alpha = s / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b0 = (1.0 + c) / 2.0 / a0;
        Self::with([b0, -2.0 * b0, b0], [-2.0 * c / a0, (1.0 - alpha) / a0])
    }

    /// A peaking bell of `gain_db` at `centre` Hz.
    pub fn peaking(sr: f32, centre: f32, q: f32, gain_db: f32) -> Self {
        let (s, c) = (TAU * centre.clamp(10.0, sr * 0.45) / sr).sin_cos();
        let a = 10f32.powf(gain_db / 40.0);
        let alpha = s / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        Self::with(
            [
                (1.0 + alpha * a) / a0,
                -2.0 * c / a0,
                (1.0 - alpha * a) / a0,
            ],
            [-2.0 * c / a0, (1.0 - alpha / a) / a0],
        )
    }

    /// A high shelf of `gain_db` above `corner` Hz (shelf slope 1).
    pub fn high_shelf(sr: f32, corner: f32, gain_db: f32) -> Self {
        let a = 10f32.powf(gain_db / 40.0);
        let (s, c) = (TAU * corner.clamp(10.0, sr * 0.45) / sr).sin_cos();
        let alpha = s / 2.0 * std::f32::consts::SQRT_2;
        let k = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * c + k;
        Self::with(
            [
                a * ((a + 1.0) + (a - 1.0) * c + k) / a0,
                -2.0 * a * ((a - 1.0) + (a + 1.0) * c) / a0,
                a * ((a + 1.0) + (a - 1.0) * c - k) / a0,
            ],
            [
                2.0 * ((a - 1.0) - (a + 1.0) * c) / a0,
                ((a + 1.0) - (a - 1.0) * c - k) / a0,
            ],
        )
    }

    fn with(b: [f32; 3], a: [f32; 2]) -> Self {
        Self { b, a, z: [0.0; 2] }
    }

    pub fn process(&mut self, x: f32) -> f32 {
        // Transposed direct form II.
        let y = self.b[0] * x + self.z[0];
        self.z[0] = flush(self.b[1] * x - self.a[0] * y + self.z[1]);
        self.z[1] = flush(self.b[2] * x - self.a[1] * y);
        y
    }
}

/// A fixed stereo delay, preallocated.
pub struct Delay {
    buf: Vec<[f32; 2]>,
    i: usize,
}

impl Delay {
    pub fn new(samples: usize) -> Self {
        Self {
            buf: vec![[0.0; 2]; samples.max(1)],
            i: 0,
        }
    }

    pub fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        let y = self.buf[self.i];
        self.buf[self.i] = x;
        self.i = wrap_index(self.i + 1, self.buf.len());
        y
    }
}

/// Kick sidechain: the gain dips by `depth_db` when a kick lands, over a
/// 5 ms attack (so sustained chords don't click), and recovers with a time
/// constant of `release / 2`, so it is 86% back after `release` seconds.
/// Kicks are scheduled ahead with their timing offset; `trigger_in` takes
/// that delay so the dip lines up with the hit, not the grid.
pub struct Ducker {
    pub depth_db: f32,
    pub release: f32,
    env: f32,
    attack_left: u32,
    /// Countdowns (in samples) to pending kicks; `u32::MAX` is empty.
    pending: [u32; 4],
    /// The attack and release coefficients and the gain, kept until
    /// their inputs change (the gain holds at 1 between kicks).
    attack_k: Memo1,
    release_k: Memo1,
    gain: Memo1,
}

impl Ducker {
    const ATTACK_S: f32 = 0.005;

    pub fn new() -> Self {
        Self {
            depth_db: 6.0,
            release: 0.2,
            env: 0.0,
            attack_left: 0,
            pending: [u32::MAX; 4],
            attack_k: Memo1::new(),
            release_k: Memo1::new(),
            gain: Memo1::new(),
        }
    }

    /// A kick sounds in `delay` samples.
    pub fn trigger_in(&mut self, delay: u32) {
        // Replace an empty slot, else the latest one (kicks rarely overlap).
        let slot = self
            .pending
            .iter()
            .position(|&p| p == u32::MAX)
            .unwrap_or_else(|| {
                let latest = self.pending.iter().max().copied().unwrap_or(0);
                self.pending.iter().position(|&p| p == latest).unwrap_or(0)
            });
        self.pending[slot] = delay;
    }

    /// The music gain for this sample (≤ 1).
    pub fn next(&mut self, sr: f32) -> f32 {
        for p in &mut self.pending {
            if *p == 0 {
                *p = u32::MAX;
                self.attack_left = (Self::ATTACK_S * sr) as u32;
            } else if *p != u32::MAX {
                *p -= 1;
            }
        }
        if self.attack_left > 0 {
            self.attack_left -= 1;
            let k = self
                .attack_k
                .one(sr, |sr| 1.0 - (-1.0 / (0.3 * Self::ATTACK_S * sr)).exp());
            self.env += (1.0 - self.env) * k;
        } else {
            self.env *= self
                .release_k
                .one(self.release * sr, |rs| (-2.0 / rs).exp());
        }
        self.gain
            .one(-self.depth_db * self.env / 20.0, |db| 10f32.powf(db))
    }
}

impl Default for Ducker {
    fn default() -> Self {
        Self::new()
    }
}

/// The "vinyl sim" glue (docs/PLAN2.md M3): a peak compressor on the whole
/// mix, mixed in parallel. The threshold follows the loudest recent peaks
/// (a hold that falls `HOLD_FALL_DB` per second), set so that those peaks,
/// the kicks, are turned down by `target_db`: the amount stays the same
/// whatever the track's level. The wet path has a small bump near 1.4 kHz
/// and a gentle clip, like a cutting lathe's chain. Also the drum bus's
/// parallel crush, with no bump.
pub struct Glue {
    pub ratio: f32,
    /// Gain reduction asked for at the held peak (dB).
    pub target_db: f32,
    /// Share of the compressed signal in the output (0..1).
    pub wet: f32,
    attack: f32,
    release: f32,
    /// Peak detector (linear) and its own fast decay.
    peak: f32,
    peak_fall: f32,
    /// The peak hold (dB) and how far it falls per sample.
    hold_db: f32,
    hold_fall: f32,
    reduction: f32,
    key_hp: Biquad,
    bump: [Biquad; 2],
    bumped: bool,
    clip: f32,
    /// What the clip gets, left channel, and its drive, when a test asks.
    #[cfg(test)]
    pub tap: Option<Vec<[f32; 2]>>,
}

impl Glue {
    const KNEE_DB: f32 = 6.0;
    const HOLD_FALL_DB: f32 = 1.5;

    pub fn new(sr: f32) -> Self {
        let mut g = Self {
            ratio: 4.0,
            target_db: 0.0,
            wet: 0.0,
            attack: 0.0,
            release: 0.0,
            peak: 0.0,
            peak_fall: (-1.0 / (0.01 * sr)).exp(),
            hold_db: -60.0,
            hold_fall: Self::HOLD_FALL_DB / sr,
            reduction: 0.0,
            key_hp: Biquad::highpass(sr, 30.0, 0.707),
            bump: [Biquad::peaking(sr, 1400.0, 0.8, 0.0); 2],
            bumped: false,
            clip: 0.0,
            #[cfg(test)]
            tap: None,
        };
        g.set_times(sr, 0.01, 0.2);
        g
    }

    pub fn set_times(&mut self, sr: f32, attack_s: f32, release_s: f32) {
        self.attack = 1.0 - (-1.0 / (attack_s * sr)).exp();
        self.release = 1.0 - (-1.0 / (release_s * sr)).exp();
    }

    /// The wet path's bump (dB at 1.4 kHz) and clip drive (0 = none).
    pub fn set_colour(&mut self, sr: f32, bump_db: f32, clip: f32) {
        self.bump = [Biquad::peaking(sr, 1400.0, 0.8, bump_db); 2];
        self.bumped = bump_db != 0.0;
        self.clip = clip;
    }

    pub fn reduction_db(&self) -> f32 {
        self.reduction
    }

    fn curve(&self, over: f32) -> f32 {
        let slope = 1.0 - 1.0 / self.ratio;
        let half = Self::KNEE_DB / 2.0;
        if over <= -half {
            0.0
        } else if over >= half {
            slope * over
        } else {
            slope * (over + half).powi(2) / (2.0 * Self::KNEE_DB)
        }
    }

    pub fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        let key = self.key_hp.process(0.5 * (x[0] + x[1])).abs();
        self.peak = key.max(self.peak * self.peak_fall);
        let level = 20.0 * self.peak.max(1e-6).log10();
        self.hold_db = level.max(self.hold_db - self.hold_fall);
        if self.wet <= 0.0 || self.target_db <= 0.0 {
            return x;
        }
        let slope = 1.0 - 1.0 / self.ratio;
        let threshold = self.hold_db - self.target_db / slope;
        let want = self.curve(level - threshold);
        let k = if want > self.reduction {
            self.attack
        } else {
            self.release
        };
        self.reduction += k * (want - self.reduction);
        let g = 10f32.powf(-self.reduction / 20.0);
        let mut out = [0.0; 2];
        for ch in 0..2 {
            let mut y = x[ch] * g;
            if self.bumped {
                y = self.bump[ch].process(y);
            }
            if self.clip > 0.0 {
                #[cfg(test)]
                if let (0, Some(t)) = (ch, &mut self.tap) {
                    t.push([y, self.clip]);
                }
                y = drive(y, self.clip);
            }
            out[ch] = x[ch] + self.wet * (y - x[ch]);
        }
        out
    }
}

/// A lookahead peak limiter that should rarely act. The gain is the minimum
/// of the required gain over the lookahead window, smoothed by a moving
/// average of the same length, so it is already down when the peak arrives
/// and never ramps faster than the window. The audio is delayed by the
/// window. The ceiling is set below the true-peak target, leaving room for
/// inter-sample peaks, which stay well under 0.5 dB in this dark material.
pub struct Limiter {
    ceiling: f32,
    delay: Vec<[f32; 2]>,
    need: Vec<f32>,
    held: Vec<f32>,
    i: usize,
    sum: f64,
    gain: f32,
    release: f32,
}

impl Limiter {
    pub fn new(sr: f32, ceiling_db: f32) -> Self {
        // 1.5 ms of lookahead.
        let n = ((0.0015 * sr) as usize).max(2);
        Self {
            ceiling: 10f32.powf(ceiling_db / 20.0),
            delay: vec![[0.0; 2]; n],
            need: vec![1.0; n],
            held: vec![1.0; n],
            i: 0,
            sum: n as f64,
            gain: 1.0,
            release: 1.0 - (-1.0 / (0.1 * sr)).exp(),
        }
    }

    /// How many samples the audio comes out late: the lookahead.
    pub fn latency(&self) -> usize {
        self.need.len() - 1
    }

    pub fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        let n = self.need.len();
        let peak = x[0].abs().max(x[1].abs());
        self.need[self.i] = if peak > self.ceiling {
            self.ceiling / peak
        } else {
            1.0
        };
        // Minimum over the last n samples, then a moving average over n.
        let min = self.need.iter().copied().fold(1.0f32, f32::min);
        self.sum += (min - self.held[self.i]) as f64;
        self.held[self.i] = min;
        let smooth = (self.sum / n as f64) as f32;
        // Recover slowly (100 ms) once the peak has passed.
        self.gain = if smooth < self.gain {
            smooth
        } else {
            self.gain + self.release * (smooth - self.gain)
        };
        // The oldest sample in the window, `n - 1` samples ago.
        let out = self.delay[wrap_index(self.i + 1, n)];
        self.delay[self.i] = x;
        self.i = wrap_index(self.i + 1, n);
        [out[0] * self.gain, out[1] * self.gain]
    }
}

/// Gives a compressed signal back part of its input's level changes
/// (Q6): follows the envelopes of the dry signal and the compressed one
/// and turns the compressed one by `share` of their difference in dB. On
/// the drums' parallel crush, so the crush thickens the hits' tails
/// without flattening the groove: at `share` 0.5, the crush's 10 dB off
/// the hits becomes about 5.
#[derive(Clone, Copy, Debug)]
pub struct Restore {
    pub share: f32,
    env: [f32; 2],
    attack: f32,
    release: f32,
}

impl Restore {
    /// The most it turns either way (dB).
    const LIMIT_DB: f32 = 12.0;

    pub fn new(sr: f32, share: f32, attack_s: f32, release_s: f32) -> Self {
        Self {
            share,
            env: [0.0; 2],
            attack: 1.0 - (-1.0 / (attack_s * sr)).exp(),
            release: 1.0 - (-1.0 / (release_s * sr)).exp(),
        }
    }

    #[inline]
    fn follow(env: &mut f32, x: f32, attack: f32, release: f32) {
        let k = if x > *env { attack } else { release };
        *env = flush(*env + k * (x - *env));
    }

    /// `wet`, the compressed `dry`, given back `share` of dry's moves.
    pub fn process(&mut self, dry: [f32; 2], wet: [f32; 2]) -> [f32; 2] {
        if self.share <= 0.0 {
            return wet;
        }
        let (a, r) = (self.attack, self.release);
        Self::follow(&mut self.env[0], 0.5 * (dry[0].abs() + dry[1].abs()), a, r);
        Self::follow(&mut self.env[1], 0.5 * (wet[0].abs() + wet[1].abs()), a, r);
        let floor = 1e-5;
        let ratio = (self.env[0] + floor) / (self.env[1] + floor);
        let lim = 10f32.powf(Self::LIMIT_DB / 20.0);
        let g = ratio.powf(self.share).clamp(1.0 / lim, lim);
        [wet[0] * g, wet[1] * g]
    }
}

/// "Crunch": sample-rate and bit-depth reduction, like a 12-bit sampler
/// (SP-1200, MPC60) that lo-fi drums were made on. Sample-and-hold at
/// `rate` Hz (aliasing included, on purpose), quantized to `bits`, mixed in
/// at `amount`.
#[derive(Clone, Debug)]
pub struct Crunch {
    pub amount: f32,
    pub rate: f32,
    pub bits: f32,
    phase: f32,
    hold: [f32; 2],
}

impl Crunch {
    pub fn new() -> Self {
        Crunch {
            amount: 0.0,
            rate: 26_040.0,
            bits: 12.0,
            phase: 1.0,
            hold: [0.0; 2],
        }
    }

    pub fn process(&mut self, sr: f32, x: [f32; 2]) -> [f32; 2] {
        if self.amount <= 0.0 {
            return x;
        }
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            let q = 2f32.powf(self.bits - 1.0);
            self.hold = x.map(|v| (v * q).round() / q);
        }
        self.phase += self.rate / sr;
        let a = self.amount;
        [
            x[0] * (1.0 - a) + self.hold[0] * a,
            x[1] * (1.0 - a) + self.hold[1] * a,
        ]
    }
}

impl Default for Crunch {
    fn default() -> Self {
        Self::new()
    }
}

/// Wow (slow) + flutter (fast) pitch wobble via a modulated delay line.
pub struct WowFlutter {
    buf: Vec<[f32; 2]>,
    w: usize,
    /// The rotation's phase at the last sample.
    rotation: f32,
    /// The rotation (once per turn of the capstan or the record).
    pub wow_hz: f32,
    pub wow_depth_ms: f32,
    pub flutter_hz: f32,
    pub flutter_depth_ms: f32,
    /// Slow 1/f drift below about 2 Hz (M4), from a hash of `drift_seed`
    /// and the position (Q4).
    pub drift_seed: u64,
    pub drift_depth_ms: f32,
    #[cfg(feature = "listening")]
    pub(crate) last_delay: f32,
    /// The straight-line read it had before Q3, for the test to compare.
    #[cfg(test)]
    linear: bool,
}

impl WowFlutter {
    /// The delay the wobble swings around (ms).
    pub const CENTRE_MS: f32 = 8.0;

    pub fn new(sr: f32) -> Self {
        Self {
            buf: vec![[0.0; 2]; (sr * 0.05) as usize],
            w: 0,
            rotation: 0.0,
            wow_hz: 0.5,
            wow_depth_ms: 1.6,
            flutter_hz: 7.3,
            flutter_depth_ms: 0.08,
            drift_seed: 0x000D_21F7,
            drift_depth_ms: 0.0,
            #[cfg(feature = "listening")]
            last_delay: 0.0,
            #[cfg(test)]
            linear: false,
        }
    }

    /// The rotation's phase (0..1), for what is locked to it.
    pub fn rotation(&self) -> f32 {
        self.rotation
    }

    /// Wobble `x`, `pos` samples into the track.
    pub fn process(&mut self, sr: f32, pos: u64, x: [f32; 2]) -> [f32; 2] {
        let n = self.buf.len();
        self.buf[self.w] = x;
        let wow = phase_at(self.wow_hz, sr, pos);
        self.rotation = wow;
        let flutter = phase_at(self.flutter_hz, sr, pos);
        let drift = if self.drift_depth_ms > 0.0 {
            drift_at(self.drift_seed, sr, pos) * self.drift_depth_ms
        } else {
            0.0
        };
        let drift = drift.clamp(-2.5, 2.5);
        let delay_ms = Self::CENTRE_MS
            + self.wow_depth_ms * sin_turns(wow)
            + drift
            + self.flutter_depth_ms * sin_turns(flutter);
        let d = delay_ms * 0.001 * sr;
        #[cfg(feature = "listening")]
        {
            self.last_delay = d;
        }

        #[cfg(test)]
        if self.linear {
            let (i, j, frac) = behind(self.w, n, d);
            let (a, b) = (self.buf[i], self.buf[j]);
            self.w = wrap_index(self.w + 1, n);
            return [a[0] + (b[0] - a[0]) * frac, a[1] + (b[1] - a[1]) * frac];
        }
        // A cubic read (Q3): the pitch bends without the highs dulling
        // and brightening as the fraction moves.
        let (k, t) = behind4(self.w, n, d);
        let b = &self.buf;
        let out = [0, 1].map(|ch| hermite(k.map(|i| b[i][ch]), t));
        self.w = wrap_index(self.w + 1, n);
        out
    }
}

/// A Juno-style chorus (docs/PLAN2.md M2): the part's mid signal through
/// one delay line, read at two taps that swing around 3.5 ms in opposite
/// phase on a triangle LFO, one tap per channel, low-passed at 8 kHz like
/// the bucket-brigade chips, and added to the dry signal. The wet path is
/// also high-passed at 250 Hz, so the lows stay in the middle. The Juno-60's
/// two modes run at about 0.5 and 0.83 Hz.
pub struct Chorus {
    buf: Vec<f32>,
    w: usize,
    lp: [f32; 2],
    hp: [f32; 2],
    pub rate_hz: f32,
    pub depth_ms: f32,
    /// Wet level against the dry signal (0 = off).
    pub mix: f32,
    #[cfg(feature = "listening")]
    pub(crate) last_delays: [f32; 2],
    /// The low- and high-pass coefficients, from the sample rate.
    k: Memo<2>,
}

impl Chorus {
    const CENTRE_MS: f32 = 3.5;

    pub fn new(sr: f32) -> Self {
        Self {
            buf: vec![0.0; (sr * 0.012) as usize + 2],
            w: 0,
            lp: [0.0; 2],
            hp: [0.0; 2],
            rate_hz: 0.5,
            depth_ms: 1.75,
            mix: 0.0,
            #[cfg(feature = "listening")]
            last_delays: [0.0; 2],
            k: Memo::new(),
        }
    }

    /// A cubic read (Q3).
    fn read(&self, delay: f32) -> f32 {
        let (k, t) = behind4(self.w, self.buf.len(), delay);
        hermite(k.map(|i| self.buf[i]), t)
    }

    /// The chorus on `x`, `pos` samples into the track.
    pub fn process(&mut self, sr: f32, pos: u64, x: [f32; 2]) -> [f32; 2] {
        let n = self.buf.len();
        self.buf[self.w] = 0.5 * (x[0] + x[1]);
        if self.mix <= 0.0 {
            self.w = wrap_index(self.w + 1, n);
            return x;
        }
        let phase = phase_at(self.rate_hz, sr, pos);
        // Triangle in [-1, 1].
        let tri = 4.0 * (phase - 0.5).abs() - 1.0;
        let [a, a_hp] = self.k.get(sr, |sr| {
            [
                1.0 - (-TAU * 8000.0f32.min(sr * 0.45) / sr).exp(),
                1.0 - (-TAU * 250.0 / sr).exp(),
            ]
        });
        let mut out = x;
        for (ch, sign) in [(0, 1.0), (1, -1.0)] {
            let d = (Self::CENTRE_MS + sign * self.depth_ms * tri) * 0.001 * sr;
            #[cfg(feature = "listening")]
            {
                self.last_delays[ch] = d;
            }
            let wet = self.read(d);
            self.lp[ch] = flush(self.lp[ch] + a * (wet - self.lp[ch]));
            // The high-pass: the low-passed wet minus its own lows.
            self.hp[ch] = flush(self.hp[ch] + a_hp * (self.lp[ch] - self.hp[ch]));
            out[ch] += self.mix * (self.lp[ch] - self.hp[ch]);
        }
        self.w = wrap_index(self.w + 1, n);
        out
    }
}

/// Stereo tremolo, as on a suitcase electric piano: the level moves from
/// one side to the other on a rounded triangle. `depth` 0 is off, 1 swings
/// each side fully out at the far end.
pub struct AutoPan {
    pub rate_hz: f32,
    pub depth: f32,
}

impl AutoPan {
    pub fn new() -> Self {
        Self {
            rate_hz: 3.0,
            depth: 0.0,
        }
    }

    /// The tremolo on `x`, `pos` samples into the track.
    pub fn process(&mut self, sr: f32, pos: u64, x: [f32; 2]) -> [f32; 2] {
        if self.depth <= 0.0 {
            return x;
        }
        let phase = phase_at(self.rate_hz, sr, pos);
        // A triangle rounded by a sine: no corners to click.
        let tri = 4.0 * (phase - 0.5).abs() - 1.0;
        let lfo = sin_turns(tri * 0.25);
        let half = 0.5 * self.depth;
        [
            x[0] * (1.0 - half * (1.0 + lfo)),
            x[1] * (1.0 - half * (1.0 - lfo)),
        ]
    }
}

impl Default for AutoPan {
    fn default() -> Self {
        Self::new()
    }
}

/// Azimuth drift: the right channel a few tens of microseconds behind the
/// left, the gap drifting slowly, as when a tape head's alignment wanders.
/// Felt as width in the highs, inaudible as delay.
pub struct Azimuth {
    buf: [f32; 16],
    w: usize,
    pub rate_hz: f32,
    /// Largest gap (µs).
    pub max_us: f32,
    #[cfg(feature = "listening")]
    pub(crate) fixed_delay: bool,
    #[cfg(feature = "listening")]
    pub(crate) last_delay: f32,
}

impl Azimuth {
    pub fn new() -> Self {
        Self {
            buf: [0.0; 16],
            w: 0,
            rate_hz: 0.07,
            max_us: 0.0,
            #[cfg(feature = "listening")]
            fixed_delay: false,
            #[cfg(feature = "listening")]
            last_delay: 0.0,
        }
    }

    /// The drift on `x`, `pos` samples into the track.
    pub fn process(&mut self, sr: f32, pos: u64, x: [f32; 2]) -> [f32; 2] {
        if self.max_us <= 0.0 {
            return x;
        }
        self.buf[self.w] = x[1];
        let phase = phase_at(self.rate_hz, sr, pos);
        let gap = self.max_us * 1e-6 * sr * 0.5 * (1.0 - cos_turns(phase));
        #[cfg(feature = "listening")]
        let gap = if self.fixed_delay {
            self.max_us * 1e-6 * sr * 0.5
        } else {
            gap
        };
        let gap = gap.min(6.0);
        #[cfg(feature = "listening")]
        {
            self.last_delay = gap;
        }

        // A cubic read (Q3), from a ring long enough for its four points.
        let (k, t) = behind4(self.w, 16, gap);
        let y = hermite(k.map(|i| self.buf[i]), t);
        self.w = (self.w + 1) % 16;
        [x[0], y]
    }
}

impl Default for Azimuth {
    fn default() -> Self {
        Self::new()
    }
}

/// The tape chain for the music bus (docs/PLAN2.md M4): pre-emphasis
/// (a high shelf), an asymmetric soft clip (a small bias, its DC taken
/// out), the matching de-emphasis, a head bump, and the tape's low-pass.
/// The emphasis pair is flat for small signals, so the clip bends the
/// highs first, as on tape.
pub struct Tape {
    pre: [Biquad; 2],
    de: [Biquad; 2],
    bump: [Biquad; 2],
    lp: [Biquad; 2],
    dc: [[f32; 2]; 2],
    dc_k: f32,
    /// How hard the clip is driven (1 = barely).
    pub drive: f32,
    pub bias: f32,
    /// The clip's offset at rest, from the drive and the bias.
    offset: Memo1,
    /// What the clip gets, left channel, with the drive and the bias,
    /// when a test asks (the engine's `oversampling_report`).
    #[cfg(test)]
    pub tap: Option<Vec<[f32; 3]>>,
}

impl Tape {
    pub fn new(sr: f32) -> Self {
        let mut t = Self {
            pre: [Biquad::default(); 2],
            de: [Biquad::default(); 2],
            bump: [Biquad::default(); 2],
            lp: [Biquad::default(); 2],
            dc: [[0.0; 2]; 2],
            dc_k: 1.0 - (-TAU * 10.0 / sr).exp(),
            drive: 1.0,
            bias: 0.1,
            offset: Memo1::new(),
            #[cfg(test)]
            tap: None,
        };
        t.set(sr, 5.0, 2.0, 80.0, 13_000.0);
        t
    }

    /// Emphasis (dB above 3 kHz), head bump (dB at `bump_hz`), low-pass.
    pub fn set(&mut self, sr: f32, emphasis_db: f32, bump_db: f32, bump_hz: f32, lp_hz: f32) {
        self.pre = [Biquad::high_shelf(sr, 3000.0, emphasis_db); 2];
        self.de = [Biquad::high_shelf(sr, 3000.0, -emphasis_db); 2];
        self.bump = [Biquad::peaking(sr, bump_hz, 1.0, bump_db); 2];
        self.lp = [Biquad::lowpass(sr, lp_hz, 0.707); 2];
    }

    pub fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        let d = self.drive.max(0.1);
        let [offset] = self.offset.get2(d, self.bias, |d, b| [(d * b).tanh() / d]);
        let bias = self.bias;
        let mut out = [0.0; 2];
        for ch in 0..2 {
            let y = self.pre[ch].process(x[ch]);
            #[cfg(test)]
            if let (0, Some(t)) = (ch, &mut self.tap) {
                t.push([y, d, bias]);
            }
            let y = (d * (y + bias)).tanh() / d - offset;
            // DC blocker: the bias leaves an offset that moves with level.
            self.dc[ch][0] += self.dc_k * (y - self.dc[ch][0]);
            let y = y - self.dc[ch][0];
            let y = self.de[ch].process(y);
            let y = self.bump[ch].process(y);
            out[ch] = self.lp[ch].process(y);
        }
        out
    }
}

/// A harder, one-sided clip for the drums before the crunch: positive
/// peaks bend, negative ones pass.
pub fn one_sided(x: f32, drive: f32) -> f32 {
    if x > 0.0 {
        (x * drive).tanh() / drive
    } else {
        x
    }
}

/// A bass harmonics generator for small speakers (M4): the bass between
/// 60 and 150 Hz, saturated, and the overtones between 150 and 600 Hz
/// mixed back in, so a phone hears the bass line it can't reproduce.
pub struct BassHarmonics {
    band: [Biquad; 2],
    over: [Biquad; 2],
    pub mix: f32,
}

impl BassHarmonics {
    pub fn new(sr: f32) -> Self {
        Self {
            band: [
                Biquad::highpass(sr, 60.0, 0.707),
                Biquad::lowpass(sr, 150.0, 0.707),
            ],
            over: [
                Biquad::highpass(sr, 150.0, 0.707),
                Biquad::lowpass(sr, 600.0, 0.707),
            ],
            mix: 0.25,
        }
    }

    /// The overtones of mono bass `x`, to add to it.
    pub fn process(&mut self, x: f32) -> f32 {
        let b = self.band[0].process(x);
        let b = self.band[1].process(b);
        let h = (b * 4.0).tanh() * 0.25;
        let h = self.over[0].process(h);
        self.mix * self.over[1].process(h)
    }
}

/// Wear on an old tape (M4): a slow gain wobble and rare short dropouts
/// that also darken. Off unless `on`.
pub struct Wear {
    rng: Rng,
    pub wobble_hz: f32,
    pub wobble_db: f32,
    /// Samples to the next dropout, and the dropout's envelope (0..1).
    next: u32,
    env: f32,
    hold: u32,
    lp: [f32; 2],
    pub on: bool,
    /// The envelope's coefficient, the gain and the low-pass coefficient,
    /// kept until their inputs change (steady between dropouts).
    env_k: Memo1,
    gain: Memo1,
    lp_k: Memo1,
}

impl Wear {
    const DROPOUT_DB: f32 = -7.0;
    const MEAN_GAP_S: f32 = 25.0;

    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            wobble_hz: 0.2,
            wobble_db: 0.0,
            next: 0,
            env: 0.0,
            hold: 0,
            lp: [0.0; 2],
            on: false,
            env_k: Memo1::new(),
            gain: Memo1::new(),
            lp_k: Memo1::new(),
        }
    }

    pub fn reseed(&mut self, seed: u64) {
        self.rng = Rng::new(seed);
    }

    /// Wear on `x`, `pos` samples into the track. The wobble comes from
    /// the position (Q4); the dropouts still from a random stream.
    pub fn process(&mut self, sr: f32, pos: u64, x: [f32; 2]) -> [f32; 2] {
        if !self.on {
            self.lp = x;
            return x;
        }
        let phase = phase_at(self.wobble_hz, sr, pos);
        let wobble = self.wobble_db * 0.5 * sin_turns(phase);
        if self.next == 0 {
            // Exponential gaps: a dropout every `MEAN_GAP_S` on average,
            // lasting 50 to 150 ms.
            let u = self.rng.f32().max(1e-6);
            self.next = (-u.ln() * Self::MEAN_GAP_S * sr) as u32 + 1;
            self.hold = 0;
        } else {
            self.next -= 1;
            if self.next == 0 {
                self.hold = (self.rng.range(0.05, 0.15) * sr) as u32;
            }
        }
        let target = if self.hold > 0 {
            self.hold -= 1;
            1.0
        } else {
            0.0
        };
        // 10 ms in and out.
        let k = self.env_k.one(sr, |sr| 1.0 - (-1.0 / (0.01 * sr)).exp());
        self.env += (target - self.env) * k;
        let g = self
            .gain
            .one((wobble + Self::DROPOUT_DB * self.env) / 20.0, |db| {
                10f32.powf(db)
            });
        // Darker while it drops: a one-pole from wide open to ~2 kHz.
        let hz = 18_000.0 * (1.0 - self.env) + 2000.0 * self.env;
        let a = self
            .lp_k
            .one(hz.min(sr * 0.45), |h| 1.0 - (-TAU * h / sr).exp());
        let mut out = [0.0; 2];
        for ch in 0..2 {
            self.lp[ch] += a * (x[ch] - self.lp[ch]);
            out[ch] = self.lp[ch] * g;
        }
        out
    }
}

/// A tape stop (M4): the whole mix slows to a halt over `seconds`, its
/// pitch and brightness falling with the speed, then silence until
/// `reset`. At normal speed it reads the input as written, so it adds no
/// delay.
pub struct TapeStop {
    buf: Vec<[f32; 2]>,
    w: usize,
    /// Read position behind the write head (samples) and the speed.
    lag: f32,
    speed: f32,
    rate: f32,
    lp: [f32; 2],
    gain: f32,
    stopping: bool,
    /// The fade-in's coefficient, from the sample rate.
    gain_k: Memo1,
}

impl TapeStop {
    pub fn new(sr: f32) -> Self {
        Self {
            buf: vec![[0.0; 2]; (sr * 1.5) as usize],
            w: 0,
            lag: 0.0,
            speed: 1.0,
            rate: 0.0,
            lp: [0.0; 2],
            gain: 1.0,
            stopping: false,
            gain_k: Memo1::new(),
        }
    }

    /// Start slowing down to a stop over `seconds`.
    pub fn stop(&mut self, sr: f32, seconds: f32) {
        self.stopping = true;
        // The speed s follows ds/dt = -rate (0.4 + s) from 1, which reaches
        // 0 after ln(1.4 / 0.4) / rate.
        self.rate = (1.4f32 / 0.4).ln() / (seconds.max(0.1) * sr);
    }

    /// Back to normal speed (between tracks, when it is silent).
    pub fn reset(&mut self) {
        self.stopping = false;
        self.speed = 1.0;
        self.lag = 0.0;
        self.gain = 0.0;
    }

    pub fn is_stopping(&self) -> bool {
        self.stopping
    }

    pub fn process(&mut self, sr: f32, x: [f32; 2]) -> [f32; 2] {
        let n = self.buf.len();
        self.buf[self.w] = x;
        self.w = wrap_index(self.w + 1, n);
        // Fade back in after a reset (5 ms).
        let k = self.gain_k.one(sr, |sr| 1.0 - (-1.0 / (0.005 * sr)).exp());
        self.gain += (1.0 - self.gain) * k;
        if !self.stopping {
            self.lp = x;
            return [x[0] * self.gain, x[1] * self.gain];
        }
        // The speed falls along a curve that slows quickly at first, like
        // a motor losing power; the read head falls behind the write head.
        self.speed = (self.speed - self.rate * (0.4 + self.speed)).max(0.0);
        self.lag = (self.lag + 1.0 - self.speed).min((n - 2) as f32);
        let pos = (self.w + n - 1) as f32 - self.lag;
        let i = floor(pos) as usize;
        let frac = pos - floor(pos);
        let a = self.buf[wrap_index(i, n)];
        let b = self.buf[wrap_index(i + 1, n)];
        let hz = 200.0 + 12_000.0 * self.speed * self.speed;
        let k = 1.0 - (-TAU * hz / sr).exp();
        let g = self.speed.sqrt();
        let mut out = [0.0; 2];
        for ch in 0..2 {
            let y = a[ch] + (b[ch] - a[ch]) * frac;
            self.lp[ch] += k * (y - self.lp[ch]);
            out[ch] = self.lp[ch] * g * self.gain;
        }
        out
    }
}

/// A delay line read at any age: `read(1)` is the last sample pushed.
struct Line {
    buf: Vec<f32>,
    w: usize,
}

impl Line {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(2)],
            w: 0,
        }
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.w = 0;
    }

    fn push(&mut self, x: f32) {
        self.buf[self.w] = flush(x);
        self.w = wrap_index(self.w + 1, self.buf.len());
    }

    fn read(&self, age: usize) -> f32 {
        let n = self.buf.len();
        self.buf[wrap_index(self.w + n - age.clamp(1, n - 1), n)]
    }

    /// Read `age` samples back (age ≥ 2), on a 4-point Hermite curve (Q3).
    fn read_cubic(&self, age: f32) -> f32 {
        let i = floor(age) as usize;
        let p = [
            self.read(i - 1),
            self.read(i),
            self.read(i + 1),
            self.read(i + 2),
        ];
        hermite(p, age - i as f32)
    }

    /// Read `age` samples back, linearly interpolated.
    fn read_frac(&self, age: f32) -> f32 {
        let a = age.max(1.0);
        let i = floor(a) as usize;
        let f = a - i as f32;
        self.read(i) * (1.0 - f) + self.read(i + 1) * f
    }
}

/// An all-pass of `len` samples and coefficient `g` on a `Line`, readable
/// inside for output taps.
struct Diffuser {
    line: Line,
    len: usize,
    g: f32,
}

impl Diffuser {
    fn new(len: usize, g: f32) -> Self {
        Self {
            line: Line::new(len + 64),
            len,
            g,
        }
    }

    fn process(&mut self, x: f32) -> f32 {
        self.process_at(x, self.len as f32)
    }

    fn process_at(&mut self, x: f32, len: f32) -> f32 {
        let d = self.line.read_frac(len);
        let w = x - self.g * d;
        self.line.push(w);
        d + self.g * w
    }
}

/// Dattorro's plate reverb ("Effect Design, Part 1", JAES 1997), scaled
/// to a smaller plate (`SIZE`): a pre-delay, four input diffusers, and a
/// figure-eight tank of two modulated all-passes, delays, damping and
/// decay, read at fourteen taps for a wide, smooth stereo tail (M5). The
/// send is band-limited, as before.
pub struct Plate {
    pre: Line,
    pre_samples: usize,
    send_hp: Biquad,
    send_lp: Biquad,
    input: [Diffuser; 4],
    mod_ap: [Diffuser; 2],
    d1: [Line; 2],
    ap2: [Diffuser; 2],
    d2: [Line; 2],
    lens: [usize; 6],
    lp: [f32; 2],
    feed: [f32; 2],
    phase: f32,
    mod_inc: f32,
    excursion: f32,
    taps: [[usize; 7]; 2],
    pub damp: f32,
    pub decay: f32,
    /// Decay time (RT60, s) last set with `set_decay`.
    pub rt60: f32,
    loop_s: f32,
}

impl Plate {
    /// The tank's size against Dattorro's.
    const SIZE: f32 = 0.75;
    /// Output gain.
    const GAIN: f32 = 0.9;

    pub fn new(sr: f32) -> Self {
        let k = sr / 29_761.0;
        let t = k * Self::SIZE;
        let n = |x: f32| (x * k).round() as usize;
        let m = |x: f32| (x * t).round() as usize;
        // Tank: mod all-pass, delay, all-pass, delay for each half.
        let lens = [
            m(4453.0),
            m(3720.0),
            m(4217.0),
            m(3163.0),
            m(1800.0),
            m(2656.0),
        ];
        let taps = [
            [
                m(266.0),
                m(2974.0),
                m(1913.0),
                m(1996.0),
                m(1990.0),
                m(187.0),
                m(1066.0),
            ],
            [
                m(353.0),
                m(3627.0),
                m(1228.0),
                m(2673.0),
                m(2111.0),
                m(335.0),
                m(121.0),
            ],
        ];
        Self {
            pre: Line::new((0.05 * sr) as usize),
            pre_samples: (0.02 * sr) as usize,
            send_hp: Biquad::highpass(sr, 250.0, 0.707),
            send_lp: Biquad::lowpass(sr, 5000.0, 0.707),
            input: [
                Diffuser::new(n(142.0), 0.75),
                Diffuser::new(n(107.0), 0.75),
                Diffuser::new(n(379.0), 0.625),
                Diffuser::new(n(277.0), 0.625),
            ],
            mod_ap: [Diffuser::new(m(672.0), -0.7), Diffuser::new(m(908.0), -0.7)],
            d1: [Line::new(lens[0] + 2), Line::new(lens[2] + 2)],
            ap2: [Diffuser::new(lens[4], 0.5), Diffuser::new(lens[5], 0.5)],
            d2: [Line::new(lens[1] + 2), Line::new(lens[3] + 2)],
            lens,
            lp: [0.0; 2],
            feed: [0.0; 2],
            phase: 0.0,
            mod_inc: 0.9 / sr,
            excursion: 16.0 * k,
            taps,
            damp: 0.35,
            decay: 0.5,
            rt60: 0.0,
            loop_s: (672.0 + 4453.0 + 1800.0 + 3720.0) * t / sr,
        }
    }

    /// Clear a previous track's tail using the already allocated delays.
    pub(crate) fn clear(&mut self) {
        self.pre.clear();
        for delay in self.d1.iter_mut().chain(&mut self.d2) {
            delay.clear();
        }
        for diffuser in self
            .input
            .iter_mut()
            .chain(&mut self.mod_ap)
            .chain(&mut self.ap2)
        {
            diffuser.line.clear();
        }
        self.send_hp.z = [0.0; 2];
        self.send_lp.z = [0.0; 2];
        self.lp = [0.0; 2];
        self.feed = [0.0; 2];
        self.phase = 0.0;
    }

    /// Set the decay time (RT60, s): each half of the tank applies `decay`
    /// twice per `loop_s`, so 60 dB takes `rt60 / loop_s` halves.
    pub fn set_decay(&mut self, rt60: f32) {
        self.rt60 = rt60;
        self.decay = 10f32
            .powf(-3.0 * self.loop_s / (2.0 * rt60.max(0.05)))
            .min(0.85);
    }

    pub fn set_predelay(&mut self, sr: f32, ms: f32) {
        self.pre_samples = ((ms * 0.001 * sr) as usize).clamp(1, self.pre.buf.len() - 1);
    }

    pub fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        let mono = (x[0] + x[1]) * 0.5;
        let mono = self.send_lp.process(self.send_hp.process(mono));
        self.pre.push(mono);
        let mut y = self.pre.read(self.pre_samples);
        for d in &mut self.input {
            y = d.process(y);
        }
        self.phase = fract(self.phase + self.mod_inc);
        let wob = sin_turns(self.phase) * self.excursion;
        let wobs = [wob, -wob];
        let dl = [self.lens[0], self.lens[2]];
        let d2l = [self.lens[1], self.lens[3]];
        let mut out_feed = [0.0; 2];
        for h in 0..2 {
            let other = self.feed[1 - h];
            let a = y + self.decay * other;
            let base = self.mod_ap[h].len as f32;
            let a = self.mod_ap[h].process_at(a, base + wobs[h]);
            self.d1[h].push(a);
            let b = self.d1[h].read(dl[h]);
            self.lp[h] = flush(b * (1.0 - self.damp) + self.lp[h] * self.damp);
            let c = self.ap2[h].process(self.lp[h] * self.decay);
            self.d2[h].push(c);
            out_feed[h] = self.d2[h].read(d2l[h]);
        }
        self.feed = out_feed;
        // Dattorro's output taps (left from both halves, right likewise).
        let [tl, tr] = self.taps;
        let l = self.d1[1].read(tl[0]) + self.d1[1].read(tl[1]) - self.ap2[1].line.read(tl[2])
            + self.d2[1].read(tl[3])
            - self.d1[0].read(tl[4])
            - self.ap2[0].line.read(tl[5])
            - self.d2[0].read(tl[6]);
        let r = self.d1[0].read(tr[0]) + self.d1[0].read(tr[1]) - self.ap2[0].line.read(tr[2])
            + self.d2[0].read(tr[3])
            - self.d1[1].read(tr[4])
            - self.ap2[1].line.read(tr[5])
            - self.d2[1].read(tr[6]);
        // About the old Freeverb's level, plus the 2 dB or so the return's
        // ducking takes on average.
        [l * Self::GAIN, r * Self::GAIN]
    }
}

/// A feedback delay network of `N` lines (a power of two) mixed by a
/// Hadamard matrix (Jot and Chaigne 1991): a smooth, dense tail. Each
/// line loses its share of 60 dB per `rt60`, its highs twice as fast (a
/// shelf on each line), so the tail darkens as it fades. For long pad
/// tails (8 lines) and the snare's short room (4 lines).
pub struct Fdn<const N: usize> {
    lines: [Line; N],
    lens: [usize; N],
    lo: [f32; N],
    hi: [f32; N],
    lp: [f32; N],
    lp_k: f32,
    pub rt60: f32,
}

impl<const N: usize> Fdn<N> {
    /// `ms`: the line lengths; `split_hz`: where the highs start.
    pub fn new(sr: f32, ms: [f32; N], split_hz: f32) -> Self {
        let lens = ms.map(|m| (m * 0.001 * sr) as usize);
        let mut f = Self {
            lines: lens.map(|l| Line::new(l + 2)),
            lens,
            lo: [0.0; N],
            hi: [0.0; N],
            lp: [0.0; N],
            lp_k: 1.0 - (-TAU * split_hz / sr).exp(),
            rt60: 1.0,
        };
        f.set_decay(sr, 1.0);
        f
    }

    pub fn set_decay(&mut self, sr: f32, rt60: f32) {
        self.rt60 = rt60;
        for i in 0..N {
            let g = 10f32.powf(-3.0 * self.lens[i] as f32 / (sr * rt60.max(0.05)));
            self.lo[i] = g;
            self.hi[i] = g * g;
        }
    }

    pub fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        let mut v = [0.0f32; N];
        for (i, o) in v.iter_mut().enumerate() {
            let y = self.lines[i].read(self.lens[i]);
            self.lp[i] = flush(self.lp[i] + self.lp_k * (y - self.lp[i]));
            *o = self.hi[i] * y + (self.lo[i] - self.hi[i]) * self.lp[i];
        }
        let out = [
            v.iter().step_by(2).sum::<f32>(),
            v.iter().skip(1).step_by(2).sum::<f32>(),
        ];
        // Fast Walsh-Hadamard transform, normalized.
        let mut h = 1;
        while h < N {
            for i in (0..N).step_by(2 * h) {
                for j in i..i + h {
                    let (a, b) = (v[j], v[j + h]);
                    v[j] = a + b;
                    v[j + h] = a - b;
                }
            }
            h *= 2;
        }
        let norm = 1.0 / (N as f32).sqrt();
        for (i, line) in self.lines.iter_mut().enumerate() {
            let input = if i % 2 == 0 { x[0] } else { x[1] };
            line.push(v[i] * norm + input);
        }
        let g = 2.0 / N as f32;
        [out[0] * g, out[1] * g]
    }
}

/// A tape echo (M5): a mono delay whose feedback path is band-passed (250
/// Hz to 3 kHz) and softly clipped, so each repeat is darker, thinner and
/// rounder than the last. Q6 adds what a tape machine does to it:
/// - a slow wobble (`wobble_hz`, `wobble_ms`) moves the delay time and
///   the feedback band together, so the repeats waver in pitch and tone;
/// - a new time glides over about a third of a second (`GLIDE_S`), so
///   the repeats already on the tape bend in pitch ("repitch") instead
///   of jumping;
/// - `hold` freezes what is on the tape: no input, the loop at unity
///   with no filter, until it is let go.
pub struct TapeEcho {
    line: Line,
    time: f32,
    target: f32,
    glide: f32,
    hp: Svf,
    lp: Svf,
    pub feedback: f32,
    /// The wobble's rate (Hz) and depth (ms of delay; 0 = none).
    pub wobble_hz: f32,
    pub wobble_ms: f32,
    pub hold: bool,
    #[cfg(feature = "listening")]
    pub(crate) fixed_time: bool,
    #[cfg(feature = "listening")]
    pub(crate) fixed_wobble: bool,
    #[cfg(feature = "listening")]
    pub(crate) last_delay: f32,
}

impl TapeEcho {
    /// How long a new time takes to settle (the glide's time constant).
    pub const GLIDE_S: f32 = 0.3;
    /// The band's edges (Hz), and how far the wobble moves them (a share
    /// of the edge at full swing).
    const BAND: (f32, f32) = (250.0, 3_000.0);
    const BAND_SWING: f32 = 0.15;
    /// The band's cutoffs are set every this many samples.
    const BAND_EVERY: u64 = 16;

    pub fn new(sr: f32) -> Self {
        Self {
            line: Line::new((1.6 * sr) as usize),
            time: 0.4 * sr,
            target: 0.4 * sr,
            glide: 1.0 - (-1.0 / (Self::GLIDE_S * sr)).exp(),
            hp: Svf::new(sr, Self::BAND.0, 0.707),
            lp: Svf::new(sr, Self::BAND.1, 0.707),
            feedback: 0.35,
            wobble_hz: 0.0,
            wobble_ms: 0.0,
            hold: false,
            #[cfg(feature = "listening")]
            fixed_time: false,
            #[cfg(feature = "listening")]
            fixed_wobble: false,
            #[cfg(feature = "listening")]
            last_delay: 0.0,
        }
    }

    pub fn set_time(&mut self, sr: f32, seconds: f32) {
        self.target = (seconds * sr).clamp(2.0, (self.line.buf.len() - 4) as f32);
    }

    /// Feed `x` in, `pos` samples into the track, and return the repeats.
    pub fn process(&mut self, sr: f32, pos: u64, x: f32) -> f32 {
        self.time += self.glide * (self.target - self.time);
        #[cfg(feature = "listening")]
        if self.fixed_time {
            self.time = self.target;
        }
        let (time, swing) = if self.wobble_ms > 0.0 {
            let s = sin_turns(phase_at(self.wobble_hz, sr, pos));
            let time = self.time + s * self.wobble_ms * 0.001 * sr;
            // Keep the wobble's filter motion when fixing the read head.
            #[cfg(feature = "listening")]
            let time = if self.fixed_wobble { self.time } else { time };
            (time, s)
        } else {
            (self.time, 0.0)
        };
        if pos % Self::BAND_EVERY == 0 {
            // The band moves with the time: longer tape, lower band.
            let m = 1.0 - Self::BAND_SWING * swing;
            self.hp.set(sr, Self::BAND.0 * m, 0.707);
            self.lp.set(sr, Self::BAND.1 * m, 0.707);
        }
        let time = time.max(2.0);
        #[cfg(feature = "listening")]
        {
            self.last_delay = time;
        }
        let y = self.line.read_cubic(time);
        let f = self.lp.low(self.hp.process(y)[2]);
        if self.hold {
            self.line.push(y);
        } else {
            self.line.push(x + (f * self.feedback * 1.5).tanh() / 1.5);
        }
        f
    }
}

/// A frozen pad (docs/PLAN2.md I2): the spectrum of a held chord, given
/// a new random phase in every FFT frame and overlap-added around a loop,
/// so it becomes a still, smeared cloud of the chord that never repeats a
/// waveform. The loop is built a frame at a time (`work`), spread over many
/// blocks, and the overlap-add wraps around its end, so it loops without a
/// seam. Every buffer is allocated in `new`.
pub struct Freeze {
    fft: crate::fft::Fft,
    mag: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
    window: Vec<f32>,
    buf: Vec<f32>,
    rng: Rng,
    hop: usize,
    frame: usize,
    frames: usize,
    pos: usize,
    ready: bool,
    gain: f32,
    pub target: f32,
}

impl Freeze {
    pub const N: usize = 4096;
    /// The loop's length (s).
    pub const LOOP_S: f32 = 4.0;
    /// The level it is normalized to (RMS).
    const RMS: f32 = 0.05;

    pub fn new(sr: f32, seed: u64) -> Self {
        let n = Self::N;
        let hop = n / 4;
        let frames = ((Self::LOOP_S * sr) as usize / hop).max(4);
        Self {
            fft: crate::fft::Fft::new(n),
            mag: vec![0.0; n / 2 + 1],
            re: vec![0.0; n],
            im: vec![0.0; n],
            window: (0..n)
                .map(|i| 0.5 - 0.5 * (TAU * i as f32 / n as f32).cos())
                .collect(),
            buf: vec![0.0; frames * hop],
            rng: Rng::new(seed),
            hop,
            frame: 0,
            frames,
            pos: 0,
            ready: false,
            gain: 0.0,
            target: 0.0,
        }
    }

    pub fn is_ready(&self) -> bool {
        self.ready
    }

    /// Start freezing the chord `notes` (Hz): saw-like partials (1/k) up to
    /// `cutoff`, each spread over a few bins.
    pub fn start(&mut self, sr: f32, notes: &[f32], cutoff: f32) {
        self.mag.iter_mut().for_each(|m| *m = 0.0);
        let bin_hz = sr / Self::N as f32;
        for &f in notes {
            let mut k = 1;
            while f * k as f32 <= cutoff.min(sr * 0.45) {
                let centre = f * k as f32 / bin_hz;
                let amp = 1.0 / k as f32;
                let lo = (centre - 3.0).max(0.0) as usize;
                let hi = ((centre + 3.0) as usize).min(self.mag.len() - 1);
                for (b, m) in self.mag.iter_mut().enumerate().take(hi + 1).skip(lo) {
                    let d = b as f32 - centre;
                    *m += amp * (-d * d / 2.0).exp();
                }
                k += 1;
            }
        }
        self.buf.iter_mut().for_each(|x| *x = 0.0);
        self.frame = 0;
        self.ready = false;
    }

    /// Build up to `frames` more frames of the loop.
    pub fn work(&mut self, frames: usize) {
        if self.ready {
            return;
        }
        let n = Self::N;
        for _ in 0..frames {
            if self.frame >= self.frames {
                break;
            }
            for (b, &m) in self.mag.iter().enumerate() {
                let p = crate::sine::phase(self.rng.f32());
                let (s, c) = (crate::sine::sine(p), crate::sine::cosine(p));
                self.re[b] = m * c;
                self.im[b] = m * s;
                if b > 0 && b < n / 2 {
                    self.re[n - b] = m * c;
                    self.im[n - b] = -m * s;
                }
            }
            self.im[0] = 0.0;
            self.im[n / 2] = 0.0;
            self.fft.run(&mut self.re, &mut self.im, true);
            let len = self.buf.len();
            let at = self.frame * self.hop;
            for i in 0..n {
                self.buf[(at + i) % len] += self.re[i] * self.window[i];
            }
            self.frame += 1;
        }
        if self.frame >= self.frames {
            let e = self.buf.iter().map(|x| x * x).sum::<f32>() / self.buf.len() as f32;
            let k = Self::RMS / e.sqrt().max(1e-9);
            self.buf.iter_mut().for_each(|x| *x *= k);
            self.ready = true;
        }
    }

    /// One stereo sample: the loop, and the same loop half a turn on for
    /// the right channel. It follows `target` over about two seconds.
    pub fn process(&mut self, sr: f32) -> [f32; 2] {
        let target = if self.ready { self.target } else { 0.0 };
        self.gain += (target - self.gain) / (2.0 * sr);
        if self.gain < 1e-4 || !self.ready {
            return [0.0; 2];
        }
        let len = self.buf.len();
        let l = self.buf[self.pos];
        let r = self.buf[wrap_index(self.pos + len / 2, len)];
        self.pos = wrap_index(self.pos + 1, len);
        [l * self.gain, r * self.gain]
    }
}

/// Vinyl surface: sparse crackle and a soft surface hiss. Each crackle is
/// a click rung through a resonance between 1 and 3 kHz, drawn per pop,
/// as a needle's impulse excites the cartridge and the groove wall; only
/// a little of the raw click passes, so pops tick instead of spraying
/// white noise to the top of the band.
pub struct Vinyl {
    rng: Rng,
    hiss_lp: f32,
    /// The click as it decays, and the resonator: state-variable filter
    /// (low, band) per channel and its frequency coefficient.
    pop: f32,
    res: [[f32; 2]; 2],
    res_f: f32,
    pub level: f32,
    /// Two layers (M4): dense dust (tiny clicks that skip the resonator)
    /// and the pops above, both at random. There are no scratches at
    /// fixed places on the record: one coming round every rotation ticked
    /// like a clock and was heard as a fault.
    dust: f32,
    pub pops_hz: f32,
    /// A needle drop: a swell of crackle at the start of a track.
    swell: f32,
    /// The coefficients below, from the sample rate.
    k: Memo<4>,
}

impl Vinyl {
    /// Resonator damping (1 / Q): about Q 1.5.
    const RES_DAMP: f32 = 0.66;

    /// Restart the noise from `seed` (no allocation).
    pub fn reseed(&mut self, seed: u64) {
        self.rng = Rng::new(seed);
    }

    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            hiss_lp: 0.0,
            pop: 0.0,
            res: [[0.0; 2]; 2],
            res_f: 0.3,
            level: 0.5,
            dust: 0.0,
            pops_hz: 6.0,
            swell: 0.0,
            k: Memo::new(),
        }
    }

    /// Drop the needle: a pop, then crackle that swells and settles over
    /// about 1.5 s.
    pub fn needle(&mut self) {
        self.swell = 1.0;
        self.pop = 0.5;
        self.res_f = 0.2;
    }

    /// One sample of crackle.
    pub fn process(&mut self, sr: f32) -> [f32; 2] {
        // Hiss one-pole, swell, pop and dust decays.
        let [a_hiss, swell_k, pop_k, dust_k] = self.k.get(sr, |sr| {
            [
                1.0 - (-TAU * 2500.0 / sr).exp(),
                (-1.0 / (0.5 * sr)).exp(),
                (-PI * 2000.0 / sr).exp(),
                (-PI * 6000.0 / sr).exp(),
            ]
        });
        // Surface hiss: noise under a one-pole at 2.5 kHz.
        let n = self.rng.bipolar();
        self.hiss_lp += a_hiss * (n - self.hiss_lp);
        let hiss = self.hiss_lp * 0.012;
        // A needle drop swells the crackle and settles.
        let swell = 1.0 + 3.0 * self.swell;
        self.swell = flush(self.swell * swell_k);
        // Pops (`pops_hz` a second on average, more in a swell), random
        // amplitude, each with its own resonance.
        if self.rng.chance(self.pops_hz * swell / sr) {
            self.pop = self.rng.range(0.05, 0.35) * if self.rng.chance(0.5) { 1.0 } else { -1.0 };
            let hz = self.rng.range(1000.0, 3000.0);
            self.res_f = 2.0 * (PI * hz.min(sr * 0.2) / sr).sin();
        }
        let pop = self.pop;
        self.pop = flush(self.pop * pop_k);
        // Dust: about 40 tiny clicks a second, straight through.
        if self.rng.chance(40.0 * swell / sr) {
            self.dust = self.rng.range(0.01, 0.04) * if self.rng.chance(0.5) { 1.0 } else { -1.0 };
        }
        let dust = self.dust;
        self.dust = flush(self.dust * dust_k);
        // The right channel hears the pop a little softer.
        let mut out = [0.0f32; 2];
        for (ch, (o, st)) in out.iter_mut().zip(&mut self.res).enumerate() {
            let x = pop * if ch == 0 { 1.0 } else { 0.85 };
            let hp = x - st[0] - Self::RES_DAMP * st[1];
            st[1] = flush(st[1] + self.res_f * hp);
            st[0] = flush(st[0] + self.res_f * st[1]);
            *o = (hiss + 1.2 * st[1] + 0.1 * x + dust) * self.level;
        }
        out
    }
}

/// Background textures mixed under the music.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Texture {
    Rain = 0,
    TapeHiss = 1,
    Room = 2,
}

impl Texture {
    pub const ALL: [Texture; 3] = [Texture::Rain, Texture::TapeHiss, Texture::Room];

    pub fn name(self) -> &'static str {
        match self {
            Texture::Rain => "rain",
            Texture::TapeHiss => "tape hiss",
            Texture::Room => "room tone",
        }
    }

    /// Parse a texture name: "rain", "hiss" / "tape" / "tape hiss",
    /// "room" / "room tone" (any case).
    pub fn from_name(s: &str) -> Option<Texture> {
        match s.trim().to_ascii_lowercase().as_str() {
            "rain" => Some(Texture::Rain),
            "hiss" | "tape" | "tape hiss" => Some(Texture::TapeHiss),
            "room" | "room tone" => Some(Texture::Room),
            _ => None,
        }
    }
}

/// Where the music is heard, as the picture shows it (docs/PLAN2.md U):
/// its recording plays as the room tone, so the night train rumbles, the
/// beach has its sea, the rooftop its city and the room crickets outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Room = 0,
    Train = 1,
    Beach = 2,
    Rooftop = 3,
}

impl Place {
    pub const ALL: [Place; 4] = [Place::Room, Place::Train, Place::Beach, Place::Rooftop];

    /// The place each mood is heard in, unless one is chosen (the
    /// scene's default in the app): focus on the night train, relax on the
    /// beach, sleep on either by the seed, energize on the rooftop and
    /// work in the room.
    pub fn for_mood(mood: Mood, seed: u64) -> Place {
        match mood {
            Mood::Focus => Place::Train,
            Mood::Relax => Place::Beach,
            Mood::Sleep if seed % 2 == 0 => Place::Train,
            Mood::Sleep => Place::Beach,
            Mood::Energize => Place::Rooftop,
            Mood::Work => Place::Room,
        }
    }

    /// What its room tone is: the name of its bed in `BEDS`.
    pub fn sound(self) -> &'static str {
        BEDS[2 + self as usize].0
    }
}

/// The recorded beds (docs/PLAN2.md I4), the texture each plays under and
/// the place it belongs to: rain replaces the synthesized rain, vinyl
/// crackle joins the tape hiss, and the place's sound replaces the
/// synthesized room tone.
pub const BEDS: [(&str, Texture, Option<Place>); 6] = [
    ("rain", Texture::Rain, None),
    ("crackle", Texture::TapeHiss, None),
    ("crickets", Texture::Room, Some(Place::Room)),
    ("train", Texture::Room, Some(Place::Train)),
    ("ocean", Texture::Room, Some(Place::Beach)),
    ("city", Texture::Room, Some(Place::Rooftop)),
];

/// One-shots (docs/PLAN2.md I4): the small sounds of someone in the room,
/// played now and then under the music. A page turn or a cup set down
/// comes every 45–150 s while the room tone plays, at its level. (The
/// needle drop between tracks is synthesized with the crackle,
/// `Vinyl::needle`.)
pub const SHOTS: [&str; 2] = ["page", "cup"];

/// The most one-shot variants held.
const MAX_SHOTS: usize = 16;

/// A one-shot variant: a mono recording at its own rate, peak −1 dBFS.
struct Shot {
    kind: usize,
    data: Pcm,
    /// Frames of it per output sample.
    step: f32,
}

/// The one-shot playing: its slot, where it is, its gain and pan.
#[derive(Clone, Copy)]
struct ShotVoice {
    slot: usize,
    pos: f32,
    gain: f32,
    pan: f32,
}

/// A recorded texture: a stereo loop at its own rate, its crossfade baked
/// in when it was built (`cargo xtask assets`), so it loops seamlessly.
pub struct Bed {
    left: Pcm,
    right: Pcm,
    /// Frames of the bed per output sample, and where it plays.
    step: f32,
    pos: f32,
    /// Gain that brings it to the texture's level at 1.0.
    gain: f32,
}

impl Bed {
    /// Linear interpolation between two frames, wrapping at the end.
    fn next(&mut self) -> [f32; 2] {
        let n = self.left.len();
        let i = self.pos as usize;
        let f = self.pos - i as f32;
        let j = if i + 1 >= n { 0 } else { i + 1 };
        let (l0, l1) = (pcm(self.left[i]), pcm(self.left[j]));
        let (r0, r1) = (pcm(self.right[i]), pcm(self.right[j]));
        let l = l0 + f * (l1 - l0);
        let r = r0 + f * (r1 - r0);
        self.pos += self.step;
        if self.pos >= n as f32 {
            self.pos -= n as f32;
        }
        [l * self.gain, r * self.gain]
    }
}

/// One rain droplet: a short, high, decaying sine "plink".
#[derive(Clone, Copy, Default)]
struct Drop {
    phase: f32,
    inc: f32,
    amp: f32,
    pan: f32,
    /// The pan's gains, left and right (equal power).
    gains: [f32; 2],
}

/// Synthesized ambience: rain, tape hiss and room tone. Each layer fades
/// toward its target level over a few seconds, so textures never switch on
/// or off abruptly. Everything is preallocated; `process` never allocates.
pub struct Ambience {
    /// Noise for the sounds themselves.
    rng: Rng,
    /// The per-track choices, on their own stream so that what the user
    /// turns on or off never changes what the mood picks next.
    choice_rng: Rng,
    /// Current level per `Texture` (0..1.5), fading toward the target.
    gain: [f32; 3],
    /// What the mood picked for this track, and the user's override.
    auto: [f32; 3],
    user: [Option<f32>; 3],
    auto_enabled: bool,
    /// The old per-track rain choice, still rolled so the hiss and room
    /// tone draw the same numbers; it no longer plays.
    rain_roll: f32,
    /// This track's passing shower: rain from `start` to `end` seconds into
    /// the track, at `level`, or none. It is the only automatic rain.
    shower: Option<(f32, f32, f32)>,
    // Rain bed: band-passed stereo noise with slow gusts.
    rain_lp: [f32; 2],
    rain_lp2: [f32; 2],
    rain_hp: [f32; 2],
    gust: f32,
    gust_target: f32,
    drops: [Drop; 8],
    next_drop: usize,
    // Tape hiss: high-passed stereo noise.
    hiss_prev: [f32; 2],
    hiss_hp: [f32; 2],
    hiss_lp: [f32; 2],
    hiss_lp2: [f32; 2],
    // Room tone: low-passed (brown-ish) noise.
    room_lp: [f32; 2],
    room_lp2: [f32; 2],
    /// Recorded beds, by `BEDS` index, once loaded; and where each starts
    /// on a track that brings it in, on a stream of its own.
    beds: [Option<Bed>; 6],
    bed_rng: Rng,
    /// The place whose sound is the room tone, the one it is leaving and
    /// how far the crossfade between them has gone (0..1).
    place: Place,
    left_place: Place,
    place_fade: f32,
    /// One-shot variants once loaded, the one playing, the last variant of
    /// each kind (not twice in a row), seconds to the next, and their own
    /// random stream.
    shots: [Option<Shot>; MAX_SHOTS],
    shot: Option<ShotVoice>,
    last_shot: [usize; 2],
    next_shot_s: f32,
    shot_rng: Rng,
    /// The filter and fade coefficients, from the sample rate.
    k: Memo<8>,
    /// The place crossfade's two gains, from how far it has gone.
    place_w: Memo<2>,
}

impl Ambience {
    /// Output scale per texture at level 1.0, chosen so rain sits around
    /// −30 dBFS RMS, room tone around −40 and tape hiss around −44, well
    /// under the music (≈ −14 dBFS). See `ambience_levels` test.
    const SCALE: [f32; 3] = [0.126, 0.025, 0.034];

    /// Rain, recorded or synthesized, 12 dB under its old level, so at
    /// level 1 it sits near −42 dBFS, between the tape hiss and the room
    /// tone: in the background like the crackle (owner, December 2026).
    const RAIN_TRIM: f32 = 0.25;

    /// How long a shower takes to come in and to die away, seconds.
    const SHOWER_FADE_S: f32 = 8.0;

    /// Restart the noise and the texture choices from `seed`, as `new`
    /// would; levels and user settings carry over (no allocation).
    pub fn reseed(&mut self, seed: u64) {
        self.rng = Rng::new(seed);
        self.choice_rng = Rng::new(seed ^ 0xC401_CE00);
        self.bed_rng = Rng::new(seed ^ 0xBED5_0000);
        self.shot_rng = Rng::new(seed ^ 0x5407_0000);
        self.next_shot_s = self.shot_rng.range(20.0, 90.0);
        self.shot = None;
    }

    /// RMS each bed plays at, at a level of 1.0: rain where the
    /// synthesized rain sits (−30 dBFS), the crackle a little under the
    /// hiss it joins (−47 dBFS).
    /// The places' sounds sit a little over the synthesized room tone
    /// (−38 dBFS against −40), as recordings have quiet stretches.
    const BED_RMS: [f32; 6] = [0.0316, 0.0045, 0.0126, 0.0126, 0.0126, 0.0126];

    /// Hand over a recorded bed: `name` from `BEDS`, mono or stereo frames
    /// at `rate`, and its RMS (or `None` to measure it). Allocates nothing
    /// and moves the buffers in, so it may run between audio blocks.
    /// Returns false for a name it doesn't know.
    pub fn set_bed(
        &mut self,
        name: &str,
        rate: f32,
        left: Pcm,
        right: Pcm,
        rms: Option<f32>,
        sr: f32,
    ) -> bool {
        let Some(i) = BEDS.iter().position(|(n, _, _)| *n == name) else {
            return false;
        };
        if left.is_empty() || right.len() != left.len() {
            return false;
        }
        let rms = rms
            .filter(|r| r.is_finite() && *r > 0.0)
            .unwrap_or_else(|| {
                let ms = left
                    .iter()
                    .chain(&right)
                    .map(|&s| pcm(s) * pcm(s))
                    .sum::<f32>();
                (ms / (2 * left.len()) as f32).sqrt()
            });
        let start = self.bed_rng.range(0.0, left.len() as f32);
        let last = (left.len() - 1) as f32;
        self.beds[i] = Some(Bed {
            left,
            right,
            step: rate / sr,
            pos: start.min(last).floor(),
            gain: if rms > 1e-6 {
                Self::BED_RMS[i] / rms
            } else {
                0.0
            },
        });
        true
    }

    /// Whether a recorded bed plays under texture `t` (for room tone, the
    /// current place's).
    pub fn has_bed(&self, t: Texture) -> bool {
        BEDS.iter()
            .zip(&self.beds)
            .any(|((_, bt, p), b)| *bt == t && p.map_or(true, |p| p == self.place) && b.is_some())
    }

    /// Hear the room tone of `place`, crossfading over ~2 s if it plays.
    pub fn set_place(&mut self, place: Place) {
        if place == self.place {
            return;
        }
        self.left_place = self.place;
        self.place = place;
        self.place_fade = if self.gain[Texture::Room as usize] > 1e-4 {
            0.0
        } else {
            1.0
        };
    }

    /// The place whose sound is the room tone.
    pub fn place(&self) -> Place {
        self.place
    }

    /// Hand over a one-shot variant of `kind` (from `SHOTS`): a mono
    /// recording at `rate`. Moves it in, allocating nothing. False for a
    /// kind it doesn't know, or when it holds `MAX_SHOTS` already.
    pub fn add_shot(&mut self, kind: &str, rate: f32, data: Pcm, sr: f32) -> bool {
        let Some(kind) = SHOTS.iter().position(|k| *k == kind) else {
            return false;
        };
        let Some(slot) = self.shots.iter_mut().find(|s| s.is_none()) else {
            return false;
        };
        if data.is_empty() {
            return false;
        }
        *slot = Some(Shot {
            kind,
            data,
            step: rate / sr,
        });
        true
    }

    /// How many one-shot variants of `kind` are loaded.
    pub fn shot_count(&self, kind: &str) -> usize {
        let k = SHOTS.iter().position(|s| *s == kind);
        self.shots
            .iter()
            .flatten()
            .filter(|s| Some(s.kind) == k)
            .count()
    }

    /// Start a variant of `kind` (not the last one, if there are others)
    /// with its peak at `peak_db` dBFS times `level`. False if none is
    /// loaded.
    fn play_shot(&mut self, kind: usize, peak_db: f32, level: f32) -> bool {
        let n = self
            .shots
            .iter()
            .flatten()
            .filter(|s| s.kind == kind)
            .count();
        if n == 0 {
            return false;
        }
        let mut pick = self.shot_rng.below(n);
        if n > 1 && pick == self.last_shot[kind] {
            pick = (pick + 1) % n;
        }
        self.last_shot[kind] = pick;
        let slot = self
            .shots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.as_ref().is_some_and(|s| s.kind == kind))
            .nth(pick)
            .map(|(i, _)| i)
            .unwrap_or(0);
        // The variants peak at −1 dBFS (0.89).
        let gain = 10f32.powf(peak_db / 20.0) / 0.89 * level;
        let pan = self.shot_rng.range(-0.4, 0.4);
        self.shot = Some(ShotVoice {
            slot,
            pos: 0.0,
            gain,
            pan,
        });
        true
    }

    /// The one-shot's next sample, panned; it ends by itself.
    fn shot_frame(&mut self) -> [f32; 2] {
        let Some(v) = &mut self.shot else {
            return [0.0; 2];
        };
        let Some(s) = &self.shots[v.slot] else {
            self.shot = None;
            return [0.0; 2];
        };
        let i = v.pos as usize;
        if i + 1 >= s.data.len() {
            self.shot = None;
            return [0.0; 2];
        }
        let f = v.pos - i as f32;
        let (a, b) = (pcm(s.data[i]), pcm(s.data[i + 1]));
        let x = (a + f * (b - a)) * v.gain;
        v.pos += s.step;
        [
            x * (0.5 * (1.0 - v.pan)).sqrt(),
            x * (0.5 * (1.0 + v.pan)).sqrt(),
        ]
    }

    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            choice_rng: Rng::new(seed ^ 0xC401_CE00),
            gain: [0.0; 3],
            auto: [0.0; 3],
            rain_roll: 0.0,
            shower: None,
            user: [None; 3],
            auto_enabled: true,
            rain_lp: [0.0; 2],
            rain_lp2: [0.0; 2],
            rain_hp: [0.0; 2],
            gust: 0.8,
            gust_target: 0.8,
            drops: [Drop::default(); 8],
            next_drop: 0,
            hiss_prev: [0.0; 2],
            hiss_hp: [0.0; 2],
            hiss_lp: [0.0; 2],
            hiss_lp2: [0.0; 2],
            room_lp: [0.0; 2],
            room_lp2: [0.0; 2],
            beds: [const { None }; 6],
            bed_rng: Rng::new(seed ^ 0xBED5_0000),
            place: Place::Room,
            left_place: Place::Room,
            place_fade: 1.0,
            shots: [const { None }; MAX_SHOTS],
            shot: None,
            last_shot: [usize::MAX; 2],
            next_shot_s: 60.0,
            shot_rng: Rng::new(seed ^ 0x5407_0000),
            k: Memo::new(),
            place_w: Memo::new(),
        }
    }

    /// Highest level a texture can be set to. A shower plays at 0.5–0.9.
    pub const MAX_LEVEL: f32 = 1.5;

    /// Pin a texture at `Some(level)` (0 = off, up to `MAX_LEVEL`), or
    /// give it back to the mood with `None`. It fades there over ~4 s.
    pub fn set_user(&mut self, t: Texture, level: Option<f32>) {
        self.user[t as usize] = level.map(|l| l.clamp(0.0, Self::MAX_LEVEL));
    }

    /// The user's override for a texture, if any.
    pub fn user(&self, t: Texture) -> Option<f32> {
        self.user[t as usize]
    }

    /// Choose this track's textures from per-texture `chances`. A texture
    /// that was playing usually carries on at the same level, so rain doesn't
    /// flicker on and off. Uses the ambience's own random stream, so the
    /// music is the same with or without textures.
    pub fn new_track(&mut self, chances: [f32; 3]) {
        for t in Texture::ALL {
            let i = t as usize;
            let current = if t == Texture::Rain {
                self.rain_roll
            } else {
                self.auto[i]
            };
            let rng = &mut self.choice_rng;
            let level = if current > 0.0 && rng.chance(0.7) {
                current
            } else if rng.chance(chances[i]) {
                rng.range(0.6, 1.1)
            } else {
                0.0
            };
            if t == Texture::Rain {
                self.rain_roll = level;
                self.auto[i] = 0.0;
            } else {
                self.auto[i] = level;
            }
        }
        self.shower = None;
        // A silent bed starts somewhere else in its loop, so each track
        // that brings it in hears another stretch of the recording.
        for ((_, t, _), bed) in BEDS.iter().zip(&mut self.beds) {
            if let Some(b) = bed {
                if self.gain[*t as usize] < 1e-3 {
                    let last = (b.left.len() - 1) as f32;
                    b.pos = self.bed_rng.range(0.0, last).floor();
                }
            }
        }
    }

    /// Give this track a passing shower, `(start, end, level)` in seconds
    /// into the track, or none (after `new_track`).
    pub fn set_shower(&mut self, shower: Option<(f32, f32, f32)>) {
        self.shower = shower;
    }

    /// This track's shower, if it has one.
    pub fn shower(&self) -> Option<(f32, f32, f32)> {
        self.shower
    }

    /// Move the automatic rain to where the shower is `t` seconds into the
    /// track: fading in from `start`, out toward `end`, and off otherwise.
    pub fn shower_at(&mut self, t: f32) {
        if let Some((start, end, level)) = self.shower {
            let fade = Self::SHOWER_FADE_S;
            let rise = ((t - start) / fade).clamp(0.0, 1.0);
            let fall = ((end - t) / fade).clamp(0.0, 1.0);
            self.auto[Texture::Rain as usize] = level * rise.min(fall);
        }
    }

    /// The mood's levels for this track (`new_track`), and setting them
    /// back (`Engine::new_without`'s `textures`).
    pub fn auto_levels(&self) -> [f32; 3] {
        self.auto
    }

    pub fn set_auto_levels(&mut self, levels: [f32; 3]) {
        self.auto = levels;
    }

    /// Keep rolling the mood's choices while its automatic ambience is silent.
    pub fn set_auto_enabled(&mut self, enabled: bool) {
        self.auto_enabled = enabled;
    }

    /// The level a texture is fading toward: the user's, else the audible mood's.
    pub fn target(&self, t: Texture) -> f32 {
        let i = t as usize;
        self.user[i].unwrap_or(if self.auto_enabled { self.auto[i] } else { 0.0 })
    }

    // Per-channel filter state lives in parallel arrays, indexed by channel.
    #[allow(clippy::needless_range_loop)]
    pub fn process(&mut self, sr: f32) -> [f32; 2] {
        let [k, gust_k, a_lo, a_hi, decay, a_hp, a_lp, a_room] = self.k.get(sr, |sr| {
            [
                1.0 - (-1.0 / (4.0 * sr)).exp(),
                1.0 - (-1.0 / (2.0 * sr)).exp(),
                1.0 - (-TAU * 7000.0f32.min(sr * 0.45) / sr).exp(),
                1.0 - (-TAU * 400.0 / sr).exp(),
                (-1.0 / (0.004 * sr)).exp(),
                (-TAU * 1000.0 / sr).exp(),
                1.0 - (-TAU * 7000.0f32.min(sr * 0.45) / sr).exp(),
                1.0 - (-TAU * 120.0 / sr).exp(),
            ]
        });
        // ~4 s fade time constant toward the targets (`k`).
        for t in Texture::ALL {
            let target = self.target(t);
            self.gain[t as usize] += k * (target - self.gain[t as usize]);
        }
        let mut out = [0.0f32; 2];

        if let (true, Some(bed)) = (self.gain[0] > 1e-4, &mut self.beds[0]) {
            let [l, r] = bed.next();
            let g = self.gain[0] * Self::RAIN_TRIM;
            out[0] += l * g;
            out[1] += r * g;
        } else if self.gain[0] > 1e-4 {
            let g = self.gain[0] * Self::SCALE[0] * Self::RAIN_TRIM;
            // Gusts: a new random intensity every ~3 s, smoothed over ~2 s.
            if self.rng.chance(1.0 / (3.0 * sr)) {
                self.gust_target = self.rng.range(0.55, 1.0);
            }
            self.gust += gust_k * (self.gust_target - self.gust);
            // Band-pass ~400 Hz – 7 kHz (`a_hi`, `a_lo`), two poles at the
            // top: the "shhh" of rain on a window, with no air above it.
            for ch in 0..2 {
                let n = self.rng.bipolar();
                self.rain_lp[ch] += a_lo * (n - self.rain_lp[ch]);
                self.rain_lp2[ch] += a_lo * (self.rain_lp[ch] - self.rain_lp2[ch]);
                self.rain_hp[ch] += a_hi * (self.rain_lp2[ch] - self.rain_hp[ch]);
                out[ch] += (self.rain_lp2[ch] - self.rain_hp[ch]) * g * self.gust;
            }
            // Droplets: ~25 per second, 2–6 kHz, decaying in ~4 ms.
            if self.rng.chance(25.0 * self.gust / sr) {
                let d = &mut self.drops[self.next_drop];
                d.phase = 0.0;
                d.inc = self.rng.range(2000.0, 6000.0) / sr;
                d.amp = self.rng.range(0.1, 0.5);
                d.pan = self.rng.bipolar();
                d.gains = [(0.5 * (1.0 - d.pan)).sqrt(), (0.5 * (1.0 + d.pan)).sqrt()];
                self.next_drop = (self.next_drop + 1) % self.drops.len();
            }
            // Each droplet decays by `decay`.
            for d in &mut self.drops {
                if d.amp > 1e-4 {
                    let s = sin_turns(d.phase) * d.amp * g;
                    out[0] += s * d.gains[0];
                    out[1] += s * d.gains[1];
                    d.phase = fract(d.phase + d.inc);
                    d.amp *= decay;
                }
            }
        }

        if self.gain[1] > 1e-4 {
            let g = self.gain[1] * Self::SCALE[1];
            // Tape hiss as it comes off a cassette: a high-pass near 1 kHz
            // and two poles at 7 kHz, so it rises gently into 2–4 kHz and
            // rolls off above, as the playback head and de-emphasis leave it
            // (`a_hp`, `a_lp`).
            for ch in 0..2 {
                let n = self.rng.bipolar();
                self.hiss_hp[ch] = a_hp * (self.hiss_hp[ch] + n - self.hiss_prev[ch]);
                self.hiss_prev[ch] = n;
                self.hiss_lp[ch] += a_lp * (self.hiss_hp[ch] - self.hiss_lp[ch]);
                self.hiss_lp2[ch] += a_lp * (self.hiss_lp[ch] - self.hiss_lp2[ch]);
                out[ch] += self.hiss_lp2[ch] * g;
            }
            if let Some(bed) = &mut self.beds[1] {
                let [l, r] = bed.next();
                out[0] += l * self.gain[1];
                out[1] += r * self.gain[1];
            }
        }

        let room = self.gain[2] > 1e-4;
        let (now, was) = (2 + self.place as usize, 2 + self.left_place as usize);
        if room && self.beds[now].is_some() {
            // The place's sound, crossfaded (equal power) from the last
            // place's over ~2 s; from silence if that one hasn't loaded.
            if self.place_fade < 1.0 {
                self.place_fade = (self.place_fade + 1.0 / (2.0 * sr)).min(1.0);
            }
            let [a, b] = self.place_w.get(self.place_fade, |f| {
                [(FRAC_PI_2 * f).sin(), (FRAC_PI_2 * f).cos()]
            });
            for (i, w) in [(now, a), (was, b)] {
                if let (true, Some(bed)) = (w > 1e-3, &mut self.beds[i]) {
                    let [l, r] = bed.next();
                    out[0] += l * self.gain[2] * w;
                    out[1] += r * self.gain[2] * w;
                }
            }
        } else if room {
            let g = self.gain[2] * Self::SCALE[2];
            // Two one-poles at ~120 Hz (`a_room`): a soft, low room rumble.
            for ch in 0..2 {
                let n = self.rng.bipolar();
                self.room_lp[ch] += a_room * (n - self.room_lp[ch]);
                self.room_lp2[ch] += a_room * (self.room_lp[ch] - self.room_lp2[ch]);
                // Two-pole lowpassed noise is quiet; scale it up to unit-ish RMS.
                out[ch] += self.room_lp2[ch] * 8.0 * g;
            }
        }

        // Now and then, while the room tone plays, someone turns a page or
        // sets a cup down, at the room tone's level.
        if self.gain[2] > 0.05 && self.shot.is_none() {
            self.next_shot_s -= 1.0 / sr;
            if self.next_shot_s <= 0.0 {
                self.next_shot_s = self.shot_rng.range(45.0, 150.0);
                let (kind, peak_db) = if self.shot_rng.chance(0.6) {
                    (0, -20.0)
                } else {
                    (1, -17.0)
                };
                self.play_shot(kind, peak_db, self.gain[2].min(1.0));
            }
        }
        let [l, r] = self.shot_frame();
        out[0] += l;
        out[1] += r;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `wrap_index` is `%` for any index and length.
    #[test]
    fn wrap_index_is_the_remainder() {
        for n in 1..40 {
            for i in 0..200 {
                assert_eq!(wrap_index(i, n), i % n, "{i} % {n}");
            }
            assert_eq!(wrap_index(usize::MAX, n), usize::MAX % n);
        }
    }

    /// `fract` and `floor` give the bits the library would, for any input.
    #[test]
    fn fract_and_floor_are_the_library_s_bit_for_bit() {
        let mut xs = vec![
            0.0,
            -0.0,
            1.0,
            -1.0,
            0.5,
            1.5,
            2.0,
            f32::MIN_POSITIVE,
            1.0 - f32::EPSILON / 2.0,
            2.0 - f32::EPSILON,
            8_388_607.5,
            8_388_608.0,
            -3.25,
            1e30,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
        ];
        let mut rng = Rng::new(9);
        for _ in 0..200_000 {
            xs.push(rng.range(-4.0, 4.0));
            xs.push(rng.range(0.0, 2.0));
            xs.push(f32::from_bits(rng.next_u64() as u32));
        }
        for x in xs {
            assert_eq!(fract(x).to_bits(), x.fract().to_bits(), "fract {x:e}");
            assert_eq!(floor(x).to_bits(), x.floor().to_bits(), "floor {x:e}");
        }
    }

    fn subnormal(x: f32) -> bool {
        x != 0.0 && x.abs() < f32::MIN_POSITIVE
    }

    /// Decaying states flush to zero before they turn subnormal, which
    /// costs most CPUs a hundredfold (docs/PLAN3.md R0): the crackle
    /// between pops, and reverb tails and filters ringing out in silence.
    #[test]
    fn decays_never_turn_subnormal() {
        let sr = 48_000.0;
        let mut v = Vinyl::new(3);
        for _ in 0..(sr * 20.0) as usize {
            let out = v.process(sr);
            assert!(out.iter().all(|&x| !subnormal(x)));
            let states = [v.pop, v.dust, v.swell, v.res[0][0], v.res[0][1]];
            assert!(states.iter().all(|&x| !subnormal(x)), "{states:?}");
        }
        // An impulse, then 60 s of silence through the plate, an FDN, a
        // biquad and the low-pass.
        let mut plate = Plate::new(sr);
        plate.set_decay(2.0);
        let mut fdn = Fdn::new(sr, [31.0, 37.0, 41.0, 43.0], 3000.0);
        fdn.set_decay(sr, 3.0);
        let mut bq = Biquad::peaking(sr, 1000.0, 4.0, 6.0);
        let mut lp = Lowpass::new(sr, 5000.0);
        for i in 0..(sr * 60.0) as usize {
            let x = if i == 0 { 1.0 } else { 0.0 };
            let outs = [
                plate.process([x, x]),
                fdn.process([x, x]),
                lp.process([x, x]),
            ];
            let b = bq.process(x);
            assert!(!subnormal(b) && bq.z.iter().all(|&z| !subnormal(z)));
            assert!(outs.iter().flatten().all(|&y| !subnormal(y)), "sample {i}");
        }
        let lines = plate.d1.iter().chain(&plate.d2).chain(&fdn.lines);
        assert!(lines.flat_map(|l| &l.buf).all(|&x| !subnormal(x)));
    }

    fn rms_db(x: &[f32]) -> f32 {
        let ms = x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32;
        10.0 * ms.max(1e-12).log10()
    }

    /// Render `secs` of one texture at full level after it has faded in.
    fn render(t: Texture, sr: f32, secs: f32) -> Vec<f32> {
        let mut a = Ambience::new(5);
        a.set_user(t, Some(1.0));
        a.gain[t as usize] = 1.0;
        (0..(sr * secs) as usize)
            .flat_map(|_| a.process(sr))
            .collect()
    }

    #[test]
    fn one_shots_come_now_and_then_under_the_room_tone() {
        let sr = 8_000.0;
        let mut a = Ambience::new(3);
        // Unknown kinds and empty recordings are refused.
        assert!(!a.add_shot("bell", sr, to_pcm(&[0.5; 10]), sr));
        assert!(!a.add_shot("page", sr, Vec::new(), sr));
        for _ in 0..2 {
            assert!(a.add_shot("page", sr, to_pcm(&[0.89; 800]), sr));
            assert!(a.add_shot("cup", sr, to_pcm(&[0.89; 800]), sr));
        }
        assert_eq!(a.shot_count("page"), 2);
        // No room tone: no one-shots.
        let quiet = (0..(sr * 200.0) as usize)
            .map(|_| a.process(sr))
            .any(|f| f[0] != 0.0);
        assert!(!quiet);
        // The room tone on: a few one-shots in 5 minutes, each peaking at
        // −17 dBFS at most.
        a.set_user(Texture::Room, Some(1.0));
        a.gain[2] = 1.0;
        let (mut starts, mut peak) = (0, 0.0f32);
        for _ in 0..(sr * 300.0) as usize {
            let was = a.shot.is_some();
            a.process(sr);
            if let (false, Some(v)) = (was, a.shot) {
                starts += 1;
                peak = peak.max(0.89 * v.gain);
            }
        }
        assert!((2..=7).contains(&starts), "{starts} one-shots");
        assert!(peak < 10f32.powf(-16.0 / 20.0), "peak {peak}");
    }

    #[test]
    fn a_recorded_bed_plays_at_its_texture_level_and_loops() {
        let sr = 44_100.0;
        // A bed of noise, 2 s long. (At the output's rate: the linear
        // interpolation softens white noise played at another rate, which
        // the real beds, low-passed under their Nyquist, don't lose.)
        let mut r = Rng::new(3);
        let left: Vec<f32> = (0..88_200).map(|_| r.bipolar() * 0.3).collect();
        let right: Vec<f32> = left.iter().map(|x| -x).collect();
        let (left, right) = (to_pcm(&left), to_pcm(&right));
        let mut a = Ambience::new(5);
        assert!(!a.set_bed(
            "thunder",
            24_000.0,
            to_pcm(&[0.1]),
            to_pcm(&[0.1]),
            None,
            sr
        ));
        assert!(a.set_bed("rain", sr, left, right, None, sr));
        assert!(a.has_bed(Texture::Rain) && !a.has_bed(Texture::Room));
        a.set_user(Texture::Rain, Some(1.0));
        a.gain[0] = 1.0;
        // Five seconds play through the 2 s loop twice, and the level is
        // the synthesized rain's (both 12 dB under the old level).
        let x: Vec<f32> = (0..(sr * 5.0) as usize)
            .flat_map(|_| a.process(sr))
            .collect();
        let db = rms_db(&x);
        assert!((db - -42.0).abs() < 1.0, "{db:.1} dBFS");
        assert!(x.iter().all(|s| s.is_finite()));
        // A bed starts somewhere else only on a track it comes in on.
        let pos = a.beds[0].as_ref().unwrap().pos;
        a.new_track([0.0; 3]);
        assert_eq!(a.beds[0].as_ref().unwrap().pos, pos, "it was playing");
        a.gain[0] = 0.0;
        a.new_track([0.0; 3]);
        assert_ne!(a.beds[0].as_ref().unwrap().pos, pos);
    }

    #[test]
    fn the_room_tone_is_the_places_sound_and_crossfades_between_places() {
        let sr = 44_100.0;
        let bed = |seed: u64| {
            let mut r = Rng::new(seed);
            let l: Vec<f32> = (0..44_100).map(|_| r.bipolar() * 0.3).collect();
            (l.clone(), l)
        };
        let mut a = Ambience::new(5);
        for (name, seed) in [("ocean", 1), ("train", 2)] {
            let (l, r) = bed(seed);
            assert!(a.set_bed(name, sr, to_pcm(&l), to_pcm(&r), None, sr));
        }
        // The room's crickets haven't loaded: its room tone is synthesized.
        assert_eq!(a.place(), Place::Room);
        assert!(!a.has_bed(Texture::Room));
        a.set_place(Place::Beach);
        assert!(a.has_bed(Texture::Room));
        a.set_user(Texture::Room, Some(1.0));
        a.gain[2] = 1.0;
        let x: Vec<f32> = (0..(sr * 2.0) as usize)
            .flat_map(|_| a.process(sr))
            .collect();
        let db = rms_db(&x);
        assert!((db - -38.0).abs() < 1.0, "{db:.1} dBFS");
        // To the train while it plays: a 2 s equal-power crossfade, at
        // about the same level throughout, then the train alone.
        a.set_place(Place::Train);
        assert!(a.place_fade < 0.01);
        let x: Vec<f32> = (0..(sr * 3.0) as usize)
            .flat_map(|_| a.process(sr))
            .collect();
        let mid = rms_db(&x[(sr * 1.6) as usize..(sr * 2.4) as usize]);
        assert!((mid - -38.0).abs() < 1.5, "{mid:.1} dBFS mid-fade");
        assert_eq!(a.place_fade, 1.0);
        // While the room tone is silent a new place needs no fade.
        a.gain[2] = 0.0;
        a.set_user(Texture::Room, Some(0.0));
        a.set_place(Place::Rooftop);
        assert_eq!(a.place_fade, 1.0);
    }

    #[test]
    fn each_mood_has_its_place() {
        assert_eq!(Place::for_mood(Mood::Focus, 1), Place::Train);
        assert_eq!(Place::for_mood(Mood::Relax, 1), Place::Beach);
        assert_eq!(Place::for_mood(Mood::Energize, 1), Place::Rooftop);
        assert_eq!(Place::for_mood(Mood::Work, 1), Place::Room);
        assert_ne!(
            Place::for_mood(Mood::Sleep, 1),
            Place::for_mood(Mood::Sleep, 2)
        );
        let sounds = Place::ALL.map(Place::sound);
        assert_eq!(sounds, ["crickets", "train", "ocean", "city"]);
    }

    #[test]
    fn without_beds_the_textures_are_as_they_were() {
        // The bed's random stream is its own: no bed, the same noise.
        let render = |bed: bool| {
            let mut a = Ambience::new(9);
            if bed {
                a.set_bed(
                    "crackle",
                    32_000.0,
                    to_pcm(&[0.2; 64]),
                    to_pcm(&[0.2; 64]),
                    None,
                    44_100.0,
                );
            }
            a.set_user(Texture::Rain, Some(1.0));
            a.gain[0] = 1.0;
            (0..4410)
                .flat_map(|_| a.process(44_100.0))
                .collect::<Vec<f32>>()
        };
        // The crackle plays under the hiss, which is off: the rain is the same.
        assert_eq!(render(false), render(true));
    }

    #[test]
    fn a_shower_fades_in_and_out() {
        let mut a = Ambience::new(1);
        a.new_track([1.0; 3]);
        let rain = |a: &Ambience| a.auto_levels()[Texture::Rain as usize];
        // The per-track roll never plays rain on its own.
        assert_eq!(rain(&a), 0.0);
        a.set_shower(Some((20.0, 60.0, 0.8)));
        for (t, want) in [
            (0.0, 0.0),
            (20.0, 0.0),
            (24.0, 0.4),
            (40.0, 0.8),
            (56.0, 0.4),
            (60.0, 0.0),
            (90.0, 0.0),
        ] {
            a.shower_at(t);
            assert!((rain(&a) - want).abs() < 1e-5, "{t}: {}", rain(&a));
        }
        // A new track starts without one.
        a.new_track([1.0; 3]);
        assert_eq!(a.shower(), None);
    }

    #[test]
    fn ambience_levels() {
        for sr in [44_100.0, 48_000.0] {
            for (t, want) in [
                (Texture::Rain, -42.0),
                (Texture::TapeHiss, -44.0),
                (Texture::Room, -40.0),
            ] {
                let x = render(t, sr, 5.0);
                let db = rms_db(&x);
                eprintln!("{} at {sr}: {db:.1} dBFS", t.name());
                assert!(x.iter().all(|s| s.is_finite() && s.abs() < 0.5));
                assert!((db - want).abs() < 2.5, "{} is {db:.1} dBFS", t.name());
            }
        }
    }

    #[test]
    fn chorus_widens_and_keeps_the_mono_sum() {
        let sr = 44_100.0;
        let mut c = Chorus::new(sr);
        c.mix = 0.6;
        let (mut side, mut mid, mut dry) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..(sr as usize * 4) {
            let x = (TAU * 440.0 * i as f32 / sr).sin() * 0.3;
            let [l, r] = c.process(sr, i as u64, [x, x]);
            if i > sr as usize {
                side += (0.5 * (l - r)).powi(2);
                mid += (0.5 * (l + r)).powi(2);
                dry += x * x;
            }
        }
        // Wide: the side is within about 20 dB of the mid.
        assert!(
            10.0 * (side / mid).log10() > -20.0,
            "{}",
            10.0 * (side / mid).log10()
        );
        // The mono sum keeps at least the dry level.
        assert!(mid >= dry * 0.9, "{mid} {dry}");
    }

    #[test]
    fn glue_turns_the_peaks_down_by_its_target() {
        let sr = 44_100.0;
        // A kick-like burst every 0.6 s over a quieter bed, at two levels:
        // the reduction on the bursts is about the target either way.
        for level in [1.0f32, 0.1] {
            let mut g = Glue::new(sr);
            g.ratio = 6.0;
            g.target_db = 5.0;
            g.wet = 1.0;
            g.set_times(sr, 0.005, 0.2);
            let mut max_red = 0.0f32;
            for i in 0..(sr as usize * 6) {
                let t = (i as f32 / sr) % 0.6;
                let burst = if t < 0.05 { 1.0 } else { 0.15 };
                let x = level * burst * (TAU * 80.0 * i as f32 / sr).sin();
                g.process([x, x]);
                if i > sr as usize * 3 {
                    max_red = max_red.max(g.reduction_db());
                }
            }
            assert!((3.5..6.5).contains(&max_red), "{level}: {max_red}");
        }
    }

    /// Q4: each LFO's phase comes from the position, as a whole number
    /// of 2^-32 turns a sample, so it matches the turns counted one by
    /// one, at any position, even hours in.
    #[test]
    fn phases_come_from_the_position() {
        let sr = 48_000.0;
        for hz in [0.07f32, 0.5, 3.3, 7.3] {
            let inc = crate::sine::inc(hz, sr);
            let mut acc = 0u32;
            for pos in 0..100_000u64 {
                assert_eq!(phase_at(hz, sr, pos), (acc >> 8) as f32 / 16_777_216.0);
                acc = acc.wrapping_add(inc);
            }
            // Ten hours in, the rate still holds.
            let pos = 10 * 3600 * 48_000u64;
            let a = phase_at(hz, sr, pos);
            let b = phase_at(hz, sr, pos + 48_000);
            let want = fract(a + hz);
            let err = (b - want).abs().min(1.0 - (b - want).abs());
            assert!(err < 1e-5, "{hz} Hz: {a} then {b}");
        }
    }

    /// Q4: an effect started cold partway into a track gives the same
    /// samples as one that played from the track's start, once its delay
    /// line has filled (within rounding where a filter remembers the
    /// past). Wear's dropouts still come from a random stream, which the
    /// two share here because neither drops out in the second compared.
    #[test]
    fn modulation_effects_can_start_anywhere() {
        let sr = 44_100.0;
        let x = |i: u64| {
            let t = i as f32 / sr;
            [(TAU * 330.0 * t).sin() * 0.3, (TAU * 220.0 * t).sin() * 0.3]
        };
        let start = 60 * 44_100u64;
        let fill = 4_096u64;
        type Fx = Box<dyn FnMut(u64, [f32; 2]) -> [f32; 2]>;
        type Maker = fn() -> Fx;
        let makers: [(&str, Maker); 5] = [
            ("chorus", || {
                let mut c = Chorus::new(44_100.0);
                c.mix = 0.5;
                Box::new(move |p, x| c.process(44_100.0, p, x))
            }),
            ("autopan", || {
                let mut a = AutoPan::new();
                a.depth = 0.5;
                Box::new(move |p, x| a.process(44_100.0, p, x))
            }),
            ("azimuth", || {
                let mut a = Azimuth::new();
                a.max_us = 60.0;
                Box::new(move |p, x| a.process(44_100.0, p, x))
            }),
            ("wow", || {
                let mut w = WowFlutter::new(44_100.0);
                w.drift_depth_ms = 1.0;
                Box::new(move |p, x| w.process(44_100.0, p, x))
            }),
            ("wear wobble", || {
                let mut w = Wear::new(5);
                w.on = true;
                w.wobble_db = 1.5;
                Box::new(move |p, x| w.process(44_100.0, p, x))
            }),
        ];
        for (name, make) in makers {
            let mut whole = make();
            for i in 0..start {
                whole(i, x(i));
            }
            let mut cold = make();
            for i in start - fill..start {
                cold(i, x(i));
            }
            for i in start..start + 44_100 {
                let (a, b) = (whole(i, x(i)), cold(i, x(i)));
                // The chorus's and the wear's one-pole filters remember
                // the past, so those agree within rounding; the others
                // are delays and gains, and agree exactly.
                if matches!(name, "chorus" | "wear wobble") {
                    let d = (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
                    assert!(d < 1e-6, "{name} at sample {i}: {a:?} {b:?}");
                } else {
                    assert_eq!(a, b, "{name} at sample {i}");
                }
            }
        }
    }

    /// The strongest component of `x` (dB under its peak) that is not a
    /// harmonic of `f0`: the aliases, folded back below Nyquist.
    fn strongest_alias_db(x: &[f32], f0: f32, sr: f32) -> f32 {
        let n = 16_384;
        let fft = crate::fft::Fft::new(n);
        let start = 4_096;
        let mut re: Vec<f32> = (0..n)
            .map(|i| x[start + i] * (0.5 - 0.5 * (TAU * i as f32 / n as f32).cos()))
            .collect();
        let mut im = vec![0.0; n];
        fft.run(&mut re, &mut im, false);
        let mag: Vec<f32> = (0..n / 2)
            .map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt())
            .collect();
        let peak = mag.iter().cloned().fold(0.0, f32::max);
        let bin = sr / n as f32;
        let mut worst = 0.0f32;
        for (k, &m) in mag.iter().enumerate() {
            let f = k as f32 * bin;
            // Away from DC and from every harmonic (the window's skirt).
            let h = (f / f0).round() * f0;
            if f < 100.0 || (f - h).abs() < 6.0 * bin {
                continue;
            }
            worst = worst.max(m);
        }
        20.0 * (worst / peak).log10()
    }

    /// Q1: a 5 kHz sine at full scale through each curve the engine
    /// oversamples, at the drive it uses (the most, where it varies): at
    /// twice the rate, the strongest alias is at least 30 dB lower.
    #[test]
    fn oversampling_cuts_the_aliases() {
        let sr = 48_000.0;
        // 5 kHz, on a bin of the 16 384-point FFT, so the harmonics are
        // too and the window leaks nothing beside them.
        let bin = sr / 16_384.0;
        let f0 = (5_000.0f32 / bin).round() * bin;
        let x: Vec<f32> = (0..24_000)
            .map(|i| {
                (std::f64::consts::TAU * f64::from(f0) * i as f64 / f64::from(sr)).sin() as f32
            })
            .collect();
        type Curve = fn(f32) -> f32;
        let curves: [(&str, Curve); 7] = [
            ("tape", |y| (2.2 * (y + 0.1)).tanh() / 2.2),
            ("bass drive", |y| drive(y, 1.4)),
            ("drums' one-sided clip", |y| one_sided(y, 1.4)),
            ("drums' drive", |y| drive(y, 1.5)),
            ("glue clip", |y| drive(y, 1.2)),
            ("reed pickup", |u| (2.0 * u).tanh()),
            ("bell pickup", |u| {
                let u = 1.5 * u;
                u / (1.0 + u * u)
            }),
        ];
        for (name, f) in curves {
            let plain: Vec<f32> = x.iter().map(|&v| f(v)).collect();
            let mut os = Oversample::default();
            let over: Vec<f32> = x.iter().map(|&v| os.run(v, f)).collect();
            let (a, b) = (
                strongest_alias_db(&plain, f0, sr),
                strongest_alias_db(&over, f0, sr),
            );
            if std::env::var("ALIASES").is_ok() {
                println!("{name}: {a:.1} dB at 1x, {b:.1} dB at 2x");
            }
            assert!(
                b <= a - 30.0,
                "{name}: aliases {a:.1} dB at 1x, {b:.1} dB at 2x"
            );
        }
    }

    /// Q1: up and down again, with nothing between, is the input back,
    /// at unity gain and a few samples late.
    #[test]
    fn up_and_down_is_the_input() {
        let sr = 48_000.0;
        let mut os = Oversample::default();
        let x: Vec<f32> = (0..4_800)
            .map(|i| (TAU * 1_000.0 * i as f32 / sr).sin())
            .collect();
        let y: Vec<f32> = x.iter().map(|&v| os.run(v, |u| u)).collect();
        let rms = |v: &[f32]| (v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).sqrt();
        let g = rms(&y[1000..]) / rms(&x[1000..]);
        assert!((g - 1.0).abs() < 1e-3, "gain {g}");
        // About 3.6 samples late at 1 kHz: closest to x three or four back.
        let err = |lag: usize| -> f32 {
            (1000..4_800)
                .map(|i| (y[i] - x[i - lag]).abs())
                .fold(0.0, f32::max)
        };
        assert!(err(3).min(err(4)) < 0.3, "{} {}", err(3), err(4));
    }

    /// Q2: standing still, the state-variable filter is the cookbook
    /// biquad: the same level, within 0.1 dB, at frequencies across the
    /// band, for cutoffs and Qs the engine uses.
    #[test]
    fn the_svf_standing_still_is_the_biquad() {
        let sr = 48_000.0;
        let level = |f: &mut dyn FnMut(f32) -> f32, hz: f32| -> f32 {
            let n = 9_600;
            let mut e = 0.0f64;
            for i in 0..n {
                let x = (TAU * hz * i as f32 / sr).sin();
                let y = f(x);
                if i >= n / 2 {
                    e += f64::from(y * y);
                }
            }
            (10.0 * (e / (n / 2) as f64 * 2.0).log10()) as f32
        };
        for (cutoff, q) in [
            (300.0, 0.707),
            (900.0, 0.8),
            (2_500.0, 0.8),
            (8_000.0, 0.707),
            (14_000.0, 0.8),
        ] {
            for probe in [60.0, 250.0, 1_000.0, 3_000.0, 7_000.0, 12_000.0] {
                let mut svf = MovingLowpass::new(sr, cutoff);
                svf.set(sr, cutoff, q);
                let mut biquad = Lowpass::new(sr, cutoff);
                biquad.set(sr, cutoff, q);
                let a = level(&mut |x| svf.process([x, x])[0], probe);
                let b = level(&mut |x| biquad.process([x, x])[0], probe);
                // Deep in the stopband both are far down; compare there
                // to a floor of -80 dB.
                let (a, b) = (a.max(-80.0), b.max(-80.0));
                assert!(
                    (a - b).abs() < 0.1,
                    "{cutoff} Hz, Q {q}, at {probe} Hz: svf {a:.3} dB, biquad {b:.3} dB"
                );
            }
        }
    }

    /// Q2: a sweep of the cutoff from 200 Hz to 8 kHz and back in 50 ms,
    /// on white noise, a new cutoff every sample: the output stays finite
    /// and its level (2 ms windows) never more than 1 dB above the static
    /// filter's at the top of the sweep, where it passes the most. Also a
    /// resonant one (Q 8) swept in 2 ms, where the old biquad (`Lowpass`)
    /// overshoots by about 11 dB.
    #[test]
    fn the_svf_sweeps_without_a_spike() {
        let sr = 48_000.0;
        let mut rng = Rng::new(3);
        let noise: Vec<f32> = (0..48_000).map(|_| rng.bipolar() * 0.5).collect();
        let win = 96;
        let rms_db = |v: &[f32]| {
            10.0 * (v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32)
                .max(1e-20)
                .log10()
        };
        let loudest = |v: &[f32]| {
            v[4_800..]
                .chunks_exact(win)
                .map(rms_db)
                .fold(f32::MIN, f32::max)
        };
        for (q, ms) in [(0.8f32, 50.0f32), (8.0, 2.0)] {
            // The static level at 8 kHz, over the same noise.
            let mut f = MovingLowpass::new(sr, 8_000.0);
            f.set(sr, 8_000.0, q);
            let y: Vec<f32> = noise.iter().map(|&x| f.process([x, x])[0]).collect();
            let top = loudest(&y);
            // Sweeps, back to back, a new cutoff each sample (log in
            // frequency).
            let mut f = MovingLowpass::new(sr, 200.0);
            let sweep = (ms * 0.001 * sr) as usize;
            let mut out = Vec::with_capacity(noise.len());
            for (i, &x) in noise.iter().enumerate() {
                let t = (i % sweep) as f32 / sweep as f32;
                let tri = 1.0 - (2.0 * t - 1.0).abs();
                f.set(sr, 200.0 * (8_000.0f32 / 200.0).powf(tri), q);
                out.push(f.process([x, x])[0]);
            }
            assert!(out.iter().all(|v| v.is_finite()));
            let worst = loudest(&out);
            assert!(
                worst <= top + 1.0,
                "Q {q}, {ms} ms: sweeping peaks at {worst:.2} dB, static top {top:.2} dB"
            );
        }
    }

    /// Q2: the multimode's slopes, an octave and two above (or below) a
    /// 1 kHz cutoff: 12 or 24 dB an octave far from it, band-pass falling
    /// both ways, and the drive leaving small signals alone.
    #[test]
    fn the_multimode_has_its_slopes() {
        let sr = 48_000.0;
        let level = |m: &mut Multimode, hz: f32| -> f32 {
            let n = 19_200;
            let mut e = 0.0f64;
            for i in 0..n {
                let y = m.process(0.1 * (TAU * hz * i as f32 / sr).sin());
                if i >= n / 2 {
                    e += f64::from(y * y);
                }
            }
            (10.0 * (e / (n / 2) as f64 / 0.005).log10()) as f32
        };
        for (pass, far, poles, slope) in [
            (Pass::Low, 4_000.0, 2, 12.0),
            (Pass::Low, 4_000.0, 4, 24.0),
            (Pass::High, 250.0, 2, 12.0),
            (Pass::High, 250.0, 4, 24.0),
        ] {
            let mut m = Multimode::new(sr, 1_000.0, 0.707, pass, poles);
            let at = level(&mut m, far);
            // Two octaves away: about twice the slope down (within 2 dB).
            assert!(
                (at + 2.0 * slope).abs() < 2.0,
                "{pass:?} {poles}-pole: {at:.1} dB two octaves out"
            );
            let mut m = Multimode::new(sr, 1_000.0, 0.707, pass, poles);
            let near = level(&mut m, 1_000.0);
            assert!(
                (near + 3.0).abs() < 0.5,
                "{pass:?} {poles}-pole: {near:.1} dB at the cutoff"
            );
        }
        let mut bp = Multimode::new(sr, 1_000.0, 2.0, Pass::Band, 2);
        let (lo, mid, hi) = (
            level(&mut bp, 250.0),
            level(&mut bp, 1_000.0),
            level(&mut bp, 4_000.0),
        );
        assert!(
            mid > lo + 10.0 && mid > hi + 10.0,
            "{lo:.1} {mid:.1} {hi:.1}"
        );
        let mut d = Multimode::new(sr, 1_000.0, 0.707, Pass::Low, 2);
        d.drive = 1.5;
        let mut plain = Multimode::new(sr, 1_000.0, 0.707, Pass::Low, 2);
        assert!((level(&mut d, 200.0) - level(&mut plain, 200.0)).abs() < 0.05);
    }

    /// Q3: a 6 kHz sine through the wow at its deepest (the oldest tape:
    /// 2 ms of wow, 1.2 of drift, 0.1 of flutter). A straight-line read
    /// dulls it by an amount that moves with the fraction, so its level
    /// wobbles; the cubic read's wobbles much less. Both are printed with
    /// `--nocapture` (docs/SOUND.md records them).
    #[test]
    fn the_cubic_read_keeps_the_level() {
        let sr = 48_000.0;
        let swing = |linear: bool| -> (f32, f32) {
            let mut w = WowFlutter::new(sr);
            w.linear = linear;
            w.wow_depth_ms = 2.0;
            w.drift_depth_ms = 1.2;
            w.flutter_depth_ms = 0.1;
            w.wow_hz = 0.5;
            w.flutter_hz = 7.3;
            let n = 10 * 48_000;
            let y: Vec<f32> = (0..n as u64)
                .map(|i| {
                    let x = (std::f64::consts::TAU * 6_000.0 * i as f64 / 48_000.0).sin() as f32;
                    w.process(sr, i, [x, x])[0]
                })
                .collect();
            // 4 ms windows (24 cycles), after the line has filled.
            let levels: Vec<f32> = y[4_800..]
                .chunks_exact(192)
                .map(|c| 10.0 * (c.iter().map(|v| v * v).sum::<f32>() / 192.0 * 2.0).log10())
                .collect();
            let lo = levels.iter().cloned().fold(f32::MAX, f32::min);
            let hi = levels.iter().cloned().fold(f32::MIN, f32::max);
            (lo, hi)
        };
        let (l0, l1) = swing(true);
        let (c0, c1) = swing(false);
        println!(
            "6 kHz through the deepest wow: linear {l0:.2} to {l1:.2} dB (swing {:.2}), cubic {c0:.2} to {c1:.2} dB (swing {:.2})",
            l1 - l0,
            c1 - c0
        );
        assert!(
            c1 - c0 < 0.5 * (l1 - l0),
            "cubic swings {:.2} dB, linear {:.2}",
            c1 - c0,
            l1 - l0
        );
        // And the cubic read keeps the level: within 0.1 dB of the input.
        assert!(c0 > -0.1 && c1 < 0.1, "{c0} {c1}");
    }

    #[test]
    fn auto_pan_moves_between_the_sides() {
        let sr = 8_000.0;
        let mut p = AutoPan::new();
        p.depth = 0.5;
        p.rate_hz = 2.0;
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for i in 0..8_000 {
            let [l, r] = p.process(sr, i, [1.0, 1.0]);
            lo = lo.min(l - r);
            hi = hi.max(l - r);
        }
        assert!(lo < -0.45 && hi > 0.45, "{lo} {hi}");
    }

    /// Textures fade in and out over seconds, never as a step.
    #[test]
    fn textures_fade() {
        let sr = 44_100.0;
        let mut a = Ambience::new(1);
        a.set_user(Texture::Rain, Some(1.0));
        let win = (sr * 0.5) as usize;
        let mut levels = vec![];
        for _ in 0..20 {
            let x: Vec<f32> = (0..win).flat_map(|_| a.process(sr)).collect();
            levels.push(rms_db(&x));
        }
        // Half-second windows rise steadily, at most ~2 dB at a time once audible.
        for w in levels.windows(2).skip(2) {
            assert!(w[1] - w[0] < 3.0, "{levels:?}");
        }
        a.set_user(Texture::Rain, Some(0.0));
        for _ in 0..(sr as usize * 40) {
            a.process(sr);
        }
        let x: Vec<f32> = (0..win).flat_map(|_| a.process(sr)).collect();
        assert!(rms_db(&x) < -80.0);
    }

    #[test]
    fn crunch_holds_and_quantizes() {
        let mut c = Crunch::new();
        c.amount = 1.0;
        c.rate = 11_025.0;
        c.bits = 4.0;
        let sr = 44_100.0;
        let out: Vec<f32> = (0..16)
            .map(|i| c.process(sr, [(i as f32 * 0.1).sin(); 2])[0])
            .collect();
        // Held for 4 samples at a time, on a grid of 1/8.
        for w in out.chunks(4) {
            assert!(w.iter().all(|&v| v == w[0]), "{w:?}");
            assert_eq!((w[0] * 8.0).fract(), 0.0);
        }
        // Off: untouched.
        let mut off = Crunch::new();
        assert_eq!(off.process(sr, [0.123, -0.4]), [0.123, -0.4]);
    }

    fn sine(hz: f32, sr: f32, n: usize, amp: f32) -> impl Iterator<Item = f32> {
        (0..n).map(move |i| amp * (TAU * hz * i as f32 / sr).sin())
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn biquads_pass_and_cut() {
        let sr = 44_100.0;
        let gain = |mut f: Biquad, hz: f32| {
            let y: Vec<f32> = sine(hz, sr, 44_100, 1.0).map(|x| f.process(x)).collect();
            20.0 * (rms(&y[22_050..]) / std::f32::consts::FRAC_1_SQRT_2).log10()
        };
        let hp = Biquad::highpass(sr, 150.0, 0.707);
        assert!(gain(hp, 1000.0).abs() < 0.3);
        assert!((gain(hp, 150.0) + 3.0).abs() < 0.3);
        assert!(gain(hp, 50.0) < -18.0);
        let lp = Biquad::lowpass(sr, 5000.0, 0.707);
        assert!(gain(lp, 200.0).abs() < 0.3);
        assert!(gain(lp, 15_000.0) < -15.0);
    }

    #[test]
    fn limiter_holds_the_ceiling_and_leaves_quiet_audio_alone() {
        let sr = 44_100.0;
        let mut lim = Limiter::new(sr, -1.5);
        let ceiling = 10f32.powf(-1.5 / 20.0);
        // A quiet sine passes untouched, only delayed.
        let quiet: Vec<f32> = sine(440.0, sr, 4410, 0.5).collect();
        let out: Vec<f32> = quiet.iter().map(|&x| lim.process([x, x])[0]).collect();
        let lag = lim.delay.len() - 1;
        for (a, b) in quiet.iter().zip(&out[lag..]) {
            assert_eq!(a, b);
        }
        // A sudden burst at +6 dBFS never gets through.
        let mut peak = 0.0f32;
        for x in sine(440.0, sr, 44_100, 2.0) {
            let [l, r] = lim.process([x, -x]);
            peak = peak.max(l.abs()).max(r.abs());
        }
        assert!(peak <= ceiling * 1.0001, "{peak}");
    }

    #[test]
    fn ducker_dips_when_the_kick_lands_and_recovers() {
        let sr = 44_100.0;
        let mut d = Ducker::new();
        d.depth_db = 6.0;
        d.release = 0.2;
        d.trigger_in(1000);
        let gains: Vec<f32> = (0..(sr as usize)).map(|_| d.next(sr)).collect();
        // Untouched until the kick, then down by ~6 dB within the attack.
        assert!(gains[..1000].iter().all(|&g| g == 1.0));
        let attack_end = 1000 + (0.005 * sr) as usize;
        let low = 20.0 * gains[attack_end].log10();
        assert!((low + 6.0).abs() < 0.3, "{low}");
        // 86% recovered (in dB) after the release time.
        let after = 20.0 * gains[attack_end + (0.2 * sr) as usize].log10();
        assert!((after + 6.0 * 0.135).abs() < 0.3, "{after}");
        assert!(gains[gains.len() - 1] > 0.999);
    }

    #[test]
    fn texture_names_parse() {
        assert_eq!(Texture::from_name("Rain"), Some(Texture::Rain));
        assert_eq!(Texture::from_name("hiss"), Some(Texture::TapeHiss));
        assert_eq!(Texture::from_name("tape hiss"), Some(Texture::TapeHiss));
        assert_eq!(Texture::from_name("room"), Some(Texture::Room));
        assert_eq!(Texture::from_name("thunder"), None);
        for t in Texture::ALL {
            assert_eq!(Texture::from_name(t.name()), Some(t));
        }
    }

    /// The tape chain is about unity for a quiet sine, adds even
    /// harmonics' DC-free bend for a loud one, and leaves no offset.
    #[test]
    fn tape_is_flat_when_quiet_and_has_no_dc() {
        let sr = 48_000.0;
        for (amp, lo, hi) in [(0.05f32, 0.85f32, 1.15f32), (0.8, 0.5, 1.1)] {
            let mut t = Tape::new(sr);
            t.drive = 2.0;
            let (mut sum, mut sq_in, mut sq_out) = (0.0f64, 0.0f64, 0.0f64);
            let n = sr as usize * 2;
            for i in 0..n {
                let x = amp * (TAU * 440.0 * i as f32 / sr).sin();
                let y = t.process([x, x])[0];
                if i > n / 2 {
                    sum += y as f64;
                    sq_in += (x * x) as f64;
                    sq_out += (y * y) as f64;
                }
            }
            let gain = (sq_out / sq_in).sqrt() as f32;
            assert!((lo..hi).contains(&gain), "{amp}: gain {gain}");
            assert!((sum / (n / 2) as f64).abs() < 1e-3, "{amp}: dc {}", sum);
        }
    }

    /// A tape stop falls silent within its time and comes back on reset.
    #[test]
    fn a_tape_stop_halts_and_resets() {
        let sr = 8_000.0;
        let mut t = TapeStop::new(sr);
        let tone = |i: usize| (TAU * 200.0 * i as f32 / sr).sin();
        for i in 0..800 {
            t.process(sr, [tone(i), tone(i)]);
        }
        t.stop(sr, 0.8);
        let mut tail = 0.0f32;
        for i in 0..(sr as usize) {
            let y = t.process(sr, [tone(i), tone(i)])[0];
            if i > (0.9 * sr) as usize {
                tail = tail.max(y.abs());
            }
        }
        assert!(tail < 0.05, "{tail}");
        t.reset();
        let mut peak = 0.0f32;
        for i in 0..800 {
            peak = peak.max(t.process(sr, [tone(i), tone(i)])[0].abs());
        }
        assert!(peak > 0.9, "{peak}");
    }

    /// Energy (dB) of `x` in 50 ms windows.
    fn window_db(x: &[f32], sr: f32) -> Vec<f32> {
        x.chunks((0.05 * sr) as usize)
            .map(|c| 10.0 * (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32 + 1e-20).log10())
            .collect()
    }

    /// Time (s) for the energy to fall from 20 dB to 50 dB under its peak,
    /// times two: an RT60 estimate (T30, past the plate's build-up).
    fn rt60(x: &[f32], sr: f32) -> f32 {
        let w = window_db(x, sr);
        let peak = w.iter().copied().fold(f32::MIN, f32::max);
        let at = |db: f32| w.iter().position(|&v| v < peak - db).unwrap_or(w.len()) as f32 * 0.05;
        2.0 * (at(50.0) - at(20.0))
    }

    /// The plate decays in about its set time, from its pre-delay on.
    #[test]
    fn plate_decays_in_its_time() {
        let sr = 44_100.0;
        for rt in [0.6f32, 1.2] {
            let mut p = Plate::new(sr);
            p.set_decay(rt);
            p.set_predelay(sr, 30.0);
            let mut out = Vec::new();
            let mut first = None;
            for i in 0..(4.0 * sr) as usize {
                // A burst of noise-like input through the send's band.
                let x = if i < 200 {
                    ((i * 7919) % 13) as f32 / 6.0 - 1.0
                } else {
                    0.0
                };
                let y = p.process([x, x]);
                if first.is_none() && y[0].abs() > 1e-6 {
                    first = Some(i);
                }
                out.push(y[0]);
            }
            let first = first.unwrap() as f32 / sr;
            assert!(first > 0.03, "{first}");
            let t = rt60(&out, sr);
            assert!((t / rt - 1.0).abs() < 0.4, "set {rt}, measured {t}");
        }
    }

    /// The FDN decays in about its set time, its highs about twice as
    /// fast.
    #[test]
    fn fdn_decays_and_darkens() {
        let sr = 44_100.0;
        let mut f = Fdn::new(sr, [29.7, 37.1, 41.1, 43.7, 53.0, 59.3, 67.7, 73.1], 2500.0);
        f.set_decay(sr, 4.0);
        let mut low = Vec::new();
        let mut high = Vec::new();
        let (mut lp, mut prev) = (0.0f32, 0.0f32);
        for i in 0..(8.0 * sr) as usize {
            let x = if i == 0 { 1.0 } else { 0.0 };
            let y = f.process([x, x])[0];
            lp += 0.02 * (y - lp);
            low.push(lp);
            high.push(y - prev);
            prev = y;
        }
        let t = rt60(&low, sr);
        assert!((t / 4.0 - 1.0).abs() < 0.3, "{t}");
        let th = rt60(&high, sr);
        assert!(th < 0.75 * t, "highs {th}, lows {t}");
    }

    /// Q6: held, the echo keeps what is on its tape at its level (within
    /// 1.5 dB over 4 s, the wobble going: the cubic reads take a little of
    /// the highs each pass); let go, it fades again.
    #[test]
    fn the_echo_holds_and_lets_go() {
        let sr = 16_000.0;
        let mut e = TapeEcho::new(sr);
        e.set_time(sr, 0.3);
        e.time = e.target;
        e.feedback = 0.4;
        e.wobble_hz = 0.7;
        e.wobble_ms = 1.2;
        let mut rng = Rng::new(9);
        let sec = sr as usize;
        let mut rms = Vec::new();
        let mut acc = 0.0f32;
        for i in 0..8 * sec {
            // A second of band-limited noise, then silence.
            let x = if i < sec { 0.3 * rng.bipolar() } else { 0.0 };
            e.hold = (sec..5 * sec).contains(&i);
            let y = e.process(sr, i as u64, x);
            acc += y * y;
            if i % (sec / 2) == sec / 2 - 1 {
                rms.push(10.0 * (acc / (sec / 2) as f32).max(1e-20).log10());
                acc = 0.0;
            }
        }
        // Half seconds 2..10 are held (1 s to 5 s).
        let held = &rms[2..10];
        let (lo, hi) = held
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
        assert!(
            hi - lo < 1.5,
            "held level moves {lo:.2} to {hi:.2} dB: {rms:?}"
        );
        assert!(rms[15] < held[7] - 20.0, "let go, it should fade: {rms:?}");
    }

    /// Q6: a new time glides, so the repeats bend instead of clicking: a
    /// sine's repeats, the time moving from 0.4 s to 0.3 s, never step
    /// from one sample to the next by more than the sine does at the bent
    /// pitch (shortening the tape by 0.1 s over a time constant of
    /// `GLIDE_S` raises it at most by 1 + 0.1 / `GLIDE_S`).
    #[test]
    fn the_echo_bends_to_a_new_time() {
        let sr = 16_000.0;
        let mut e = TapeEcho::new(sr);
        e.set_time(sr, 0.4);
        e.time = e.target;
        e.feedback = 0.0;
        let hz = 440.0;
        let mut last = 0.0f32;
        let mut worst = 0.0f32;
        for i in 0..3 * sr as usize {
            if i == sr as usize {
                e.set_time(sr, 0.3);
            }
            let x = (TAU * hz * i as f32 / sr).sin();
            let y = e.process(sr, i as u64, x);
            if i > sr as usize / 2 {
                worst = worst.max((y - last).abs());
            }
            last = y;
        }
        let step = TAU * hz / sr * (1.0 + 0.1 / TapeEcho::GLIDE_S);
        assert!(
            worst < 1.05 * step,
            "steepest step {worst:.4}, the sine's {step:.4}"
        );
    }

    /// Q6: on hits through an 8:1 compressor, `Restore` at 0.5 gives
    /// back half the hits' level over their tails, in dB (within 1.5).
    #[test]
    fn restore_gives_back_part_of_the_groove() {
        let sr = 48_000.0;
        let mut c = Glue::new(sr);
        c.ratio = 8.0;
        c.target_db = 10.0;
        c.wet = 1.0;
        c.set_times(sr, 0.001, 0.06);
        let mut r = Restore::new(sr, 0.5, 0.001, 0.02);
        let beat = (0.5 * sr) as usize;
        let mut rng = Rng::new(4);
        let (mut dry, mut wet, mut back) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..20 * beat {
            let t = (i % beat) as f32 / sr;
            // A hit: a fast decay over a long, low tail.
            let env = 0.8 * (-t / 0.02).exp() + 0.08 * (-t / 0.4).exp();
            let x = env * rng.bipolar();
            let y = c.process([x, x]);
            let z = r.process([x, x], y);
            dry.push(x);
            wet.push(y[0]);
            back.push(z[0]);
        }
        // The hits (first 10 ms) against the tails (150 to 250 ms), dB,
        // over the last ten beats.
        let span = |v: &[f32]| -> f32 {
            let rms = |a: usize, b: usize| {
                let mut e = 0.0;
                for k in 10..20 {
                    let o = k * beat;
                    e += v[o + a..o + b].iter().map(|s| s * s).sum::<f32>() / (b - a) as f32;
                }
                10.0 * (e / 10.0).log10()
            };
            let ms = |m: f32| (m * 0.001 * sr) as usize;
            rms(0, ms(10.0)) - rms(ms(150.0), ms(250.0))
        };
        let (d, w, b) = (span(&dry), span(&wet), span(&back));
        assert!(
            w < d - 4.0,
            "the crush should flatten: dry {d:.1}, crushed {w:.1}"
        );
        let want = w + 0.5 * (d - w);
        assert!(
            (b - want).abs() < 1.5,
            "dry {d:.1}, crushed {w:.1}, restored {b:.1} (want {want:.1})"
        );
    }

    /// Q6: the glue's gain computer is Giannoulis, Massberg and Reiss's
    /// (2012, eq. 4) with the knee: no reduction below it, (1 − 1/R) of
    /// the overshoot above it, and between them the quadratic that meets
    /// both with the same slope.
    #[test]
    fn the_glue_curve_is_the_papers() {
        for ratio in [2.0f32, 4.0, 8.0] {
            let mut g = Glue::new(48_000.0);
            g.ratio = ratio;
            let w = Glue::KNEE_DB;
            for i in -400..=400 {
                let over = i as f32 * 0.05;
                // The paper's output level minus its input level, negated.
                let paper = if 2.0 * over < -w {
                    0.0
                } else if 2.0 * over.abs() <= w {
                    -(1.0 / ratio - 1.0) * (over + w / 2.0).powi(2) / (2.0 * w)
                } else {
                    -(1.0 / ratio - 1.0) * over
                };
                let ours = g.curve(over);
                assert!(
                    (ours - paper).abs() < 1e-4,
                    "R {ratio}, {over} dB over: {ours} vs {paper}"
                );
            }
        }
    }

    /// Q6: the glue smooths its reduction in dB, branching (the paper's
    /// smooth branching peak detector, eq. 17, after the gain computer):
    /// a step up in reduction gets 63% of the way to where it settles in
    /// the attack time, and a step down 63% of the way back in the release
    /// time, give or take 15% (the level detector in front holds each peak
    /// for its 10 ms fall).
    #[test]
    fn the_glue_smooths_in_decibels() {
        let sr = 48_000.0;
        let (attack, release) = (0.01f32, 0.2f32);
        let mut g = Glue::new(sr);
        g.ratio = 8.0;
        g.target_db = 6.0;
        g.wet = 1.0;
        g.set_times(sr, attack, release);
        let n = (1.5 * sr) as usize;
        let trace: Vec<f32> = (0..2 * n)
            .map(|i| {
                // A 1 kHz tone, then 20 dB down.
                let a = if i < n { 0.5 } else { 0.05 };
                g.process([a * (TAU * 1_000.0 * i as f32 / sr).sin(); 2]);
                g.reduction_db()
            })
            .collect();
        let settled = trace[n - 4_800..n].iter().sum::<f32>() / 4_800.0;
        assert!(settled > 4.0, "settled at {settled} dB");
        let up = trace.iter().position(|&r| r >= 0.632 * settled).unwrap() as f32 / sr;
        let down = trace[n..]
            .iter()
            .position(|&r| r <= 0.368 * settled)
            .unwrap() as f32
            / sr;
        println!("settled {settled:.2} dB; 63% up in {up:.4} s, 63% back in {down:.4} s");
        assert!(
            (up / attack - 1.0).abs() < 0.15,
            "up in {up} s, attack {attack}"
        );
        assert!(
            (down / release - 1.0).abs() < 0.15,
            "back in {down} s, release {release}"
        );
    }

    /// The echo repeats after its time, each repeat softer.
    #[test]
    fn echo_repeats_on_time() {
        let sr = 8_000.0;
        let mut e = TapeEcho::new(sr);
        e.set_time(sr, 0.4);
        e.time = e.target;
        e.feedback = 0.5;
        let mut out = Vec::new();
        for i in 0..(2.0 * sr) as usize {
            // A short 1 kHz burst, inside the feedback band.
            let x = if i < 40 {
                (TAU * 1000.0 * i as f32 / sr).sin()
            } else {
                0.0
            };
            out.push(e.process(sr, i as u64, x).abs());
        }
        let peak = |a: f32, b: f32| {
            out[(a * sr) as usize..(b * sr) as usize]
                .iter()
                .copied()
                .fold(0.0f32, f32::max)
        };
        assert!(peak(0.0, 0.35) < 1e-3);
        let (one, two) = (peak(0.38, 0.5), peak(0.78, 0.9));
        assert!(one > 0.3 && two < one && two > 0.02, "{one} {two}");
    }

    /// The frozen pad builds a seamless loop at its level, with the
    /// chord's partials and nothing between them.
    #[test]
    fn freeze_builds_a_loop_of_the_chord() {
        let sr = 22_050.0;
        let mut f = Freeze::new(sr, 3);
        f.start(sr, &[220.0], 2000.0);
        let mut steps = 0;
        while !f.is_ready() {
            f.work(1);
            steps += 1;
            assert!(steps < 1000);
        }
        f.target = 1.0;
        f.gain = 1.0;
        let x: Vec<f32> = (0..f.buf.len() * 2).map(|_| f.process(sr)[0]).collect();
        let rms = (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        assert!((rms / Freeze::RMS - 1.0).abs() < 0.05, "{rms}");
        // At the seam no larger step than inside the loop.
        let len = f.buf.len();
        let seam = (f.buf[0] - f.buf[len - 1]).abs();
        let biggest = f
            .buf
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(seam <= biggest);
        // Energy at the partial, little between partials.
        let mag = |hz: f32| {
            let w = TAU * hz / sr;
            let (mut a, mut b) = (0.0f32, 0.0f32);
            for (i, v) in x.iter().enumerate().take(16_384) {
                a += v * (w * i as f32).cos();
                b += v * (w * i as f32).sin();
            }
            (a * a + b * b).sqrt()
        };
        assert!(mag(440.0) > 4.0 * mag(330.0));
    }
}
