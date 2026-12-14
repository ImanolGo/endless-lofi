//! `cargo xtask soak [hours] [seed] [--check]`: long runs (docs/PLAN3.md
//! R1). Every mood plays `hours` from `seed`, each on its own thread, as
//! the app does (the embedded instruments loaded, 128-frame blocks at
//! 48 kHz), and each 10-minute window is measured:
//!
//! - every sample finite and at or under full scale;
//! - integrated loudness, against the mood's target;
//! - the most voices sounding at once, against the engine's limit;
//! - the render's CPU time, as a real-time factor, so a slowdown that
//!   grows with the session shows.
//!
//! `--check` fails when a window breaks one of `Soak::problems`. A short
//! run (20 minutes: `cargo xtask soak 0.333 1 --check`) is the nightly
//! version.

use crate::bench::{thread_cpu, BLOCK, SR};
use ebur128::{EbuR128, Mode};
use endless_lofi_core::{Engine, Mood};

/// The window each line measures (s).
pub const WINDOW_S: u32 = 600;
/// How far a window's loudness may sit from the mood's target (LU): a
/// window holds a few tracks, quieter and louder ones.
pub const WINDOW_LU: f64 = 3.0;
/// How much slower than the run's median a window may render: more is a
/// cost that grows with the session.
pub const MAX_SLOWDOWN: f64 = 1.5;
/// Windows shorter than this (the last, when the run isn't a whole number
/// of windows) are too short to hold their loudness to the target.
pub const MIN_LOUDNESS_S: u32 = 300;

#[derive(Clone, Debug)]
pub struct Window {
    /// Start of the window (s into the session) and its length (s).
    pub start_s: u32,
    pub len_s: u32,
    pub lufs: f64,
    /// Largest sample magnitude.
    pub peak: f32,
    pub non_finite: u64,
    pub max_voices: usize,
    /// Seconds of audio per second of CPU (`None` without a thread clock).
    pub rtf: Option<f64>,
    /// Tracks started by the end of the window.
    pub tracks: u64,
}

pub struct Soak {
    pub mood: Mood,
    pub windows: Vec<Window>,
}

impl Soak {
    /// What is wrong with the run, one line each; empty if nothing.
    pub fn problems(&self) -> Vec<String> {
        let target = crate::target(self.mood);
        let mut rtfs: Vec<f64> = self.windows.iter().filter_map(|w| w.rtf).collect();
        rtfs.sort_by(f64::total_cmp);
        let median = rtfs.get(rtfs.len() / 2).copied();
        let mut out = Vec::new();
        for w in &self.windows {
            let at = format!("{} at {}", self.mood.name(), clock(w.start_s));
            if w.non_finite > 0 {
                out.push(format!("{at}: {} samples not finite", w.non_finite));
            }
            if w.peak > 1.0 {
                out.push(format!("{at}: peak {:.3} over full scale", w.peak));
            }
            if w.len_s >= MIN_LOUDNESS_S && (w.lufs - target).abs() > WINDOW_LU {
                out.push(format!(
                    "{at}: {:.1} LUFS, more than {WINDOW_LU} LU from {target}",
                    w.lufs
                ));
            }
            if w.max_voices >= Engine::MAX_VOICES {
                out.push(format!(
                    "{at}: {} voices, the limit (the oldest were stolen)",
                    w.max_voices
                ));
            }
            if let (Some(rtf), Some(median)) = (w.rtf, median) {
                if rtf * MAX_SLOWDOWN < median {
                    out.push(format!(
                        "{at}: {rtf:.1}x real time, against {median:.1}x for the run"
                    ));
                }
            }
        }
        out
    }
}

/// `h:mm`.
pub fn clock(s: u32) -> String {
    format!("{}:{:02}", s / 3600, s / 60 % 60)
}

/// Play `mood` for `seconds` from `seed` and measure each window.
pub fn soak(mood: Mood, seed: u64, seconds: u32) -> Soak {
    let mut engine = crate::engine(SR as f32, seed, mood);
    let mut buf = [0.0f32; 2 * BLOCK];
    let blocks_per_window = (WINDOW_S * SR) as usize / BLOCK;
    let windows = seconds.div_ceil(WINDOW_S);
    let mut out = Vec::new();
    for k in 0..windows {
        let len = (seconds - k * WINDOW_S).min(WINDOW_S);
        let blocks = (len * SR) as usize / BLOCK;
        let mut meter = EbuR128::new(2, SR, Mode::I).expect("ebur128 meter");
        let (mut peak, mut non_finite, mut max_voices) = (0.0f32, 0u64, 0usize);
        let mut cpu = 0.0;
        for _ in 0..blocks.min(blocks_per_window) {
            let t0 = thread_cpu();
            engine.render(&mut buf);
            if let (Some(a), Some(b)) = (t0, thread_cpu()) {
                cpu += b - a;
            }
            for &s in &buf {
                if s.is_finite() {
                    peak = peak.max(s.abs());
                } else {
                    non_finite += 1;
                }
            }
            max_voices = max_voices.max(engine.voice_count());
            meter.add_frames_f32(&buf).expect("ebur128 frames");
        }
        let audio_s = (blocks * BLOCK) as f64 / f64::from(SR);
        out.push(Window {
            start_s: k * WINDOW_S,
            len_s: len,
            lufs: meter.loudness_global().unwrap_or(f64::NEG_INFINITY),
            peak,
            non_finite,
            max_voices,
            rtf: (cpu > 0.0).then(|| audio_s / cpu),
            tracks: engine.status().track,
        });
    }
    Soak { mood, windows: out }
}

/// Every mood at once, a thread each.
pub fn soak_all(seed: u64, seconds: u32) -> Vec<Soak> {
    std::thread::scope(|s| {
        let runs: Vec<_> = Mood::ALL
            .into_iter()
            .map(|m| s.spawn(move || soak(m, seed, seconds)))
            .collect();
        runs.into_iter()
            .map(|r| r.join().expect("soak thread"))
            .collect()
    })
}
