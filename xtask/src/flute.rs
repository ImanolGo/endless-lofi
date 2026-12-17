//! Offline PLAN4 A4 comparison on the same captured hook.

use crate::work_score::{levels, write_matched};
use endless_lofi_core::fx::Biquad;
use endless_lofi_core::rng::Rng;
use endless_lofi_core::synth::{Bus, Inst, Kind, Voice};
use endless_lofi_core::theory::midi_to_hz;
use hound::{SampleFormat, WavReader};
use serde::Deserialize;
use serde_json::json;
use std::error::Error;
use std::f32::consts::TAU;
use std::fs;
use std::path::Path;

pub mod production;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const RATE: u32 = 44_100;
const SR: f32 = RATE as f32;
const CONNECT_S: f32 = 0.1;
const ROOTS: [(u8, &str); 5] = [(69, "A3"), (72, "C4"), (76, "E4"), (81, "A4"), (84, "C5")];

#[derive(Deserialize)]
struct Marker {
    track: u32,
    instruments: Vec<String>,
}

#[derive(Deserialize)]
struct Fixture {
    schema: u32,
    commit: String,
    mood: String,
    seed: u64,
    sample_rate_hz: u32,
    first_frame: u64,
    frames: usize,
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

#[derive(Deserialize)]
struct TraceNote {
    id: u64,
    track: u32,
    frame: u64,
    delay_frames: i64,
    gate_frames: usize,
    midi: f32,
    part: String,
    velocity: f32,
}

struct Note {
    id: u64,
    start: usize,
    gate: usize,
    midi: f32,
    velocity: f32,
}

fn notes(fixture: &Fixture, trace: Trace) -> Result<Vec<Note>> {
    let first = fixture.bars.first().ok_or("missing fixture bar")?;
    if fixture.schema != 1
        || trace.schema != 1
        || fixture.sample_rate_hz != RATE
        || trace.sample_rate_hz != RATE
        || fixture.first_frame != trace.clip_first_frame
        || trace.clip_end_frame.checked_sub(trace.clip_first_frame) != Some(fixture.frames as u64)
        || !fixture.bars.iter().all(|bar| {
            bar.track == first.track && bar.instruments.get(1).map(String::as_str) == Some("flute")
        })
    {
        return Err("expected matching 44.1 kHz fixture and trace for one flute lead track".into());
    }
    let mut notes = Vec::new();
    for n in trace.notes {
        if n.track != first.track || n.part != "lead" {
            continue;
        }
        let onset = n
            .frame
            .checked_add(n.delay_frames.max(0) as u64)
            .ok_or("note onset overflow")?;
        if !(trace.clip_first_frame..trace.clip_end_frame).contains(&onset) {
            continue;
        }
        if n.gate_frames == 0
            || n.gate_frames > fixture.frames
            || !(67.0..=85.0).contains(&n.midi)
            || !(0.0..=1.0).contains(&n.velocity)
        {
            return Err("invalid or out-of-range note in flute fixture".into());
        }
        notes.push(Note {
            id: n.id,
            start: (onset - trace.clip_first_frame) as usize,
            gate: n.gate_frames,
            midi: n.midi,
            velocity: n.velocity,
        });
    }
    if notes.is_empty() {
        return Err("fixture has no flute lead attacks".into());
    }
    notes.sort_by_key(|n| n.start);
    Ok(notes)
}

fn read_bus(path: &Path, frames: usize) -> Result<Vec<f32>> {
    let mut wav = WavReader::open(path)?;
    let spec = wav.spec();
    if spec.channels != 2
        || spec.sample_rate != RATE
        || spec.sample_format != SampleFormat::Float
        || wav.duration() as usize != frames
    {
        return Err(format!("invalid fixture bus {}", path.display()).into());
    }
    let data = wav
        .samples()
        .collect::<std::result::Result<Vec<f32>, _>>()?;
    if data.iter().any(|s| !s.is_finite()) {
        return Err(format!("non-finite fixture bus {}", path.display()).into());
    }
    Ok(data)
}

struct Recording {
    root: u8,
    rate: u32,
    pcm: Vec<i16>,
    filename: String,
    sha256: String,
}

fn load_samples(folder: &Path) -> Result<Vec<Recording>> {
    load_samples_with_upper_take(folder, "v1")
}

fn load_samples_with_upper_take(folder: &Path, upper_take: &str) -> Result<Vec<Recording>> {
    ROOTS
        .into_iter()
        .map(|(root, name)| {
            let take = if root == 84 { upper_take } else { "v1" };
            let filename = format!("LDFlute_susNV_{name}_{take}_1.wav");
            let bytes = fs::read(folder.join(&filename))?;
            let mut wav = WavReader::new(std::io::Cursor::new(&bytes))?;
            let spec = wav.spec();
            let channels = usize::from(spec.channels);
            if !matches!(channels, 1 | 2)
                || spec.sample_format != SampleFormat::Int
                || spec.sample_rate < 22_050
            {
                return Err(format!("unsupported source WAV {filename}").into());
            }
            let scale = 2.0_f32.powi(i32::from(spec.bits_per_sample) - 1);
            let source = wav
                .samples::<i32>()
                .take(4 * spec.sample_rate as usize * channels)
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let mut mono: Vec<_> = source
                .chunks_exact(channels)
                .map(|x| (x[0] as f32 + x[channels - 1] as f32) / (2.0 * scale))
                .collect();
            // Keep a little air before the first clearly audible attack.
            let second = spec.sample_rate as usize;
            let attack = mono.get(..second).ok_or("short flute recording")?;
            let peak = attack.iter().map(|x| x.abs()).fold(0.0, f32::max);
            let onset = attack
                .iter()
                .position(|x| x.abs() > peak * 0.035)
                .ok_or("silent flute recording")?
                .saturating_sub(second / 100);
            mono.drain(..onset);
            let sustain = mono
                .get(second / 4..second * 3 / 4)
                .ok_or("short flute sustain")?;
            let rms = (sustain.iter().map(|x| x * x).sum::<f32>() / sustain.len() as f32).sqrt();
            let peak = mono.iter().map(|x| x.abs()).fold(0.0, f32::max);
            let gain = (0.075 / rms).min(0.9 / peak);
            let pcm = mono
                .iter()
                .map(|x| (x * gain * 32768.0).round() as i16)
                .collect();
            Ok(Recording {
                root,
                rate: spec.sample_rate,
                pcm,
                filename,
                sha256: crate::listening::sha256(&bytes)?,
            })
        })
        .collect()
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rendered_frames(note: &Note) -> usize {
    note.gate + (0.8 * SR) as usize
}

fn synth_voice(note: &Note, kind: Kind, gain: f32) -> Voice {
    Voice::new(
        kind,
        Bus::Lead,
        midi_to_hz(note.midi),
        note.velocity,
        0,
        note.gate as i64,
        0.0,
        gain,
        note.id + 1,
    )
}

fn articulate(note: &Note, connected: bool, out: &mut [f32]) {
    let hz = midi_to_hz(note.midi);
    let mut air_hp = Biquad::highpass(SR, hz * 0.9, 0.707);
    let mut air_lp = Biquad::lowpass(SR, hz * 3.2, 0.707);
    let mut rng = Rng::new(note.id + 1);
    let mut phase = 0.0_f32;
    let (delay, attack, chiff) = if connected {
        (0.0, 0.028, 0.24)
    } else {
        (0.014, 0.064, 0.72)
    };
    let register = ((note.midi - 67.0) / 18.0).clamp(0.0, 1.0);
    for (i, dst) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let release = i.saturating_sub(note.gate) as f32 / SR;
        let grow = smooth((t - delay) / attack);
        let hold = (-release / 0.135).exp();
        let pressure = (0.32 + 0.47 * note.velocity + 0.21 * register) * grow * hold;
        let tone = (phase * TAU).sin()
            + (0.085 + 0.26 * pressure) * (2.0 * phase * TAU).sin()
            + (0.028 + 0.11 * pressure) * (3.0 * phase * TAU).sin();
        // Keep the nominal baseline vibrato while testing articulation.
        let vib = ((t - 0.25) / 0.4).clamp(0.0, 1.0);
        phase = (phase + hz * (1.0 + 0.004 * vib * (TAU * 5.0 * t).sin()) / SR).fract();
        let air = air_lp.process(air_hp.process(rng.bipolar()));
        let breath = smooth(t / 0.007) * (0.10 * pressure + chiff * (-t / 0.047).exp());
        *dst += note.velocity * 0.85 * (tone * grow * hold + air * breath);
    }
}

fn synthesize(notes: &[Note], samples: &[Recording], frames: usize) -> [Vec<f32>; 3] {
    let mut leads = std::array::from_fn(|_| vec![0.0; frames]);
    let preset = Inst::Flute.preset();
    let mut previous_end = None;
    for note in notes {
        let last = (note.start + rendered_frames(note)).min(frames);
        let connected =
            previous_end.is_some_and(|end| note.start <= end + (SR * CONNECT_S) as usize);
        previous_end = Some(note.start + note.gate);
        let mut rng = Rng::new(note.id + 1);
        let mut stock = synth_voice(note, Kind::from_patch(&preset, &mut rng), preset.gain);
        for dst in &mut leads[0][note.start..last] {
            *dst += stock.tick(SR);
        }
        articulate(note, connected, &mut leads[1][note.start..last]);

        let recording = samples
            .iter()
            .min_by(|a, b| {
                (f32::from(a.root) - note.midi)
                    .abs()
                    .total_cmp(&(f32::from(b.root) - note.midi).abs())
            })
            .expect("five samples");
        let kind = Kind::recorded_note(
            0,
            recording.rate as f32,
            SR,
            note.midi - f32::from(recording.root),
            0.135,
        );
        let mut voice = synth_voice(note, kind, 1.0);
        for dst in &mut leads[2][note.start..last] {
            *dst += voice.tick_sample(SR, &recording.pcm);
        }
    }
    leads
}

pub fn run(args: &[String]) -> Result<()> {
    let [source, samples, out] = args else {
        return Err("cargo xtask flute-study FIXTURE SAMPLES OUT".into());
    };
    let source = Path::new(source);
    let out = Path::new(out);
    let trace_bytes = fs::read(source.join("score.json"))?;
    let fixture: Fixture = serde_json::from_slice(&fs::read(source.join("fixture.json"))?)?;
    let trace: Trace = serde_json::from_slice(&trace_bytes)?;
    let notes = notes(&fixture, trace)?;
    let samples = load_samples(Path::new(samples))?;
    let leads = synthesize(&notes, &samples, fixture.frames);

    let captured_lead = read_bus(&source.join("dry-lead.wav"), fixture.frames)?;
    let reference_lufs = levels(&captured_lead)?.0;
    let mut backing = vec![0.0; fixture.frames * 2];
    for part in ["bass", "keys", "counter", "pad", "drums"] {
        let stem = read_bus(&source.join(format!("dry-{part}.wav")), fixture.frames)?;
        for (total, sample) in backing.iter_mut().zip(stem) {
            *total += sample;
        }
    }

    let mut solos = Vec::new();
    let mut mixes = Vec::new();
    let mut gains = Vec::new();
    for ((solo_name, mix_name), lead) in [
        ("solo-current", "mix-current"),
        ("solo-articulated", "mix-articulated"),
        ("solo-sampled", "mix-sampled"),
    ]
    .into_iter()
    .zip(leads)
    {
        let solo: Vec<_> = lead.into_iter().flat_map(|x| [x; 2]).collect();
        let gain_db = reference_lufs - levels(&solo)?.0;
        let gain = 10.0_f64.powf(gain_db / 20.0) as f32;
        let edge_frames = (0.010 * SR) as usize;
        let mix = backing
            .iter()
            .zip(&solo)
            .enumerate()
            .map(|(i, (&a, &b))| {
                let frame = i / 2;
                let edge = frame.min(fixture.frames - 1 - frame).min(edge_frames) as f32
                    / edge_frames as f32;
                edge * (a + gain * b)
            })
            .collect();
        gains.push(gain_db);
        solos.push((solo_name, solo));
        mixes.push((mix_name, mix));
    }
    fs::create_dir(out)?;
    let (solo_target_lufs, solos) = write_matched(out, &mut solos)?;
    let (mix_target_lufs, mixes) = write_matched(out, &mut mixes)?;
    let report = json!({
        "schema": 1, "sample_rate_hz": RATE, "frames": fixture.frames, "seed": fixture.seed,
        "mood": fixture.mood, "fixture_commit": fixture.commit,
        "note_count": notes.len(), "trace_sha256": crate::listening::sha256(&trace_bytes)?,
        "samples": samples.iter().map(|s| json!({"file":s.filename,"sha256":s.sha256,"root":s.root}))
            .collect::<Vec<_>>(),
        "lead_gains_db": gains, "captured_lead_lufs": reference_lufs,
        "solo_target_lufs": solo_target_lufs, "solo_clips": solos,
        "mix_target_lufs": mix_target_lufs, "mix_clips": mixes,
    });
    fs::write(
        out.join("flute-study.json"),
        serde_json::to_string_pretty(&report)? + "\n",
    )?;
    println!(
        "{}: {} {} flute notes in three matched solo and mix takes",
        out.display(),
        notes.len(),
        fixture.mood
    );
    Ok(())
}
