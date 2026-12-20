//! Framewise renderer for the beatless score.

use super::{smooth, Layer, SleepScore, CUTOFF_HZ, DURATION_S, EXIT_S, OVERLAP_S, WIND_DOWN_S};
use crate::fx::{Biquad, MovingLowpass, Plate};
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
    next_frame: u64,
    cycle: u64,
    previous: Option<Swell>,
    current: Option<Swell>,
}

impl LayerPlayer {
    fn new(layer: Layer, instrument: Inst, seed: u64, sr: f32) -> Self {
        Self {
            layer,
            instrument,
            seed,
            next_s: layer.start_s,
            next_frame: frame_at(layer.start_s, sr),
            cycle: 0,
            previous: None,
            current: None,
        }
    }

    fn schedule_next(&mut self, period: u32, sr: f32) {
        self.next_s += period;
        self.next_frame = frame_at(self.next_s, sr);
        self.cycle += 1;
    }

    fn mix(&mut self, frame: u64, sr: f32, moving: bool, out: &mut [f32; 2]) {
        // A composition-only advance can skip entrances. Resume at the next
        // one without synthesizing the skipped notes.
        while self.next_frame < frame {
            let period = self.layer.period_at(self.next_s, moving);
            self.schedule_next(period, sr);
        }
        let start = self.next_frame;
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
            self.schedule_next(period, sr);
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
pub(crate) struct SleepTrack {
    layers: [LayerPlayer; 3],
    filter: MovingLowpass,
    side_hp: [Biquad; 2],
    sr: f32,
    moving: bool,
    frames: u64,
}

impl SleepTrack {
    pub(crate) fn new(sr: f32, seed: u64, score: &SleepScore, moving: bool) -> Self {
        let [first, second, third] = score.layers;
        Self {
            layers: [
                LayerPlayer::new(first, Inst::JunoPad, seed ^ 72, sr),
                LayerPlayer::new(second, Inst::JunoPad, seed ^ 87, sr),
                LayerPlayer::new(third, Inst::WarmPad, seed ^ 98, sr),
            ],
            filter: MovingLowpass::new(sr, CUTOFF_HZ.0),
            // Two stages keep the overlapping low pads centred while
            // leaving the upper pad and plate spread across the image.
            side_hp: [Biquad::highpass(sr, 235.0, 0.707); 2],
            sr,
            moving,
            frames: frame_at(DURATION_S, sr),
        }
    }

    pub(crate) fn clear_voices(&mut self) {
        for layer in &mut self.layers {
            layer.previous = None;
            layer.current = None;
        }
    }

    pub(crate) fn frames(&self) -> u64 {
        self.frames
    }

    pub(crate) fn narrow_bass(&mut self, [l, r]: [f32; 2]) -> [f32; 2] {
        let mid = 0.5 * (l + r);
        let side = self.side_hp[0].process(0.5 * (l - r));
        let side = self.side_hp[1].process(side);
        [mid + side, mid - side]
    }

    pub(crate) fn render(&mut self, frame: u64, plate: &mut Plate) -> [f32; 2] {
        if frame >= self.frames {
            return [0.0; 2];
        }
        let sr = self.sr;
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
        sample.map(|x| x * fade)
    }
}

#[cfg(feature = "listening")]
/// Renders one sixteen-minute score using a dedicated plate.
pub struct SleepRenderer {
    track: SleepTrack,
    plate: Plate,
    position: u64,
}

#[cfg(feature = "listening")]
impl SleepRenderer {
    pub fn new(sr: f32, seed: u64, score: &SleepScore, moving: bool) -> Self {
        let mut plate = Plate::new(sr);
        plate.set_decay(4.5);
        Self {
            track: SleepTrack::new(sr, seed, score, moving),
            plate,
            position: 0,
        }
    }
}

#[cfg(feature = "listening")]
impl Iterator for SleepRenderer {
    type Item = [f32; 2];

    fn next(&mut self) -> Option<Self::Item> {
        if self.position >= self.track.frames() {
            return None;
        }
        let frame = self.track.render(self.position, &mut self.plate);
        self.position += 1;
        Some(frame)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let frames = (self.track.frames() - self.position) as usize;
        (frames, Some(frames))
    }
}
