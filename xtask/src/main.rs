//! Development tasks:
//!
//! - `cargo xtask loudness [seconds] [seed]`: EBU R 128 loudness of every mood.
//! - `cargo xtask audit [seconds] [seed]`: the mix measurements of
//!   docs/RESEARCH.md for every mood.
//! - `cargo xtask assets`: build the embedded drum kits from
//!   assets/manifest.toml.
//! - `cargo xtask groove`: the groove templates from the Groove MIDI
//!   Dataset (xtask/src/groove.rs).
//! - `cargo xtask android [install]`: build the Android app (and install
//!   it on the connected device or emulator).
//! - `cargo xtask web [out]`: build the web app into `out` (target/web);
//!   `cargo xtask web serve [port]` builds it and serves it on localhost.

use endless_lofi_core::Mood;
use xtask::audit::{audit, Audit};
use xtask::{measure, target, CEILING_DBTP, TOLERANCE_LU};

const USAGE: &str = "usage: cargo xtask loudness [seconds = 600] [seed = 1]
       cargo xtask audit    [seconds = 600] [seed = 1]
       cargo xtask assets
       cargo xtask groove
       cargo xtask android [install]
       cargo xtask web [out = target/web]
       cargo xtask web serve [port = 8080]";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seconds = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(600.0);
    let seed = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    match args.first().map(String::as_str) {
        Some("loudness") => loudness(seconds, seed),
        Some("audit") => audit_all(seconds, seed),
        Some("assets") => {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
            if let Err(e) = xtask::kits::build(&root) {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        Some("groove") => {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
            if let Err(e) = xtask::groove::build(&root) {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        Some("android") => {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
            let install = args.get(1).is_some_and(|a| a == "install");
            if let Err(e) = xtask::android::build(&root, install) {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        Some("web") => web(&args[1..]),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}

/// Measure every mood in parallel and print one row each.
fn audit_all(seconds: f32, seed: u64) {
    let results: Vec<(Mood, Audit)> = std::thread::scope(|s| {
        let handles: Vec<_> = Mood::ALL
            .iter()
            .map(|&mood| s.spawn(move || (mood, audit(mood, seed, seconds, 44_100))))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!("{seconds} s per mood, seed {seed}, 44.1 kHz. Columns as in docs/RESEARCH.md.");
    println!(
        "mood        LUFS  dBTP  drums/music  crest  env p95/p50  level std  side/mid<200  roll-off 99%  centroid  loop corr"
    );
    for (mood, a) in results {
        let drums = a
            .drums_to_music
            .map_or("—".into(), |d| format!("{d:+.1} dB"));
        let loop_corr = a
            .loop_corr
            .map_or("—".into(), |(c, lag)| format!("{c:.2} at {lag:.1} s"));
        println!(
            "{:<9} {:>6.1} {:>5.1}  {:>11}  {:>5.1}  {:>11.1}  {:>9.1}  {:>12.1}  {:>9.0} Hz  {:>5.0} Hz  {}",
            mood.name(),
            a.lufs,
            a.true_peak,
            drums,
            a.crest,
            a.env_p95_p50,
            a.level_std,
            a.side_mid_low,
            a.rolloff99,
            a.centroid,
            loop_corr
        );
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

/// `cargo xtask web [out]` and `cargo xtask web serve [port]`.
fn web(args: &[String]) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let serve = args.first().is_some_and(|a| a == "serve");
    let out = match (serve, args.first()) {
        (false, Some(dir)) => std::path::PathBuf::from(dir),
        _ => root.join("target/web"),
    };
    let result = xtask::web::build(&root, &out).and_then(|files| {
        for f in &files {
            let size = std::fs::metadata(out.join(f)).map_or(0, |m| m.len());
            println!("{:>10}  {f}", size);
        }
        println!("built {}", out.display());
        if serve {
            let port = args.get(1).and_then(|p| p.parse().ok()).unwrap_or(8080);
            xtask::web::serve(&out, port)
        } else {
            Ok(())
        }
    });
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
