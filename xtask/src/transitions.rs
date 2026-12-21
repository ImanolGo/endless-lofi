//! Offline captures of the actual transport, without matching away level changes.

use crate::engine_versioned;
use ebur128::{EbuR128, Mode};
use endless_lofi_core::{Command, Engine, Mood, ReplayVersion};
use serde::Serialize;
use std::collections::VecDeque;
use std::path::Path;

const RATE: u32 = 44_100;
const BLOCK: usize = 128;
const WINDOW: usize = RATE as usize * 7 / BLOCK;
const COMMAND_AT: usize = RATE as usize * 20 / BLOCK;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Copy)]
enum Change {
    Natural,
    Skip,
    Mood(Mood),
}

impl Change {
    fn command(self) -> Option<Command> {
        match self {
            Self::Natural => None,
            Self::Skip => Some(Command::Skip),
            Self::Mood(mood) => Some(Command::SetMood(mood)),
        }
    }

    fn name(self, source: Mood) -> String {
        match self {
            Self::Natural => format!("{}-natural", source.name()),
            Self::Skip => format!("{}-skip", source.name()),
            Self::Mood(mood) => format!("{}-to-{}", source.name(), mood.name()),
        }
    }
}

#[derive(Serialize)]
struct Capture {
    file: String,
    from: String,
    to: String,
    command_from_start_s: Option<f64>,
    boundary_from_start_s: f64,
    boundary_in_clip_s: f64,
    boundary_precision_ms: f64,
    before_rms_dbfs: f64,
    after_rms_dbfs: f64,
    jump_db: f64,
    true_peak_dbtp: f64,
    max_sample_step_near_boundary_dbfs: f64,
}

pub fn run(args: &[String]) -> Result<()> {
    let [out, seed, version] = args else {
        return Err("usage: cargo xtask transitions OUT SEED REPLAY_VERSION".into());
    };
    let seed: u64 = seed.parse()?;
    let version = ReplayVersion::from_number(version.parse()?).ok_or("unknown replay version")?;
    let out = Path::new(out);
    std::fs::create_dir(out)?;
    let mut reports = Vec::new();
    for mood in Mood::ALL {
        let changes = [Change::Natural, Change::Skip].into_iter().chain(
            Mood::ALL
                .into_iter()
                .filter(|&next| next != mood)
                .map(Change::Mood),
        );
        for change in changes {
            let engine = engine_versioned(RATE as f32, seed, mood, version);
            reports.push(capture(engine, out, mood, change)?);
        }
    }
    let report =
        serde_json::json!({ "seed": seed, "version": version as u32, "captures": reports });
    std::fs::write(
        out.join("transitions.json"),
        serde_json::to_string_pretty(&report)?,
    )?;
    Ok(())
}

fn capture(mut engine: Engine, out: &Path, mood: Mood, change: Change) -> Result<Capture> {
    let name = change.name(mood);
    let command = change.command();
    let first_track = engine.status().track;
    let mut history = VecDeque::with_capacity(WINDOW);
    let mut audio = [0.0; BLOCK * 2];
    let limit = if command.is_some() {
        COMMAND_AT + WINDOW
    } else {
        RATE as usize * 20 * 60 / BLOCK
    };
    let mut boundary = None;
    for block in 0..limit {
        if block == COMMAND_AT {
            if let Some(command) = command {
                engine.apply(command);
            }
        }
        engine.render(&mut audio);
        let status = engine.status();
        if status.track != first_track || status.mood != mood {
            boundary = Some((block, status.mood));
            break;
        }
        if history.len() == WINDOW {
            history.pop_front();
        }
        history.push_back(audio);
    }
    let (boundary, destination) =
        boundary.ok_or_else(|| format!("{name}: no boundary within capture limit"))?;
    let pre_frames = history.len() * BLOCK;
    if pre_frames < RATE as usize * 2 {
        return Err(format!("{name}: less than two seconds before the boundary").into());
    }
    let mut captured = Vec::with_capacity((pre_frames + WINDOW * BLOCK) * 2);
    for block in history {
        captured.extend_from_slice(&block);
    }
    captured.extend_from_slice(&audio);
    for _ in 1..WINDOW {
        engine.render(&mut audio);
        captured.extend_from_slice(&audio);
    }
    if captured.iter().any(|sample| !sample.is_finite()) {
        return Err(format!("{name}: non-finite audio").into());
    }
    let before = rms_db(&captured[..RATE as usize * 4]);
    let after = rms_db(&captured[captured.len() - RATE as usize * 4..]);
    let mut meter = EbuR128::new(2, RATE, Mode::TRUE_PEAK)?;
    meter.add_frames_f32(&captured)?;
    let peak = meter.true_peak(0)?.max(meter.true_peak(1)?);
    let local = RATE as usize / 10;
    let near = &captured[(pre_frames - local) * 2..(pre_frames + local) * 2];
    let step = near.windows(4).step_by(2).fold(0.0f32, |max, w| {
        max.max((w[2] - w[0]).abs()).max((w[3] - w[1]).abs())
    });
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: RATE,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let file = format!("{name}.wav");
    let mut writer = hound::WavWriter::create(out.join(&file), spec)?;
    for sample in captured {
        writer.write_sample(sample)?;
    }
    writer.finalize()?;
    println!(
        "{name}: {before:.1} → {after:.1} dBFS RMS, peak {:.1} dBTP",
        db(peak)
    );
    Ok(Capture {
        file,
        from: mood.name().into(),
        to: destination.name().into(),
        command_from_start_s: command.map(|_| seconds(COMMAND_AT * BLOCK)),
        boundary_from_start_s: seconds(boundary * BLOCK),
        boundary_in_clip_s: seconds(pre_frames),
        boundary_precision_ms: seconds(BLOCK) * 1000.0,
        before_rms_dbfs: before,
        after_rms_dbfs: after,
        jump_db: after - before,
        true_peak_dbtp: db(peak),
        max_sample_step_near_boundary_dbfs: db(f64::from(step)),
    })
}

fn seconds(frames: usize) -> f64 {
    frames as f64 / f64::from(RATE)
}

fn db(amplitude: f64) -> f64 {
    20.0 * amplitude.max(1e-12).log10()
}

fn rms_db(samples: &[f32]) -> f64 {
    let squares = samples.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>();
    db((squares / samples.len() as f64).sqrt())
}
