//! Offline PLAN4 B2 comparison of two Work scores and two mixes.

use crate::work_rhythm::{
    bass_score, bass_voice, drum_score, frames, render_bass, render_drums, step_time, Bass, Feel,
    BPM, RATE,
};
use ebur128::{EbuR128, Mode};
use endless_lofi_assets::DRUMS;
use endless_lofi_core::fx::{drive, Plate};
use endless_lofi_core::rng::Rng;
use endless_lofi_core::synth::{Bus, Inst, Kind, Voice};
use endless_lofi_core::theory::midi_to_hz;
use hound::{SampleFormat, WavSpec, WavWriter};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::error::Error;
use std::fs;
use std::path::Path;

pub mod production;
pub mod slice;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const BARS: usize = 8;
const TARGET_LUFS: f64 = -18.0;
const ROOM_DECAY: f32 = 0.55;
const ROOM_PREDELAY: f32 = 12.0;
const ROOM_RETURN: f32 = 0.24;
const SAT_SHARE: f32 = 0.25;
const DRIVE: f32 = 3.0;

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Part {
    Bass,
    Keys,
    Lead,
}

#[derive(Clone, PartialEq, Serialize)]
struct Note {
    part: Part,
    midi: f32,
    velocity: f32,
    start: usize,
    gate: usize,
}

#[derive(Deserialize)]
struct TraceNote {
    track: u32,
    bar: u32,
    frame: u64,
    delay_frames: i64,
    gate_frames: u64,
    part: String,
    midi: f32,
    velocity: f32,
}

#[derive(Deserialize)]
struct Marker {
    track: u32,
    bar: u32,
    frame: u64,
    bpm: f64,
    section: String,
}

#[derive(Deserialize)]
struct Fixture {
    schema: u32,
    commit: String,
    mood: String,
    seed: u64,
    sample_rate_hz: u32,
    bars: Vec<Marker>,
}

#[derive(Deserialize)]
struct Trace {
    schema: u32,
    sample_rate_hz: u32,
    clip_first_frame: u64,
    clip_end_frame: u64,
    notes: Vec<TraceNote>,
}

fn import(fixture: &Fixture, trace: Trace, period: usize) -> Result<Vec<Note>> {
    let markers = &fixture.bars;
    if fixture.schema != 1
        || trace.schema != 1
        || fixture.mood != "work"
        || fixture.sample_rate_hz != RATE
        || trace.sample_rate_hz != RATE
        || markers.len() != BARS + 1
    {
        return Err("expected a Work score fixture with nine bar markers at 44.1 kHz".into());
    }
    let first = &markers[0];
    let last = &markers[BARS];
    if first.frame != trace.clip_first_frame || trace.clip_end_frame <= last.frame {
        return Err("score window must match the fixture and include the ninth bar marker".into());
    }
    if !markers.windows(2).all(|m| {
        m[0].bar.checked_add(1) == Some(m[1].bar)
            && m[0].frame < m[1].frame
            && m[0].bpm == m[1].bpm
            && m[1].track == first.track
            && m[1].section == first.section
    }) {
        return Err(
            "source markers must cover eight consecutive bars in one section at one tempo".into(),
        );
    }
    let scale = period as f64 / (last.frame - first.frame) as f64;
    let mut notes = Vec::new();
    for n in trace.notes {
        if n.track != first.track || !(first.bar..last.bar).contains(&n.bar) {
            continue;
        }
        let part = match n.part.as_str() {
            "bass" => Part::Bass,
            "keys" => Part::Keys,
            "lead" => Part::Lead,
            _ => continue,
        };
        let onset = n
            .frame
            .checked_add(n.delay_frames.max(0) as u64)
            .ok_or("source note onset overflow")?;
        if !(first.frame..last.frame).contains(&onset) {
            continue;
        }
        if !(0.0..=127.0).contains(&n.midi)
            || !(0.0..=1.0).contains(&n.velocity)
            || n.gate_frames > last.frame - first.frame
        {
            return Err("invalid source note".into());
        }
        let start = (((onset - first.frame) as f64 * scale).round() as usize).min(period - 1);
        let gate = (n.gate_frames as f64 * scale).round() as usize;
        notes.push(Note {
            part,
            midi: n.midi,
            velocity: n.velocity,
            start,
            gate: gate.max(1),
        });
    }
    if ![Part::Bass, Part::Keys, Part::Lead]
        .iter()
        .all(|part| notes.iter().any(|n| n.part == *part))
    {
        return Err("source score must contain bass, keys and lead".into());
    }
    Ok(notes)
}

fn written_phrase(answer: bool) -> Vec<Note> {
    let mut notes = Vec::new();
    let mut add = |part, midi, velocity, step, steps| {
        notes.push(Note {
            part,
            midi,
            velocity,
            start: frames(step_time(step)),
            gate: frames(step_time(steps)),
        });
    };
    // Dm9 -> G13/D. Sustain the shared F3 and E4 through the change.
    for (midi, velocity) in [(53.0, 0.29), (64.0, 0.24)] {
        add(Part::Keys, midi, velocity, 2, 27);
    }
    for (step, moving_tone) in [(2, 60.0), (18, 59.0)] {
        add(Part::Keys, 57.0, 0.23, step, 11);
        add(Part::Keys, moving_tone, 0.27, step, 11);
    }
    if answer {
        for (step, midi, velocity) in [(5, 69.0, 0.44), (7, 72.0, 0.38), (9, 76.0, 0.31)] {
            add(Part::Lead, midi, velocity, step, 1);
        }
    }
    notes
}

fn written_score(mut bass: Vec<Bass>, pair_frames: usize) -> (Vec<Note>, Vec<Bass>) {
    let mut notes = Vec::new();
    let mut bass_notes = Vec::new();
    for pair in 0..BARS / 2 {
        let offset = pair * pair_frames;
        notes.extend(written_phrase(pair < 2).into_iter().map(|mut n| {
            n.start += offset;
            n
        }));
        if pair == 3 {
            let pickup = bass.iter_mut().find(|n| n.midi == 36).expect("B1 pickup");
            pickup.release -= frames(0.080);
            pickup.end -= frames(0.080);
        }
        bass_notes.extend(bass.iter().copied().map(|mut n| {
            n.offset(offset);
            n
        }));
    }
    (notes, bass_notes)
}

fn render_note(output: &mut [f32], note: &Note) {
    render_note_at_gain(output, note, 1.0);
}

fn render_note_at_gain(output: &mut [f32], note: &Note, level: f32) {
    let mut voice = match note.part {
        Part::Bass => bass_voice(note.midi, note.velocity, note.gate),
        Part::Keys | Part::Lead => {
            let (bus, gain) = match note.part {
                Part::Keys => (Bus::Keys, 0.65),
                _ => (Bus::Lead, 0.80),
            };
            let patch = Inst::Vibes.patch(&mut Rng::new(4));
            Voice::new(
                Kind::from_patch(&patch, &mut Rng::new(5)),
                bus,
                midi_to_hz(note.midi),
                note.velocity,
                0,
                note.gate as i64,
                0.0,
                patch.gain * gain * level,
                6,
            )
        }
    };
    let len = output.len();
    // Wrap releases into the previous cycle's tail at frame zero.
    for i in 0..note.gate + RATE as usize * 4 {
        let sample = voice.tick(RATE as f32);
        output[(note.start + i) % len] += sample;
        if voice.is_done() {
            break;
        }
    }
}

fn mixes(
    notes: &[Note],
    written_bass: &[Bass],
    kick: &[f32],
    snare: &[f32],
    period: usize,
) -> [Vec<f32>; 2] {
    let [bass, keys, lead] = render_parts(notes, written_bass, period);
    mix_pitched(period, kick, snare, &bass, |i| {
        [keys[i] + lead[i] * 0.82, keys[i] * 0.82 + lead[i]]
    })
}

fn render_parts(notes: &[Note], written_bass: &[Bass], period: usize) -> [Vec<f32>; 3] {
    let mut bass = vec![0.0; period];
    let mut keys = vec![0.0; period];
    let mut lead = vec![0.0; period];
    for note in notes {
        let stem = match note.part {
            Part::Bass => &mut bass,
            Part::Keys => &mut keys,
            Part::Lead => &mut lead,
        };
        render_note(stem, note);
    }
    for note in written_bass {
        render_bass(note, &mut bass);
    }
    [bass, keys, lead]
}

fn mix_pitched(
    period: usize,
    kick: &[f32],
    snare: &[f32],
    bass: &[f32],
    pitched: impl Fn(usize) -> [f32; 2],
) -> [Vec<f32>; 2] {
    let mut plate = Plate::new(RATE as f32);
    plate.set_decay(ROOM_DECAY);
    plate.set_predelay(RATE as f32, ROOM_PREDELAY);
    for i in 0..period {
        plate.process(pitched(i));
    }
    let mut dry = Vec::with_capacity(period * 2);
    let mut produced = Vec::with_capacity(period * 2);
    let fade = frames(0.008);
    for i in 0..period {
        let piano = pitched(i);
        let wet = plate.process(piano);
        let rhythm = kick[i % kick.len()] + snare[i % snare.len()] + bass[i];
        let edge = i.min(period - 1 - i).min(fade) as f32 / fade as f32;
        for (x, y) in piano.into_iter().zip(wet) {
            dry.push(edge * (rhythm + x));
            let coloured = x + SAT_SHARE * (drive(x, DRIVE) - x);
            produced.push(edge * (rhythm + coloured + ROOM_RETURN * y));
        }
    }
    [dry, produced]
}

pub(crate) fn levels(samples: &[f32]) -> Result<(f64, f64)> {
    if samples.iter().any(|x| !x.is_finite()) {
        return Err("non-finite audition output".into());
    }
    let mut meter = EbuR128::new(2, RATE, Mode::I | Mode::TRUE_PEAK)?;
    meter.add_frames_f32(samples)?;
    let loudness = meter.loudness_global()?;
    let peak = 20.0 * meter.true_peak(0)?.max(meter.true_peak(1)?).log10();
    if !loudness.is_finite() || !peak.is_finite() {
        return Err("silent audition output".into());
    }
    Ok((loudness, peak))
}

fn write_wav(path: &Path, samples: &[f32]) -> Result<()> {
    let mut wav = WavWriter::create(
        path,
        WavSpec {
            channels: 2,
            sample_rate: RATE,
            bits_per_sample: 32,
            sample_format: SampleFormat::Float,
        },
    )?;
    for &sample in samples {
        wav.write_sample(sample)?;
    }
    wav.finalize()?;
    Ok(())
}

pub(crate) fn write_matched(
    out: &Path,
    clips: &mut [(&str, Vec<f32>)],
) -> Result<(f64, Vec<serde_json::Value>)> {
    write_matched_at(out, clips, TARGET_LUFS)
}

pub(crate) fn write_matched_at(
    out: &Path,
    clips: &mut [(&str, Vec<f32>)],
    target_lufs: f64,
) -> Result<(f64, Vec<serde_json::Value>)> {
    let measurements = clips
        .iter()
        .map(|(_, samples)| levels(samples))
        .collect::<Result<Vec<_>>>()?;
    let target = measurements.iter().fold(target_lufs, |target, &(lu, tp)| {
        // Leave 0.1 dB for meter and float-rounding differences.
        target.min(lu - tp + crate::CEILING_DBTP - 0.1)
    });

    let mut entries = Vec::new();
    for ((name, samples), (raw_lu, raw_peak)) in clips.iter_mut().zip(measurements) {
        let gain_db = target - raw_lu;
        let gain = 10.0_f64.powf(gain_db / 20.0) as f32;
        for sample in samples.iter_mut() {
            *sample *= gain;
        }
        let (lu, peak) = levels(samples)?;
        if (lu - target).abs() > 0.1 || peak > crate::CEILING_DBTP {
            return Err(format!("{name} failed the loudness or peak check").into());
        }
        write_wav(&out.join(format!("{name}.wav")), samples)?;
        entries.push(json!({
            "name": name, "raw_lufs": raw_lu, "raw_dbtp": raw_peak, "gain_db": gain_db,
            "lufs": lu, "dbtp": peak,
        }));
    }
    Ok((target, entries))
}

pub fn run(args: &[String]) -> Result<()> {
    let (source, out, feel) = match args {
        [source, out] => (source, out, Feel::Template),
        [source, out, control] if control == "--straight" => (source, out, Feel::Straight),
        _ => return Err("cargo xtask work-score SOURCE OUT [--straight]".into()),
    };
    let source = Path::new(source);
    let out = Path::new(out);
    let fixture_bytes = fs::read(source.join("fixture.json"))?;
    let trace_bytes = fs::read(source.join("score.json"))?;
    let fixture: Fixture = serde_json::from_slice(&fixture_bytes)?;
    let trace: Trace = serde_json::from_slice(&trace_bytes)?;
    let pair_frames = frames(step_time(32));
    let period = pair_frames * (BARS / 2);
    let composer_notes = import(&fixture, trace, period)?;
    let drums = drum_score(feel)?;
    let (kick, snare) = render_drums(&drums, pair_frames)?;
    let (hand_notes, hand_bass) = written_score(bass_score(&drums, pair_frames), pair_frames);
    let [composer_dry, composer_produced] = mixes(&composer_notes, &[], &kick, &snare, period);
    let [hand_dry, hand_produced] = mixes(&hand_notes, &hand_bass, &kick, &snare, period);
    let mut clips = [
        ("composer-dry", composer_dry),
        ("composer-produced", composer_produced),
        ("hand-dry", hand_dry),
        ("hand-produced", hand_produced),
    ];
    fs::create_dir(out)?;
    let (target, entries) = write_matched(out, &mut clips)?;
    let manifest = json!({
        "schema": 1, "bpm": BPM, "sample_rate_hz": RATE, "frames": period,
        "feel": feel.name(), "kit": "virtuosity", "drums_sha256": crate::listening::sha256(DRUMS)?,
        "source": {
            "mood": fixture.mood, "seed": fixture.seed, "track": fixture.bars[0].track,
            "commit": fixture.commit,
            "first_bar": fixture.bars[0].bar, "bpm": fixture.bars[0].bpm,
            "section": fixture.bars[0].section,
            "fixture_sha256": crate::listening::sha256(&fixture_bytes)?,
            "score_sha256": crate::listening::sha256(&trace_bytes)?,
        },
        "instruments": {"bass": Inst::SubBass.name(), "keys": Inst::Vibes.name(), "lead": Inst::Vibes.name()},
        "production": {"rt60_s": ROOM_DECAY, "predelay_ms": ROOM_PREDELAY, "return": ROOM_RETURN,
            "saturation_share": SAT_SHARE, "drive": DRIVE},
        "target_lufs": target, "clips": entries,
        "composer_notes": composer_notes, "hand_notes": hand_notes, "hand_bass": hand_bass,
    });
    fs::write(
        out.join("work-score.json"),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    println!(
        "{}: four eight-bar Work clips at {BPM} BPM, {target:.2} LUFS",
        out.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_phrase_repeats_then_clears_the_answer_and_shortens_the_last_pickup() {
        let period = frames(step_time(32));
        let base_bass = bass_score(&drum_score(Feel::Template).unwrap(), period);
        let (notes, bass) = written_score(base_bass.clone(), period);
        let phrasing: Vec<Vec<_>> = (0..4)
            .map(|pair| {
                notes
                    .iter()
                    .filter(|n| n.start / period == pair)
                    .cloned()
                    .map(|mut n| {
                        n.start %= period;
                        n
                    })
                    .collect()
            })
            .collect();
        assert!(phrasing[0] == phrasing[1]);
        assert!(phrasing[2] == phrasing[3]);
        assert_eq!(
            phrasing[0]
                .iter()
                .filter(|n| n.part == Part::Lead)
                .map(|n| n.midi)
                .collect::<Vec<_>>(),
            [69.0, 72.0, 76.0]
        );
        assert!(phrasing[2].iter().all(|n| n.part == Part::Keys));
        assert!(bass[..base_bass.len()] == base_bass);
        let last = &bass[3 * base_bass.len() + 2];
        assert_eq!(last.midi, 36);
        assert!(last.release > last.start);
        assert_eq!(last.end - 3 * period, base_bass[2].end - frames(0.080));
    }
}
