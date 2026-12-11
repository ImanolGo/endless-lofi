//! Sampled drum kits and melodic instruments. The bank holds `f32` buffers
//! that the app hands over before playback (decoded by
//! `endless-lofi-assets`); the core never reads files (AGENTS.md rule 2).
//! Building a bank allocates; playing from it does not, so `Engine::render`
//! stays real-time safe.

use crate::drums::Lane;
use crate::synth::Inst;

/// Velocity at and above which a hit plays the hard layer.
pub const HARD_LAYER_FROM: f32 = 0.6;

/// One recorded hit.
pub struct Buffer {
    pub data: Vec<f32>,
    /// The buffer's own sample rate (Hz).
    pub rate: f32,
    /// Gain that matches it to the synthesized voice it stands in for (set
    /// by `Engine::load_samples`), times its zone's own level.
    pub gain: f32,
    /// The drum lane, or `None` for a note of a melodic instrument.
    pub lane: Option<Lane>,
}

/// A sampled melodic instrument: recorded notes by key range and velocity
/// layer, standing in for one of the synthesized instruments.
pub struct SampledInst {
    pub name: String,
    pub replaces: Inst,
    /// Lowest velocity (0..1) of each layer, softest first.
    layers: Vec<f32>,
    zones: Vec<Zone>,
    /// Release time constant after the note ends (s).
    pub release_s: f32,
}

/// The keys one recording plays at one velocity layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub lo: u8,
    pub hi: u8,
    pub layer: u8,
    /// Index into the bank's buffers.
    pub buffer: usize,
    /// The MIDI pitch the recording plays at (fractional: tuning included).
    pub root: f32,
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
    pub(crate) instruments: Vec<SampledInst>,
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
            lane: Some(lane),
        });
    }

    /// Add a melodic instrument that can stand in for `replaces`, with its
    /// velocity layers' lowest velocities (0..1, softest first) and its
    /// release time (s). Returns its index.
    pub fn add_instrument(
        &mut self,
        name: &str,
        replaces: Inst,
        layers: &[f32],
        release_s: f32,
    ) -> usize {
        self.instruments.push(SampledInst {
            name: name.to_string(),
            replaces,
            layers: layers.to_vec(),
            zones: Vec::new(),
            release_s,
        });
        self.instruments.len() - 1
    }

    /// Add a recording to the bank for zones to share. `rate` is its sample
    /// rate. Returns its buffer index.
    pub fn add_note_sample(&mut self, rate: f32, data: Vec<f32>) -> usize {
        self.buffers.push(Buffer {
            data,
            rate,
            gain: 1.0,
            lane: None,
        });
        self.buffers.len() - 1
    }

    /// Map keys `lo..=hi` of velocity `layer` of instrument `ins` to the
    /// recording `buffer`, which sounds at MIDI pitch `root` and plays at
    /// `gain_db` relative to the instrument's other zones. A recording that
    /// other zones already use at another level or layer is copied, so that
    /// every buffer has one level and one layer (`Engine::load_samples`
    /// sets a gain per layer).
    #[allow(clippy::too_many_arguments)]
    pub fn add_zone(
        &mut self,
        ins: usize,
        lo: u8,
        hi: u8,
        layer: u8,
        buffer: usize,
        root: f32,
        gain_db: f32,
    ) {
        let gain = 10f32.powf(gain_db / 20.0);
        let users: Vec<(u8, f32)> = self
            .instruments
            .iter()
            .flat_map(|i| &i.zones)
            .filter(|z| z.buffer == buffer)
            .map(|z| (z.layer, self.buffers[z.buffer].gain))
            .collect();
        let buffer = if users.iter().all(|&(l, g)| l == layer && g == gain) {
            buffer
        } else {
            let copy = Buffer {
                data: self.buffers[buffer].data.clone(),
                ..self.buffers[buffer]
            };
            self.buffers.push(copy);
            self.buffers.len() - 1
        };
        self.buffers[buffer].gain = gain;
        self.instruments[ins].zones.push(Zone {
            lo,
            hi,
            layer,
            buffer,
            root,
        });
    }

    pub fn instrument_count(&self) -> usize {
        self.instruments.len()
    }

    pub fn instrument(&self, ins: usize) -> &SampledInst {
        &self.instruments[ins]
    }

    /// The zones of instrument `ins`.
    pub fn zones(&self, ins: usize) -> &[Zone] {
        &self.instruments[ins].zones
    }

    /// The lowest velocity (0..1) of each layer of instrument `ins`.
    pub fn layer_velocities(&self, ins: usize) -> &[f32] {
        &self.instruments[ins].layers
    }

    /// The velocity layer `vel` (0..1) plays on instrument `ins`.
    pub fn layer_for(&self, ins: usize, vel: f32) -> u8 {
        self.instruments[ins]
            .layers
            .iter()
            .rposition(|&lo| vel >= lo)
            .unwrap_or(0) as u8
    }

    /// One of the instruments that stand in for `inst`, if any: the
    /// `pick`-th of them, counting round. No allocation.
    pub fn instrument_for(&self, inst: Inst, pick: u32) -> Option<usize> {
        let fits = |i: &&SampledInst| i.replaces == inst && !i.zones.is_empty();
        let n = self.instruments.iter().filter(fits).count();
        if n == 0 {
            return None;
        }
        let nth = pick as usize % n;
        self.instruments
            .iter()
            .enumerate()
            .filter(|(_, i)| fits(i))
            .nth(nth)
            .map(|(k, _)| k)
    }

    /// The recording for `note` (MIDI, may be fractional) at `vel` (0..1)
    /// on instrument `ins`: the zone nearest the key (one that holds it,
    /// if any), and among those the one whose layer is nearest the
    /// velocity's. Returns the buffer and how many semitones to
    /// shift it. No allocation.
    pub fn pick_note(&self, ins: usize, note: f32, vel: f32) -> Option<(usize, f32)> {
        let inst = &self.instruments[ins];
        let want = self.layer_for(ins, vel) as i32;
        let key = note.round().clamp(0.0, 127.0) as u8;
        // Rank by distance in keys, then by distance in layers.
        let distance = |z: &Zone| {
            let off = if key < z.lo {
                z.lo - key
            } else {
                key.saturating_sub(z.hi)
            };
            off as u32 * 1000 + (want - z.layer as i32).unsigned_abs()
        };
        let z = inst.zones.iter().min_by_key(|z| distance(z))?;
        Some((z.buffer, note - z.root))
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

    #[test]
    fn picks_notes_by_key_and_layer() {
        let mut b = SampleBank::new();
        let i = b.add_instrument("wurli", Inst::EPiano, &[0.0, 0.5], 0.1);
        let soft = b.add_note_sample(26_040.0, vec![0.0; 4]);
        let hard = b.add_note_sample(26_040.0, vec![0.0; 4]);
        let high = b.add_note_sample(26_040.0, vec![0.0; 4]);
        b.add_zone(i, 48, 59, 0, soft, 52.0, 0.0);
        b.add_zone(i, 48, 59, 1, hard, 53.5, -6.0);
        b.add_zone(i, 60, 72, 1, high, 66.0, 0.0);
        assert_eq!(b.instrument_for(Inst::EPiano, 0), Some(i));
        assert_eq!(b.instrument_for(Inst::Vibes, 0), None);
        // A second stand-in: picks alternate between the two.
        let j = b.add_instrument("piano", Inst::EPiano, &[0.0], 0.1);
        assert_eq!(b.instrument_for(Inst::EPiano, 0), Some(i), "no zones yet");
        b.add_zone(j, 0, 127, 0, soft, 60.0, 0.0);
        assert_eq!(b.instrument_for(Inst::EPiano, 0), Some(i));
        assert_eq!(b.instrument_for(Inst::EPiano, 1), Some(j));
        assert_eq!(b.instrument_for(Inst::EPiano, 7), Some(j));
        assert_eq!(b.pick_note(i, 50.0, 0.3), Some((soft, -2.0)));
        assert_eq!(b.pick_note(i, 50.0, 0.8), Some((hard, -3.5)));
        assert_eq!(b.pick_note(i, 70.0, 0.9), Some((high, 4.0)));
        // No soft zone up there: the hard one, rather than a far soft one.
        assert_eq!(b.pick_note(i, 70.0, 0.2), Some((high, 4.0)));
        // Below every zone: the nearest ones, then the layer's.
        assert_eq!(b.pick_note(i, 40.0, 0.2), Some((soft, -12.0)));
        assert!((b.buffers[hard].gain - 0.501).abs() < 0.001);
        // Shared at another level: copied, and the first keeps its level.
        let n = b.buffers.len();
        b.add_zone(i, 73, 80, 1, high, 76.0, -6.0);
        assert_eq!(b.buffers.len(), n + 1);
        assert_eq!(b.buffers[high].gain, 1.0);
        assert_eq!(b.pick_note(i, 76.0, 0.9).unwrap().0, n);
        // Shared at the same level and layer: not copied.
        b.add_zone(i, 81, 90, 1, n, 86.0, -6.0);
        assert_eq!(b.buffers.len(), n + 1);
    }
}
