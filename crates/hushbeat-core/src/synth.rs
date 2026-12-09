//! Synthesized instrument voices. Every voice is a small state machine that
//! renders one mono sample at a time. No allocation happens per sample.

use crate::rng::Rng;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    /// Keys, pads, melody, bass: ducked by the kick and sent to reverb.
    Music,
    Drums,
}

const KS_LEN: usize = 1024;

// Intentionally unboxed: a fixed-size buffer avoids heap allocation per note.
#[allow(clippy::large_enum_variant)]
#[derive(Clone)]
pub enum Kind {
    /// Two-operator FM electric piano (DX7-style "tine" with a bell transient).
    /// Ref: Chowning 1973; Dexed (DX7 emulator) for patch ideas.
    EPiano {
        phase_c: f32,
        phase_m: f32,
        phase_t: f32,
    },
    /// Sine + soft 2nd harmonic bass.
    Bass {
        phase: f32,
    },
    /// Three detuned, low-passed saws with a slow attack.
    Pad {
        phases: [f32; 3],
        lp: f32,
    },
    /// Karplus-Strong plucked string (guitar-ish lead). Ref: Karplus & Strong 1983.
    Pluck {
        buf: [f32; KS_LEN],
        len: usize,
        idx: usize,
        last: f32,
    },
    Kick {
        phase: f32,
    },
    Snare {
        lp: f32,
        hp: f32,
        phase: f32,
    },
    Hat {
        hp: f32,
        prev: f32,
    },
}

#[derive(Clone)]
pub struct Voice {
    pub kind: Kind,
    pub bus: Bus,
    /// Samples since note-on. Negative = still waiting (swing/humanize delay).
    t: i64,
    freq: f32,
    vel: f32,
    /// Note length in samples (gate). Release starts after this.
    gate: i64,
    pub pan: f32,
    noise: Rng,
    done: bool,
}

impl Voice {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        kind: Kind,
        bus: Bus,
        freq: f32,
        vel: f32,
        delay: i64,
        gate: i64,
        pan: f32,
        seed: u64,
    ) -> Self {
        Self {
            kind,
            bus,
            t: -delay.max(0),
            freq,
            vel,
            gate,
            pan,
            noise: Rng::new(seed),
            done: false,
        }
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    /// Render one sample at sample rate `sr`.
    pub fn tick(&mut self, sr: f32) -> f32 {
        if self.done {
            return 0.0;
        }
        if self.t < 0 {
            self.t += 1;
            return 0.0;
        }
        let ts = self.t as f32 / sr; // seconds since note-on
        let released = self.t > self.gate;
        let rel_t = if released {
            (self.t - self.gate) as f32 / sr
        } else {
            0.0
        };
        self.t += 1;
        let f = self.freq;
        let vel = self.vel;

        let out = match &mut self.kind {
            Kind::EPiano {
                phase_c,
                phase_m,
                phase_t,
            } => {
                let index = (1.2 + 2.0 * vel) * (-ts * 3.0).exp() + 0.3;
                let m = (*phase_m * TAU).sin();
                let tine = (*phase_t * TAU).sin() * (-ts * 40.0).exp() * 0.15 * vel;
                let c = (*phase_c * TAU + index * m).sin();
                *phase_c = (*phase_c + f / sr).fract();
                *phase_m = (*phase_m + f / sr).fract();
                *phase_t = (*phase_t + f * 14.0 / sr).fract();
                let attack = (ts / 0.003).min(1.0);
                let decay = (-ts / 2.2).exp();
                let rel = if released { (-rel_t / 0.25).exp() } else { 1.0 };
                if released && rel < 1e-4 || decay < 1e-4 {
                    self.done = true;
                }
                (c + tine) * attack * decay * rel * vel
            }
            Kind::Bass { phase } => {
                let s = (*phase * TAU).sin() + 0.25 * (*phase * 2.0 * TAU).sin();
                *phase = (*phase + f / sr).fract();
                let attack = (ts / 0.006).min(1.0);
                let decay = 0.6 + 0.4 * (-ts / 0.4).exp();
                let rel = if released { (-rel_t / 0.08).exp() } else { 1.0 };
                if released && rel < 1e-4 {
                    self.done = true;
                }
                s * attack * decay * rel * vel
            }
            Kind::Pad { phases, lp } => {
                let detune = [0.996, 1.0, 1.005];
                let mut s = 0.0;
                for (p, d) in phases.iter_mut().zip(detune) {
                    s += *p * 2.0 - 1.0;
                    *p = (*p + f * d / sr).fract();
                }
                s /= 3.0;
                let cutoff = 900.0 + 300.0 * (ts * 0.3 * TAU).sin();
                let a = 1.0 - (-TAU * cutoff / sr).exp();
                *lp += a * (s - *lp);
                let attack = (ts / 1.5).min(1.0);
                let rel = if released { (-rel_t / 1.2).exp() } else { 1.0 };
                if released && rel < 1e-4 {
                    self.done = true;
                }
                *lp * attack * rel * vel
            }
            Kind::Pluck {
                buf,
                len,
                idx,
                last,
            } => {
                if *len == 0 {
                    *len = ((sr / f) as usize).clamp(2, KS_LEN);
                    for x in buf.iter_mut().take(*len) {
                        *x = self.noise.bipolar();
                    }
                    // Soften the excitation for a warmer, nylon-ish tone.
                    for i in 1..*len {
                        buf[i] = 0.5 * (buf[i] + buf[i - 1]);
                    }
                }
                let cur = buf[*idx];
                let next = buf[(*idx + 1) % *len];
                let damp = 0.996;
                buf[*idx] = damp * 0.5 * (cur + next);
                *idx = (*idx + 1) % *len;
                *last += 0.5 * (cur - *last); // gentle lowpass
                let rel = if released { (-rel_t / 0.15).exp() } else { 1.0 };
                if ts > 4.0 || (released && rel < 1e-4) {
                    self.done = true;
                }
                *last * rel * vel * 0.9
            }
            Kind::Kick { phase } => {
                let pf = 45.0 + 80.0 * (-ts * 28.0).exp();
                let s = (*phase * TAU).sin();
                *phase = (*phase + pf / sr).fract();
                let env = (-ts / 0.28).exp();
                if env < 1e-4 {
                    self.done = true;
                }
                s * env * vel
            }
            Kind::Snare { lp, hp, phase } => {
                let n = self.noise.bipolar();
                // Band-limit the noise: lowpass ~5k, highpass ~400 Hz.
                *lp += 0.45 * (n - *lp);
                *hp += 0.05 * (*lp - *hp);
                let noise = *lp - *hp;
                let tone = (*phase * TAU).sin() * (-ts / 0.04).exp();
                *phase = (*phase + 185.0 / sr).fract();
                let env = (-ts / 0.13).exp();
                if env < 1e-4 {
                    self.done = true;
                }
                (noise * 1.4 * env + tone * 0.5) * vel
            }
            Kind::Hat { hp, prev } => {
                let n = self.noise.bipolar();
                // One-pole highpass ~7 kHz.
                let a = 0.4;
                *hp = a * (*hp + n - *prev);
                *prev = n;
                let env = (-ts / 0.035).exp();
                if env < 1e-4 {
                    self.done = true;
                }
                *hp * env * vel
            }
        };
        if !out.is_finite() {
            self.done = true;
            return 0.0;
        }
        out
    }
}

pub fn epiano() -> Kind {
    Kind::EPiano {
        phase_c: 0.0,
        phase_m: 0.0,
        phase_t: 0.0,
    }
}
pub fn bass() -> Kind {
    Kind::Bass { phase: 0.0 }
}
pub fn pad(rng: &mut Rng) -> Kind {
    Kind::Pad {
        phases: [rng.f32(), rng.f32(), rng.f32()],
        lp: 0.0,
    }
}
pub fn pluck() -> Kind {
    Kind::Pluck {
        buf: [0.0; KS_LEN],
        len: 0,
        idx: 0,
        last: 0.0,
    }
}
pub fn kick() -> Kind {
    Kind::Kick { phase: 0.0 }
}
pub fn snare() -> Kind {
    Kind::Snare {
        lp: 0.0,
        hp: 0.0,
        phase: 0.0,
    }
}
pub fn hat() -> Kind {
    Kind::Hat { hp: 0.0, prev: 0.0 }
}
