//! Offline C2 deep-house study. All comparisons share a score and mix.

use endless_lofi_core::focus::{bass_root, chord_notes, BASS_GATE_BEATS};
use endless_lofi_core::fx::Plate;
use endless_lofi_core::rng::Rng;
use endless_lofi_core::synth::{hat, kick, shaker, snare, Bus, DrumKit, Inst, Kind, Voice};
use endless_lofi_core::theory::midi_to_hz;
use serde_json::json;
use std::fs;
use std::path::Path;

use crate::work_rhythm::RATE;
use crate::work_score::write_matched;

pub mod form;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Stereo = [f32; 2];

const BPM: f64 = 112.0;
const BARS: usize = 32;
const SR: f32 = RATE as f32;
const HELD_GATE: f64 = 0.62;

#[derive(Clone, Copy)]
pub(crate) struct Pulse {
    pub(crate) bpm: f64,
    pub(crate) bars: usize,
}

const STUDY: Pulse = Pulse {
    bpm: BPM,
    bars: BARS,
};

impl Pulse {
    pub(crate) fn frame(self, beat: f64) -> usize {
        (beat * 60.0 / self.bpm * f64::from(RATE)).round() as usize
    }

    fn beats(self) -> usize {
        self.bars * 4
    }

    pub(crate) fn frames(self) -> usize {
        self.frame(self.beats() as f64)
    }
}

pub(crate) fn add_voice(
    output: &mut [Stereo],
    start: usize,
    mut voice: Voice,
    gain: f32,
    pan: f32,
) {
    for [left, right] in &mut output[start..] {
        let x = voice.tick(SR) * gain;
        *left += x * (1.0 - pan);
        *right += x * (1.0 + pan);
        if voice.is_done() {
            break;
        }
    }
}

pub(crate) struct Note {
    pub(crate) instrument: Inst,
    pub(crate) midi: f32,
    pub(crate) beat: f64,
    pub(crate) gate: f64,
    pub(crate) gain: f32,
    pub(crate) pan: f32,
    pub(crate) cutoff: f32,
}

impl Note {
    pub(crate) fn play(self, output: &mut [Stereo], bus: Bus, seed: u64, pulse: Pulse) {
        let start = pulse.frame(self.beat);
        let patch = self.instrument.preset();
        let kind = Kind::from_patch(&patch, &mut Rng::new(seed));
        let mut voice = Voice::new(
            kind,
            bus,
            midi_to_hz(self.midi),
            0.65,
            0,
            (pulse.frame(self.beat + self.gate) - start) as i64,
            0.0,
            patch.gain,
            seed,
        );
        voice.set_tone(self.cutoff, 0.0);
        add_voice(output, start, voice, self.gain, self.pan);
    }
}

fn harmony(pulse: Pulse, transpose: f32, cutoff_for_bar: impl Fn(usize) -> f32) -> Vec<Stereo> {
    let mut music = vec![[0.0; 2]; pulse.frames()];
    for bar in 0..pulse.bars {
        let beat = (bar * 4) as f64;
        let chord = chord_notes(bar);
        let cutoff = cutoff_for_bar(bar);
        for (i, pitch) in chord.into_iter().enumerate() {
            let midi = pitch + transpose;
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
                .play(&mut music, Bus::Pad, seed, pulse);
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
                .play(&mut music, Bus::Keys, seed, pulse);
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

fn bass(
    pulse: Pulse,
    gate: f64,
    transpose: f32,
    octave_reply: impl Fn(usize) -> bool,
) -> Vec<Stereo> {
    let mut output = vec![[0.0; 2]; pulse.frames()];
    for beat in 0..pulse.beats() {
        let root = bass_root(beat / 4);
        let reply = octave_reply(beat);
        Note {
            instrument: Inst::LadderBass,
            midi: root + transpose + if reply { 12.0 } else { 0.0 },
            beat: beat as f64 + 0.5,
            gate,
            gain: if reply { 0.17 } else { 0.23 },
            pan: 0.0,
            cutoff: 760.0,
        }
        .play(&mut output, Bus::Bass, (beat + 1) as u64, pulse);
    }
    output
}

fn drums(pulse: Pulse, thin_hats: bool) -> Vec<Stereo> {
    let mut output = vec![[0.0; 2]; pulse.frames()];
    let kit = DrumKit {
        kick_hz: 55.0,
        kick_decay: 0.23,
        kick_click: 0.12,
        ..Default::default()
    };
    for beat in 0..pulse.beats() {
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
            add_voice(
                &mut output,
                pulse.frame(beat as f64 + offset),
                voice,
                gain,
                0.0,
            );
        }
    }
    output
}

fn mix(keys: &[Stereo], bass: &[Stereo], drums: &[Stereo], fade_seconds: f32) -> Vec<f32> {
    let frames = keys.len();
    keys.iter()
        .zip(bass)
        .zip(drums)
        .enumerate()
        .flat_map(|(i, ((keys, bass), drums))| {
            let fade = ((frames - i) as f32 / (SR * fade_seconds)).min(1.0);
            [
                ((keys[0] + bass[0] + drums[0]) * 1.1).tanh() * fade,
                ((keys[1] + bass[1] + drums[1]) * 1.1).tanh() * fade,
            ]
        })
        .collect()
}

// Relative dry-bass energy during the first 50 ms of each kick.
fn overlap_db(bass: &[Stereo], pulse: Pulse) -> f64 {
    let window = (0.05 * SR) as usize;
    let energy = |start: usize| {
        bass[start..start + window]
            .iter()
            .map(|sample| f64::from(sample[0]).powi(2))
            .sum::<f64>()
    };
    let (mut overlap, mut offbeat) = (0.0, 0.0);
    for beat in 0..pulse.beats() - 1 {
        overlap += energy(pulse.frame(beat as f64 + 1.0));
        offbeat += energy(pulse.frame(beat as f64 + 0.6));
    }
    10.0 * (overlap / offbeat).max(1e-12).log10()
}

pub fn run(args: &[String]) -> Result<()> {
    let [out] = args else {
        return Err("usage: cargo xtask focus-study OUT".into());
    };
    let out = Path::new(out);
    fs::create_dir(out)?;
    let keys = harmony(STUDY, 0.0, |bar| {
        1150.0 + 850.0 * bar as f32 / (BARS - 1) as f32
    });
    let held = bass(STUDY, HELD_GATE, 0.0, |_| false);
    let short = bass(STUDY, BASS_GATE_BEATS, 0.0, |_| false);
    let steady = drums(STUDY, false);
    let thin = drums(STUDY, true);
    let mut clips = [
        ("held-bass", mix(&keys, &held, &steady, 0.4)),
        ("short-bass", mix(&keys, &short, &steady, 0.4)),
        ("thin-hats", mix(&keys, &short, &thin, 0.4)),
    ];
    let (target, levels) = write_matched(out, &mut clips)?;
    let manifest = json!({
        "bpm": BPM, "bars": BARS, "frames": keys.len(), "sample_rate_hz": RATE,
        "short_bass_gate_beats": BASS_GATE_BEATS, "held_bass_gate_beats": HELD_GATE,
        "dry_bass_kick_db": { "held": overlap_db(&held, STUDY), "short": overlap_db(&short, STUDY) },
        "thin_hats_bars_inclusive": [17, 24], "target_lufs": target, "levels": levels,
    });
    fs::write(
        out.join("study.json"),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    Ok(())
}
