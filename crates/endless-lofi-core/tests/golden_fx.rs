//! Golden renders for the effects (docs/PLAN3.md R4).
//!
//! Every effect in `fx` renders four fixed inputs (an impulse, a sine
//! sweep, noise and a synthesized drum loop) at the settings the engine
//! uses. Each output's hash is kept in `tests/golden/fx.txt`, with its
//! RMS and peak so a change shows how much it moved. A refactor that
//! should not change the sound (R0's optimisations, R2's fixes) must
//! leave every hash as it was.
//!
//! When a change is meant to change an effect, rewrite the file and
//! commit it with the sound PR (rule 6):
//!
//! ```sh
//! GOLDEN=bless cargo test -p endless-lofi-core --test golden_fx
//! ```
//!
//! The hashes are of the exact `f32` bits, which depend on the platform's
//! maths library (`tanh`, `exp`, `sin`): they are compared on x86-64
//! Linux, where they were made. Elsewhere only the zero-amount and
//! finiteness tests run, until R2 settles what may differ between targets.

use endless_lofi_core::fx::{
    AutoPan, Azimuth, BassHarmonics, Chorus, Crunch, Fdn, Glue, Limiter, MovingLowpass, Plate,
    Restore, Tape, TapeEcho, TapeStop, Vinyl, Wear, WowFlutter,
};
use endless_lofi_core::rng::Rng;
use std::f32::consts::TAU;
use std::fmt::Write as _;

const SR: f32 = 48_000.0;
/// Each input: 1.5 s, so the reverbs' and the echo's tails are in.
const LEN: usize = 72_000;

/// The fixed inputs, stereo, with the channels different so stereo
/// effects show it.
fn inputs() -> Vec<(&'static str, Vec<[f32; 2]>)> {
    let mut impulse = vec![[0.0; 2]; LEN];
    impulse[0] = [0.5, 0.25];

    // A logarithmic sweep from 20 Hz to 20 kHz over the first second.
    let mut phase = 0.0f64;
    let sweep = (0..LEN)
        .map(|i| {
            let t = (i as f64 / SR as f64).min(1.0);
            let hz = 20.0 * 1000f64.powf(t);
            phase = (phase + hz / SR as f64).fract();
            let s = (phase * std::f64::consts::TAU).sin() as f32 * 0.5;
            [s, 0.7 * s]
        })
        .collect();

    let mut rng = Rng::new(0x0060_1DE7);
    let noise = (0..LEN)
        .map(|_| [0.25 * rng.bipolar(), 0.25 * rng.bipolar()])
        .collect();

    // 120 bpm: a kick on every beat (a falling sine), a snare on 2 and 4
    // (noise and a tone), closed hats on the eighths.
    let mut rng = Rng::new(0x00D2_0435);
    let beat = (SR * 0.5) as usize;
    let drums = (0..LEN)
        .map(|i| {
            let (b, t) = (i / beat, (i % beat) as f32 / SR);
            let kick_hz = 50.0 + 100.0 * (-t / 0.03).exp();
            let kick = 0.8 * (TAU * kick_hz * t).sin() * (-t / 0.25).exp();
            let snare = if b % 2 == 1 {
                (0.3 * rng.bipolar() + 0.2 * (TAU * 190.0 * t).sin()) * (-t / 0.12).exp()
            } else {
                0.0
            };
            let th = ((i % (beat / 2)) as f32) / SR;
            let hat = 0.08 * rng.bipolar() * (-th / 0.02).exp();
            // Peaks about -3 dBFS.
            [kick + snare + hat, kick + 0.8 * snare + 1.2 * hat].map(|v| 0.6 * v)
        })
        .collect();

    vec![
        ("impulse", impulse),
        ("sweep", sweep),
        ("noise", noise),
        ("drums", drums),
    ]
}

/// An effect at the engine's settings, fresh for each input.
type Make = fn() -> Box<dyn FnMut([f32; 2]) -> [f32; 2]>;

fn effects() -> Vec<(&'static str, Make)> {
    vec![
        ("crush", || {
            // The drums' parallel crush (8:1, 10 dB on the hits) with half
            // the dry's level changes given back (Q6), wet only.
            let mut c = Glue::new(SR);
            c.ratio = 8.0;
            c.target_db = 10.0;
            c.wet = 1.0;
            c.set_times(SR, 0.001, 0.06);
            let mut r = Restore::new(SR, 0.5, 0.001, 0.02);
            Box::new(move |x| {
                let y = c.process(x);
                r.process(x, y)
            })
        }),
        ("movinglp", || {
            // The master filter (Q 0.8) closing from 8 kHz to 700 Hz and
            // opening again over the input, as an outro and an intro do.
            let mut f = MovingLowpass::new(SR, 8_000.0);
            let mut n = 0usize;
            Box::new(move |x| {
                let t = (n % LEN) as f32 / LEN as f32;
                let tri = 1.0 - (2.0 * t - 1.0).abs();
                f.set(SR, 8_000.0 * (700.0f32 / 8_000.0).powf(tri), 0.8);
                n += 1;
                f.process(x)
            })
        }),
        ("tape", || {
            let mut t = Tape::new(SR);
            t.drive = 2.0;
            Box::new(move |x| t.process(x))
        }),
        ("crunch", || {
            let mut c = Crunch::new();
            c.amount = 0.5;
            Box::new(move |x| c.process(SR, x))
        }),
        ("chorus", || {
            let mut c = Chorus::new(SR);
            c.mix = 0.5;
            {
                let mut n = 0;
                Box::new(move |x| {
                    n += 1;
                    c.process(SR, n - 1, x)
                })
            }
        }),
        ("glue", || {
            // The drum bus's settings: a peak compressor with a bump and
            // a clip.
            let mut g = Glue::new(SR);
            g.target_db = 4.0;
            g.wet = 0.6;
            g.set_times(SR, 0.01, 0.25);
            g.set_colour(SR, 1.0, 1.2);
            Box::new(move |x| g.process(x))
        }),
        ("plate", || {
            let mut p = Plate::new(SR);
            p.set_decay(2.0);
            p.set_predelay(SR, 20.0);
            Box::new(move |x| p.process(x))
        }),
        ("fdn8", || {
            let mut f = Fdn::<8>::new(SR, [29.7, 37.1, 41.1, 43.7, 53.0, 59.3, 67.7, 73.1], 2500.0);
            f.set_decay(SR, 3.0);
            Box::new(move |x| f.process(x))
        }),
        ("fdn4", || {
            let mut f = Fdn::<4>::new(SR, [7.1, 9.7, 11.3, 13.9], 3000.0);
            f.set_decay(SR, 0.4);
            Box::new(move |x| f.process(x))
        }),
        ("echo", || {
            let mut e = TapeEcho::new(SR);
            e.set_time(SR, 0.25);
            e.wobble_hz = 0.6;
            e.wobble_ms = 1.0;
            let mut n = 0u64;
            Box::new(move |x| {
                let y = e.process(SR, n, 0.5 * (x[0] + x[1]));
                n += 1;
                [y, y]
            })
        }),
        ("wow", || {
            let mut w = WowFlutter::new(SR);
            w.drift_depth_ms = 0.5;
            {
                let mut n = 0;
                Box::new(move |x| {
                    n += 1;
                    w.process(SR, n - 1, x)
                })
            }
        }),
        ("wear", || {
            let mut w = Wear::new(7);
            w.on = true;
            w.wobble_db = 1.0;
            {
                let mut n = 0;
                Box::new(move |x| {
                    n += 1;
                    w.process(SR, n - 1, x)
                })
            }
        }),
        ("autopan", || {
            let mut a = AutoPan::new();
            a.depth = 0.5;
            {
                let mut n = 0;
                Box::new(move |x| {
                    n += 1;
                    a.process(SR, n - 1, x)
                })
            }
        }),
        ("azimuth", || {
            let mut a = Azimuth::new();
            a.max_us = 40.0;
            a.rate_hz = 2.0;
            {
                let mut n = 0;
                Box::new(move |x| {
                    n += 1;
                    a.process(SR, n - 1, x)
                })
            }
        }),
        ("tapestop", || {
            // Normal speed for 0.3 s, then a stop over 0.8 s.
            let mut t = TapeStop::new(SR);
            let mut n = 0;
            Box::new(move |x| {
                n += 1;
                if n == (0.3 * SR) as usize {
                    t.stop(SR, 0.8);
                }
                t.process(SR, x)
            })
        }),
        ("bassharm", || {
            let mut b = BassHarmonics::new(SR);
            Box::new(move |x| {
                let m = 0.5 * (x[0] + x[1]);
                let h = b.process(m);
                [x[0] + h, x[1] + h]
            })
        }),
        ("limiter", || {
            let mut l = Limiter::new(SR, -1.5);
            Box::new(move |x| l.process([2.0 * x[0], 2.0 * x[1]]))
        }),
    ]
}

/// FNV-1a over the output's bits.
fn hash(out: &[[f32; 2]]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for s in out.iter().flatten() {
        for b in s.to_bits().to_le_bytes() {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-10).log10()
}

/// One line of the golden file: name, hash, RMS and peak (dBFS).
fn line(name: &str, out: &[[f32; 2]]) -> String {
    let n = (out.len() * 2) as f64;
    let rms = (out
        .iter()
        .flatten()
        .map(|&s| (s as f64).powi(2))
        .sum::<f64>()
        / n)
        .sqrt();
    let peak = out.iter().flatten().fold(0.0f32, |m, s| m.max(s.abs())) as f64;
    format!(
        "{name:<20} {:016x}  rms {:7.2}  peak {:7.2}",
        hash(out),
        db(rms),
        db(peak)
    )
}

fn render() -> String {
    let ins = inputs();
    let mut file = String::new();
    for (fx, make) in effects() {
        for (input, x) in &ins {
            let mut f = make();
            let out: Vec<[f32; 2]> = x.iter().map(|&s| f(s)).collect();
            assert!(
                out.iter().flatten().all(|s| s.is_finite()),
                "{fx} on {input}: not finite"
            );
            writeln!(file, "{}", line(&format!("{fx}/{input}"), &out)).unwrap();
        }
    }
    // Vinyl makes its own sound: two seconds of surface, a needle drop
    // first.
    let mut v = Vinyl::new(11);
    v.needle();
    v.scratches = [Some(0.3), None];
    let out: Vec<[f32; 2]> = (0..LEN)
        .map(|i| v.process(SR, (i as f32 * 0.5 / SR).fract()))
        .collect();
    writeln!(file, "{}", line("vinyl/surface", &out)).unwrap();
    file
}

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/fx.txt");

#[test]
fn effects_match_their_golden_renders() {
    let now = render();
    if std::env::var("GOLDEN").as_deref() == Ok("bless") {
        std::fs::create_dir_all(std::path::Path::new(GOLDEN).parent().unwrap()).unwrap();
        std::fs::write(GOLDEN, &now).unwrap();
        return;
    }
    if !cfg!(all(target_arch = "x86_64", target_os = "linux")) {
        return;
    }
    let was = std::fs::read_to_string(GOLDEN).expect("tests/golden/fx.txt (GOLDEN=bless)");
    let mut changed = String::new();
    for (a, b) in was.lines().zip(now.lines()) {
        if a != b {
            writeln!(changed, "  was {a}\n  now {b}").unwrap();
        }
    }
    if was.lines().count() != now.lines().count() {
        writeln!(changed, "  the list of renders changed").unwrap();
    }
    assert!(
        changed.is_empty(),
        "effects changed:\n{changed}\nIf meant (a sound PR, rule 6): \
         GOLDEN=bless cargo test -p endless-lofi-core --test golden_fx"
    );
}

/// Each effect at zero amount passes its input through unchanged, delayed
/// only by its stated latency.
#[test]
fn effects_at_zero_amount_pass_their_input() {
    for (input, x) in inputs() {
        let mut crunch = Crunch::new();
        let mut chorus = Chorus::new(SR);
        let mut autopan = AutoPan::new();
        let mut azimuth = Azimuth::new();
        let mut wear = Wear::new(7);
        let mut tapestop = TapeStop::new(SR);
        let mut glue = Glue::new(SR);
        glue.set_colour(SR, 1.0, 1.2);
        glue.target_db = 4.0;
        let mut bass = BassHarmonics::new(SR);
        bass.mix = 0.0;
        // Below its ceiling the limiter only delays.
        let mut limiter = Limiter::new(SR, 0.0);
        let latency = limiter.latency();
        for (i, &s) in x.iter().enumerate() {
            let same: [(&str, [f32; 2]); 7] = [
                ("crunch", crunch.process(SR, s)),
                ("chorus", chorus.process(SR, i as u64, s)),
                ("autopan", autopan.process(SR, i as u64, s)),
                ("azimuth", azimuth.process(SR, i as u64, s)),
                ("wear", wear.process(SR, i as u64, s)),
                ("tapestop", tapestop.process(SR, s)),
                ("glue", glue.process(s)),
            ];
            for (name, y) in same {
                assert_eq!(y, s, "{name} at zero on {input}, sample {i}");
            }
            assert_eq!(bass.process(s[0]), 0.0, "bassharm at zero on {input}");
            let y = limiter.process(s);
            let want = if i >= latency {
                x[i - latency]
            } else {
                [0.0; 2]
            };
            assert_eq!(y, want, "limiter on {input}, sample {i}");
        }
    }
}
