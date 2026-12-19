//! Offline C2 deep-house study. All comparisons share a score and mix.

use endless_lofi_core::fx::Plate;
use endless_lofi_core::rng::Rng;
use endless_lofi_core::synth::{hat, kick, shaker, snare, Bus, DrumKit, Inst, Kind, Voice};
use endless_lofi_core::theory::midi_to_hz;
use serde_json::json;
use std::fs;
use std::path::Path;

use crate::work_rhythm::RATE;
use crate::work_score::write_matched;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Stereo = [f32; 2];

const BPM: f64 = 112.0;
const BARS: usize = 32;
const SR: f32 = RATE as f32;
const HELD_GATE: f64 = 0.62;
const SHORT_GATE: f64 = 0.28;

fn frame(beat: f64) -> usize {
    (beat * 60.0 / BPM * f64::from(RATE)).round() as usize
}

fn add_voice(output: &mut [Stereo], start: usize, mut voice: Voice, gain: f32, pan: f32) {
    for [left, right] in &mut output[start..] {
        let x = voice.tick(SR) * gain;
        *left += x * (1.0 - pan);
        *right += x * (1.0 + pan);
        if voice.is_done() {
            break;
        }
    }
}

struct Note {
    instrument: Inst,
    midi: f32,
    beat: f64,
    gate: f64,
    gain: f32,
    pan: f32,
    cutoff: f32,
}

impl Note {
    fn play(self, output: &mut [Stereo], bus: Bus, seed: u64) {
        let start = frame(self.beat);
        let patch = self.instrument.preset();
        let kind = Kind::from_patch(&patch, &mut Rng::new(seed));
        let mut voice = Voice::new(
            kind,
            bus,
            midi_to_hz(self.midi),
            0.65,
            0,
            (frame(self.beat + self.gate) - start) as i64,
            0.0,
            patch.gain,
            seed,
        );
        voice.set_tone(self.cutoff, 0.0);
        add_voice(output, start, voice, self.gain, self.pan);
    }
}

fn harmony() -> Vec<Stereo> {
    let mut music = vec![[0.0; 2]; frame((BARS * 4) as f64)];
    for bar in 0..BARS {
        let beat = (bar * 4) as f64;
        // Dm9 and G13 keep F, A and E in place.
        let third_voice = if bar % 4 < 2 { 60.0 } else { 59.0 };
        let chord = [53.0, 57.0, third_voice, 64.0];
        let cutoff = 1150.0 + 850.0 * bar as f32 / (BARS - 1) as f32;
        for (i, midi) in chord.into_iter().enumerate() {
            let pan = (i as f32 - 1.5) * 0.15;
            let seed = (bar * 16 + i + 1) as u64;
            if bar % 2 == 0 {
                Note {
                    instrument: Inst::JunoPad,
                    midi,
                    beat: beat + 0.07,
                    gate: 7.7,
                    gain: 0.065,
                    pan,
                    cutoff: 1350.0,
                }
                .play(&mut music, Bus::Pad, seed);
            }
            let reply = if bar % 2 == 0 { 2.5 } else { 3.25 };
            for (position, gain) in [(0.75, 0.135), (reply, 0.082)] {
                Note {
                    instrument: Inst::Wurli,
                    midi,
                    beat: beat + position + i as f64 * 0.011,
                    gate: 0.36,
                    gain,
                    pan,
                    cutoff,
                }
                .play(&mut music, Bus::Keys, seed);
            }
        }
    }
    let mut plate = Plate::new(SR);
    plate.set_decay(1.6);
    for sample in &mut music {
        let wet = plate.process(*sample);
        sample[0] += 0.13 * wet[0];
        sample[1] += 0.13 * wet[1];
    }
    music
}

fn bass(gate: f64, len: usize) -> Vec<Stereo> {
    let mut output = vec![[0.0; 2]; len];
    for beat in 0..BARS * 4 {
        let root = if beat / 4 % 4 < 2 { 38.0 } else { 31.0 };
        Note {
            instrument: Inst::LadderBass,
            midi: root,
            beat: beat as f64 + 0.5,
            gate,
            gain: 0.23,
            pan: 0.0,
            cutoff: 760.0,
        }
        .play(&mut output, Bus::Bass, (beat + 1) as u64);
    }
    output
}

fn drums(thin_hats: bool, len: usize) -> Vec<Stereo> {
    let mut output = vec![[0.0; 2]; len];
    let kit = DrumKit {
        kick_hz: 55.0,
        kick_decay: 0.23,
        kick_click: 0.12,
        ..Default::default()
    };
    for beat in 0..BARS * 4 {
        let bar = beat / 4;
        let hat_gain = if thin_hats && (16..24).contains(&bar) && beat % 2 == 1 {
            0.0
        } else {
            0.115
        };
        let snare_gain = if beat % 2 == 1 { 0.045 } else { 0.0 };
        for (i, (kind, offset, gain)) in [
            (kick(&kit), 0.0, 0.44),
            (hat(&kit), 0.5, hat_gain),
            (snare(&kit), 0.022, snare_gain),
            (shaker(), 0.76, 0.035),
        ]
        .into_iter()
        .enumerate()
        {
            let voice = Voice::new(
                kind,
                Bus::Drums,
                0.0,
                1.0,
                0,
                SR as i64,
                0.0,
                1.0,
                (beat * 4 + i + 1) as u64,
            );
            add_voice(&mut output, frame(beat as f64 + offset), voice, gain, 0.0);
        }
    }
    output
}

fn mix(keys: &[Stereo], bass: &[Stereo], drums: &[Stereo]) -> Vec<f32> {
    let frames = keys.len();
    keys.iter()
        .zip(bass)
        .zip(drums)
        .enumerate()
        .flat_map(|(i, ((keys, bass), drums))| {
            let fade = ((frames - i) as f32 / (SR * 0.4)).min(1.0);
            [
                ((keys[0] + bass[0] + drums[0]) * 1.1).tanh() * fade,
                ((keys[1] + bass[1] + drums[1]) * 1.1).tanh() * fade,
            ]
        })
        .collect()
}

// Relative dry-bass energy during the first 50 ms of each kick.
fn overlap_db(bass: &[Stereo]) -> f64 {
    let window = (0.05 * SR) as usize;
    let energy = |start: usize| {
        bass[start..start + window]
            .iter()
            .map(|sample| f64::from(sample[0]).powi(2))
            .sum::<f64>()
    };
    let (mut overlap, mut offbeat) = (0.0, 0.0);
    for beat in 0..BARS * 4 - 1 {
        overlap += energy(frame(beat as f64 + 1.0));
        offbeat += energy(frame(beat as f64 + 0.6));
    }
    10.0 * (overlap / offbeat).max(1e-12).log10()
}

pub fn run(args: &[String]) -> Result<()> {
    let [out] = args else {
        return Err("usage: cargo xtask focus-study OUT".into());
    };
    let out = Path::new(out);
    fs::create_dir(out)?;
    let keys = harmony();
    let held = bass(HELD_GATE, keys.len());
    let short = bass(SHORT_GATE, keys.len());
    let steady = drums(false, keys.len());
    let thin = drums(true, keys.len());
    let mut clips = [
        ("held-bass", mix(&keys, &held, &steady)),
        ("short-bass", mix(&keys, &short, &steady)),
        ("thin-hats", mix(&keys, &short, &thin)),
    ];
    let (target, levels) = write_matched(out, &mut clips)?;
    let manifest = json!({
        "bpm": BPM, "bars": BARS, "frames": keys.len(), "sample_rate_hz": RATE,
        "short_bass_gate_beats": SHORT_GATE, "held_bass_gate_beats": HELD_GATE,
        "dry_bass_kick_db": { "held": overlap_db(&held), "short": overlap_db(&short) },
        "thin_hats_bars_inclusive": [17, 24], "target_lufs": target, "levels": levels,
    });
    fs::write(
        out.join("study.json"),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    Ok(())
}
