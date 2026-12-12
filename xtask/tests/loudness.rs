//! EBU R 128 loudness of every mood: −16 LUFS integrated (sleep −20),
//! true peak at or below −1 dBTP. Lives here, not in the core, because the
//! meter is a dependency (AGENTS.md hard rule 2).

use endless_lofi_core::Mood;
use xtask::{measure, target, CEILING_DBTP};

/// Songs differ by about ±1 LU between seeds (`cargo xtask loudness`
/// measures longer and wider). This checks the calibration, not each song:
/// the mean of three seeds' first 180 s, as the levels are set from the
/// mean of three (one seed alone moves whenever what it composes does).
const TOLERANCE_LU: f64 = 1.5;
const SEEDS: [u64; 3] = [1, 2, 3];

#[test]
fn every_mood_meets_the_loudness_target() {
    let results: Vec<_> = std::thread::scope(|s| {
        let handles: Vec<_> = Mood::ALL
            .iter()
            .map(|&mood| {
                let seeds = SEEDS.map(|seed| s.spawn(move || measure(mood, seed, 180.0, 44_100)));
                (mood, seeds)
            })
            .collect();
        handles
            .into_iter()
            .map(|(mood, hs)| {
                let runs: Vec<_> = hs.into_iter().map(|h| h.join().unwrap()).collect();
                let n = runs.len() as f64;
                let integrated = runs.iter().map(|l| l.integrated).sum::<f64>() / n;
                let true_peak = runs.iter().map(|l| l.true_peak).fold(f64::MIN, f64::max);
                (mood, integrated, true_peak)
            })
            .collect()
    });
    let mut failures = Vec::new();
    for (mood, integrated, true_peak) in results {
        let t = target(mood);
        println!(
            "{:<9} {integrated:6.1} LUFS (target {t}), {true_peak:5.1} dBTP",
            mood.name()
        );
        if (integrated - t).abs() > TOLERANCE_LU {
            failures.push(format!("{}: {integrated:.1} LUFS, target {t}", mood.name()));
        }
        // The ceiling holds on every seed.
        if true_peak > CEILING_DBTP {
            failures.push(format!("{}: true peak {true_peak:.1} dBTP", mood.name()));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
