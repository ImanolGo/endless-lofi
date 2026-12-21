//! Offline C5 comparison over a shared D pedal and backbeat.

use crate::focus_study::{add_voice, Note, Pulse};
use crate::work_rhythm::RATE;
use crate::work_score::write_matched;
use endless_lofi_core::synth::{kick, shaker, snare, Bus, DrumKit, Inst, Voice};
use std::path::Path;

const PULSE: Pulse = Pulse {
    bpm: 112.0,
    bars: 16,
};

pub fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (seed, out, long) = match args {
        [seed, out] => (seed, out, false),
        [seed, out, flag] if flag == "--long" => (seed, out, true),
        _ => return Err("usage: cargo xtask energize-study SEED OUT [--long]".into()),
    };
    let pulse = if long {
        Pulse { bars: 128, ..PULSE }
    } else {
        PULSE
    };
    let seed: u64 = seed.parse()?;
    let out = Path::new(out);
    std::fs::create_dir(out)?;
    let bed = backing(seed, pulse);
    let mut clips = vec![
        (
            "dorian",
            riff(&bed, seed, [62.0, 65.0, 64.0, 71.0], false, pulse),
        ),
        (
            "phrygian-dominant",
            riff(&bed, seed, [62.0, 66.0, 63.0, 70.0], false, pulse),
        ),
    ];
    if !long {
        clips.push((
            "dorian-lowered-reply",
            riff(&bed, seed, [62.0, 65.0, 64.0, 71.0], true, pulse),
        ));
    }
    let (target, levels) = write_matched(out, &mut clips)?;
    let report = serde_json::json!({
        "seed": seed, "bpm": pulse.bpm, "bars": pulse.bars,
        "accents": [3, 3, 2], "pedal_midi": 38,
        "reply_offset_cents": if long { 0 } else { -50 }, "target_lufs": target, "levels": levels,
    });
    std::fs::write(
        out.join("study.json"),
        serde_json::to_string_pretty(&report)?,
    )?;
    Ok(())
}

fn backing(seed: u64, pulse: Pulse) -> Vec<[f32; 2]> {
    let mut output = vec![[0.0; 2]; pulse.frames()];
    let kit = DrumKit {
        kick_click: 0.1,
        ..Default::default()
    };
    for bar in 0..pulse.bars {
        let start = (bar * 4) as f64;
        let shaker_level = if pulse.bars > PULSE.bars && (32..48).contains(&bar) {
            0.4
        } else {
            1.0
        };
        for (i, (kind, offset, gain)) in [
            (kick(&kit), 0.0, 0.28),
            (snare(&kit), 1.012, 0.12),
            (kick(&kit), 2.0, 0.23),
            (snare(&kit), 3.012, 0.12),
            (shaker(), 0.75, 0.024 * shaker_level),
            (shaker(), 2.75, 0.024 * shaker_level),
        ]
        .into_iter()
        .enumerate()
        {
            let voice = Voice::new(
                kind,
                Bus::Drums,
                0.0,
                0.72,
                0,
                RATE as i64,
                0.0,
                1.0,
                seed.wrapping_add((bar * 8 + i) as u64),
            );
            add_voice(&mut output, pulse.frame(start + offset), voice, gain, 0.0);
        }
        // Bass answers in the guitar's gaps. Its pedal works in both modes.
        for (offset, midi, gate) in [(0.51, 38.0, 0.74), (2.03, 45.0, 0.72), (3.53, 38.0, 0.38)] {
            Note {
                instrument: Inst::FingerBass,
                midi,
                beat: start + offset,
                gate,
                gain: 0.21,
                pan: 0.0,
                cutoff: 950.0,
            }
            .play(&mut output, Bus::Bass, seed.wrapping_add(bar as u64), pulse);
        }
    }
    output
}

fn riff(
    bed: &[[f32; 2]],
    seed: u64,
    pitches: [f32; 4],
    lower_reply: bool,
    pulse: Pulse,
) -> Vec<f32> {
    let mut mix = bed.to_vec();
    let [tonic, third, passing, colour] = pitches;
    let long = pulse.bars > PULSE.bars;
    for bar in 0..pulse.bars {
        // A drum and bass opening, two sparsely answered passages and an outro.
        if long
            && (bar < 4
                || bar >= 124
                || ((32..48).contains(&bar) && bar % 2 == 0)
                || ((64..80).contains(&bar) && bar % 4 != 3))
        {
            continue;
        }
        let start = (bar * 4) as f64;
        let reply = bar % 4 == 3;
        let passing = passing - if lower_reply && reply { 0.5 } else { 0.0 };
        let phrase = if reply {
            [
                (0.0, colour, 0.36, 0.13),
                (1.5, passing, 0.22, 0.10),
                (3.0, tonic, 0.34, 0.12),
            ]
        } else {
            [
                (0.0, tonic, 0.38, 0.15),
                (1.5, third, 0.32, 0.12),
                (3.0, tonic, 0.30, 0.14),
            ]
        };
        for (i, (beat, midi, gate, gain)) in phrase.into_iter().enumerate() {
            Note {
                instrument: Inst::MutedGuitar,
                midi,
                beat: start + beat,
                gate,
                gain: if long && reply && i == 0 {
                    gain * 0.82
                } else {
                    gain
                },
                pan: -0.16,
                cutoff: if long && reply && i == 0 {
                    2100.0
                } else {
                    2600.0
                },
            }
            .play(
                &mut mix,
                Bus::Lead,
                seed.wrapping_add((bar * 4 + i) as u64),
                pulse,
            );
        }
    }
    let frames = mix.len();
    let fade_seconds = if long {
        4.0 * 60.0 / pulse.bpm as f32 * 4.0
    } else {
        1.0
    };
    mix.into_iter()
        .enumerate()
        .flat_map(|(i, stereo)| {
            let fade = ((frames - i) as f32 / (RATE as f32 * fade_seconds)).min(1.0);
            stereo.map(|x| x * fade)
        })
        .collect()
}
