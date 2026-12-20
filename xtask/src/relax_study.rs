//! Offline C4 comparison of phrase spacing and lead colour.

use crate::focus_study::{add_voice, Note, Pulse};
use crate::work_rhythm::RATE;
use crate::work_score::write_matched;
use endless_lofi_core::fx::Plate;
use endless_lofi_core::rng::Rng;
use endless_lofi_core::synth::{kick, shaker, Bus, DrumKit, Inst, Voice};
use std::path::Path;

const PULSE: Pulse = Pulse {
    bpm: 80.0,
    bars: 16,
};
const CHORDS: [[f32; 4]; 4] = [
    [55.0, 59.0, 60.0, 64.0],
    [55.0, 57.0, 60.0, 64.0],
    [53.0, 57.0, 60.0, 64.0],
    [55.0, 57.0, 59.0, 62.0],
];

pub fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (seed, out, long) = match args {
        [seed, out] => (seed, out, false),
        [seed, out, flag] if flag == "--long" => (seed, out, true),
        _ => return Err("usage: cargo xtask relax-study SEED OUT [--long]".into()),
    };
    let pulse = if long {
        Pulse { bars: 128, ..PULSE }
    } else {
        PULSE
    };
    let seed: u64 = seed.parse()?;
    let out = Path::new(out);
    std::fs::create_dir(out)?;
    let transpose = *Rng::new(seed).pick(&[-2.0, 0.0, 2.0]);
    let backing = backing(seed, transpose, pulse);
    let mut mixes = if long {
        vec![(
            "keys-form",
            mix(&backing, seed, transpose, Inst::Wurli, true, pulse),
        )]
    } else {
        vec![
            (
                "nylon-repeat",
                mix(&backing, seed, transpose, Inst::Nylon, false, pulse),
            ),
            (
                "nylon-space",
                mix(&backing, seed, transpose, Inst::Nylon, true, pulse),
            ),
            (
                "keys-space",
                mix(&backing, seed, transpose, Inst::Wurli, true, pulse),
            ),
        ]
    };
    let (target, levels) = write_matched(out, &mut mixes)?;
    std::fs::write(
        out.join("study.json"),
        serde_json::to_string_pretty(
            &serde_json::json!({"seed": seed, "bpm": 80, "bars": pulse.bars, "transpose": transpose,
                           "target_lufs": target, "levels": levels}),
        )?,
    )?;
    Ok(())
}

fn backing(seed: u64, transpose: f32, pulse: Pulse) -> Vec<[f32; 2]> {
    let mut backing = vec![[0.0; 2]; pulse.frames()];
    let kit = DrumKit {
        kick_click: 0.06,
        ..Default::default()
    };
    for bar in 0..pulse.bars {
        let start = (bar * 4) as f64;
        let salt = seed.wrapping_add(bar as u64 * 32);
        for (i, midi) in CHORDS[bar % 4].into_iter().enumerate() {
            Note {
                instrument: Inst::Wurli,
                midi: midi + transpose,
                beat: start + i as f64 * 0.035,
                gate: 4.12,
                gain: 0.045,
                pan: (i as f32 - 1.5) * 0.12,
                cutoff: 1600.0,
            }
            .play(&mut backing, Bus::Keys, salt.wrapping_add(i as u64), pulse);
        }
        for offset in [0.12, 2.55] {
            Note {
                instrument: Inst::LadderBass,
                midi: [36.0, 33.0, 41.0, 43.0][bar % 4] + transpose,
                beat: start + offset,
                gate: 1.2,
                gain: 0.18,
                pan: 0.0,
                cutoff: 550.0,
            }
            .play(&mut backing, Bus::Bass, salt.wrapping_add(5), pulse);
        }
        let shaker_gain = if pulse.bars > PULSE.bars && (48..64).contains(&bar) {
            0.4
        } else {
            1.0
        };
        for (i, (kind, offset, gain, pan)) in [
            (kick(&kit), 0.0, 0.17, 0.0),
            (kick(&kit), 2.0, 0.11, 0.0),
            (shaker(), 1.52, 0.025 * shaker_gain, -0.18),
            (shaker(), 3.03, 0.033 * shaker_gain, 0.15),
        ]
        .into_iter()
        .enumerate()
        {
            let voice = Voice::new(
                kind,
                Bus::Drums,
                0.0,
                0.7,
                0,
                RATE as i64,
                0.0,
                1.0,
                salt.wrapping_add(8 + i as u64),
            );
            add_voice(&mut backing, pulse.frame(start + offset), voice, gain, pan);
        }
    }
    backing
}

fn mix(
    backing: &[[f32; 2]],
    seed: u64,
    transpose: f32,
    instrument: Inst,
    spaced: bool,
    pulse: Pulse,
) -> Vec<f32> {
    let mut lead = vec![[0.0; 2]; backing.len()];
    let phrase = [
        (0.55, 67.0, 1.15),
        (2.3, 64.0, 1.15),
        (4.4, 60.0, 1.8),
        (6.7, 64.0, 1.0),
    ];
    let long = pulse.bars > PULSE.bars;
    for cycle in 0..pulse.bars / 4 {
        if long && matches!(cycle, 0 | 1 | 12 | 13 | 20 | 21 | 30 | 31) {
            continue;
        }
        let start = cycle as f64 * 16.0;
        for (i, (beat, midi, gate)) in phrase.into_iter().enumerate() {
            let salt = seed.wrapping_add((cycle * 16) as u64 + i as u64);
            for (offset, gain, pan, cutoff) in if spaced {
                [(0.0, 0.11, -0.10, 1900.0), (8.35, 0.035, 0.56, 1150.0)]
            } else {
                [(0.0, 0.11, -0.10, 1900.0), (8.0, 0.11, -0.10, 1900.0)]
            } {
                Note {
                    instrument,
                    midi: midi + transpose,
                    beat: start + beat + offset,
                    gate,
                    gain,
                    pan,
                    cutoff,
                }
                .play(&mut lead, Bus::Lead, salt, pulse);
            }
        }
    }
    let mut plate = Plate::new(RATE as f32);
    plate.set_decay(2.4);
    let fade_seconds = if long { 12.0 } else { 2.0 };
    backing
        .iter()
        .zip(lead)
        .enumerate()
        .flat_map(|(i, (bed, lead))| {
            let wet = plate.process(lead);
            let fade = ((backing.len() - i) as f32 / (RATE as f32 * fade_seconds)).min(1.0);
            std::array::from_fn::<_, 2, _>(|ch| (bed[ch] + lead[ch] + 0.18 * wet[ch]) * fade)
        })
        .collect()
}
