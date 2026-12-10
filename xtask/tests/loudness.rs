//! EBU R 128 loudness of every mood: −16 LUFS integrated (sleep −20),
//! true peak at or below −1 dBTP. Lives here, not in the core, because the
//! meter is a dependency (AGENTS.md hard rule 2).

use endless_lofi_core::Mood;
use xtask::{measure, target, CEILING_DBTP};

/// Songs differ by about ±1 LU between seeds (`cargo xtask loudness`
/// measures longer and wider). This checks the calibration, not each song.
const TOLERANCE_LU: f64 = 1.5;

#[test]
fn every_mood_meets_the_loudness_target() {
    let results: Vec<_> = std::thread::scope(|s| {
        let handles: Vec<_> = Mood::ALL
            .iter()
            .map(|&mood| s.spawn(move || (mood, measure(mood, 1, 180.0, 44_100))))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut failures = Vec::new();
    for (mood, l) in results {
        let t = target(mood);
        println!(
            "{:<9} {:6.1} LUFS (target {t}), {:5.1} dBTP",
            mood.name(),
            l.integrated,
            l.true_peak
        );
        if (l.integrated - t).abs() > TOLERANCE_LU {
            failures.push(format!(
                "{}: {:.1} LUFS, target {t}",
                mood.name(),
                l.integrated
            ));
        }
        if l.true_peak > CEILING_DBTP {
            failures.push(format!(
                "{}: true peak {:.1} dBTP",
                mood.name(),
                l.true_peak
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
