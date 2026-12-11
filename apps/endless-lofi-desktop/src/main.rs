//! Minimal terminal player. Type a mood name (or its number) and press Enter.
//! Background textures work like sliders: `rain 0.8`, `rain +`, `hiss off`,
//! `room auto`, and `t` to show them.
//!
//! cargo run --release -p endless-lofi-desktop -- focus
//! cargo run --release -p endless-lofi-desktop -- focus --seed 42

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use endless_lofi_core::fx::{Ambience, Texture};
use endless_lofi_core::{Engine, Mood};
use std::io::BufRead;
use std::sync::mpsc;

enum Command {
    SetMood(Mood),
    SetTexture(Texture, Option<f32>),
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

    let (tx, rx) = mpsc::channel::<Command>();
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
                while let Ok(cmd) = rx.try_recv() {
                    match cmd {
                        Command::SetMood(m) => engine.set_mood(m),
                        Command::SetTexture(t, level) => engine.set_texture(t, level),
                    }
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
    // The UI's copy of the texture settings (the engine lives on the audio
    // thread).
    let mut textures: [Option<f32>; 3] = [None; 3];
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap_or_default();
        let input = line.trim();
        if input == "q" {
            break;
        }
        if input == "t" {
            println!("{}", texture_bars(&textures));
            continue;
        }
        match parse_texture(input, &textures) {
            Some(Ok((t, level))) => {
                textures[t as usize] = level;
                let _ = tx.send(Command::SetTexture(t, level));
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
                let _ = tx.send(Command::SetMood(m));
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
    fn bars_show_levels_and_auto() {
        let bars = texture_bars(&[Some(0.5), None, Some(0.0)]);
        let lines: Vec<&str> = bars.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].contains("▮▮▮▮▮▯") && lines[0].ends_with("0.5"));
        assert!(lines[1].ends_with("auto"));
        assert!(lines[2].ends_with("0.0") && !lines[2].contains('▮'));
    }
}
