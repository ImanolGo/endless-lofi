//! Development tasks:
//!
//! - `cargo xtask loudness [seconds] [seed]`: EBU R 128 loudness of every mood.
//! - `cargo xtask audit [seconds] [seed]`: the mix measurements of
//!   docs/RESEARCH.md for every mood, and the round-2 scorecard against the
//!   target bands of docs/PLAN2.md section 4.
//! - `cargo xtask bench [seconds] [seeds] [--check]`: render speed per
//!   mood (real-time factor, worst block) and where the time goes, against
//!   the desktop budget of docs/PLAN3.md section 4.
//! - `cargo xtask variety [minutes] [seed]`: what a long session of each
//!   mood is made of (instruments, grooves, progressions, forms, keys...).
//! - `cargo xtask assets`: build the embedded drum kits from
//!   assets/manifest.toml.
//! - `cargo xtask groove`: the groove templates from the Groove MIDI
//!   Dataset (xtask/src/groove.rs).
//! - `cargo xtask android [install]`: build the Android app (and install
//!   it on the connected device or emulator).
//! - `cargo xtask web [out]`: build the web app into `out` (target/site);
//!   `cargo xtask web serve [port]` builds it and serves it on localhost.

use endless_lofi_core::{Mood, ReplayVersion};
use xtask::audit::{audit_versioned, checks, Audit};
use xtask::{measure, target, CEILING_DBTP, TOLERANCE_LU};

/// Counts each thread's heap, for the soak's memory check.
#[global_allocator]
static ALLOC: xtask::soak::Counting = xtask::soak::Counting;

const USAGE: &str = "usage: cargo xtask loudness [seconds = 600] [seed = 1]
       cargo xtask audit    [seconds = 600] [seed = 1] [replay-version]
       cargo xtask loopcost [seconds = 600] [seeds = 4] [variation ...]
       cargo xtask bench    [seconds = 60] [seeds = 5] [--check]
       cargo xtask variety  [minutes = 90] [seed = 1]
       cargo xtask fixture MOOD SEED OUT [options]
       cargo xtask pitch-bench OUT [options]
       cargo xtask score-join OUT
       cargo xtask focus-study OUT
       cargo xtask transitions OUT SEED REPLAY_VERSION
       cargo xtask energize-study SEED OUT [--long]
       cargo xtask relax-study SEED OUT [--long]
       cargo xtask focus-form SEED OUT [--steady]
       cargo xtask sleep-study OUT
       cargo xtask sleep-form SEED OUT [--steady]
       cargo xtask work-rhythm OUT
       cargo xtask work-score SOURCE OUT [--straight]
       cargo xtask work-slice OUT [RECORDED_WAV DOWNBEAT_FRAME]
       cargo xtask work-production SOURCE OUT
       cargo xtask flute-study FIXTURE SAMPLES OUT
       cargo xtask flute-production FIXTURE SAMPLES OUT
       cargo xtask flute-articulation FIXTURE OUT
       cargo xtask assets
       cargo xtask groove
       cargo xtask android [install]
       cargo xtask determinism
       cargo xtask soak [hours = 1] [seed = 1] [--check]
       cargo xtask budgets [--check] [--android]
       cargo xtask web [out = target/site]
       cargo xtask web serve [port = 8080]";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seconds = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(600.0);
    let seed = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    match args.first().map(String::as_str) {
        Some("loudness") => loudness(seconds, seed),
        Some("audit") => {
            let version = args.get(3).map_or(ReplayVersion::CURRENT, |raw| {
                raw.parse()
                    .ok()
                    .and_then(ReplayVersion::from_number)
                    .unwrap_or_else(|| {
                        eprintln!("unknown replay version {raw}");
                        std::process::exit(1);
                    })
            });
            audit_all(seconds, seed, version);
        }
        Some("loopcost") => loopcost(
            seconds,
            args.get(2).and_then(|s| s.parse().ok()).unwrap_or(4),
            &args
                .get(3..)
                .unwrap_or_default()
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
        ),
        Some("bench") => {
            let check = args.iter().any(|a| a == "--check");
            let nums: Vec<&String> = args[1..].iter().filter(|a| !a.starts_with("--")).collect();
            let seconds = nums.first().and_then(|s| s.parse().ok()).unwrap_or(60.0);
            let seeds = nums.get(1).and_then(|s| s.parse().ok()).unwrap_or(5);
            if args.iter().any(|a| a == "--web") {
                bench_web(seconds, seeds, check);
            } else {
                bench(seconds, seeds, check);
            }
        }
        Some("variety") => {
            let minutes = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(90.0);
            variety(minutes, seed);
        }
        Some("fixture") => {
            if let Err(e) = xtask::listening::export(&args[1..]) {
                eprintln!("{e}\n{}", xtask::listening::USAGE);
                std::process::exit(1);
            }
        }
        Some("pitch-bench") => {
            if let Err(e) = xtask::pitch::run(&args[1..]) {
                eprintln!("{e}\n{}", xtask::pitch::USAGE);
                std::process::exit(1);
            }
        }
        Some("score-join") => {
            if let Err(e) = xtask::score_join::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("focus-study") => {
            if let Err(e) = xtask::focus_study::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("transitions") => {
            if let Err(e) = xtask::transitions::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("energize-study") => {
            if let Err(e) = xtask::energize_study::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("relax-study") => {
            if let Err(e) = xtask::relax_study::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("focus-form") => {
            if let Err(e) = xtask::focus_study::form::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("sleep-study") => {
            if let Err(e) = xtask::sleep_study::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("sleep-form") => {
            if let Err(e) = xtask::sleep_study::form::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("work-rhythm") => {
            if let Err(e) = xtask::work_rhythm::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("work-score") => {
            if let Err(e) = xtask::work_score::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("work-slice") => {
            if let Err(e) = xtask::work_score::slice::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("work-production") => {
            if let Err(e) = xtask::work_score::production::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("flute-study") => {
            if let Err(e) = xtask::flute::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("flute-production") => {
            if let Err(e) = xtask::flute::production::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Some("flute-articulation") => {
            if let Err(e) = xtask::flute::production::run_articulation(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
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
        Some("determinism") => determinism(),
        Some("budgets") => budgets(
            args.iter().any(|a| a == "--check"),
            args.iter().any(|a| a == "--android"),
        ),
        Some("soak") => {
            let check = args.iter().any(|a| a == "--check");
            let nums: Vec<&String> = args[1..].iter().filter(|a| !a.starts_with("--")).collect();
            let hours: f64 = nums.first().and_then(|s| s.parse().ok()).unwrap_or(1.0);
            let seed = nums.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
            soak(hours, seed, check);
        }
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}

/// What each round-2 variation costs in loop-likeness (PLAN3 K2): the
/// per-track loop corr of every mood on seeds 1 to `seeds`, with
/// everything on and with each variation off in turn (or only those in
/// `only`). A positive cost means the music is more loop-like without it.
fn loopcost(seconds: f32, seeds: u64, only: &[&str]) {
    use endless_lofi_core::VARIATIONS;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use xtask::audit::{loop_track, loop_track_min};
    let configs: Vec<Option<&str>> = std::iter::once(None)
        .chain(
            VARIATIONS
                .iter()
                .filter(|v| only.is_empty() || only.contains(v))
                .map(|v| Some(*v)),
        )
        .collect();
    let n = configs.len();
    let jobs: Vec<(Mood, u64, usize)> = Mood::ALL
        .iter()
        .flat_map(|&m| (1..=seeds).flat_map(move |s| (0..n).map(move |c| (m, s, c))))
        .collect();
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let started = std::time::Instant::now();
    let mut results: Vec<(usize, Option<f64>)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut out = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&(mood, seed, c)) = jobs.get(i) else {
                            break;
                        };
                        let off: Vec<&str> = configs[c].into_iter().collect();
                        out.push((i, loop_track(mood, seed, seconds, 44_100, &off)));
                    }
                    out
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    });
    results.sort_by_key(|r| r.0);
    let value = |m: usize, s: u64, c: usize| {
        let i = (m * seeds as usize + (s - 1) as usize) * configs.len() + c;
        results[i].1
    };
    println!(
        "loopcost: {seconds} s per mood, seeds 1-{seeds}, 44.1 kHz ({:.0} s): per-track loop corr with everything on, and with each variation off; cost = off minus on, averaged over the seeds (positive: more loop-like without it)\n",
        started.elapsed().as_secs_f64()
    );
    for (m, &mood) in Mood::ALL.iter().enumerate() {
        let on: Vec<f64> = (1..=seeds).filter_map(|s| value(m, s, 0)).collect();
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
        println!(
            "{} (target >= {:.2}): everything on {:.3}  [{}]",
            mood.name(),
            loop_track_min(mood),
            mean(&on),
            on.iter()
                .map(|v| format!("{v:.2}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
        for (c, name) in configs.iter().enumerate().skip(1) {
            let pairs: Vec<(f64, f64)> = (1..=seeds)
                .filter_map(|s| Some((value(m, s, 0)?, value(m, s, c)?)))
                .collect();
            let off: Vec<f64> = pairs.iter().map(|p| p.1).collect();
            let cost = mean(&pairs.iter().map(|(a, b)| b - a).collect::<Vec<_>>());
            println!(
                "  {:<9} off {:.3}  cost {cost:+.3}  [{}]",
                name.unwrap_or(""),
                mean(&off),
                off.iter()
                    .map(|v| format!("{v:.2}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
    }
}

/// The size and licence budgets (PLAN3 R3).
fn budgets(check: bool, android: bool) {
    use xtask::budgets::{after_first_sound, measure, NATIVE, WEB_FIRST_SOUND, WEB_LISTENER};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let report = match measure(&root, android) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    let mb = |b: u64| b as f64 / 1e6;
    println!("web (gzipped at level 9, as a server sends it):");
    let mut files: Vec<_> = report.web.iter().collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.gzipped));
    for f in files.iter().filter(|f| f.gzipped >= 10_000) {
        let later = if after_first_sound(&f.name) {
            "  (after the first sound)"
        } else {
            ""
        };
        println!(
            "  {:<24} {:7.2} MB  {:7.2} MB gzipped{later}",
            f.name,
            mb(f.bytes),
            mb(f.gzipped)
        );
    }
    println!(
        "  {} smaller files: {:.2} MB gzipped",
        files.iter().filter(|f| f.gzipped < 10_000).count(),
        mb(files
            .iter()
            .filter(|f| f.gzipped < 10_000)
            .map(|f| f.gzipped)
            .sum())
    );
    println!(
        "  before the first sound  {:7.2} MB  (budget {:.1} MB)",
        mb(report.first_sound()),
        mb(WEB_FIRST_SOUND)
    );
    println!(
        "  a listener's download   {:7.2} MB  (budget {:.1} MB; the first sound, the instruments and the largest bed)",
        mb(report.listener()),
        mb(WEB_LISTENER)
    );
    println!("  the whole site          {:7.2} MB", mb(report.all()));
    println!("native packages (budget {:.0} MB each):", mb(NATIVE));
    for (name, bytes) in &report.native {
        println!("  {name:<30} {:6.1} MB", mb(*bytes));
    }
    if !android {
        println!("  (the Android package with --android: it builds the app with Gradle)");
    }
    println!("licences:");
    let counts: Vec<String> = report
        .asset_counts
        .iter()
        .map(|(l, n)| format!("{l} {n}"))
        .collect();
    println!(
        "  asset sources: {} (exceptions recorded in docs/ASSETS.md are allowed)",
        counts.join(", ")
    );
    for (source, licence) in &report.asset_exceptions {
        println!("  in the default build by exception: {source} ({licence}); PLAN3 section 4 wants it behind an option");
    }
    println!(
        "  crates in the apps: {}, all under free licences unless listed below",
        report.crates
    );
    let problems = report.problems();
    if problems.is_empty() {
        println!("\nevery budget met");
    } else {
        println!("\nover budget:");
        for p in &problems {
            println!("  {p}");
        }
        if check {
            std::process::exit(1);
        }
    }
}

/// Every mood for `hours`, measured per 10-minute window (PLAN3 R1).
fn soak(hours: f64, seed: u64, check: bool) {
    use xtask::soak::{clock, soak_all, WINDOW_S};
    let seconds = (hours * 3600.0).round().max(1.0) as u32;
    let started = std::time::Instant::now();
    let runs = soak_all(seed, seconds);
    println!(
        "soak: {} per mood, seed {seed}, the instruments loaded, 128-frame blocks at 48 kHz, a thread per mood ({:.0} s); per {} min window: LUFS / peak dBFS / most voices / x real time / the reference render's x real time / heap MB (the mood's thread) / resident MB (the whole process)\n",
        clock(seconds),
        started.elapsed().as_secs_f64(),
        WINDOW_S / 60
    );
    let mut problems = Vec::new();
    for run in &runs {
        println!(
            "{} ({} tracks)",
            run.mood.name(),
            run.windows.last().map_or(0, |w| w.tracks)
        );
        for w in &run.windows {
            println!(
                "  {}  {:6.1}  {:6.1}  {:3}  {}  {}  {}  {}{}{}{}",
                clock(w.start_s),
                w.lufs,
                20.0 * w.peak.max(1e-9).log10(),
                w.max_voices,
                w.rtf.map_or("-".to_string(), |r| format!("{r:5.1}")),
                w.ref_rtf.map_or("-".to_string(), |r| format!("{r:5.1}")),
                w.heap_mb.map_or("-".to_string(), |m| format!("{m:6.1}")),
                w.rss_mb.map_or("-".to_string(), |m| format!("{m:6.1}")),
                if w.non_finite > 0 { "  NOT FINITE" } else { "" },
                if w.stolen > 0 {
                    format!(
                        "  ({} stolen at the limit, the loudest {:.0} dBFS)",
                        w.stolen,
                        20.0 * w.loudest_stolen.max(1e-9).log10()
                    )
                } else {
                    String::new()
                },
                if w.len_s < xtask::soak::MIN_LOUDNESS_S {
                    format!("  ({} s: loudness not held to the target)", w.len_s)
                } else {
                    String::new()
                }
            );
        }
        if let Some(d) = run.drift() {
            println!("  loudness trend {d:+.2} LU an hour");
        }
        if let Some(g) = run.growth_mb() {
            println!("  heap after the first hour {g:+.2} MB");
        }
        if let Some(x) = run.slowdown() {
            println!("  last hour against the first: {x:.2}x the render time");
        }
        problems.extend(run.problems());
    }
    if problems.is_empty() {
        println!("\nno problems: every sample finite and under full scale, every window within {} LU of its target, no voice stolen above -60 dBFS, and (over 2 hours or more) loudness drift within {} LU an hour, each mood's heap not growing after the first hour, and the last hour rendering within 1.25x of the first's time", xtask::soak::WINDOW_LU, xtask::soak::MAX_DRIFT_LU);
    } else {
        println!("\nproblems:");
        for p in &problems {
            println!("  {p}");
        }
        if check {
            std::process::exit(1);
        }
    }
}

/// The note hashes on every target there is here (docs/PLAN3.md R2).
fn determinism() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut failed = false;
    println!("the same seed, the same notes (crates/endless-lofi-core/tests/golden/notes.txt):");
    for (target, result) in xtask::determinism::run(&root) {
        match result {
            Ok(true) => println!("  {target:<22} same"),
            Ok(false) => println!("  {target:<22} skipped: no device (adb)"),
            Err(e) => {
                failed = true;
                println!("  {target:<22} DIFFERENT\n{e}");
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
}

/// Time every mood, one at a time on this thread, then profile seed 1.
fn bench_web(seconds: f64, seeds: u64, check: bool) {
    use xtask::bench::{BLOCK, MAX_WORST_WEB, SR};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let results = match xtask::bench::bench_web(&root, seconds, seeds.max(1)) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    println!(
        "engine.wasm in Node (V8), as the AudioWorklet runs it: {seconds} s per seed, seeds 1-{}, {BLOCK}-frame blocks at {SR} Hz, compiled afresh per seed and warmed up as worklet.js does, instruments loading from the first block",
        seeds.max(1)
    );
    println!(
        "budget: worst block <= {:.0}% (docs/PLAN3.md section 4, web)\n",
        MAX_WORST_WEB * 100.0
    );
    println!(
        "{:<9} {:>7} {:>7} {:>7} {:>7}  {:<18} {:>7}  {:<26} {:>7} {:>7}  gc pauses",
        "mood", "RTF", "p99", "p99.9", "worst", "worst at", "loaded", "loading", "memory", "start"
    );
    let mut failed = false;
    for r in &results {
        let b = &r.bench;
        failed |= !r.passes();
        println!(
            "{:<9} {:>7.1} {:>6.1}% {:>6.1}% {:>6.1}%  seed {} at {:>5.1} s {:>6.1}%  {:>5.1} s, a step <= {:>5.2} ms {:>4.0} MiB {:>4.0} ms  {} blocks, <= {:.0}%{}",
            r.mood,
            b.rtf,
            b.p99 * 100.0,
            b.p999 * 100.0,
            b.worst * 100.0,
            b.worst_at.0,
            b.worst_at.1,
            r.steady * 100.0,
            r.load_s,
            r.step_ms,
            r.memory_mib,
            r.start_ms,
            r.gc_blocks,
            r.gc_worst * 100.0,
            if r.passes() { "" } else { "  OVER BUDGET" }
        );
    }
    println!(
        "\nworst: any block, the start included; loaded: the worst once the instruments are in;\nloading: playback until they are, one step a block, and the longest step; memory: the engine's at the end;\nstart: compiling, the worklet's warm-up and the player, before the first sound (the longest);\ngc pauses: blocks a JavaScript garbage collection overlapped, left out of worst and loaded\n(most come from the bench compiling a module per seed; the worklet allocates a few bytes a status)"
    );
    if results.first().is_some_and(|r| !r.bench.cpu_time) {
        println!("(real-time factor from wall time: this Node has no per-thread CPU time)");
    }
    if check && failed {
        eprintln!("\nover the web budget of docs/PLAN3.md section 4");
        std::process::exit(1);
    }
}

fn bench(seconds: f64, seeds: u64, check: bool) {
    use xtask::bench::{self, BLOCK, MAX_WORST, MIN_RTF, SR};
    let seeds: Vec<u64> = (1..=seeds.max(1)).collect();
    println!(
        "{seconds} s per seed, seeds 1-{}, {BLOCK}-frame blocks at {SR} Hz ({:.2} ms), one thread",
        seeds.len(),
        BLOCK as f64 * 1000.0 / SR as f64
    );
    println!(
        "budget: real-time factor >= {MIN_RTF}, worst block <= {:.0}%\n",
        MAX_WORST * 100.0
    );
    println!(
        "{:<9} {:>7} {:>7} {:>7} {:>7}  {:<18}",
        "mood", "RTF", "p99", "p99.9", "worst", "worst at"
    );
    let mut failed = false;
    for &mood in Mood::ALL.iter() {
        let b = bench::bench(mood, &seeds, seconds);
        let pass = b.passes();
        failed |= !pass;
        println!(
            "{:<9} {:>7.1} {:>6.1}% {:>6.1}% {:>6.1}%  seed {} at {:>5.1} s{}",
            mood.name(),
            b.rtf,
            b.p99 * 100.0,
            b.p999 * 100.0,
            b.worst * 100.0,
            b.worst_at.0,
            b.worst_at.1,
            if pass { "" } else { "  OVER BUDGET" }
        );
        if !b.cpu_time {
            println!("          (real-time factor from wall time: no per-thread CPU time here)");
        }
    }

    let clock = bench::clock_cost();
    println!(
        "\nwhere the time goes, seed 1 ({seconds} s, a clock read of {clock:.0} ns taken out):"
    );
    for &mood in Mood::ALL.iter() {
        let p = bench::profile(mood, 1, seconds);
        let (stages, kinds) = bench::shares(&p, clock);
        let fmt = |v: &[(&str, f64)]| {
            v.iter()
                .map(|(n, s)| format!("{n} {:.0}%", s * 100.0))
                .collect::<Vec<_>>()
                .join(", ")
        };
        println!("{:<9} stages: {}", mood.name(), fmt(&stages));
        println!(
            "{:<9} voices: {} (at most {} at once)",
            "",
            fmt(&kinds),
            p.peak_voices
        );
    }
    if check && failed {
        eprintln!("\nover the desktop budget of docs/PLAN3.md section 4");
        std::process::exit(1);
    }
}

/// Measure every mood in parallel and print one row each.
fn audit_all(seconds: f32, seed: u64, version: ReplayVersion) {
    let results: Vec<(Mood, Audit)> = std::thread::scope(|s| {
        let handles: Vec<_> = Mood::ALL
            .iter()
            .map(|&mood| {
                s.spawn(move || (mood, audit_versioned(mood, seed, seconds, 44_100, version)))
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!(
        "{seconds} s per mood, seed {seed}, replay version {}, 44.1 kHz. Columns as in docs/RESEARCH.md.",
        version as u32
    );
    println!(
        "mood        LUFS  dBTP  drums/music  crest  env p95/p50  level std  side/mid<200  roll-off 99%  centroid  loop corr"
    );
    for &(mood, a) in &results {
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
    scorecard(&results);
}

/// The round-2 scorecard: every metric per mood against its target band
/// (docs/PLAN2.md section 4). A value outside its band is marked "low" or
/// "high"; the band is on the line under it.
fn scorecard(results: &[(Mood, Audit)]) {
    let rows: Vec<_> = results.iter().map(|(m, a)| checks(*m, a)).collect();
    let outside = rows
        .iter()
        .flatten()
        .filter(|c| matches!((c.value, c.band), (Some(v), Some(b)) if b.place(v) != 0))
        .count();
    println!();
    println!("Targets (docs/PLAN2.md section 4): {outside} values outside their band.");
    print!("{:<24}", "metric");
    for (mood, _) in results {
        print!("{:>18}", mood.name());
    }
    println!();
    for i in 0..rows[0].len() {
        let name = rows[0][i].name;
        print!("{name:<24}");
        for r in &rows {
            let c = &r[i];
            let cell = match c.value {
                None => "—".to_string(),
                Some(v) => {
                    let mark = match c.band.map(|b| b.place(v)) {
                        Some(-1) => " low",
                        Some(1) => " high",
                        _ => "",
                    };
                    format!("{v:.*}{mark}", c.digits)
                }
            };
            print!("{cell:>18}");
        }
        println!();
        if rows.iter().any(|r| r[i].band.is_some()) {
            print!("{:<24}", "");
            for r in &rows {
                let band = r[i].band.map_or("".into(), |b| b.text(r[i].digits));
                print!("{:>18}", band);
            }
            println!();
        }
    }
}

/// `cargo xtask variety`: every mood in parallel, one report each.
fn variety(minutes: f32, seed: u64) {
    let reports: Vec<String> = std::thread::scope(|s| {
        let handles: Vec<_> = Mood::ALL
            .iter()
            .map(|&mood| {
                s.spawn(move || {
                    let tracks = xtask::variety::tracks(mood, seed, minutes);
                    xtask::variety::report(mood, minutes, &tracks)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!("{minutes} min per mood, seed {seed}. \"!\": one instrument over 25% of a role.");
    for r in reports {
        println!("\n{r}");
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
        // Not target/web: that is the `web` profile's build folder.
        _ => root.join("target/site"),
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
