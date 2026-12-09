//! The lo-fi effects chain. All buffers are allocated in constructors,
//! never inside `process` calls (those run on the audio thread).

use crate::rng::Rng;
use std::f32::consts::{PI, TAU};

/// RBJ biquad low-pass, processed in stereo.
/// Ref: Audio EQ Cookbook, https://www.w3.org/TR/audio-eq-cookbook/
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
            self.z[ch][0] = self.b1 * x[ch] - self.a1 * y + self.z[ch][1];
            self.z[ch][1] = self.b2 * x[ch] - self.a2 * y;
            out[ch] = y;
        }
        out
    }
}

/// Soft tape-style saturation.
pub fn saturate(x: f32, drive: f32) -> f32 {
    (x * drive).tanh() / drive.tanh()
}

/// Wow (slow) + flutter (fast) pitch wobble via a modulated delay line.
pub struct WowFlutter {
    buf: Vec<[f32; 2]>,
    w: usize,
    wow_phase: f32,
    flutter_phase: f32,
    pub wow_hz: f32,
    pub wow_depth_ms: f32,
    pub flutter_depth_ms: f32,
}

impl WowFlutter {
    pub fn new(sr: f32) -> Self {
        Self {
            buf: vec![[0.0; 2]; (sr * 0.05) as usize],
            w: 0,
            wow_phase: 0.0,
            flutter_phase: 0.0,
            wow_hz: 0.5,
            wow_depth_ms: 1.6,
            flutter_depth_ms: 0.08,
        }
    }

    pub fn process(&mut self, sr: f32, x: [f32; 2]) -> [f32; 2] {
        let n = self.buf.len();
        self.buf[self.w] = x;
        self.wow_phase = (self.wow_phase + self.wow_hz / sr).fract();
        self.flutter_phase = (self.flutter_phase + 7.3 / sr).fract();
        let delay_ms = 8.0
            + self.wow_depth_ms * (self.wow_phase * TAU).sin()
            + self.flutter_depth_ms * (self.flutter_phase * TAU).sin();
        let d = delay_ms * 0.001 * sr;
        let pos = self.w as f32 - d + n as f32;
        let i = pos.floor() as usize;
        let frac = pos - pos.floor();
        let a = self.buf[i % n];
        let b = self.buf[(i + 1) % n];
        self.w = (self.w + 1) % n;
        [a[0] + (b[0] - a[0]) * frac, a[1] + (b[1] - a[1]) * frac]
    }
}

struct Comb {
    buf: Vec<f32>,
    i: usize,
    store: f32,
}

impl Comb {
    fn process(&mut self, x: f32, feedback: f32, damp: f32) -> f32 {
        let y = self.buf[self.i];
        self.store = y * (1.0 - damp) + self.store * damp;
        self.buf[self.i] = x + self.store * feedback;
        self.i = (self.i + 1) % self.buf.len();
        y
    }
}

struct Allpass {
    buf: Vec<f32>,
    i: usize,
}

impl Allpass {
    fn process(&mut self, x: f32) -> f32 {
        let b = self.buf[self.i];
        let y = -x + b;
        self.buf[self.i] = x + b * 0.5;
        self.i = (self.i + 1) % self.buf.len();
        y
    }
}

/// A small Freeverb-style stereo reverb (Jezar's public-domain design).
/// Ref: https://ccrma.stanford.edu/~jos/pasp/Freeverb.html
pub struct Reverb {
    combs: [Vec<Comb>; 2],
    allpasses: [Vec<Allpass>; 2],
    pub feedback: f32,
    pub damp: f32,
}

impl Reverb {
    pub fn new(sr: f32) -> Self {
        let scale = sr / 44100.0;
        let comb_lens = [1116, 1188, 1277, 1356];
        let ap_lens = [556, 441];
        let mk = |spread: usize| {
            let combs = comb_lens
                .iter()
                .map(|&l| Comb {
                    buf: vec![0.0; ((l + spread) as f32 * scale) as usize],
                    i: 0,
                    store: 0.0,
                })
                .collect();
            let aps = ap_lens
                .iter()
                .map(|&l| Allpass {
                    buf: vec![0.0; ((l + spread) as f32 * scale) as usize],
                    i: 0,
                })
                .collect();
            (combs, aps)
        };
        let (cl, al) = mk(0);
        let (cr, ar) = mk(23);
        Self {
            combs: [cl, cr],
            allpasses: [al, ar],
            feedback: 0.82,
            damp: 0.35,
        }
    }

    #[allow(clippy::needless_range_loop)]
    pub fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        let input = (x[0] + x[1]) * 0.5 * 0.2;
        let mut out = [0.0; 2];
        for ch in 0..2 {
            let mut s = 0.0;
            for c in &mut self.combs[ch] {
                s += c.process(input, self.feedback, self.damp);
            }
            for a in &mut self.allpasses[ch] {
                s = a.process(s);
            }
            out[ch] = s;
        }
        out
    }
}

/// Vinyl surface: sparse crackle impulses + filtered hiss.
pub struct Vinyl {
    rng: Rng,
    hiss_lp: f32,
    pop: f32,
    pub level: f32,
}

impl Vinyl {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            hiss_lp: 0.0,
            pop: 0.0,
            level: 0.5,
        }
    }

    pub fn process(&mut self, sr: f32) -> [f32; 2] {
        let n = self.rng.bipolar();
        self.hiss_lp += 0.25 * (n - self.hiss_lp);
        let hiss = self.hiss_lp * 0.012;
        // ~6 crackles per second on average, random amplitude.
        if self.rng.chance(6.0 / sr) {
            self.pop = self.rng.range(0.05, 0.35) * if self.rng.chance(0.5) { 1.0 } else { -1.0 };
        }
        let pop = self.pop;
        self.pop *= (-PI * 2000.0 / sr).exp();
        let s = (hiss + pop * 0.5) * self.level;
        [s, s * 0.9 + pop * 0.05 * self.level]
    }
}
