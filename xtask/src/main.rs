//! `cargo xtask loudness [seconds] [seed]`: measure every mood (EBU R 128).

use endless_lofi_core::Mood;
use xtask::{measure, target, CEILING_DBTP, TOLERANCE_LU};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("loudness") => {
            let seconds = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(600.0);
            let seed = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
            loudness(seconds, seed);
        }
        _ => {
            eprintln!("usage: cargo xtask loudness [seconds = 600] [seed = 1]");
            std::process::exit(2);
        }
    }
}

fn loudness(seconds: f32, seed: u64) {
    println!("{seconds} s per mood, seed {seed}, 44.1 kHz");
    println!("mood       integrated  target  range   true peak");
    let mut ok = true;
    for mood in Mood::ALL {
        let l = measure(mood, seed, seconds, 44_100);
        let t = target(mood);
        let good = (l.integrated - t).abs() <= TOLERANCE_LU && l.true_peak <= CEILING_DBTP;
        ok &= good;
        println!(
            "{:<10} {:>6.1} LUFS  {:>5.1}  {:>4.1} LU  {:>5.1} dBTP  {}",
            mood.name(),
            l.integrated,
            t,
            l.range,
            l.true_peak,
            if good { "ok" } else { "OFF" }
        );
    }
    if !ok {
        std::process::exit(1);
    }
}
