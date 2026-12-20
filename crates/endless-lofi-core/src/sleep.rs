//! Free-time score for the C3 Sleep form. All timing is in seconds.

use crate::rng::Rng;

pub const OVERLAP_S: f32 = 18.0;
pub const CUTOFF_HZ: (f32, f32) = (1700.0, 600.0);
pub const DURATION_S: u32 = 16 * 60;
pub const WIND_DOWN_S: (f32, f32) = (4.0 * 60.0, 14.0 * 60.0);
const MAX_PERIOD_EXTENSION_S: f32 = 18.0;
pub const EXIT_S: f32 = 30.0;

fn period_extension(at: u32) -> u32 {
    let (begin, end) = WIND_DOWN_S;
    let progress = smooth((at as f32 - begin) / (end - begin));
    (MAX_PERIOD_EXTENSION_S * progress).round() as u32
}

#[derive(Clone, Copy)]
pub struct Layer {
    pub period_s: u32,
    pub start_s: u32,
    pub pitches: [f32; 2],
    pub gain: f32,
    pub pan: f32,
}

impl Layer {
    /// Time to the next swell, in seconds.
    pub fn period_at(self, at: u32, moving: bool) -> u32 {
        self.period_s + if moving { period_extension(at) } else { 0 }
    }
}

pub const LAYERS: [Layer; 3] = [
    Layer {
        period_s: 37,
        start_s: 0,
        pitches: [50.0; 2],
        gain: 0.19,
        pan: -0.10,
    },
    Layer {
        period_s: 53,
        start_s: 5,
        pitches: [57.0; 2],
        gain: 0.16,
        pan: 0.14,
    },
    Layer {
        period_s: 71,
        start_s: 13,
        pitches: [64.0, 60.0],
        gain: 0.095,
        pan: 0.21,
    },
];

pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Seed-specific pitches and entrance offsets for the shared three-layer score.
pub struct SleepScore {
    pub layers: [Layer; 3],
    pub transpose: i8,
}

impl SleepScore {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let transpose = *rng.pick(&[-3, -2, 0, 2, 3]);
        let offsets = [0, rng.below(9) as u32, rng.below(9) as u32];
        let layers = core::array::from_fn(|i| {
            let mut layer = LAYERS[i];
            layer.start_s += offsets[i];
            layer.pitches = layer.pitches.map(|note| note + f32::from(transpose));
            layer
        });
        Self { layers, transpose }
    }
}

mod render;
#[cfg(feature = "listening")]
pub use render::SleepRenderer;
pub(crate) use render::SleepTrack;
