//! Shared musical score for the six-minute Relax arrangement.

use crate::rng::Rng;

pub const BPM: f64 = 80.0;
pub const FORM_BARS: usize = 128;
pub const BASS_ROOTS: [f32; 4] = [36.0, 33.0, 41.0, 43.0];
pub const CHORDS: [[f32; 4]; 4] = [
    [55.0, 59.0, 60.0, 64.0],
    [55.0, 57.0, 60.0, 64.0],
    [53.0, 57.0, 60.0, 64.0],
    [55.0, 57.0, 59.0, 62.0],
];

/// Lead events as beat offsets, MIDI pitches and gates in beats.
pub const PHRASE: [(f64, f32, f64); 4] = [
    (0.55, 67.0, 1.15),
    (2.3, 64.0, 1.15),
    (4.4, 60.0, 1.8),
    (6.7, 64.0, 1.0),
];

pub fn transpose(seed: u64) -> f32 {
    *Rng::new(seed).pick(&[-2.0, 0.0, 2.0])
}

/// Four-bar phrases absent during the intro, breaks and outro.
pub fn lead_active(cycle: usize) -> bool {
    !matches!(cycle, 0 | 1 | 12 | 13 | 20 | 21 | 30 | 31)
}

pub fn shaker_level(bar: usize, long: bool) -> f32 {
    if long && (48..64).contains(&bar) {
        0.4
    } else {
        1.0
    }
}
