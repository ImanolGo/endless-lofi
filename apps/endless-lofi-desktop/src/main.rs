//! Minimal terminal player. Type a mood name (or its number) and press Enter.
//!
//! cargo run --release -p endless-lofi-desktop -- focus
//! cargo run --release -p endless-lofi-desktop -- focus --seed 42

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use endless_lofi_core::{Engine, Mood};
use std::io::BufRead;
use std::sync::mpsc;

enum Command {
    SetMood(Mood),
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
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap_or_default();
        let input = line.trim();
        if input == "q" {
            break;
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
