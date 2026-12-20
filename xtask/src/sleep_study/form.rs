//! A 16-minute Sleep study using the accepted warm pad and slow filter.

use super::RATE;
use crate::work_score::write_matched_at;
use endless_lofi_core::sleep::{SleepRenderer, SleepScore, DURATION_S, OVERLAP_S, WIND_DOWN_S};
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
    let score = SleepScore::new(seed);
    let frames = (DURATION_S * RATE) as usize;
    let layer_starts = score.layers.map(|layer| {
        std::iter::successors(Some(layer.start_s), |&at| {
            Some(at + layer.period_at(at, moving))
        })
        .take_while(|&at| at < DURATION_S)
        .collect::<Vec<_>>()
    });
    let mut audio = Vec::with_capacity(frames * 2);
    audio.extend(SleepRenderer::new(RATE as f32, seed, &score, moving).flatten());
    let (target, levels) = write_matched_at(out, &mut [("mix", audio)], -20.0)?;
    let report = json!({
        "seed": seed, "moving": moving, "seconds": DURATION_S, "frames": frames,
        "sample_rate_hz": RATE, "transpose_semitones": score.transpose,
        "overlap_s": OVERLAP_S, "wind_down_s": moving.then_some(WIND_DOWN_S),
        "layer_starts_s": layer_starts, "target_lufs": target, "levels": levels,
    });
    fs::write(
        out.join("form.json"),
        serde_json::to_string_pretty(&report)? + "\n",
    )?;
    Ok(())
}
