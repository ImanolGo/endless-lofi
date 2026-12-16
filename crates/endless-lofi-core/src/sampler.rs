//! Sampled drum kits and melodic instruments. The bank holds 16-bit
//! buffers ([`Pcm`]) that the app hands over before playback (decoded by
//! `endless-lofi-assets`); the core never reads files (AGENTS.md rule 2).
//! Building a bank allocates; playing from it does not, so `Engine::render`
//! stays real-time safe.

use crate::drums::Lane;
use crate::synth::{self, Inst};

/// Recorded audio as 16-bit samples, read with [`pcm`]: half the memory of
/// `f32` (docs/PLAN3.md R0, section 4's 80 MB), and what the recordings
/// are stored as anyway.
pub type Pcm = Vec<i16>;

/// A 16-bit sample as −1..1: `s / 32767`, −32768 read as −1. The same bits
/// the decoders gave as `f32`, so keeping `i16` changes no output.
#[inline]
pub fn pcm(s: i16) -> f32 {
    (s as f32 / i16::MAX as f32).max(-1.0)
}

/// −1..1 samples as [`Pcm`], rounded: exact for what [`pcm`] gave.
pub fn to_pcm(x: &[f32]) -> Pcm {
    x.iter()
        .map(|&v| (v.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16)
        .collect()
}

/// Velocity at and above which a hit plays the hard layer.
pub const HARD_LAYER_FROM: f32 = 0.6;

/// One recorded hit.
pub struct Buffer {
    pub data: Pcm,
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
    /// Each layer's level-matching gain, if known in advance (see
    /// [`instrument_level`]); otherwise `Engine::load_samples` works it out.
    levels: Vec<Option<f32>>,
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

const LANES: usize = Lane::ALL.len();

/// A kit: for each lane and velocity layer, its round robins.
pub struct SampleKit {
    pub name: String,
    hits: [[Vec<usize>; 2]; LANES],
    next: [[usize; 2]; LANES],
}

#[derive(Default)]
pub struct SampleBank {
    pub(crate) buffers: Vec<Buffer>,
    kits: Vec<SampleKit>,
    pub(crate) instruments: Vec<SampledInst>,
    /// Recorded texture beds (`fx::BEDS`), on their way to the ambience.
    pub(crate) beds: Vec<BedData>,
}

/// A recorded texture bed as handed over: its name in `fx::BEDS`, rate,
/// left and right frames, and RMS if known.
pub(crate) struct BedData {
    pub name: String,
    pub rate: f32,
    pub left: Pcm,
    pub right: Pcm,
    pub rms: Option<f32>,
}

impl SampleBank {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a recorded texture bed (docs/PLAN2.md I4): `name` from
    /// `fx::BEDS`, stereo frames at `rate` (pass the same buffer twice for
    /// mono), and its RMS if known (otherwise it is measured on loading).
    /// A one-shot's variant comes the same way: `name` is `shot:<kind>`
    /// (`fx::SHOTS`), `left` the recording and `right` empty.
    pub fn add_bed(&mut self, name: &str, rate: f32, left: Pcm, right: Pcm, rms: Option<f32>) {
        self.beds.push(BedData {
            name: name.to_string(),
            rate,
            left,
            right,
            rms,
        });
    }

    /// Take a recording added with `add_note_sample` back out, leaving it
    /// empty (for a loader that decodes beds the same way as notes).
    pub fn take_note_sample(&mut self, buffer: usize) -> Pcm {
        self.buffers
            .get_mut(buffer)
            .map(|b| std::mem::take(&mut b.data))
            .unwrap_or_default()
    }

    /// How many texture beds the bank carries.
    pub fn bed_count(&self) -> usize {
        self.beds.len()
    }

    /// Add an empty kit and return its index.
    pub fn add_kit(&mut self, name: &str) -> usize {
        self.kits.push(SampleKit {
            name: name.to_string(),
            hits: Default::default(),
            next: [[0; 2]; LANES],
        });
        self.kits.len() - 1
    }

    /// Add one round robin of `lane` at velocity `layer` (0 soft, 1 hard;
    /// higher counts as hard) to `kit`. `rate` is the buffer's sample rate.
    pub fn add(&mut self, kit: usize, lane: Lane, layer: u8, rate: f32, data: Pcm) {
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
            levels: vec![None; layers.len()],
        });
        self.instruments.len() - 1
    }

    /// Add a recording to the bank for zones to share. `rate` is its sample
    /// rate. Returns its buffer index.
    pub fn add_note_sample(&mut self, rate: f32, data: Pcm) -> usize {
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

    /// Move the melodic instruments of `from`, and the recordings they
    /// use, to the end of this bank. Its drum kits are dropped.
    pub(crate) fn append_instruments(&mut self, from: SampleBank) {
        let mut map = vec![usize::MAX; from.buffers.len()];
        let mut buffers: Vec<Option<Buffer>> = from.buffers.into_iter().map(Some).collect();
        for mut ins in from.instruments {
            for z in &mut ins.zones {
                if map[z.buffer] == usize::MAX {
                    if let Some(b) = buffers[z.buffer].take() {
                        self.buffers.push(b);
                        map[z.buffer] = self.buffers.len() - 1;
                    }
                }
                z.buffer = map[z.buffer];
            }
            self.instruments.push(ins);
        }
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

    /// Set the level-matching gain of `layer` of instrument `ins`, worked out
    /// in advance with [`instrument_level`] (`cargo xtask assets` stores it
    /// with the instrument), so loading needn't run the synth.
    pub fn set_level(&mut self, ins: usize, layer: u8, gain: f32) {
        self.instruments[ins].levels[layer as usize] = Some(gain);
    }

    /// The stored level-matching gain of `layer` of instrument `ins`.
    pub fn level(&self, ins: usize, layer: u8) -> Option<f32> {
        self.instruments[ins].levels[layer as usize]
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

    /// One of the instruments that stand in for `inst`, among the first
    /// `among` of the bank, if any: the `pick`-th of them, counting round.
    /// No allocation.
    pub fn instrument_for(&self, inst: Inst, pick: u32, among: usize) -> Option<usize> {
        let fits = |i: &&SampledInst| i.replaces == inst && !i.zones.is_empty();
        let first = &self.instruments[..among.min(self.instruments.len())];
        let n = first.iter().filter(fits).count();
        if n == 0 {
            return None;
        }
        let nth = pick as usize % n;
        first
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
        self.pick_note_from(ins, note, note, vel)
    }

    /// As `pick_note`, but the recording is the one for `from`, shifted to
    /// play `note`: with `from` above `note`, a higher recording slowed
    /// down (the "resample" trick).
    pub fn pick_note_from(
        &self,
        ins: usize,
        from: f32,
        note: f32,
        vel: f32,
    ) -> Option<(usize, f32)> {
        let (_, zone) = self.note_zone(ins, from, vel)?;
        Some((zone.buffer, note - zone.root))
    }

    /// The selected zone index and its decoded recording for offline probes.
    #[cfg(feature = "listening")]
    pub fn probe_note(&self, ins: usize, from: f32, vel: f32) -> Option<(usize, &Buffer)> {
        let (index, zone) = self.note_zone(ins, from, vel)?;
        Some((index, &self.buffers[zone.buffer]))
    }

    fn note_zone(&self, ins: usize, from: f32, vel: f32) -> Option<(usize, &Zone)> {
        let inst = &self.instruments[ins];
        let want = self.layer_for(ins, vel) as i32;
        let key = from.round().clamp(0.0, 127.0) as u8;
        // Rank by distance in keys, then by distance in layers.
        inst.zones.iter().enumerate().min_by_key(|(_, z)| {
            let off = if key < z.lo {
                z.lo - key
            } else {
                key.saturating_sub(z.hi)
            };
            off as u32 * 1000 + (want - z.layer as i32).unsigned_abs()
        })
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

    /// The first kit with samples for `lane`: hand percussion comes from
    /// whichever kit brought it, whatever kit the track plays.
    pub fn kit_with(&self, lane: Lane) -> Option<usize> {
        (0..self.kits.len()).find(|&k| self.has(k, lane))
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

/// The rate the synth is run at to match levels: the result hardly depends
/// on it (within 0.01 dB of 48 kHz), and it is a third of the work.
const LEVEL_RATE: f32 = 16_000.0;

/// The gain that matches velocity layer `layer` of instrument `ins` of
/// `bank` to the synthesized instrument it stands in for: at the layer's
/// middle velocity, the median over the layer's zones with roots within an
/// octave of the instrument's home register (middle C, or E2 for basses; or
/// all its zones, if none are) of the synth's level over the zone's, both
/// over their first 300 ms (a second for basses). It runs the synth for
/// each zone (about a millisecond each), so `cargo xtask assets` stores
/// the result with the instrument. It does not depend on the output rate.
pub fn instrument_level(bank: &SampleBank, ins: usize, layer: u8) -> f32 {
    let inst = bank.instrument(ins);
    // Bass notes ring longer, and a plucked one decays where the synth's
    // sustains: match them over a second, around E2.
    let bass = matches!(
        inst.replaces,
        Inst::RoundBass | Inst::SubBass | Inst::PluckBass
    );
    let (window_s, home) = if bass { (1.0, 40.0) } else { (0.3, 60.0) };
    let lows = bank.layer_velocities(ins);
    let lo = if layer == 0 {
        0.0
    } else {
        lows[layer as usize]
    };
    let hi = lows.get(layer as usize + 1).copied().unwrap_or(1.0);
    let vel = ((lo + hi) / 2.0).max(0.1);
    let level = |z: &Zone| {
        let b = &bank.buffers[z.buffer];
        let n = ((window_s * b.rate) as usize).max(1);
        let m = n.min(b.data.len());
        let rms = (b.data[..m].iter().map(|&s| pcm(s) * pcm(s)).sum::<f32>() / n as f32).sqrt()
            * b.gain
            * vel;
        (rms > 1e-6)
            .then(|| synth::note_rms(inst.replaces, z.root, vel, LEVEL_RATE, window_s) / rms)
    };
    let in_layer = || bank.zones(ins).iter().filter(|z| z.layer == layer);
    let mut ratios: Vec<f32> = in_layer()
        .filter(|z| (home - 12.0..=home + 12.0).contains(&z.root))
        .filter_map(level)
        .collect();
    if ratios.is_empty() {
        ratios = in_layer().filter_map(level).collect();
    }
    if ratios.is_empty() {
        return 1.0;
    }
    ratios.sort_by(f32::total_cmp);
    ratios[ratios.len() / 2]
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
                b.add(k, Lane::Snare, layer, 26_040.0, vec![0; 4]);
            }
        }
        b.add(k, Lane::Hat, 1, 26_040.0, vec![0; 4]);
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
        let soft = b.add_note_sample(26_040.0, vec![0; 4]);
        let hard = b.add_note_sample(26_040.0, vec![0; 4]);
        let high = b.add_note_sample(26_040.0, vec![0; 4]);
        b.add_zone(i, 48, 59, 0, soft, 52.0, 0.0);
        b.add_zone(i, 48, 59, 1, hard, 53.5, -6.0);
        b.add_zone(i, 60, 72, 1, high, 66.0, 0.0);
        assert_eq!(b.instrument_for(Inst::EPiano, 0, usize::MAX), Some(i));
        assert_eq!(b.instrument_for(Inst::Vibes, 0, usize::MAX), None);
        // A second stand-in: picks alternate between the two.
        let j = b.add_instrument("piano", Inst::EPiano, &[0.0], 0.1);
        assert_eq!(
            b.instrument_for(Inst::EPiano, 0, usize::MAX),
            Some(i),
            "no zones yet"
        );
        b.add_zone(j, 0, 127, 0, soft, 60.0, 0.0);
        assert_eq!(b.instrument_for(Inst::EPiano, 0, usize::MAX), Some(i));
        assert_eq!(b.instrument_for(Inst::EPiano, 1, usize::MAX), Some(j));
        assert_eq!(b.instrument_for(Inst::EPiano, 7, usize::MAX), Some(j));
        // Only the first one counts if `among` is 1.
        assert_eq!(b.instrument_for(Inst::EPiano, 7, 1), Some(i));
        assert_eq!(b.pick_note(i, 50.0, 0.3), Some((soft, -2.0)));
        assert_eq!(b.pick_note(i, 50.0, 0.8), Some((hard, -3.5)));
        assert_eq!(b.pick_note(i, 70.0, 0.9), Some((high, 4.0)));
        // From a higher recording: the high zone's, 6 semitones down.
        assert_eq!(b.pick_note_from(i, 62.0, 60.0, 0.9), Some((high, -6.0)));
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
