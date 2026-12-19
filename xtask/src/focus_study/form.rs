//! Six 32-bar spans using the Focus study's instruments, score and mix.

use super::{
    bass, drums, fs, harmony, json, mix, overlap_db, Path, Pulse, Result, Rng, SHORT_GATE,
};
use crate::work_rhythm::RATE;
use crate::work_score::write_matched;

const SPAN_BARS: usize = 32;
const SECTIONS: [&str; 6] = [
    "establish pulse",
    "add bass detail",
    "open chord colour",
    "remove bass detail",
    "return bass detail",
    "dissolve",
];

pub fn run(args: &[String]) -> Result<()> {
    let (seed, out, moving) = match args {
        [seed, out] => (seed, out, true),
        [seed, out, flag] if flag == "--steady" => (seed, out, false),
        _ => return Err("usage: cargo xtask focus-form SEED OUT [--steady]".into()),
    };
    let seed: u64 = seed.parse()?;
    let mut rng = Rng::new(seed);
    let pulse = Pulse {
        bpm: 108.0 + rng.below(9) as f64,
        bars: SPAN_BARS * SECTIONS.len(),
    };
    let transpose = *rng.pick(&[-3, -2, 0, 2, 3]);
    let reply_beat = 1 + rng.below(2);
    let out = Path::new(out);
    fs::create_dir(out)?;

    let keys = harmony(pulse, transpose as f32, |bar| {
        let progress = bar.saturating_sub(2 * SPAN_BARS).min(SPAN_BARS - 1);
        let opening = if moving {
            850.0 * progress as f32 / (SPAN_BARS - 1) as f32
        } else {
            0.0
        };
        1150.0 + opening
    });
    let bass = bass(pulse, SHORT_GATE, transpose as f32, |beat| {
        let bar = beat / 4;
        moving && matches!(bar / SPAN_BARS, 1 | 2 | 4) && bar % 8 == 6 && beat % 4 == reply_beat
    });
    let overlap = overlap_db(&bass, pulse);
    let drums = drums(pulse, false);
    // Both arrangements take eight bars to dissolve and hold the beat
    // through the fade. This isolates the movement in the middle spans.
    let fade_seconds = 8.0 * 4.0 * 60.0 / pulse.bpm;
    let audio = mix(&keys, &bass, &drums, fade_seconds as f32);
    drop((keys, bass, drums));
    let (target, levels) = write_matched(out, &mut [("mix", audio)])?;
    let section_names = if moving {
        SECTIONS
    } else {
        [
            "establish pulse",
            "steady",
            "steady",
            "steady",
            "steady",
            "dissolve",
        ]
    };
    let sections = section_names
        .into_iter()
        .enumerate()
        .map(|(i, label)| {
            let bar = i * SPAN_BARS;
            json!({
                "first_bar": bar + 1,
                "frame": pulse.frame((bar * 4) as f64),
                "name": label,
            })
        })
        .collect::<Vec<_>>();
    let report = json!({
        "seed": seed, "bpm": pulse.bpm, "bars": pulse.bars, "frames": pulse.frames(),
        "sample_rate_hz": RATE, "transpose_semitones": transpose, "moving": moving,
        "octave_reply_beat": moving.then_some(reply_beat + 1),
        "bass_gate_beats": SHORT_GATE, "dry_bass_kick_db": overlap, "sections": sections,
        "target_lufs": target, "levels": levels,
    });
    fs::write(
        out.join("form.json"),
        serde_json::to_string_pretty(&report)? + "\n",
    )?;
    Ok(())
}
