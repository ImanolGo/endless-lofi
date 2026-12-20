//! A 16-minute Sleep study using the accepted warm pad and slow filter.

use super::{mix, play_layer, smooth, Inst, Rng, LAYERS, OVERLAP_S, RATE};
use crate::work_score::write_matched_at;
use serde_json::json;
use std::fs;
use std::path::Path;

const SECONDS: u32 = 16 * 60;
const WIND_DOWN_S: (f32, f32) = (4.0 * 60.0, 14.0 * 60.0);
const MAX_PERIOD_EXTENSION_S: f32 = 18.0;
const EXIT_S: f32 = 30.0;

fn period_extension(at: u32) -> u32 {
    let (begin, end) = WIND_DOWN_S;
    let progress = smooth((at as f32 - begin) / (end - begin));
    (MAX_PERIOD_EXTENSION_S * progress).round() as u32
}

pub fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (seed, out, moving) = match args {
        [seed, out] => (seed, out, true),
        [seed, out, flag] if flag == "--steady" => (seed, out, false),
        _ => return Err("usage: cargo xtask sleep-form SEED OUT [--steady]".into()),
    };
    let seed: u64 = seed.parse()?;
    let out = Path::new(out);
    fs::create_dir(out)?;
    let mut rng = Rng::new(seed);
    let transpose: i8 = *rng.pick(&[-3, -2, 0, 2, 3]);
    let offsets = [0, rng.below(9) as u32, rng.below(9) as u32];
    let layers = std::array::from_fn::<_, 3, _>(|i| {
        let mut layer = LAYERS[i];
        layer.start_s += offsets[i];
        layer.pitches = layer.pitches.map(|note| note + f32::from(transpose));
        layer
    });
    let frames = (SECONDS * RATE) as usize;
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
        "seed": seed, "moving": moving, "seconds": SECONDS, "frames": frames,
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
