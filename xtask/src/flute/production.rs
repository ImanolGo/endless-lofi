//! A4 audition through the normal player signal path, with local sample assets.

use super::{load_samples_with_upper_take, smooth, Fixture, Recording, Result, RATE, SR};
use crate::work_score::write_matched;
use endless_lofi_assets::{Instrument, Zone};
use endless_lofi_core::fx::Biquad;
use endless_lofi_core::score_trace::{ScoreEvent, ScoreNote};
use endless_lofi_core::synth::Bus;
use endless_lofi_core::{Engine, Mood};
use serde_json::json;
use std::fs;
use std::path::Path;

const PROTOTYPE: &str = "concert flute prototype";
const SAX: &str = "tenor sax";
const BANK_RATE: u32 = RATE / 2;
const KEEP_S: f32 = 3.2;
const RELEASE_MS: u16 = 135;
const ATTACK_S: f32 = 0.003;
const END_FADE_S: f32 = 0.12;

fn pack(recordings: &[Recording]) -> Result<Vec<u8>> {
    let mut instrument = Instrument {
        name: PROTOTYPE.into(),
        replaces: "flute".into(),
        rate: BANK_RATE,
        release_ms: RELEASE_MS,
        layers: vec![0],
        levels: Vec::new(),
        samples: Vec::new(),
        zones: Vec::new(),
    };
    for (i, recording) in recordings.iter().enumerate() {
        if recording.rate != RATE {
            return Err("production prototype expects 44.1 kHz source recordings".into());
        }
        let count = (KEEP_S * SR) as usize;
        if recording.pcm.len() < count {
            return Err(format!(
                "{} is shorter than the production window",
                recording.filename
            )
            .into());
        }
        // Low-pass before 2:1 decimation. Preserve the lead-in and soften
        // the sample boundary without reshaping the recorded breath.
        let mut lowpass = [Biquad::lowpass(SR, 8500.0, 0.707); 2];
        let samples = recording.pcm[..count]
            .iter()
            .enumerate()
            .map(|(frame, &pcm)| {
                let t = frame as f32 / SR;
                let x = f32::from(pcm) / 32768.0
                    * smooth(t / ATTACK_S)
                    * smooth((KEEP_S - t) / END_FADE_S);
                let filtered = lowpass[0].process(x);
                lowpass[1].process(filtered)
            })
            .step_by(2)
            .collect();
        instrument.samples.push(samples);
        // Choose by distance to the root, with the lower recording winning
        // ties. The engine can still report out-of-range usage in the trace.
        let lo = if i == 0 {
            recording.root
        } else {
            (recordings[i - 1].root + recording.root) / 2 + 1
        };
        let hi = if i + 1 == recordings.len() {
            recording.root
        } else {
            (recording.root + recordings[i + 1].root) / 2
        };
        instrument.zones.push(Zone {
            lo,
            hi,
            layer: 0,
            sample: i as u16,
            root_cents: i32::from(recording.root) * 100,
            gain_db: 0.0,
        });
    }
    Ok(endless_lofi_assets::ins_format::encode(&[instrument]))
}

fn render(fixture: &Fixture, replaced_lead: &str, pack: &[u8], frames: usize) -> Result<Rendered> {
    let mood = Mood::from_name(&fixture.mood).ok_or("unknown production mood")?;
    let mut instruments = endless_lofi_assets::default_instruments();
    if replaced_lead != SAX {
        instruments.retain(|i| i.name != SAX);
    }
    if replaced_lead == PROTOTYPE {
        instruments.extend(endless_lofi_assets::ins_format::decode(pack)?);
    }
    let mut bank = endless_lofi_assets::drum_bank();
    endless_lofi_assets::add_instruments(&mut bank, instruments);
    let mut engine = Engine::new(SR, fixture.seed, mood);
    engine.load_samples(bank);
    engine.start_score_trace();
    let start = fixture.first_frame as usize;
    let end = start
        .checked_add(frames)
        .ok_or("production window overflow")?;
    let fade = (0.008 * SR) as usize;
    let mut output = Vec::with_capacity(frames * 2);
    let mut notes = Vec::new();
    let mut lead_ids = Vec::new();
    let mut lead_sample_roots = Vec::new();
    for frame in 0..end {
        let tap = engine.render_listening_frame();
        let (events, overflow) = engine.score_events();
        if overflow {
            return Err("production score overflowed".into());
        }
        for event in events {
            match event {
                ScoreEvent::Note(note) => {
                    let note = *note;
                    if frame >= start && note.bus == Bus::Lead {
                        lead_ids.push(note.id);
                    }
                    notes.push(event_key(note));
                }
                ScoreEvent::Sample(sample)
                    if frame >= start && lead_ids.last() == Some(&sample.id) =>
                {
                    if engine.score_sample_name(sample.instrument) != replaced_lead {
                        return Err("lead selected an unexpected recording".into());
                    }
                    lead_sample_roots.push(sample.root);
                }
                _ => {}
            }
        }
        if frame >= start {
            let at = frame - start;
            let edge = at.min(frames - 1 - at).min(fade) as f32 / fade as f32;
            output.extend(tap.mix.map(|x| x * edge));
        }
    }
    if engine.instrument_name(1) != replaced_lead
        || lead_ids.is_empty()
        || (replaced_lead != "flute" && lead_ids.len() != lead_sample_roots.len())
    {
        return Err(format!(
            "{} seed {} did not play {replaced_lead} on the auditioned hook",
            fixture.mood, fixture.seed
        )
        .into());
    }
    Ok(Rendered {
        audio: output,
        notes,
        lead_count: lead_ids.len(),
        lead_sample_roots,
    })
}

fn event_key(note: ScoreNote) -> [u64; 9] {
    [
        note.frame,
        note.track,
        u64::from(note.bar),
        u64::from(note.step),
        note.bus as u64,
        u64::from(note.midi.to_bits()),
        u64::from(note.velocity.to_bits()),
        note.delay as u64,
        note.gate as u64,
    ]
}

struct Rendered {
    audio: Vec<f32>,
    notes: Vec<[u64; 9]>,
    lead_count: usize,
    lead_sample_roots: Vec<f32>,
}

pub fn run(args: &[String]) -> Result<()> {
    let [fixture, samples, out] = args else {
        return Err("cargo xtask flute-production FIXTURE SAMPLES OUT".into());
    };
    let fixture: Fixture =
        serde_json::from_slice(&fs::read(Path::new(fixture).join("fixture.json"))?)?;
    if fixture.schema != 1
        || fixture.sample_rate_hz != RATE
        || fixture.bars.len() != 4
        || !(RATE as usize..=20 * RATE as usize).contains(&fixture.frames)
        || fixture.first_frame >= u64::from(RATE) * 120
    {
        return Err("expected a four-bar 44.1 kHz hook capture".into());
    }
    let frames = fixture.frames * 2;
    let recordings = load_samples_with_upper_take(Path::new(samples), "v2")?;
    let pack = pack(&recordings)?;
    let dry = render(&fixture, "flute", &pack, frames)?;
    let sax = render(&fixture, SAX, &pack, frames)?;
    let sampled = render(&fixture, PROTOTYPE, &pack, frames)?;
    if dry.notes != sax.notes || dry.notes != sampled.notes {
        return Err("production takes did not play the same score".into());
    }

    let out = Path::new(out);
    fs::create_dir(out)?;
    fs::write(out.join("flute-prototype.lofikit"), &pack)?;
    let (target, clips) = write_matched(
        out,
        &mut [
            ("synth", dry.audio),
            ("stock-sax", sax.audio),
            ("sampled", sampled.audio),
        ],
    )?;
    let report = json!({
        "schema": 1, "mood": fixture.mood, "seed": fixture.seed, "frames": frames,
        "start_frame": fixture.first_frame, "fixture_commit": fixture.commit,
        "sample_rate_hz": RATE, "score_events_matched": dry.notes.len(),
        "lead_notes": sampled.lead_count, "sampled_roots": sampled.lead_sample_roots,
        "packed_bytes": pack.len(), "packed_gzip_bytes": crate::budgets::gzipped(&pack),
        "bank_sample_rate_hz": BANK_RATE, "sample_window_s": KEEP_S,
        "samples": recordings.iter().map(|r| json!({"file": r.filename, "sha256": r.sha256, "root": r.root})).collect::<Vec<_>>(),
        "target_lufs": target, "clips": clips,
    });
    fs::write(
        out.join("flute-production.json"),
        serde_json::to_string_pretty(&report)? + "\n",
    )?;
    println!(
        "{}: {} with {} matched lead events",
        out.display(),
        fixture.mood,
        sampled.lead_count
    );
    Ok(())
}
