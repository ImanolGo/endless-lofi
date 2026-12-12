//! Mix targets of docs/PLAN.md S1, checked on 600 s of every mood from
//! seed 1 (the window the PR audits use): transient punch and crest (moods
//! with drums), and mono lows. 600 s spans three to five tracks: intros,
//! breakdowns and outros drop the drums, and since the form templates of
//! PLAN2 C3 a shorter window measures which forms it lands on more than
//! the mix.
//! The bounds sit a little under what the mix measures today, so they catch
//! regressions; `cargo xtask audit` gives the full picture.

use endless_lofi_core::Mood;
use xtask::audit::audit;

#[test]
fn every_mood_meets_the_mix_targets() {
    let results: Vec<_> = std::thread::scope(|s| {
        let handles: Vec<_> = Mood::ALL
            .iter()
            .map(|&mood| s.spawn(move || (mood, audit(mood, 1, 600.0, 44_100))))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut failures = Vec::new();
    for (mood, a) in results {
        println!("{:<9} {a:?}", mood.name());
        // Lows stay near mono (references: −14 to −45 dB).
        if a.side_mid_low > -15.0 {
            failures.push(format!(
                "{}: side/mid below 200 Hz {:.1} dB",
                mood.name(),
                a.side_mid_low
            ));
        }
        // Sleep has no drums, so no punch to ask for.
        if mood == Mood::Sleep {
            continue;
        }
        if a.crest < 12.5 {
            failures.push(format!("{}: crest {:.1} dB", mood.name(), a.crest));
        }
        if a.env_p95_p50 < 5.0 {
            failures.push(format!(
                "{}: envelope p95/p50 {:.1} dB",
                mood.name(),
                a.env_p95_p50
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
