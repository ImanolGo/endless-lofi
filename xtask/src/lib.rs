//! Development tasks that need dependencies the core must not have.

pub mod android;
pub mod audit;
pub mod bench;
pub mod budgets;
pub mod determinism;
pub mod energize_study;
pub mod flute;
pub mod focus_study;
pub mod groove;
pub mod instruments;
pub mod kits;
pub mod listening;
pub mod pitch;
mod score;
pub mod score_join;
pub mod sf2;
pub mod sleep_study;
pub mod soak;
pub mod textures;
pub mod transitions;
pub mod variety;
pub mod web;
pub mod work_rhythm;
pub mod work_score;

use ebur128::{EbuR128, Mode};
use endless_lofi_core::{Engine, Mood, ReplayVersion};

/// Loudness targets for background listening (docs/SOUND.md).
pub const TARGET_LUFS: f64 = -16.0;
/// How far a mood may sit from its target, in LU.
pub const TOLERANCE_LU: f64 = 1.0;
/// True-peak ceiling (dBTP).
pub const CEILING_DBTP: f64 = -1.0;

/// A mood's target: −16 LUFS, with sleep 4 LU quieter.
pub fn target(mood: Mood) -> f64 {
    match mood {
        Mood::Sleep => TARGET_LUFS - 4.0,
        _ => TARGET_LUFS,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Loudness {
    /// Integrated loudness (LUFS).
    pub integrated: f64,
    /// Loudness range (LU).
    pub range: f64,
    /// True peak over both channels (dBTP).
    pub true_peak: f64,
}

/// An engine as the app runs it: with the embedded drum kits and
/// instruments loaded.
pub fn engine(sr: f32, seed: u64, mood: Mood) -> Engine {
    engine_versioned(sr, seed, mood, ReplayVersion::CURRENT)
}

pub fn engine_versioned(sr: f32, seed: u64, mood: Mood, version: ReplayVersion) -> Engine {
    let mut e = Engine::new_versioned(sr, seed, mood, version);
    e.load_samples(endless_lofi_assets::bank());
    e
}

/// Render `seconds` of `mood` from `seed` at `sr` and measure it.
pub fn measure(mood: Mood, seed: u64, seconds: f32, sr: u32) -> Loudness {
    let mut engine = engine(sr as f32, seed, mood);
    let mut meter =
        EbuR128::new(2, sr, Mode::I | Mode::LRA | Mode::TRUE_PEAK).expect("ebur128 meter");
    let mut buf = vec![0.0f32; 4096 * 2];
    let mut left = (seconds * sr as f32) as usize;
    while left > 0 {
        let frames = left.min(4096);
        let chunk = &mut buf[..frames * 2];
        engine.render(chunk);
        meter.add_frames_f32(chunk).expect("ebur128 frames");
        left -= frames;
    }
    let peak = (0..2)
        .map(|ch| meter.true_peak(ch).unwrap_or(0.0))
        .fold(0.0, f64::max);
    Loudness {
        integrated: meter.loudness_global().unwrap_or(f64::NEG_INFINITY),
        range: meter.loudness_range().unwrap_or(0.0),
        true_peak: 20.0 * peak.max(1e-9).log10(),
    }
}

pub mod relax_study;
