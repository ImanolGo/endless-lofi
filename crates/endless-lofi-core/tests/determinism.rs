//! Determinism across targets (docs/PLAN3.md R2): the same seed composes
//! the same music everywhere. For a grid of seeds and moods, the hash of
//! every note composed in the first minutes (`Engine::composed_hash`) is
//! kept in `tests/golden/notes.txt`, and this test must pass unchanged on
//! x86-64, on ARM64 and in WebAssembly (`cargo xtask determinism` runs
//! the last two). The file is compiled in, so the test needs no files on
//! the device.
//!
//! A change to composition changes the hashes: rewrite them with the
//! sound PR (rule 6), on x86-64:
//!
//! ```sh
//! GOLDEN=bless cargo test -p endless-lofi-core --test determinism
//! ```

use endless_lofi_core::{Engine, Mood};
use std::fmt::Write as _;

/// Seeds 1 to 4 and two large ones, every mood.
const SEEDS: [u64; 6] = [1, 2, 3, 4, 0x5EED_0000_0001, u64::MAX];
/// Long enough for several tracks.
const SECONDS: u32 = 900;

fn render() -> String {
    let mut file = format!("# seconds {SECONDS}: mood, seed, note hash\n");
    for mood in Mood::ALL {
        for seed in SEEDS {
            let h = Engine::composed_hash(seed, mood, SECONDS);
            writeln!(file, "{:<9} {seed:>20} {h:016x}", mood.name()).unwrap();
        }
    }
    file
}

#[test]
fn every_target_composes_the_same_notes() {
    let now = render();
    if std::env::var("GOLDEN").as_deref() == Ok("bless") {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/notes.txt");
        std::fs::write(path, &now).unwrap();
        return;
    }
    let was = include_str!("golden/notes.txt");
    let changed: Vec<String> = was
        .lines()
        .zip(now.lines())
        .filter(|(a, b)| a != b)
        .map(|(a, b)| format!("  was {a}\n  now {b}"))
        .collect();
    assert!(
        changed.is_empty() && was.lines().count() == now.lines().count(),
        "the composed notes changed:\n{}\nIf meant (a sound PR, rule 6), on x86-64: \
         GOLDEN=bless cargo test -p endless-lofi-core --test determinism",
        changed.join("\n")
    );
}
