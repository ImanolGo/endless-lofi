//! A 16-minute Sleep study using the accepted warm pad and slow filter.

use super::{mix, play_layer, Inst, RATE};
use crate::work_score::write_matched_at;
use endless_lofi_core::sleep::{
    period_extension, SleepScore, DURATION_S, EXIT_S, OVERLAP_S, WIND_DOWN_S,
};
use serde_json::json;
use std::fs;
use std::path::Path;

pub fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (seed, out, moving) = match args {
        [seed, out] => (seed, out, true),
        [seed, out, flag] if flag == "--steady" => (seed, out, false),
        _ => return Err("usage: cargo xtask sleep-form SEED OUT [--steady]".into()),
    };
    let seed: u64 = seed.parse()?;
    let out = Path::new(out);
    fs::create_dir(out)?;
    let SleepScore { layers, transpose } = SleepScore::new(seed);
    let frames = (DURATION_S * RATE) as usize;
    let mut bed = vec![[0.0; 2]; frames];
    let mut upper = vec![[0.0; 2]; frames];
    let extra_seconds = |at| if moving { period_extension(at) } else { 0 };
    let first = play_layer(&mut bed, layers[0], Inst::JunoPad, seed ^ 72, extra_seconds);
    let second = play_layer(&mut bed, layers[1], Inst::JunoPad, seed ^ 87, extra_seconds);
    let third = play_layer(
        &mut upper,
        layers[2],
        Inst::WarmPad,
        seed ^ 98,
        extra_seconds,
    );
    let audio = mix(&bed, &upper, moving.then_some(WIND_DOWN_S), EXIT_S);
    drop((bed, upper));
    let (target, levels) = write_matched_at(out, &mut [("mix", audio)], -20.0)?;
    let report = json!({
        "seed": seed, "moving": moving, "seconds": DURATION_S, "frames": frames,
        "sample_rate_hz": RATE, "transpose_semitones": transpose,
        "overlap_s": OVERLAP_S, "wind_down_s": moving.then_some(WIND_DOWN_S),
        "layer_starts_s": [first, second, third], "target_lufs": target, "levels": levels,
    });
    fs::write(
        out.join("form.json"),
        serde_json::to_string_pretty(&report)? + "\n",
    )?;
    Ok(())
}
