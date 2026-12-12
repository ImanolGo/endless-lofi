//! Mix targets of docs/PLAN.md S1, checked on 600 s of every mood from
//! seeds 1 to 3 (the windows the PR audits use), as their mean: transient
//! punch and crest (moods with drums), and mono lows. 600 s spans three to
//! five tracks: intros, breakdowns and outros drop the drums, and since the
//! form templates of PLAN2 C3 a shorter window measures which forms it
//! lands on more than the mix. One seed alone measures its songs: any
//! change to what a seed composes (a new table entry, a weighted pick)
//! moves it by more than a dB, so the mean of three checks the mix.
//! The bounds sit a little under what the mix measures today, so they catch
//! regressions; `cargo xtask audit` gives the full picture.

use endless_lofi_core::Mood;
use xtask::audit::{audit, Audit};

const SEEDS: [u64; 3] = [1, 2, 3];

#[test]
fn every_mood_meets_the_mix_targets() {
    let results: Vec<(Mood, Vec<Audit>)> = std::thread::scope(|s| {
        let handles: Vec<_> = Mood::ALL
            .iter()
            .map(|&mood| {
                let seeds = SEEDS.map(|seed| s.spawn(move || audit(mood, seed, 600.0, 44_100)));
                (mood, seeds)
            })
            .collect();
        handles
            .into_iter()
            .map(|(mood, hs)| (mood, hs.into_iter().map(|h| h.join().unwrap()).collect()))
            .collect()
    });
    let mut failures = Vec::new();
    for (mood, runs) in results {
        let mean = |f: fn(&Audit) -> f64| runs.iter().map(f).sum::<f64>() / runs.len() as f64;
        let a = MixMean {
            side_mid_low: mean(|a| a.side_mid_low),
            crest: mean(|a| a.crest),
            env_p95_p50: mean(|a| a.env_p95_p50),
        };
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

/// The measures checked, averaged over the seeds.
#[derive(Debug)]
struct MixMean {
    side_mid_low: f64,
    crest: f64,
    env_p95_p50: f64,
}
