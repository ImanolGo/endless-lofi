//! Minimal terminal player. Type a mood name (or its number) and press Enter.
//! Background textures work like sliders: `rain 0.8`, `rain +`, `hiss off`,
//! `room auto`, and `t` to show them. `p` pauses and plays, `n` skips the
//! track, `seed 42` starts over from a seed, `sleep 30` sets a 30-minute
//! sleep timer, `vol 70` sets the volume, and `s` shows what is playing.
//!
//! Commands reach the audio thread through a lock-free ring buffer
//! (`rtrb`), and the audio thread sends its `Status` back the same way.
//!
//! cargo run --release -p endless-lofi-desktop -- focus
//! cargo run --release -p endless-lofi-desktop -- focus --seed 42

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use endless_lofi_core::fx::{Ambience, Texture};
use endless_lofi_core::{Command, Engine, Mood, Status};
use std::io::BufRead;

/// Default fade of the sleep timer (s), and the volume step of `vol +`.
const SLEEP_FADE_S: f32 = 45.0;
const VOLUME_STEP: f32 = 0.1;

/// Parse a transport command: `p`, `play`, `pause`, `n`/`skip`, `seed N`,
/// `sleep MIN [FADE_S]` / `sleep off`, `vol 0–100 | + | -`. `playing` and
/// `volume` are the engine's current state (for `p` and `vol +`). `None` if
/// the input is none of these; otherwise the command and a line to print,
/// or an error.
fn parse_control(
    input: &str,
    playing: bool,
    volume: f32,
) -> Option<Result<(Command, String), String>> {
    let mut words = input.split_whitespace();
    let first = words.next()?;
    let arg = words.next();
    Some(match (first, arg) {
        ("p", None) if playing => Ok((Command::Pause, "paused".into())),
        ("p", None) | ("play", None) => Ok((Command::Play, "playing".into())),
        ("pause", None) => Ok((Command::Pause, "paused".into())),
        ("n" | "skip", None) => Ok((
            Command::Skip,
            "→ next track (after the transition bar)".into(),
        )),
        ("seed", Some(v)) => match v.parse::<u64>() {
            Ok(seed) => Ok((
                Command::SetSeed(seed),
                format!("→ seed {seed}, from track 1 (after the transition bar)"),
            )),
            Err(_) => Err(format!("seed needs a whole number, got '{v}'")),
        },
        ("sleep", Some("off")) => Ok((
            Command::SleepTimer {
                seconds: 0.0,
                fade_seconds: 0.0,
            },
            "sleep timer off".into(),
        )),
        ("sleep", Some(v)) => {
            let fade = match words.next().map(str::parse::<f32>) {
                None => Ok(SLEEP_FADE_S),
                Some(Ok(f)) if f.is_finite() && f >= 0.0 => Ok(f),
                Some(_) => Err("the fade is in seconds, e.g. sleep 30 45".to_string()),
            };
            match (v.parse::<f32>(), fade) {
                (Ok(min), Ok(fade)) if min.is_finite() && min > 0.0 => Ok((
                    Command::SleepTimer {
                        seconds: min * 60.0,
                        fade_seconds: fade,
                    },
                    format!("sleep timer: {min} min, fading over the last {fade} s"),
                )),
                (_, Err(e)) => Err(e),
                _ => Err(format!("sleep needs minutes or 'off', got '{v}'")),
            }
        }
        ("vol", Some(v)) => {
            let level = match v {
                "+" => Ok(volume + VOLUME_STEP),
                "-" => Ok(volume - VOLUME_STEP),
                _ => match v.trim_end_matches('%').parse::<f32>() {
                    Ok(pct) if pct.is_finite() => Ok(pct / 100.0),
                    _ => Err(format!("vol needs 0–100, + or -, got '{v}'")),
                },
            };
            level.map(|l| {
                let l = (l.clamp(0.0, 1.0) * 100.0).round() / 100.0;
                (Command::SetVolume(l), format!("volume {:.0}%", l * 100.0))
            })
        }
        ("seed" | "sleep" | "vol", None) => Err(format!("{first} needs a value")),
        _ => return None,
    })
}

/// A now-playing line from the engine's status.
fn now_playing(st: &Status) -> String {
    let t = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
    let [keys, lead, _, _, bass] = st.instruments;
    let mut line = format!(
        "{} {} · seed {} track {} · {} · {} bpm, key {} · {} · {keys}, {lead}, {bass} · {} in track",
        if st.playing { "▶" } else { "⏸" },
        st.mood.name(),
        st.seed,
        st.track,
        st.arrangement,
        st.bpm,
        st.key,
        st.progression,
        t(st.track_elapsed_s),
    );
    if st.volume < 1.0 {
        line += &format!(" · volume {:.0}%", st.volume * 100.0);
    }
    if let Some(r) = st.sleep_remaining_s {
        line += &format!(" · sleep in {}", t(r));
    }
    line
}

/// One slider step, and where `+` / `-` start from while the mood decides.
const TEXTURE_STEP: f32 = 0.1;
const TEXTURE_DEFAULT: f32 = 0.8;

/// Parse a texture command such as `rain 0.8`, `hiss +`, `room off` or
/// `rain auto` against the current settings. `None` if the input doesn't
/// start with a texture name; `Some(Err)` for a bad value.
fn parse_texture(
    input: &str,
    current: &[Option<f32>; 3],
) -> Option<Result<(Texture, Option<f32>), String>> {
    let mut words = input.split_whitespace();
    let texture = Texture::from_name(words.next()?)?;
    let now = current[texture as usize];
    let level = match words.next() {
        None => {
            return Some(Err(format!(
                "{}: give a level 0–{}, +, -, off or auto",
                texture.name(),
                Ambience::MAX_LEVEL
            )))
        }
        Some("auto") => None,
        Some("off") => Some(0.0),
        Some("on") => Some(now.unwrap_or(TEXTURE_DEFAULT).max(TEXTURE_STEP)),
        Some("+") => Some(now.unwrap_or(TEXTURE_DEFAULT) + TEXTURE_STEP),
        Some("-") => Some(now.unwrap_or(TEXTURE_DEFAULT) - TEXTURE_STEP),
        Some(v) => match v.parse::<f32>() {
            Ok(l) if l.is_finite() => Some(l),
            _ => {
                return Some(Err(format!(
                    "'{v}' isn't a level (0–{}, +, -, off, auto)",
                    Ambience::MAX_LEVEL
                )))
            }
        },
    };
    let level = level.map(|l| (l.clamp(0.0, Ambience::MAX_LEVEL) * 10.0).round() / 10.0);
    Some(Ok((texture, level)))
}

/// One line per texture: a bar of 0.1 steps, or "auto".
fn texture_bars(current: &[Option<f32>; 3]) -> String {
    let cells = (Ambience::MAX_LEVEL / TEXTURE_STEP).round() as usize;
    Texture::ALL
        .iter()
        .map(|&t| {
            let name = t.name();
            match current[t as usize] {
                None => format!("  {name:<10} {} auto", "·".repeat(cells)),
                Some(l) => {
                    let on = ((l / TEXTURE_STEP).round() as usize).min(cells);
                    format!(
                        "  {name:<10} {}{} {l:.1}",
                        "▮".repeat(on),
                        "▯".repeat(cells - on)
                    )
                }
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Stereo frames rendered per engine call. The audio callback works through
/// the host buffer in chunks of this size, so it never has to allocate.
const CHUNK_FRAMES: usize = 1024;

/// Parse `[mood] [--seed N]` in any order. Without `--seed`, use the clock.
fn parse_args() -> (Mood, u64) {
    let mut mood = Mood::Focus;
    let mut seed = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--seed" {
            let value = args.next().unwrap_or_default();
            match value.parse::<u64>() {
                Ok(s) => seed = Some(s),
                Err(_) => {
                    eprintln!("--seed needs a whole number, got '{value}'");
                    std::process::exit(2);
                }
            }
        } else if let Some(m) = Mood::from_name(&arg) {
            mood = m;
        } else {
            eprintln!("unknown argument '{arg}' (usage: endless-lofi [mood] [--seed N])");
            std::process::exit(2);
        }
    }
    let seed = seed.unwrap_or_else(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1)
    });
    (mood, seed)
}

fn main() {
    let (start_mood, seed) = parse_args();

    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .expect("no audio output device");
    let config = device
        .default_output_config()
        .expect("no default output config");
    let sample_rate = config.sample_rate() as f32;
    let channels = config.channels() as usize;
    let stream_config: cpal::StreamConfig = config.into();

    // Lock-free single-producer queues: commands to the audio thread, and
    // its status back, about four times a second.
    let (mut tx, mut rx) = rtrb::RingBuffer::<Command>::new(64);
    let (mut status_tx, mut status_rx) = rtrb::RingBuffer::<Status>::new(8);
    let status_every = (sample_rate / 4.0) as usize;
    let mut since_status = status_every;
    let mut engine = Engine::new(sample_rate, seed, start_mood);
    // The embedded drum kits, loaded before the audio thread starts.
    engine.load_samples(endless_lofi_assets::drum_bank());
    // Fixed scratch buffer, allocated once here and never resized.
    let mut scratch = vec![0.0f32; CHUNK_FRAMES * 2];

    let stream = device
        .build_output_stream(
            stream_config,
            move |out: &mut [f32], _| {
                // Non-blocking command intake: never lock on the audio thread.
                while let Ok(cmd) = rx.pop() {
                    engine.apply(cmd);
                }
                // Host buffers can be any size: render in fixed chunks
                // instead of growing the scratch buffer (no allocation here).
                for out_chunk in out.chunks_mut(CHUNK_FRAMES * channels) {
                    let frames = out_chunk.len() / channels;
                    let stereo = &mut scratch[..frames * 2];
                    engine.render(stereo);
                    for (frame, src) in out_chunk
                        .chunks_exact_mut(channels)
                        .zip(stereo.chunks_exact(2))
                    {
                        for (ch, sample) in frame.iter_mut().enumerate() {
                            *sample = if ch < 2 { src[ch] } else { 0.0 };
                        }
                    }
                }
                since_status += out.len() / channels;
                if since_status >= status_every {
                    since_status = 0;
                    // Dropped if the UI hasn't read the last ones.
                    let _ = status_tx.push(engine.status());
                }
            },
            |err| eprintln!("audio stream error: {err}"),
            None,
        )
        .expect("failed to build output stream (is the device f32?)");
    stream.play().expect("failed to start audio stream");

    println!(
        "endless-lofi — playing '{}' at {} Hz, seed {}",
        start_mood.name(),
        sample_rate,
        seed
    );
    println!("moods: 1 focus · 2 work · 3 energize · 4 relax · 5 sleep · q quit");
    println!("textures: rain|hiss|room <0–1.5 | + | - | off | auto> · t to show");
    println!(
        "p play/pause · n skip · seed N · sleep MIN [FADE_S] | off · vol 0–100 | + | - · s status"
    );
    // The UI's copy of the texture settings (the engine lives on the audio
    // thread), and the latest status it sent.
    let mut textures: [Option<f32>; 3] = [None; 3];
    let mut status: Option<Status> = None;
    let mut send = |cmd: Command| {
        if tx.push(cmd).is_err() {
            println!("busy, try again");
        }
    };
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap_or_default();
        let input = line.trim();
        while let Ok(st) = status_rx.pop() {
            status = Some(st);
        }
        if input == "q" {
            break;
        }
        if input == "t" {
            println!("{}", texture_bars(&textures));
            continue;
        }
        if input == "s" {
            match &status {
                Some(st) => println!("{}", now_playing(st)),
                None => println!("starting…"),
            }
            continue;
        }
        let (playing, volume) = status
            .as_ref()
            .map_or((true, 1.0), |s| (s.playing, s.volume));
        match parse_control(input, playing, volume) {
            Some(Ok((cmd, msg))) => {
                send(cmd);
                // Keep `p` and `vol +` right until the next status arrives.
                if let Some(st) = &mut status {
                    match cmd {
                        Command::Play => st.playing = true,
                        Command::Pause => st.playing = false,
                        Command::SetVolume(v) => st.volume = v,
                        _ => {}
                    }
                }
                println!("{msg}");
                continue;
            }
            Some(Err(e)) => {
                println!("{e}");
                continue;
            }
            None => {}
        }
        match parse_texture(input, &textures) {
            Some(Ok((t, level))) => {
                textures[t as usize] = level;
                send(Command::SetTexture(t, level));
                println!("{}", texture_bars(&textures));
                continue;
            }
            Some(Err(e)) => {
                println!("{e}");
                continue;
            }
            None => {}
        }
        let mood = input
            .parse::<usize>()
            .ok()
            .and_then(|i| Mood::ALL.get(i.wrapping_sub(1)).copied())
            .or_else(|| Mood::from_name(input));
        match mood {
            Some(m) => {
                send(Command::SetMood(m));
                println!("→ switching to {} (after a one-bar transition)", m.name());
            }
            None => println!("unknown mood '{input}'"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_commands() {
        let auto = [None; 3];
        let ok = |input: &str, current: &[Option<f32>; 3]| {
            parse_texture(input, current).unwrap().unwrap()
        };
        assert_eq!(ok("rain 0.8", &auto), (Texture::Rain, Some(0.8)));
        assert_eq!(ok("hiss off", &auto), (Texture::TapeHiss, Some(0.0)));
        assert_eq!(ok("room auto", &auto), (Texture::Room, None));
        // + and - step from the current level, or from the default.
        assert_eq!(ok("rain +", &auto), (Texture::Rain, Some(0.9)));
        assert_eq!(
            ok("rain -", &[Some(0.3), None, None]),
            (Texture::Rain, Some(0.2))
        );
        assert_eq!(
            ok("rain on", &[Some(0.0), None, None]),
            (Texture::Rain, Some(0.1))
        );
        // Clamped to the range.
        assert_eq!(
            ok("rain 7", &auto),
            (Texture::Rain, Some(Ambience::MAX_LEVEL))
        );
        assert_eq!(
            ok("rain -", &[Some(0.0), None, None]),
            (Texture::Rain, Some(0.0))
        );
        // Not a texture: left to the mood parser. Bad values: an error.
        assert!(parse_texture("focus", &auto).is_none());
        assert!(parse_texture("rain lots", &auto).unwrap().is_err());
        assert!(parse_texture("rain", &auto).unwrap().is_err());
    }

    #[test]
    fn control_commands() {
        let ok = |input: &str, playing: bool, volume: f32| {
            parse_control(input, playing, volume).unwrap().unwrap().0
        };
        assert_eq!(ok("p", true, 1.0), Command::Pause);
        assert_eq!(ok("p", false, 1.0), Command::Play);
        assert_eq!(ok("play", true, 1.0), Command::Play);
        assert_eq!(ok("n", true, 1.0), Command::Skip);
        assert_eq!(ok("seed 42", true, 1.0), Command::SetSeed(42));
        assert_eq!(
            ok("sleep 30", true, 1.0),
            Command::SleepTimer {
                seconds: 1800.0,
                fade_seconds: SLEEP_FADE_S
            }
        );
        assert_eq!(
            ok("sleep 15 60", true, 1.0),
            Command::SleepTimer {
                seconds: 900.0,
                fade_seconds: 60.0
            }
        );
        assert_eq!(
            ok("sleep off", true, 1.0),
            Command::SleepTimer {
                seconds: 0.0,
                fade_seconds: 0.0
            }
        );
        assert_eq!(ok("vol 70", true, 1.0), Command::SetVolume(0.7));
        assert_eq!(ok("vol 70%", true, 1.0), Command::SetVolume(0.7));
        assert_eq!(ok("vol +", true, 0.5), Command::SetVolume(0.6));
        assert_eq!(ok("vol +", true, 1.0), Command::SetVolume(1.0));
        assert_eq!(ok("vol -", true, 0.05), Command::SetVolume(0.0));
        // Not a control command: left to the other parsers.
        assert!(parse_control("focus", true, 1.0).is_none());
        assert!(parse_control("rain 0.5", true, 1.0).is_none());
        for bad in [
            "seed x",
            "seed",
            "sleep",
            "sleep -5",
            "sleep 10 x",
            "vol loud",
        ] {
            assert!(parse_control(bad, true, 1.0).unwrap().is_err(), "{bad}");
        }
    }

    #[test]
    fn bars_show_levels_and_auto() {
        let bars = texture_bars(&[Some(0.5), None, Some(0.0)]);
        let lines: Vec<&str> = bars.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].contains("▮▮▮▮▮▯") && lines[0].ends_with("0.5"));
        assert!(lines[1].ends_with("auto"));
        assert!(lines[2].ends_with("0.0") && !lines[2].contains('▮'));
    }
}
