//! Framewise renderer for the beatless score.

use super::{smooth, Layer, SleepScore, CUTOFF_HZ, DURATION_S, EXIT_S, OVERLAP_S, WIND_DOWN_S};
use crate::fx::{MovingLowpass, Plate};
use crate::rng::Rng;
use crate::synth::{Bus, Inst, Kind, Voice};
use crate::theory::midi_to_hz;

struct Swell {
    voice: Voice,
    start_frame: u64,
    gate: f32,
}

struct LayerPlayer {
    layer: Layer,
    instrument: Inst,
    seed: u64,
    next_s: u32,
    cycle: u64,
    previous: Option<Swell>,
    current: Option<Swell>,
}

impl LayerPlayer {
    fn new(layer: Layer, instrument: Inst, seed: u64) -> Self {
        Self {
            layer,
            instrument,
            seed,
            next_s: layer.start_s,
            cycle: 0,
            previous: None,
            current: None,
        }
    }

    fn mix(&mut self, frame: u64, sr: f32, moving: bool, out: &mut [f32; 2]) {
        let start = frame_at(self.next_s, sr);
        if frame == start {
            let period = self.layer.period_at(self.next_s, moving);
            let gate = (period as f32 + OVERLAP_S) * sr;
            let patch = self.instrument.preset();
            let salt = self.seed.wrapping_add(self.cycle);
            let kind = Kind::from_patch(&patch, &mut Rng::new(salt));
            let pitch = self.layer.pitches[self.cycle as usize % self.layer.pitches.len()];
            let voice = Voice::new(
                kind,
                Bus::Pad,
                midi_to_hz(pitch),
                0.55,
                0,
                gate as i64,
                self.layer.pan,
                patch.gain,
                salt,
            );
            self.previous = self.current.take();
            self.current = Some(Swell {
                voice,
                start_frame: start,
                gate,
            });
            self.next_s += period;
            self.cycle += 1;
        }

        let overlap = OVERLAP_S * sr;
        for slot in [&mut self.previous, &mut self.current] {
            if let Some(swell) = slot {
                let elapsed = frame - swell.start_frame;
                if elapsed >= swell.gate as u64 {
                    *slot = None;
                } else {
                    let t = elapsed as f32;
                    let env = smooth((t / overlap).min((swell.gate - t) / overlap));
                    let x = swell.voice.tick(sr) * self.layer.gain * env;
                    let [left, right] = swell.voice.pan_gains();
                    out[0] += left * x;
                    out[1] += right * x;
                }
            }
        }
    }
}

fn frame_at(seconds: u32, sr: f32) -> u64 {
    (f64::from(seconds) * f64::from(sr)).round() as u64
}

/// The live voices and filter for one score, without owning the plate.
struct SleepTrack {
    layers: [LayerPlayer; 3],
    filter: MovingLowpass,
    sr: f32,
    moving: bool,
    position: u64,
    frames: u64,
}

impl SleepTrack {
    fn new(sr: f32, seed: u64, score: &SleepScore, moving: bool) -> Self {
        let [first, second, third] = score.layers;
        Self {
            layers: [
                LayerPlayer::new(first, Inst::JunoPad, seed ^ 72),
                LayerPlayer::new(second, Inst::JunoPad, seed ^ 87),
                LayerPlayer::new(third, Inst::WarmPad, seed ^ 98),
            ],
            filter: MovingLowpass::new(sr, CUTOFF_HZ.0),
            sr,
            moving,
            position: 0,
            frames: frame_at(DURATION_S, sr),
        }
    }

    fn render(&mut self, plate: &mut Plate) -> Option<[f32; 2]> {
        if self.position >= self.frames {
            return None;
        }
        let sr = self.sr;
        let frame = self.position;
        let t = frame as f32 / sr;
        let [first, second, third] = &mut self.layers;
        let mut bed = [0.0; 2];
        first.mix(frame, sr, self.moving, &mut bed);
        second.mix(frame, sr, self.moving, &mut bed);
        let mut upper = [0.0; 2];
        third.mix(frame, sr, self.moving, &mut upper);
        let dry = [bed[0] + upper[0], bed[1] + upper[1]];
        let wet = plate.process(dry);
        if self.moving && frame % 256 == 0 {
            let (start, end) = WIND_DOWN_S;
            let fraction = smooth((t - start) / (end - start));
            let cutoff = CUTOFF_HZ.0 * (CUTOFF_HZ.1 / CUTOFF_HZ.0).powf(fraction);
            self.filter.set(sr, cutoff, 0.707);
        }
        let sample = self
            .filter
            .process([dry[0] + 0.24 * wet[0], dry[1] + 0.24 * wet[1]]);
        let fade = smooth((self.frames as f32 / sr - t) / EXIT_S);
        self.position += 1;
        Some(sample.map(|x| x * fade))
    }
}

/// Renders one sixteen-minute score using a dedicated plate.
pub struct SleepRenderer {
    track: SleepTrack,
    plate: Plate,
}

impl SleepRenderer {
    pub fn new(sr: f32, seed: u64, score: &SleepScore, moving: bool) -> Self {
        let mut plate = Plate::new(sr);
        plate.set_decay(4.5);
        Self {
            track: SleepTrack::new(sr, seed, score, moving),
            plate,
        }
    }
}

impl Iterator for SleepRenderer {
    type Item = [f32; 2];

    fn next(&mut self) -> Option<Self::Item> {
        self.track.render(&mut self.plate)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let frames = (self.track.frames - self.track.position) as usize;
        (frames, Some(frames))
    }
}
