//! Sampled drum kits. The bank holds `f32` buffers that the app hands over
//! before playback (decoded by `endless-lofi-assets`); the core never reads
//! files (AGENTS.md rule 2). Building a bank allocates; playing from it
//! does not, so `Engine::render` stays real-time safe.

use crate::drums::Lane;

/// Velocity at and above which a hit plays the hard layer.
pub const HARD_LAYER_FROM: f32 = 0.6;

/// One recorded hit.
pub struct Buffer {
    pub data: Vec<f32>,
    /// The buffer's own sample rate (Hz).
    pub rate: f32,
    /// Gain that matches it to the synthesized voice of its lane (set by
    /// `Engine::load_samples`).
    pub gain: f32,
    pub lane: Lane,
}

/// A kit: for each lane and velocity layer, its round robins.
pub struct SampleKit {
    pub name: String,
    hits: [[Vec<usize>; 2]; 6],
    next: [[usize; 2]; 6],
}

#[derive(Default)]
pub struct SampleBank {
    pub(crate) buffers: Vec<Buffer>,
    kits: Vec<SampleKit>,
}

impl SampleBank {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add an empty kit and return its index.
    pub fn add_kit(&mut self, name: &str) -> usize {
        self.kits.push(SampleKit {
            name: name.to_string(),
            hits: Default::default(),
            next: [[0; 2]; 6],
        });
        self.kits.len() - 1
    }

    /// Add one round robin of `lane` at velocity `layer` (0 soft, 1 hard;
    /// higher counts as hard) to `kit`. `rate` is the buffer's sample rate.
    pub fn add(&mut self, kit: usize, lane: Lane, layer: u8, rate: f32, data: Vec<f32>) {
        self.kits[kit].hits[lane as usize][layer.min(1) as usize].push(self.buffers.len());
        self.buffers.push(Buffer {
            data,
            rate,
            gain: 1.0,
            lane,
        });
    }

    pub fn kit_count(&self) -> usize {
        self.kits.len()
    }

    pub fn kit_name(&self, kit: usize) -> &str {
        &self.kits[kit].name
    }

    /// Whether `kit` has any sample for `lane`.
    pub fn has(&self, kit: usize, lane: Lane) -> bool {
        self.kits[kit].hits[lane as usize]
            .iter()
            .any(|l| !l.is_empty())
    }

    /// The buffer for a hit of `lane` at `vel`: the layer the velocity asks
    /// for (or the other one, if that is empty), then the next round robin
    /// in turn, so two hits in a row never play the same recording.
    pub fn pick(&mut self, kit: usize, lane: Lane, vel: f32) -> Option<usize> {
        let k = &mut self.kits[kit];
        let want = (vel >= HARD_LAYER_FROM) as usize;
        let layer = [want, 1 - want]
            .into_iter()
            .find(|&l| !k.hits[lane as usize][l].is_empty())?;
        let list = &k.hits[lane as usize][layer];
        let next = &mut k.next[lane as usize][layer];
        let id = list[*next % list.len()];
        *next = (*next + 1) % list.len();
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_by_velocity_and_cycles_round_robins() {
        let mut b = SampleBank::new();
        let k = b.add_kit("test");
        for (layer, n) in [(0, 3), (1, 2)] {
            for _ in 0..n {
                b.add(k, Lane::Snare, layer, 26_040.0, vec![0.0; 4]);
            }
        }
        b.add(k, Lane::Hat, 1, 26_040.0, vec![0.0; 4]);
        // Soft: buffers 0, 1, 2 in turn; hard: 3, 4.
        let soft: Vec<_> = (0..4)
            .map(|_| b.pick(k, Lane::Snare, 0.3).unwrap())
            .collect();
        assert_eq!(soft, [0, 1, 2, 0]);
        let hard: Vec<_> = (0..3)
            .map(|_| b.pick(k, Lane::Snare, 0.9).unwrap())
            .collect();
        assert_eq!(hard, [3, 4, 3]);
        // A missing layer falls back to the other one; a missing lane to none.
        assert_eq!(b.pick(k, Lane::Hat, 0.2), Some(5));
        assert_eq!(b.pick(k, Lane::Kick, 0.9), None);
        assert!(b.has(k, Lane::Hat) && !b.has(k, Lane::Rim));
    }
}
