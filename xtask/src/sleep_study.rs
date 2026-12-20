//! Beatless C3 study with independently overlapping pad layers.

use crate::work_rhythm::RATE;
use crate::work_score::write_matched_at;
use endless_lofi_core::fx::{MovingLowpass, Plate};
use endless_lofi_core::rng::Rng;
use endless_lofi_core::synth::{Bus, Inst, Kind, Voice};
use endless_lofi_core::theory::midi_to_hz;
use serde_json::json;
use std::fs;
use std::path::Path;

pub mod form;

const SR: f32 = RATE as f32;
const SECONDS: u32 = 152;
const OVERLAP_S: f32 = 18.0;
const WIND_DOWN_S: (f32, f32) = (32.0, 128.0);
const CUTOFF_HZ: (f32, f32) = (1700.0, 600.0);

#[derive(Clone, Copy)]
struct Layer {
    period_s: u32,
    start_s: u32,
    pitches: [f32; 2],
    gain: f32,
    pan: f32,
}

const LAYERS: [Layer; 3] = [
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

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn play_layer(
    output: &mut [[f32; 2]],
    layer: Layer,
    inst: Inst,
    seed: u64,
    extra_seconds: impl Fn(u32) -> u32,
) -> Vec<u32> {
    let seconds = (output.len() / RATE as usize) as u32;
    let overlap = OVERLAP_S * SR;
    let patch = inst.preset();
    let mut starts = Vec::new();
    let mut at = layer.start_s;
    while at < seconds {
        let cycle = starts.len();
        let period = layer.period_s + extra_seconds(at);
        let gate = (period as f32 + OVERLAP_S) * SR;
        starts.push(at);
        let salt = seed.wrapping_add(cycle as u64);
        let kind = Kind::from_patch(&patch, &mut Rng::new(salt));
        let note = layer.pitches[cycle % layer.pitches.len()];
        let mut voice = Voice::new(
            kind,
            Bus::Pad,
            midi_to_hz(note),
            0.55,
            0,
            gate as i64,
            layer.pan,
            patch.gain,
            salt,
        );
        let start = (at * RATE) as usize;
        for (frame, sample) in output[start..].iter_mut().take(gate as usize).enumerate() {
            let t = frame as f32;
            let swell = smooth((t / overlap).min((gate - t) / overlap));
            let x = voice.tick(SR) * layer.gain * swell;
            let [left, right] = voice.pan_gains();
            sample[0] += left * x;
            sample[1] += right * x;
        }
        at += period;
    }
    starts
}

fn mix(
    chords: &[[f32; 2]],
    upper: &[[f32; 2]],
    wind_down: Option<(f32, f32)>,
    exit_s: f32,
) -> Vec<f32> {
    let mut plate = Plate::new(SR);
    plate.set_decay(4.5);
    let mut filter = MovingLowpass::new(SR, CUTOFF_HZ.0);
    let seconds = chords.len() as f32 / SR;
    chords
        .iter()
        .zip(upper)
        .enumerate()
        .flat_map(|(i, (bed, colour))| {
            let t = i as f32 / SR;
            let dry = [bed[0] + colour[0], bed[1] + colour[1]];
            let wet = plate.process(dry);
            if let Some((start, end)) = wind_down.filter(|_| i % 256 == 0) {
                let fraction = smooth((t - start) / (end - start));
                let cutoff = CUTOFF_HZ.0 * (CUTOFF_HZ.1 / CUTOFF_HZ.0).powf(fraction);
                filter.set(SR, cutoff, 0.707);
            }
            let frame = filter.process([dry[0] + 0.24 * wet[0], dry[1] + 0.24 * wet[1]]);
            let end = smooth((seconds - t) / exit_s);
            frame.map(|x| x * end)
        })
        .collect()
}

pub fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let [out] = args else {
        return Err("usage: cargo xtask sleep-study OUT".into());
    };
    let out = Path::new(out);
    fs::create_dir(out)?;
    let frames = (SECONDS * RATE) as usize;
    let empty = || vec![[0.0; 2]; frames];
    let mut bed = empty();
    let mut vowel = empty();
    let mut warm = empty();
    play_layer(&mut bed, LAYERS[0], Inst::JunoPad, 72, |_| 0);
    play_layer(&mut bed, LAYERS[1], Inst::JunoPad, 87, |_| 0);
    play_layer(&mut vowel, LAYERS[2], Inst::VowelPad, 98, |_| 0);
    play_layer(&mut warm, LAYERS[2], Inst::WarmPad, 98, |_| 0);
    let mut clips = [
        ("vowel", mix(&bed, &vowel, None, 12.0)),
        ("warm", mix(&bed, &warm, None, 12.0)),
        ("wind-down", mix(&bed, &warm, Some(WIND_DOWN_S), 12.0)),
    ];
    let (target, levels) = write_matched_at(out, &mut clips, -20.0)?;
    let report = json!({
        "seconds": SECONDS, "frames": frames, "sample_rate_hz": RATE,
        "periods_s": LAYERS.each_ref().map(|layer| layer.period_s),
        "overlap_s": OVERLAP_S,
        "wind_down_s": [WIND_DOWN_S.0, WIND_DOWN_S.1],
        "cutoff_hz": [CUTOFF_HZ.0, CUTOFF_HZ.1],
        "target_lufs": target, "levels": levels,
    });
    fs::write(
        out.join("study.json"),
        serde_json::to_string_pretty(&report)? + "\n",
    )?;
    Ok(())
}
