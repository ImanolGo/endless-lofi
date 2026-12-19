//! Six 32-bar spans using the Focus study's instruments, score and mix.

use super::{bass, drums, fs, harmony, json, mix, overlap_db, Path, Pulse, Result};
use crate::work_rhythm::RATE;
use crate::work_score::write_matched;
use endless_lofi_core::focus::{FocusPlan, BARS, BASS_GATE_BEATS, FADE_BARS};

pub fn run(args: &[String]) -> Result<()> {
    let (seed, out, moving) = match args {
        [seed, out] => (seed, out, true),
        [seed, out, flag] if flag == "--steady" => (seed, out, false),
        _ => return Err("usage: cargo xtask focus-form SEED OUT [--steady]".into()),
    };
    let seed: u64 = seed.parse()?;
    let plan = FocusPlan::new(seed, moving);
    let pulse = Pulse {
        bpm: f64::from(plan.bpm),
        bars: BARS,
    };
    let out = Path::new(out);
    fs::create_dir(out)?;

    let keys = harmony(pulse, f32::from(plan.transpose), |bar| {
        plan.keys_cutoff(bar)
    });
    let bass = bass(pulse, BASS_GATE_BEATS, f32::from(plan.transpose), |beat| {
        plan.octave_reply(beat)
    });
    let overlap = overlap_db(&bass, pulse);
    let drums = drums(pulse, false);
    // Both arrangements take eight bars to dissolve and hold the beat
    // through the fade. This isolates the movement in the middle spans.
    let fade_seconds = FADE_BARS as f64 * 4.0 * 60.0 / pulse.bpm;
    let audio = mix(&keys, &bass, &drums, fade_seconds as f32);
    drop((keys, bass, drums));
    let (target, levels) = write_matched(out, &mut [("mix", audio)])?;
    let sections = plan
        .spans()
        .map(|(bar, label)| {
            json!({
                "first_bar": bar + 1,
                "frame": pulse.frame((bar * 4) as f64),
                "name": label,
            })
        })
        .collect::<Vec<_>>();
    let report = json!({
        "seed": seed, "bpm": pulse.bpm, "bars": pulse.bars, "frames": pulse.frames(),
        "sample_rate_hz": RATE, "transpose_semitones": plan.transpose, "moving": moving,
        "octave_reply_beat": moving.then_some(plan.reply_beat + 1),
        "bass_gate_beats": BASS_GATE_BEATS, "dry_bass_kick_db": overlap, "sections": sections,
        "target_lufs": target, "levels": levels,
    });
    fs::write(
        out.join("form.json"),
        serde_json::to_string_pretty(&report)? + "\n",
    )?;
    Ok(())
}
