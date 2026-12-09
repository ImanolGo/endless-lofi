//! Minimal terminal player. Type a mood name (or its number) and press Enter.
//!
//! cargo run --release -p hushbeat-desktop -- focus

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use hushbeat_core::{Engine, Mood};
use std::io::BufRead;
use std::sync::mpsc;

enum Command {
    SetMood(Mood),
}

fn main() {
    let start_mood = std::env::args()
        .nth(1)
        .and_then(|s| Mood::from_name(&s))
        .unwrap_or(Mood::Focus);
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);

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
    // Pre-allocated scratch buffer; resized only if the host asks for more.
    let mut scratch = vec![0.0f32; 8192];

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
                let frames = out.len() / channels;
                if scratch.len() < frames * 2 {
                    scratch.resize(frames * 2, 0.0);
                }
                let stereo = &mut scratch[..frames * 2];
                engine.render(stereo);
                for (frame, src) in out.chunks_exact_mut(channels).zip(stereo.chunks_exact(2)) {
                    for (ch, sample) in frame.iter_mut().enumerate() {
                        *sample = if ch < 2 { src[ch] } else { 0.0 };
                    }
                }
            },
            |err| eprintln!("audio stream error: {err}"),
            None,
        )
        .expect("failed to build output stream (is the device f32?)");
    stream.play().expect("failed to start audio stream");

    println!(
        "hushbeat — playing '{}' at {} Hz",
        start_mood.name(),
        sample_rate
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
