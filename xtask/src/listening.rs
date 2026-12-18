//! Offline PLAN4 A0 fixtures. Tap and reference engines receive the same input.

use endless_lofi_assets::{DRUMS, KEYS};
use endless_lofi_core::control::Words;
use endless_lofi_core::movement::{Movement, PitchSource};
use endless_lofi_core::{Command, Engine, Mood, ReplayVersion};
use hound::{SampleFormat, WavSpec, WavWriter};
use serde::Deserialize;
use serde_json::{json, Value};
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command as Process, Stdio};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub const USAGE: &str = "cargo xtask fixture MOOD SEED OUT [--track N] [--bar N --bars N | --whole-track]
       [--rate HZ] [--bank render-wav|full|drums|synth] [--commands FILE] [--max-seconds N] [--score] [--movement MODE] [--mute-bed]
       [--sparse-work-hook | --stock-work-hook] [--replay-version N | --long-work-form]";

const FILES: [&str; 16] = [
    "mix",
    "dry-keys",
    "dry-pad",
    "dry-lead",
    "dry-counter",
    "dry-bass",
    "dry-drums",
    "send-pad-tail",
    "send-echo",
    "send-plate",
    "send-snare-room",
    "return-pad-tail",
    "return-echo",
    "return-plate",
    "return-snare-room",
    "bed",
];

#[derive(Deserialize)]
struct Event {
    frame: u64,
    op: u32,
    #[serde(default)]
    a: u32,
    #[serde(default)]
    b: u32,
    #[serde(default)]
    x: f32,
    #[serde(default)]
    y: f32,
}

impl Event {
    fn decode(self) -> Result<(u64, Command)> {
        let Self {
            frame,
            op,
            a,
            b,
            x,
            y,
        } = self;
        let command = (Words { op, a, b, x, y })
            .decode()
            .ok_or("invalid command words")?;
        Ok((frame, command))
    }
}

#[derive(Clone, Copy)]
enum Bank {
    RenderWav,
    Full,
    Drums,
    Synth,
}

impl Bank {
    fn name(self) -> &'static str {
        match self {
            Self::RenderWav => "render-wav",
            Self::Full => "full",
            Self::Drums => "drums",
            Self::Synth => "synth",
        }
    }

    fn engine(self, rate: u32, seed: u64, mood: Mood, version: ReplayVersion) -> Engine {
        let mut engine = Engine::new_versioned(rate as f32, seed, mood, version);
        match self {
            Self::RenderWav => {
                let mut bank = endless_lofi_assets::drum_bank();
                let mut instruments = endless_lofi_assets::default_instruments();
                // render_wav keeps recording levels on texture beds only.
                for instrument in &mut instruments {
                    if !instrument
                        .replaces
                        .starts_with(endless_lofi_assets::TEXTURE)
                    {
                        instrument.levels.clear();
                    }
                }
                endless_lofi_assets::add_instruments(&mut bank, instruments);
                engine.load_samples(bank);
            }
            Self::Full => engine.load_samples(endless_lofi_assets::bank()),
            Self::Drums => {
                engine.load_samples(endless_lofi_assets::drum_bank());
            }
            Self::Synth => {}
        }
        engine
    }

    fn hashes(self) -> Result<Value> {
        let mut hashes = json!({});
        if !matches!(self, Self::Synth) {
            hashes["drums.lofikit"] = json!(sha256(DRUMS)?);
        }
        if matches!(self, Self::RenderWav | Self::Full) {
            hashes["keys.lofikit"] = json!(sha256(KEYS)?);
        }
        Ok(hashes)
    }
}

struct Fixture {
    mood: Mood,
    seed: u64,
    out: PathBuf,
    track: u64,
    start_bar: u32,
    bars: u32,
    whole_track: bool,
    rate: u32,
    bank: Bank,
    max_seconds: u32,
    commands: Vec<(u64, Command)>,
    score: bool,
    mute_bed: bool,
    sparse_work_hook: Option<bool>,
    long_work_form: bool,
    replay_version: ReplayVersion,
    movement: Option<(String, Movement)>,
}

pub fn export(args: &[String]) -> Result<()> {
    let [mood, seed, out, flags @ ..] = args else {
        return Err(USAGE.into());
    };
    let mut config = Fixture {
        mood: Mood::from_name(mood).ok_or("unknown mood")?,
        seed: seed.parse()?,
        out: out.into(),
        track: 1,
        start_bar: 1,
        bars: 9,
        whole_track: false,
        rate: 44_100,
        bank: Bank::RenderWav,
        max_seconds: 600,
        commands: Vec::new(),
        score: false,
        mute_bed: false,
        sparse_work_hook: None,
        long_work_form: false,
        replay_version: ReplayVersion::CURRENT,
        movement: None,
    };
    let mut flags = flags.iter();
    let mut explicit_range = false;
    let mut explicit_version = false;
    while let Some(flag) = flags.next() {
        match flag.as_str() {
            "--score" => {
                config.score = true;
                continue;
            }
            "--whole-track" => {
                config.whole_track = true;
                continue;
            }
            "--mute-bed" => {
                config.mute_bed = true;
                continue;
            }
            "--long-work-form" => {
                config.long_work_form = true;
                continue;
            }
            "--sparse-work-hook" | "--stock-work-hook" => {
                if config
                    .sparse_work_hook
                    .replace(flag == "--sparse-work-hook")
                    .is_some()
                {
                    return Err("select only one Work hook override".into());
                }
                continue;
            }
            _ => {}
        }
        let value = flags.next().ok_or("missing fixture option value")?;
        match flag.as_str() {
            "--movement" => config.movement = Some((value.clone(), movement(value)?)),
            "--replay-version" => {
                config.replay_version =
                    ReplayVersion::from_number(value.parse()?).ok_or("unknown replay version")?;
                explicit_version = true;
            }
            "--track" => config.track = value.parse()?,
            "--bar" => {
                config.start_bar = value.parse()?;
                explicit_range = true;
            }
            "--bars" => {
                config.bars = value.parse()?;
                explicit_range = true;
            }
            "--rate" => config.rate = value.parse()?,
            "--max-seconds" => config.max_seconds = value.parse()?,
            "--bank" => {
                config.bank = match value.as_str() {
                    "render-wav" => Bank::RenderWav,
                    "full" => Bank::Full,
                    "drums" => Bank::Drums,
                    "synth" => Bank::Synth,
                    _ => return Err("bank must be render-wav, full, drums or synth".into()),
                }
            }
            "--commands" => {
                let events: Vec<Event> = serde_json::from_slice(&fs::read(value)?)?;
                config.commands = events
                    .into_iter()
                    .map(Event::decode)
                    .collect::<Result<_>>()?;
            }
            flag => return Err(format!("unknown fixture option {flag}").into()),
        }
    }
    if config.whole_track && explicit_range {
        return Err("--whole-track cannot be combined with --bar or --bars".into());
    }
    if (config.sparse_work_hook.is_some() || config.long_work_form) && config.mood != Mood::Work {
        return Err("a Work comparison option requires Work".into());
    }
    if config.long_work_form {
        if explicit_version {
            return Err("select only one replay version option".into());
        }
        config.replay_version = ReplayVersion::V2;
    }
    if config.track == 0 || config.start_bar == 0 || config.bars == 0 || config.max_seconds == 0 {
        return Err("track, bar, bars and max-seconds must be positive".into());
    }
    if ![44_100, 48_000].contains(&config.rate) {
        return Err("fixture rate must be 44100 or 48000".into());
    }
    if config
        .commands
        .windows(2)
        .any(|events| events[0].0 > events[1].0)
    {
        return Err("commands must be in frame order".into());
    }
    config.render()
}

fn movement(mode: &str) -> Result<Movement> {
    match mode {
        "stock" => return Ok(Movement::Stock),
        "straight" => return Ok(Movement::Straight),
        "coherent-detune" => return Ok(Movement::CoherentDetune),
        _ => {}
    }
    let (choice, source) = mode.split_once(':').ok_or(
        "movement mode must be stock, straight, coherent-detune, only:SOURCE or without:SOURCE",
    )?;
    let source = match source {
        "sample-drift" => PitchSource::SampleDrift,
        "detune" => PitchSource::Detune,
        "bass-slide" => PitchSource::BassSlide,
        "scoop" => PitchSource::Scoop,
        "vibrato" => PitchSource::Vibrato,
        "chorus" => PitchSource::Chorus,
        "azimuth" => PitchSource::Azimuth,
        "wow" => PitchSource::Wow,
        "echo-wobble" => PitchSource::EchoWobble,
        "echo-glide" => PitchSource::EchoGlide,
        _ => return Err(format!("unknown pitch source {source}").into()),
    };
    match choice {
        "only" => Ok(Movement::Only(source)),
        "without" => Ok(Movement::Without(source)),
        _ => Err(format!("unknown movement selector {choice}").into()),
    }
}

impl Fixture {
    fn render(&self) -> Result<()> {
        let mut end_bar = self
            .start_bar
            .checked_add(self.bars)
            .ok_or("bar range overflow")?;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let commit = git(&root, &["rev-parse", "HEAD"])?;
        let dirty = !git(&root, &["status", "--porcelain", "--untracked-files=no"])?.is_empty();
        let hashes = self.bank.hashes()?;
        let mut tapped = self
            .bank
            .engine(self.rate, self.seed, self.mood, self.replay_version);
        let mut reference = self
            .bank
            .engine(self.rate, self.seed, self.mood, self.replay_version);
        if self.mute_bed {
            tapped.mute_listening_bed();
            reference.mute_listening_bed();
        }
        if let Some(enabled) = self.sparse_work_hook {
            tapped.set_listening_sparse_work_hook(enabled);
            reference.set_listening_sparse_work_hook(enabled);
        }
        let mut score_trace =
            (self.score || self.movement.is_some()).then(crate::score::Trace::default);
        if let Some((_, movement)) = self.movement {
            tapped.set_listening_movement(movement);
            reference.set_listening_movement(movement);
        }
        if score_trace.is_some() {
            tapped.start_score_trace();
        }

        let mut commands = self.commands.iter().peekable();
        let mut applied = Vec::new();
        let mut timeline: Vec<Value> = Vec::new();
        let mut first_frame = None;
        let mut end_frame = None;
        let mut files = Vec::new();
        for frame in 0..u64::from(self.max_seconds) * u64::from(self.rate) {
            while let Some(&(at, command)) = commands.next_if(|event| event.0 == frame) {
                tapped.apply(command);
                reference.apply(command);
                let Words { op, a, b, x, y } = command.encode();
                applied.push(json!({"frame": at, "op": op, "a": a, "b": b, "x": x, "y": y}));
            }
            let capture = tapped.render_listening_frame();
            if let Some(trace) = &mut score_trace {
                trace.collect(&tapped)?;
            }

            let mut plain = [0.0; 2];
            reference.render(&mut plain);
            if capture.mix.map(f32::to_bits) != plain.map(f32::to_bits) {
                return Err(format!("tap changed mix at frame {frame}").into());
            }
            if let Some(marker) = capture.bar_start {
                let status = tapped.status();
                let bar = marker.bar + 1;
                if let Some(first) = first_frame {
                    let next = self.start_bar + timeline.len() as u32;
                    let first_bar = &timeline[0];
                    let same_track = status.track == self.track
                        && first_bar["seed"] == status.seed
                        && first_bar["mood"] == status.mood.name();
                    let at_track_end = Some(status.track) == self.track.checked_add(1)
                        && first_bar["seed"] == status.seed
                        && first_bar["mood"] == status.mood.name()
                        && bar == 1
                        && first_bar["track_bars"] == end_bar - 1;
                    if next == end_bar && ((same_track && bar == end_bar) || at_track_end) {
                        end_frame = Some(frame);
                        break;
                    }
                    if !same_track || bar != next || bar >= end_bar {
                        return Err(
                            "a command or track boundary interrupted the requested bars".into()
                        );
                    }
                    debug_assert!(first < frame);
                } else if status.track == self.track && bar == self.start_bar {
                    if self.whole_track {
                        end_bar = status.bars.checked_add(1).ok_or("bar range overflow")?;
                    }
                    fs::create_dir(&self.out)?;
                    files = FILES
                        .iter()
                        .map(|name| {
                            WavWriter::create(
                                self.out.join(format!("{name}.wav")),
                                WavSpec {
                                    channels: 2,
                                    sample_rate: self.rate,
                                    bits_per_sample: 32,
                                    sample_format: SampleFormat::Float,
                                },
                            )
                        })
                        .collect::<std::result::Result<Vec<_>, _>>()?;
                    first_frame = Some(frame);
                    if self.movement.is_some() {
                        tapped.observe_listening_movement();
                    }
                }
                if let Some(first) = first_frame {
                    let instruments: [_; 5] =
                        std::array::from_fn(|role| tapped.instrument_name(role));
                    timeline.push(json!({
                        "frame": frame, "clip_frame": frame - first,
                        "seconds": frame as f64 / f64::from(self.rate),
                        "track_frame": marker.track_frame,
                        "track_seconds": marker.track_frame as f64 / f64::from(self.rate),
                        "track": status.track, "seed": status.seed, "mood": status.mood.name(),
                        "bar": bar, "track_bars": status.bars,
                        "section": status.arrangement, "section_index": status.section,
                        "loop_bar": marker.loop_bar + 1, "loop_bars": marker.loop_bars,
                        "bpm": status.bpm, "key": status.key, "progression": status.progression,
                        "instruments": instruments, "kit": tapped.drum_kit(),
                    }));
                }
            }
            if first_frame.is_some() {
                let channels = [capture.mix]
                    .into_iter()
                    .chain(capture.dry)
                    .chain(capture.sends)
                    .chain(capture.returns)
                    .chain([capture.bed]);
                for (file, stereo) in files.iter_mut().zip(channels) {
                    for sample in stereo {
                        if !sample.is_finite() {
                            return Err(format!("non-finite sample at frame {frame}").into());
                        }
                        file.write_sample(sample)?;
                    }
                }
            }
        }
        let (Some(first), Some(end)) = (first_frame, end_frame) else {
            return Err("requested bars were not reached within --max-seconds".into());
        };
        if tapped.note_hash() != reference.note_hash() {
            return Err("tap changed note history".into());
        }
        for file in files {
            file.finalize()?;
        }
        if let Some(mut trace) = score_trace {
            tapped.finish_score_trace();
            trace.collect(&tapped)?;
            trace.write(&self.out.join("score.json"), self.rate, first, end)?;
            if self.score && !self.whole_track {
                crate::score::previews(&self.out)?;
            }
        }
        let mut manifest = json!({
            "schema": 1, "commit": commit, "tracked_changes": dirty,
            "mood": self.mood.name(), "seed": self.seed, "sample_rate_hz": self.rate,
            "bank": self.bank.name(), "asset_sha256": hashes, "commands": applied,
            "replay_version": self.replay_version as u32,
            "first_frame": first, "frames": end - first, "bars": timeline,
            "mix_null": {"frames_checked": end + 1, "bit_identical": true},
            "note_hash": format!("{:016x}", tapped.note_hash()),
        });
        if let Some((ref mode, _)) = self.movement {
            manifest["movement"] = json!(mode);
        }
        if self.mute_bed {
            manifest["mute_bed"] = json!(true);
        }
        if self.whole_track {
            manifest["whole_track"] = json!(true);
        }
        if self.mood == Mood::Work {
            manifest["sparse_work_hook"] = json!(self
                .sparse_work_hook
                .unwrap_or(self.mood.params().alternate_hook_rests));
        }
        if self.long_work_form {
            manifest["long_work_form"] = json!(true);
        }
        let mut out = fs::File::create(self.out.join("fixture.json"))?;
        serde_json::to_writer_pretty(&mut out, &manifest)?;
        writeln!(out)?;
        println!(
            "{}: {} frames, mixer null verified",
            self.out.display(),
            end - first
        );
        Ok(())
    }
}

fn git(root: &Path, args: &[&str]) -> Result<String> {
    let result = Process::new("git").current_dir(root).args(args).output()?;
    if !result.status.success() {
        return Err(io::Error::other(String::from_utf8_lossy(&result.stderr).trim()).into());
    }
    Ok(String::from_utf8(result.stdout)?.trim().to_owned())
}

pub(crate) fn sha256(bytes: &[u8]) -> Result<String> {
    let mut process = Process::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    process
        .stdin
        .take()
        .ok_or("missing sha256sum stdin")?
        .write_all(bytes)?;
    let result = process.wait_with_output()?;
    if !result.status.success() {
        return Err("sha256sum failed".into());
    }
    Ok(String::from_utf8(result.stdout)?
        .split_whitespace()
        .next()
        .ok_or("empty sha256sum output")?
        .to_owned())
}
