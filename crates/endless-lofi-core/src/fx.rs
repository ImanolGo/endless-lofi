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

/// One rain droplet: a short, high, decaying sine "plink".
#[derive(Clone, Copy, Default)]
struct Drop {
    phase: f32,
    inc: f32,
    amp: f32,
    pan: f32,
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
    // Rain bed: band-passed stereo noise with slow gusts.
    rain_lp: [f32; 2],
    rain_hp: [f32; 2],
    gust: f32,
    gust_target: f32,
    drops: [Drop; 8],
    next_drop: usize,
    // Tape hiss: high-passed stereo noise.
    hiss_prev: [f32; 2],
    hiss_hp: [f32; 2],
    hiss_lp: [f32; 2],
    // Room tone: low-passed (brown-ish) noise.
    room_lp: [f32; 2],
    room_lp2: [f32; 2],
}

impl Ambience {
    /// Output scale per texture at level 1.0, chosen so rain sits around
    /// −30 dBFS RMS, room tone around −40 and tape hiss around −44, well
    /// under the music (≈ −14 dBFS). See `ambience_levels` test.
    const SCALE: [f32; 3] = [0.126, 0.0157, 0.034];

    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            choice_rng: Rng::new(seed ^ 0xC401_CE00),
            gain: [0.0; 3],
            auto: [0.0; 3],
            user: [None; 3],
            rain_lp: [0.0; 2],
            rain_hp: [0.0; 2],
            gust: 0.8,
            gust_target: 0.8,
            drops: [Drop::default(); 8],
            next_drop: 0,
            hiss_prev: [0.0; 2],
            hiss_hp: [0.0; 2],
            hiss_lp: [0.0; 2],
            room_lp: [0.0; 2],
            room_lp2: [0.0; 2],
        }
    }

    /// Highest level a texture can be set to. The mood picks 0.6–1.1.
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
            let current = self.auto[i];
            let rng = &mut self.choice_rng;
            self.auto[i] = if current > 0.0 && rng.chance(0.7) {
                current
            } else if rng.chance(chances[i]) {
                rng.range(0.6, 1.1)
            } else {
                0.0
            };
        }
    }

    /// The level a texture is fading toward: the user's, else the mood's.
    pub fn target(&self, t: Texture) -> f32 {
        self.user[t as usize].unwrap_or(self.auto[t as usize])
    }

    // Per-channel filter state lives in parallel arrays, indexed by channel.
    #[allow(clippy::needless_range_loop)]
    pub fn process(&mut self, sr: f32) -> [f32; 2] {
        // ~4 s fade time constant toward the targets.
        let k = 1.0 - (-1.0 / (4.0 * sr)).exp();
        for t in Texture::ALL {
            let target = self.target(t);
            self.gain[t as usize] += k * (target - self.gain[t as usize]);
        }
        let mut out = [0.0f32; 2];

        if self.gain[0] > 1e-4 {
            let g = self.gain[0] * Self::SCALE[0];
            // Gusts: a new random intensity every ~3 s, smoothed over ~2 s.
            if self.rng.chance(1.0 / (3.0 * sr)) {
                self.gust_target = self.rng.range(0.55, 1.0);
            }
            self.gust += (1.0 - (-1.0 / (2.0 * sr)).exp()) * (self.gust_target - self.gust);
            // Band-pass ~400 Hz – 5 kHz: the "shhh" of rain on a window.
            let a_lo = 1.0 - (-TAU * 5000.0 / sr).exp();
            let a_hi = 1.0 - (-TAU * 400.0 / sr).exp();
            for ch in 0..2 {
                let n = self.rng.bipolar();
                self.rain_lp[ch] += a_lo * (n - self.rain_lp[ch]);
                self.rain_hp[ch] += a_hi * (self.rain_lp[ch] - self.rain_hp[ch]);
                out[ch] += (self.rain_lp[ch] - self.rain_hp[ch]) * g * self.gust;
            }
            // Droplets: ~25 per second, 2–6 kHz, decaying in ~4 ms.
            if self.rng.chance(25.0 * self.gust / sr) {
                let d = &mut self.drops[self.next_drop];
                d.phase = 0.0;
                d.inc = self.rng.range(2000.0, 6000.0) / sr;
                d.amp = self.rng.range(0.1, 0.5);
                d.pan = self.rng.bipolar();
                self.next_drop = (self.next_drop + 1) % self.drops.len();
            }
            let decay = (-1.0 / (0.004 * sr)).exp();
            for d in &mut self.drops {
                if d.amp > 1e-4 {
                    let s = (d.phase * TAU).sin() * d.amp * g;
                    out[0] += s * (0.5 * (1.0 - d.pan)).sqrt();
                    out[1] += s * (0.5 * (1.0 + d.pan)).sqrt();
                    d.phase = (d.phase + d.inc).fract();
                    d.amp *= decay;
                }
            }
        }

        if self.gain[1] > 1e-4 {
            let g = self.gain[1] * Self::SCALE[1];
            // High-pass ~1.5 kHz, gentle low-pass ~12 kHz: tape's bright hiss.
            let a_hp = (-TAU * 1500.0 / sr).exp();
            let a_lp = 1.0 - (-TAU * 12000.0f32.min(sr * 0.45) / sr).exp();
            for ch in 0..2 {
                let n = self.rng.bipolar();
                self.hiss_hp[ch] = a_hp * (self.hiss_hp[ch] + n - self.hiss_prev[ch]);
                self.hiss_prev[ch] = n;
                self.hiss_lp[ch] += a_lp * (self.hiss_hp[ch] - self.hiss_lp[ch]);
                out[ch] += self.hiss_lp[ch] * g;
            }
        }

        if self.gain[2] > 1e-4 {
            let g = self.gain[2] * Self::SCALE[2];
            // Two one-poles at ~120 Hz: a soft, low room rumble.
            let a = 1.0 - (-TAU * 120.0 / sr).exp();
            for ch in 0..2 {
                let n = self.rng.bipolar();
                self.room_lp[ch] += a * (n - self.room_lp[ch]);
                self.room_lp2[ch] += a * (self.room_lp[ch] - self.room_lp2[ch]);
                // Two-pole lowpassed noise is quiet; scale it up to unit-ish RMS.
                out[ch] += self.room_lp2[ch] * 8.0 * g;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn ambience_levels() {
        for sr in [44_100.0, 48_000.0] {
            for (t, want) in [
                (Texture::Rain, -30.0),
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
}
