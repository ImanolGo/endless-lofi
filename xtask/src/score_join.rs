//! Developer-only re-performance of one Work loop join from the A2 trace.

use endless_lofi_core::rng::Rng;
use endless_lofi_core::synth::{Bus, Inst, Kind, Voice};
use endless_lofi_core::theory::midi_to_hz;
#[cfg(test)]
use endless_lofi_core::theory::Quality;
use hound::{SampleFormat, WavSpec, WavWriter};
use std::error::Error;
use std::fs;
use std::path::Path;

const RATE: u32 = 44_100;
#[cfg(test)]
const BEFORE: (i32, Quality) = (10, Quality::Dom13);
#[cfg(test)]
const AFTER: (i32, Quality) = (5, Quality::Min9);
const LOCAL: i32 = 62;
const COMMON: i32 = 60;
const RESOLUTION: i32 = 63;
const VERSIONS: [&str; 3] = ["local-voicing", "common-tone", "stepwise"];

#[cfg(test)]
fn tone((root, quality): (i32, Quality), note: i32) -> bool {
    quality
        .intervals()
        .iter()
        .any(|&iv| (note - root - iv).rem_euclid(12) == 0)
}

fn note(inst: Inst, midi: i32, delay: usize, gate: usize, velocity: f32, seed: u64) -> Voice {
    let patch = inst.patch(&mut Rng::new(seed));
    let kind = Kind::from_patch(&patch, &mut Rng::new(seed + 1));
    Voice::new(
        kind,
        Bus::Keys,
        midi_to_hz(midi as f32),
        velocity,
        delay as i64,
        gate as i64,
        0.0,
        patch.gain,
        seed + 2,
    )
}

fn render(variant: usize) -> Vec<f32> {
    let bar = (f64::from(RATE) * 240.0 / 88.0).round() as usize;
    let half = bar / 2;
    let step = bar / 16;
    let mut buffer = vec![0.0; bar * 4 + RATE as usize];
    let mut voices = Vec::new();
    for bar_index in 0..4 {
        let start = bar_index * bar;
        for (offset, bass, keys) in [(0, 46, [56, 60, 67]), (half, 41, [56, 63, 67])] {
            let at = start + offset;
            voices.push(note(Inst::SubBass, bass, at, half * 3 / 4, 0.20, 1));
            for midi in keys {
                voices.push(note(Inst::EPiano, midi, at, half * 3 / 4, 0.075, 2));
            }
        }
        let incoming = if variant == 1 { COMMON } else { LOCAL };
        voices.push(note(
            Inst::Vibes,
            incoming,
            start + half - step * 2,
            step * 9 / 5,
            0.32,
            3,
        ));
        if variant == 2 {
            voices.push(note(
                Inst::Vibes,
                RESOLUTION,
                start + half + step,
                step * 2,
                0.24,
                4,
            ));
        }
    }
    for sample in &mut buffer {
        for voice in &mut voices {
            *sample += voice.tick(RATE as f32);
        }
    }
    buffer
}

pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let [out] = args else {
        return Err("cargo xtask score-join OUT".into());
    };
    let folder = Path::new(out);
    fs::create_dir(folder)?;
    let renders: [Vec<f32>; 3] = std::array::from_fn(render);
    let peak = renders
        .iter()
        .flatten()
        .map(|x| x.abs())
        .fold(0.0f32, f32::max);
    let gain = (0.8 / peak).min(1.0);
    let spec = WavSpec {
        channels: 2,
        sample_rate: RATE,
        bits_per_sample: 32,
        sample_format: SampleFormat::Float,
    };
    for (name, samples) in VERSIONS.into_iter().zip(renders) {
        let mut wav = WavWriter::create(folder.join(format!("{name}.wav")), spec)?;
        for x in samples {
            wav.write_sample(gain * x)?;
            wav.write_sample(gain * x)?;
        }
        wav.finalize()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_tone_and_resolution_match_the_observed_chords() {
        assert!(tone(BEFORE, LOCAL) && !tone(AFTER, LOCAL));
        assert!(tone(BEFORE, COMMON) && tone(AFTER, COMMON));
        assert!((RESOLUTION - LOCAL).abs() <= 2 && tone(AFTER, RESOLUTION));
    }
}
