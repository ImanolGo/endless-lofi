//! Offline PLAN4 B4 comparisons on the B2 score and the stock capture.

use super::{
    bass_score, drum_score, frames, import, levels, mix_pitched, render_drums, render_note_at_gain,
    render_parts, step_time, write_matched, written_score, Feel, Fixture, Part, Result, Trace,
    BARS, BPM, DRIVE, RATE, ROOM_DECAY, ROOM_PREDELAY, ROOM_RETURN, SAT_SHARE,
};
use endless_lofi_core::fx::{drive, Biquad, Delay, Glue, Plate};
use hound::{SampleFormat, WavReader};
use serde_json::json;
use std::fs;
use std::path::Path;

type Stereo = [f32; 2];
const THROW_SEND: f32 = 0.30;
const THROW_HP: f32 = 350.0;
const THROW_LP: f32 = 3200.0;
const TRIM_DB: f32 = 2.5;
const STRONG_TRIM_DB: f32 = 4.0;
const COMP_RATIO: f32 = 2.0;
const COMP_TARGET: f32 = 3.0;
const COMP_ATTACK: f32 = 0.003;
const COMP_RELEASE: f32 = 0.065;

fn throw_window(frame: usize) -> f32 {
    // Throw only the last two sixteenths of the final keys gate in bars 4 and 8.
    let phase = frame % frames(step_time(64));
    let start = frames(step_time(59));
    let end = frames(step_time(61));
    if !(start..end).contains(&phase) {
        return 0.0;
    }
    let position = (phase - start) as f32 / (end - start - 1) as f32;
    (std::f32::consts::PI * position).sin().powi(2)
}

fn throws(pitched: &[Stereo]) -> Vec<Stereo> {
    let sr = RATE as f32;
    let mut delay = Delay::new(frames(step_time(2)));
    let mut hp = [Biquad::highpass(sr, THROW_HP, 0.707); 2];
    let mut lp = [Biquad::lowpass(sr, THROW_LP, 0.707); 2];
    pitched
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            let wet = delay.process(x.map(|v| v * THROW_SEND * throw_window(i)));
            std::array::from_fn(|ch| lp[ch].process(hp[ch].process(wet[ch])))
        })
        .collect()
}

fn room(pitched: &[Stereo]) -> Vec<Stereo> {
    let mut plate = Plate::new(RATE as f32);
    plate.set_decay(ROOM_DECAY);
    plate.set_predelay(RATE as f32, ROOM_PREDELAY);
    for &frame in pitched {
        plate.process(frame);
    }
    pitched
        .iter()
        .map(|&x| plate.process(x).map(|v| ROOM_RETURN * v))
        .collect()
}

fn faded_mix(rhythm: &[f32], pitched: impl Iterator<Item = Stereo>) -> Vec<f32> {
    let fade = frames(0.008);
    rhythm
        .iter()
        .zip(pitched)
        .enumerate()
        .flat_map(|(i, (&beat, x))| {
            let edge = i.min(rhythm.len() - 1 - i).min(fade) as f32 / fade as f32;
            x.map(|v| edge * (beat + v))
        })
        .collect()
}

fn read_stock(source: &Path, name: &str, frames: usize) -> Result<Vec<f32>> {
    let mut reader = WavReader::open(source.join(format!("{name}.wav")))?;
    let spec = reader.spec();
    if spec.channels != 2
        || spec.sample_rate != RATE
        || spec.sample_format != SampleFormat::Float
        || reader.duration() as usize <= frames
    {
        return Err(format!("invalid stock capture stem {name}").into());
    }
    Ok(reader
        .samples::<f32>()
        .take(2 * frames)
        .collect::<std::result::Result<_, _>>()?)
}

fn trimmed_lead(notes: &[super::Note], period: usize, trim_db: f32) -> (Vec<f32>, Vec<usize>) {
    let mut lead = vec![0.0; period];
    let mut changed = Vec::new();
    for note in notes.iter().filter(|n| n.part == Part::Lead) {
        let gain = if note.midi >= 79.0 && note.velocity >= 0.55 {
            changed.push(note.start);
            10.0_f32.powf(-trim_db / 20.0)
        } else {
            1.0
        };
        render_note_at_gain(&mut lead, note, gain);
    }
    (lead, changed)
}

fn compress_lead(lead: &[f32]) -> (Vec<f32>, f32) {
    let mut comp = Glue::new(RATE as f32);
    comp.ratio = COMP_RATIO;
    comp.target_db = COMP_TARGET;
    comp.wet = 1.0;
    comp.set_times(RATE as f32, COMP_ATTACK, COMP_RELEASE);
    for &sample in lead {
        comp.process([sample; 2]);
    }
    let mut max_reduction = 0.0_f32;
    let result = lead
        .iter()
        .map(|&sample| {
            let out = comp.process([sample; 2])[0];
            max_reduction = max_reduction.max(comp.reduction_db());
            out
        })
        .collect();
    (result, max_reduction)
}

pub fn run(args: &[String]) -> Result<()> {
    let [source, out] = args else {
        return Err("cargo xtask work-production SOURCE OUT".into());
    };
    let source = Path::new(source);
    let out = Path::new(out);
    let fixture: Fixture = serde_json::from_slice(&fs::read(source.join("fixture.json"))?)?;
    let trace: Trace = serde_json::from_slice(&fs::read(source.join("score.json"))?)?;
    let two_bars = frames(step_time(32));
    let period = two_bars * (BARS / 2);
    let composer_notes = import(&fixture, trace, period)?;
    let stock_frames = (fixture.bars[BARS].frame - fixture.bars[0].frame) as usize;
    let mut stock_dry = vec![0.0; stock_frames * 2];
    for stem in ["bass", "keys", "lead", "counter", "pad", "drums"] {
        let samples = read_stock(source, &format!("dry-{stem}"), stock_frames)?;
        for (total, sample) in stock_dry.iter_mut().zip(samples) {
            *total += sample;
        }
    }
    let stock_full = read_stock(source, "mix", stock_frames)?;

    let drums = drum_score(Feel::Template)?;
    let (kick, snare) = render_drums(&drums, two_bars)?;
    let (hand_notes, hand_bass) = written_score(bass_score(&drums, two_bars), two_bars);
    let [bass, keys, lead] = render_parts(&hand_notes, &hand_bass, period);
    let rhythm = |bass: &[f32]| {
        bass.iter()
            .enumerate()
            .map(|(i, &sub)| kick[i % two_bars] + snare[i % two_bars] + sub)
            .collect::<Vec<_>>()
    };
    let pitched = |keys: &[f32], lead: &[f32]| {
        keys.iter()
            .zip(lead)
            .map(|(&k, &l)| [k + l * 0.82, k * 0.82 + l])
            .collect::<Vec<_>>()
    };
    let hand_rhythm = rhythm(&bass);
    let hand = pitched(&keys, &lead);
    let [dry, current] = mix_pitched(period, &kick, &snare, &bass, |i| hand[i]);
    let room = room(&hand);
    let throws = throws(&hand);
    let saturated: Vec<_> = hand
        .iter()
        .map(|x| x.map(|v| v + SAT_SHARE * (drive(v, DRIVE) - v)))
        .collect();
    let stem_level = |stem: &[Stereo]| levels(&stem.iter().flatten().copied().collect::<Vec<_>>());
    let makeup_db = stem_level(&hand)?.0 - stem_level(&saturated)?.0;
    let makeup = 10.0_f64.powf(makeup_db / 20.0) as f32;
    let room_only = (0..period).map(|i| std::array::from_fn(|ch| hand[i][ch] + room[i][ch]));
    let throw_only = (0..period).map(|i| std::array::from_fn(|ch| hand[i][ch] + throws[i][ch]));
    let sat_only = saturated.iter().map(|x| x.map(|v| v * makeup));
    let combined = (0..period)
        .map(|i| std::array::from_fn(|ch| saturated[i][ch] * makeup + room[i][ch] + throws[i][ch]));
    let mut production = [
        ("work-dry", dry),
        ("work-b2", current),
        ("work-room", faded_mix(&hand_rhythm, room_only)),
        ("work-throw", faded_mix(&hand_rhythm, throw_only)),
        ("work-saturation", faded_mix(&hand_rhythm, sat_only)),
        ("work-combined", faded_mix(&hand_rhythm, combined)),
    ];

    let [bass, keys, lead] = render_parts(&composer_notes, &[], period);
    let composer_rhythm = rhythm(&bass);
    let (trimmed, trimmed_frames) = trimmed_lead(&composer_notes, period, TRIM_DB);
    let (strong_trim, _) = trimmed_lead(&composer_notes, period, STRONG_TRIM_DB);
    let (compressed, max_comp_db) = compress_lead(&lead);
    let mut dynamics = [
        (
            "composer-dry",
            faded_mix(&composer_rhythm, pitched(&keys, &lead).into_iter()),
        ),
        (
            "composer-trim",
            faded_mix(&composer_rhythm, pitched(&keys, &trimmed).into_iter()),
        ),
        (
            "composer-lead-comp",
            faded_mix(&composer_rhythm, pitched(&keys, &compressed).into_iter()),
        ),
        (
            "composer-trim-4db",
            faded_mix(&composer_rhythm, pitched(&keys, &strong_trim).into_iter()),
        ),
    ];
    let mut stock = [("stock-dry", stock_dry), ("stock-full", stock_full)];
    fs::create_dir(out)?;
    let (work_lufs, work_clips) = write_matched(out, &mut production)?;
    let (dynamics_lufs, dynamics_clips) = write_matched(out, &mut dynamics)?;
    let (stock_lufs, stock_clips) = write_matched(out, &mut stock)?;
    let manifest = json!({
        "schema": 1,
        "sample_rate_hz": RATE,
        "work": {
            "bpm": BPM, "frames": period, "drum_feel": Feel::Template.name(),
            "target_lufs": work_lufs, "clips": work_clips,
            "room": {"rt60_s": ROOM_DECAY, "predelay_ms": ROOM_PREDELAY, "return": ROOM_RETURN},
            "ending_throw": {"send": THROW_SEND, "delay_frames": frames(step_time(2)),
                "highpass_hz": THROW_HP, "lowpass_hz": THROW_LP, "bars": [4, 8]},
            "saturation": {"share": SAT_SHARE, "drive": DRIVE, "stem_makeup_db": makeup_db},
        },
        "dynamics": {
            "target_lufs": dynamics_lufs, "clips": dynamics_clips,
            "trim_db": TRIM_DB, "strong_trim_db": STRONG_TRIM_DB,
            "trimmed_frames": trimmed_frames,
            "lead_compressor": {"ratio": COMP_RATIO, "target_db": COMP_TARGET,
                "attack_s": COMP_ATTACK, "release_s": COMP_RELEASE, "max_reduction_db": max_comp_db},
        },
        "stock": {"commit": fixture.commit, "seed": fixture.seed, "track": fixture.bars[0].track,
            "first_bar": fixture.bars[0].bar, "bpm": fixture.bars[0].bpm, "frames": stock_frames,
            "target_lufs": stock_lufs, "clips": stock_clips},
    });
    fs::write(
        out.join("work-production.json"),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    println!(
        "{}: six Work production, four dynamics and two stock clips",
        out.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_trims_target_the_same_high_strikes() {
        let period = frames(2.0);
        let strong = super::super::Note {
            part: Part::Lead,
            midi: 84.0,
            velocity: 0.65,
            start: 0,
            gate: frames(0.1),
        };
        let quiet = super::super::Note {
            velocity: 0.54,
            start: frames(0.5),
            ..strong.clone()
        };
        let notes = [strong, quiet.clone()];
        let (mild_mix, mild_frames) = trimmed_lead(&notes, period, TRIM_DB);
        let (strong_mix, strong_frames) = trimmed_lead(&notes, period, STRONG_TRIM_DB);
        assert_eq!(mild_frames, [0]);
        assert_eq!(strong_frames, mild_frames);
        assert!(
            strong_mix[..quiet.start]
                .iter()
                .map(|x| x.abs())
                .fold(0.0, f32::max)
                < mild_mix[..quiet.start]
                    .iter()
                    .map(|x| x.abs())
                    .fold(0.0, f32::max)
        );
        let (quiet_mild, _) = trimmed_lead(std::slice::from_ref(&quiet), period, TRIM_DB);
        let (quiet_strong, _) = trimmed_lead(&[quiet], period, STRONG_TRIM_DB);
        assert_eq!(quiet_mild, quiet_strong);
    }

    #[test]
    fn throw_is_silent_before_the_late_phrase_reply() {
        let duration = frames(step_time(128));
        let tone: Vec<_> = (0..duration)
            .map(|i| [(std::f32::consts::TAU * 800.0 * i as f32 / RATE as f32).sin(); 2])
            .collect();
        let wet = throws(&tone);
        let first = frames(step_time(59)) + frames(step_time(2));
        assert!(wet[..=first].iter().all(|&x| x == [0.0; 2]));
        assert!(wet[first + 1..first + 4000]
            .iter()
            .any(|&x| x[0].abs() > 0.01));
        assert!(throw_window(frames(step_time(31))) == 0.0);
        assert!(throw_window(frames(step_time(63))) == 0.0);
    }
}
