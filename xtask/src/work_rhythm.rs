//! Developer-only PLAN4 B1 fixture. All three performances share a score.

use endless_lofi_assets::{decode_as, Kit, DRUMS};
use endless_lofi_core::drums::Lane;
use endless_lofi_core::groove::TEMPLATES;
use endless_lofi_core::rng::Rng;
use endless_lofi_core::synth::{Bus, Inst, Kind, Voice};
use endless_lofi_core::theory::midi_to_hz;
use hound::{SampleFormat, WavSpec, WavWriter};
use serde_json::{json, Value};
use std::error::Error;
use std::fs;
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub(crate) const RATE: u32 = 44_100;
pub(crate) const BPM: f64 = 84.0;
const STEPS: usize = 32;
const REPEATS: usize = 4;
const KIT: &str = "virtuosity";
const TEMPLATE: &str = "drummer3/session2/25";
const TAKE: &str = "drummer3/session1/7_rock_105_beat_4-4.mid";
const TAKE_SHA: &str = "5285774821399cdf7a8c021e8de906a1367afd9230fa96f81ddd42351ee0b172";
const TAKE_FIRST_BAR: u32 = 9;
const TAKE_PPQ: f64 = 480.0;
// The eight kick and snare offsets from the nearest 16th, in MIDI ticks,
// and their original velocities. See docs/WORK4.md for source and adaptation.
const TAKE_HITS: [(i32, u8); 8] = [
    (4, 78),
    (13, 124),
    (13, 62),
    (28, 120),
    (24, 60),
    (22, 118),
    (30, 67),
    (29, 119),
];
const SCORE: [(usize, Lane); 8] = [
    (0, Lane::Kick),
    (4, Lane::Snare),
    (10, Lane::Kick),
    (12, Lane::Snare),
    (16, Lane::Kick),
    (20, Lane::Snare),
    (26, Lane::Kick),
    (28, Lane::Snare),
];

#[derive(Clone, Copy)]
pub(crate) enum Feel {
    Straight,
    Template,
    Played,
}

impl Feel {
    const ALL: [Self; 3] = [Self::Straight, Self::Template, Self::Played];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Straight => "straight",
            Self::Template => "groove-midi",
            Self::Played => "hand-played",
        }
    }

    fn timing(self) -> Result<[(f64, f32); 8]> {
        match self {
            Self::Straight => Ok([(0.0, 1.0); 8]),
            Self::Template => {
                let t = TEMPLATES
                    .iter()
                    .find(|t| t.id == TEMPLATE)
                    .ok_or("missing B1 template")?;
                let mut hits = [(0.0, 0.0); 8];
                for ((offset, vel), (step, lane)) in hits.iter_mut().zip(SCORE) {
                    *offset = f64::from(t.deviation(lane, step as u32)) * 0.001;
                    *vel = t
                        .velocity(lane, step as u32)
                        .ok_or("B1 step missing in template")?;
                }
                Ok(hits)
            }
            Self::Played => {
                let mut hits = [(0.0, 0.0); 8];
                for (i, ((offset, vel), (ticks, midi_vel))) in
                    hits.iter_mut().zip(TAKE_HITS).enumerate()
                {
                    let lane_max = TAKE_HITS
                        .iter()
                        .zip(SCORE)
                        .filter(|(_, (_, lane))| *lane == SCORE[i].1)
                        .map(|((_, velocity), _)| *velocity)
                        .max()
                        .expect("the lane has this hit");
                    *offset = f64::from(ticks) / TAKE_PPQ * 60.0 / BPM;
                    *vel = f32::from(midi_vel) / f32::from(lane_max);
                }
                Ok(hits)
            }
        }
    }
}

pub(crate) fn frames(seconds: f64) -> usize {
    (seconds * f64::from(RATE)).round() as usize
}

pub(crate) fn step_time(step: usize) -> f64 {
    step as f64 * 15.0 / BPM
}

#[derive(Clone, Copy)]
pub(crate) struct Drum {
    step: usize,
    lane: Lane,
    start: usize,
    accent: f32,
}

pub(crate) fn drum_score(feel: Feel) -> Result<[Drum; 8]> {
    let offsets = feel.timing()?;
    // Align the first kick across takes and keep all the relative offsets.
    let origin = offsets[0].0;
    Ok(std::array::from_fn(|i| {
        let (step, lane) = SCORE[i];
        let (offset, accent) = offsets[i];
        Drum {
            step,
            lane,
            start: frames(step_time(step) + offset - origin),
            accent,
        }
    }))
}

#[derive(Clone, Copy, PartialEq, serde::Serialize)]
pub(crate) struct Bass {
    pub(crate) midi: u8,
    pub(crate) start: usize,
    pub(crate) release: usize,
    pub(crate) end: usize,
    next_kick: usize,
    velocity: f32,
}

impl Bass {
    pub(crate) fn offset(&mut self, frames: usize) {
        self.start += frames;
        self.release += frames;
        self.end += frames;
        self.next_kick += frames;
    }
}

pub(crate) fn bass_score(drums: &[Drum; 8], period: usize) -> Vec<Bass> {
    let kicks: Vec<_> = drums
        .iter()
        .filter(|hit| hit.lane == Lane::Kick)
        .map(|hit| hit.start)
        .chain([period])
        .collect();
    let mut notes: Vec<_> = kicks[..4]
        .iter()
        .zip([0.60, 0.53, 0.58, 0.51])
        .map(|(&kick, velocity)| (kick + frames(0.026), 38, velocity))
        .collect();
    // C2 is an eighth-note pickup into the second bar's D2 downbeat.
    notes.insert(2, (kicks[2] - frames(step_time(2)), 36, 0.44));
    notes
        .iter()
        .enumerate()
        .map(|(i, &(start, midi, velocity))| {
            let next_kick = *kicks
                .iter()
                .find(|&&kick| kick > start)
                .expect("next loop kick");
            let next_bass = notes.get(i + 1).map_or(period, |next| next.0);
            let end = next_kick.min(next_bass);
            Bass {
                midi,
                start,
                end,
                next_kick,
                velocity,
                release: end - frames(0.225),
            }
        })
        .collect()
}

fn render_drum(kit: &Kit<i16>, hit: Drum, output: &mut [f32]) -> Result<()> {
    let pcm = kit
        .hits
        .iter()
        .find(|h| h.lane == hit.lane as u8 && h.layer == 1)
        .and_then(|h| h.round_robins.first())
        .ok_or("missing hard B1 drum sample")?;
    let kind = Kind::recorded_note(0, kit.rate as f32, RATE as f32, 0.0, 0.02);
    let voice_gain = if hit.lane == Lane::Kick { 0.74 } else { 0.50 };
    let mut voice = Voice::new(
        kind,
        Bus::Drums,
        0.0,
        hit.accent,
        0,
        i64::MAX,
        0.0,
        voice_gain,
        1,
    );
    let len = output.len();
    for frame in hit.start.. {
        let x = voice.tick_sample(RATE as f32, pcm);
        if voice.is_done() {
            break;
        }
        output[frame % len] += x;
    }
    Ok(())
}

pub(crate) fn bass_voice(midi: f32, velocity: f32, gate: usize) -> Voice {
    let patch = Inst::SubBass.patch(&mut Rng::new(1));
    let kind = Kind::from_patch(&patch, &mut Rng::new(2));
    Voice::new(
        kind,
        Bus::Bass,
        midi_to_hz(midi),
        velocity,
        0,
        gate as i64,
        0.0,
        patch.gain * 0.55,
        3,
    )
}

pub(crate) fn render_bass(note: &Bass, output: &mut [f32]) {
    let mut voice = bass_voice(
        f32::from(note.midi),
        note.velocity,
        note.release - note.start,
    );
    let len = output.len();
    let taper = frames(0.018);
    for frame in note.start..note.end {
        // Close the residual release smoothly before the next bass or kick.
        let t = ((note.end - 1 - frame).min(taper)) as f32 / taper as f32;
        let edge = t * t * (3.0 - 2.0 * t);
        output[frame % len] += voice.tick(RATE as f32) * edge;
    }
}

struct Performance {
    name: &'static str,
    kick: Vec<f32>,
    snare: Vec<f32>,
    bass: Vec<f32>,
    timing: Value,
}

impl Performance {
    fn mix(&self, frame: usize) -> f32 {
        self.kick[frame] + self.snare[frame] + self.bass[frame]
    }
}

pub(crate) fn render_drums(drums: &[Drum; 8], period: usize) -> Result<(Vec<f32>, Vec<f32>)> {
    let kits = decode_as(DRUMS, |pcm| pcm)?;
    let kit = kits
        .iter()
        .find(|kit| kit.name == KIT)
        .ok_or("missing B1 drum kit")?;
    let mut kick = vec![0.0; period];
    let mut snare = vec![0.0; period];
    for &hit in drums {
        let bus = if hit.lane == Lane::Kick {
            &mut kick
        } else {
            &mut snare
        };
        render_drum(kit, hit, bus)?;
    }
    Ok((kick, snare))
}

fn performance(feel: Feel, period: usize) -> Result<Performance> {
    let drums = drum_score(feel)?;
    let notes = bass_score(&drums, period);
    let (kick, snare) = render_drums(&drums, period)?;
    let mut bass = vec![0.0; period];
    for note in &notes {
        render_bass(note, &mut bass);
    }
    let timing = json!({
        "name": feel.name(),
        "drums": drums.map(|d| json!({"part": format!("{:?}", d.lane).to_lowercase(),
            "step": d.step, "start_frame": d.start, "relative_velocity": d.accent})),
        "bass": notes.iter().map(|n| json!({
            "midi": n.midi, "start_frame": n.start, "release_frame": n.release,
            "end_frame": n.end, "next_kick_frame": n.next_kick, "velocity": n.velocity,
        })).collect::<Vec<_>>(),
    });
    Ok(Performance {
        name: feel.name(),
        kick,
        snare,
        bass,
        timing,
    })
}

fn write_wav(path: &Path, samples: impl Iterator<Item = f32>) -> Result<()> {
    let spec = WavSpec {
        channels: 2,
        sample_rate: RATE,
        bits_per_sample: 32,
        sample_format: SampleFormat::Float,
    };
    let mut wav = WavWriter::create(path, spec)?;
    for x in samples {
        if !x.is_finite() {
            return Err("non-finite B1 output".into());
        }
        wav.write_sample(x)?;
        wav.write_sample(x)?;
    }
    wav.finalize()?;
    Ok(())
}

pub fn run(args: &[String]) -> Result<()> {
    let [out] = args else {
        return Err("cargo xtask work-rhythm OUT".into());
    };
    let folder = Path::new(out);
    let period = frames(step_time(STEPS));
    let performances = Feel::ALL
        .into_iter()
        .map(|feel| performance(feel, period))
        .collect::<Result<Vec<_>>>()?;
    let peak = performances
        .iter()
        .flat_map(|p| (0..period).map(|i| p.mix(i).abs()))
        .fold(0.0f32, f32::max);
    let gain = (0.8 / peak).min(1.0);
    fs::create_dir(folder)?;
    for p in &performances {
        let path = folder.join(p.name);
        fs::create_dir(&path)?;
        for (name, stem) in [("kick", &p.kick), ("snare", &p.snare), ("bass", &p.bass)] {
            write_wav(
                &path.join(format!("{name}.wav")),
                stem.iter().map(|x| gain * x),
            )?;
        }
        write_wav(&path.join("loop.wav"), (0..period).map(|i| gain * p.mix(i)))?;
        let length = period * REPEATS;
        let edge = frames(0.008);
        write_wav(
            &path.join("preview.wav"),
            (0..length).map(|i| {
                let fade = i.min(length - 1 - i).min(edge) as f32 / edge as f32;
                gain * p.mix(i % period) * fade
            }),
        )?;
    }
    let manifest = json!({
        "schema": 1, "bpm": BPM, "sample_rate_hz": RATE, "loop_frames": period,
        "preview_repeats": REPEATS, "gain": gain, "kit": KIT, "drums_sha256": crate::listening::sha256(DRUMS)?,
        "drum_layer": 1, "round_robin": 0, "bass_patch": Inst::SubBass.name(), "bass_patch_seed": 1,
        "template": TEMPLATE, "hand_played": {
            "file": TAKE, "sha256": TAKE_SHA, "first_bar": TAKE_FIRST_BAR, "ticks_per_quarter": TAKE_PPQ,
            "offset_ticks_and_velocity": TAKE_HITS,
        },
        "performances": performances.iter().map(|p| &p.timing).collect::<Vec<_>>(),
    });
    let mut json = serde_json::to_string_pretty(&manifest)?;
    json.push('\n');
    fs::write(folder.join("rhythm.json"), json)?;
    println!(
        "{}: three two-bar Work loops at {BPM} BPM",
        folder.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_takes_keep_the_score_and_clear_the_next_kick() {
        let period = frames(step_time(STEPS));
        assert_eq!(period, 252_000);
        let mut schedules = Vec::new();
        for feel in Feel::ALL {
            let drums = drum_score(feel).unwrap();
            assert_eq!(drums[0].start, 0);
            assert!(drums.windows(2).all(|pair| pair[0].start < pair[1].start));
            assert_eq!(drums.map(|d| (d.step, d.lane)), SCORE);
            let bass = bass_score(&drums, period);
            assert_eq!(
                bass.iter().map(|note| note.midi).collect::<Vec<_>>(),
                [38, 38, 36, 38, 38]
            );
            for n in bass {
                assert!(n.start < n.release && n.release < n.end && n.end <= n.next_kick);
            }
            schedules.push(drums.map(|hit| hit.start));
        }
        assert_ne!(schedules[0], schedules[1]);
        assert_ne!(schedules[1], schedules[2]);
    }
}
