//! Drum patterns: a library of grooves, written as one string of 16th
//! steps per instrument, and fills for the end of a section.
//!
//! A lane is 16 steps (one bar, repeated) or 32 (two bars, so the second
//! bar can answer the first). Each character is one 16th:
//!
//! | char | meaning |
//! |---|---|
//! | `X` | accent |
//! | `x` | normal hit |
//! | `o` | soft hit |
//! | `g` | ghost note |
//! | `?` | soft hit, half of the time |
//! | `h` | ghost note, half of the time |
//! | `.` | rest |

use crate::theory::{ENERGIZE, FOCUS, RELAX, WORK};

/// The drum instruments a pattern can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Kick = 0,
    Snare = 1,
    Rim = 2,
    Hat = 3,
    OpenHat = 4,
    Shaker = 5,
}

impl Lane {
    pub const ALL: [Lane; 6] = [
        Lane::Kick,
        Lane::Snare,
        Lane::Rim,
        Lane::Hat,
        Lane::OpenHat,
        Lane::Shaker,
    ];
}

pub struct Pattern {
    pub name: &'static str,
    /// Moods that may use it, as `theory::FOCUS | ...`.
    pub moods: u8,
    /// One string per `Lane`, in `Lane::ALL` order; "" for an unused lane.
    pub lanes: [&'static str; 6],
}

/// A hit read from a lane: velocity (0..1) and the chance it plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub vel: f32,
    pub chance: f32,
}

/// Read the hit at `step` (0..16) of `bar` in a lane string.
pub fn hit(lane: &str, bar: u32, step: u32) -> Option<Hit> {
    let bytes = lane.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let i = (bar as usize * 16 + step as usize) % bytes.len();
    let (vel, chance) = match bytes[i] {
        b'X' => (1.0, 1.0),
        b'x' => (0.82, 1.0),
        b'o' => (0.55, 1.0),
        b'g' => (0.25, 1.0),
        b'?' => (0.55, 0.5),
        b'h' => (0.25, 0.5),
        _ => return None,
    };
    Some(Hit { vel, chance })
}

const F: u8 = FOCUS;
const W: u8 = WORK;
const E: u8 = ENERGIZE;
const R: u8 = RELAX;

const fn p(name: &'static str, moods: u8, lanes: [&'static str; 6]) -> Pattern {
    Pattern { name, moods, lanes }
}

/// Lanes: kick, snare, rim, closed hat, open hat, shaker.
pub const PATTERNS: &[Pattern] = &[
    p(
        "boom bap",
        F | W | E,
        [
            "X.........x.....X......x..x.....",
            "....X..h....X.......X..h....X..g",
            "",
            "x.x.x.x.x.x.x.x.",
            "",
            "",
        ],
    ),
    p(
        "lazy",
        F | R,
        [
            "X......x..x.....",
            "....X.......X..h",
            "",
            "x.o.x.o.x.o.x.o.",
            "",
            "",
        ],
    ),
    p(
        "push",
        F | W | E,
        [
            "X..x......x..x..X..x.......x.x..",
            "....X...h...X.g.....X...h...X...",
            "",
            "x.x.x.xox.x.x.xo",
            "",
            "",
        ],
    ),
    p(
        "half-time",
        F | R,
        [
            "X.....x.........X.........x.....",
            "........X...............X.....h.",
            "",
            "x.o.x.o.x.o.x.o.",
            "",
            "",
        ],
    ),
    p(
        "rim shuffle",
        F | W | R,
        [
            "X.......x.x.....",
            "",
            "....x..h....x...",
            "x.o.x.o.x.o.x.o.",
            "",
            "",
        ],
    ),
    p(
        "four on the floor",
        E,
        [
            "x...x...x...x...",
            "....x.......x..h",
            "",
            "x...x...x...x...",
            "..o...o...o...o.",
            "",
        ],
    ),
    p(
        "16th hats",
        W | E,
        [
            "X.....x...x.....",
            "....X.......X...",
            "",
            "xgogxgogxgogxgog",
            "",
            "",
        ],
    ),
    p(
        "sparse",
        R,
        [
            "X.................x.............",
            "",
            "........x...............x.......",
            "",
            "",
            "o.g.o.g.o.g.o.g.",
        ],
    ),
    p(
        "broken",
        W | E,
        [
            "X......x..x..x..",
            "....X.......X...",
            "",
            "x.x.x.x.x.x.x.x.",
            "..............o.",
            "",
        ],
    ),
    p(
        "ride",
        F | W,
        [
            "X.......x.......",
            "....o..g....o..g",
            "",
            "X...x.o.X...x.o.",
            "",
            "",
        ],
    ),
    p(
        "bossa",
        F | R,
        [
            "X..x....X..x....",
            "",
            "x.....x.....x.......x...x.......",
            "",
            "",
            "o.g.o.g.o.g.o.g.",
        ],
    ),
    p(
        "shaker groove",
        F | W | R,
        [
            "X.....x...x.....",
            "....X.......X...",
            "",
            "",
            "",
            "ogogogogogogogog",
        ],
    ),
];

/// Snare fills for the second half of a section's last bar (steps 8–15).
pub const FILLS: &[&str] = &[
    "........x..gx.x.",
    "........g.g.x.xX",
    "............x.xx",
    "..........x...X.",
    "........xgxgxgxg",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::SLEEP;

    #[test]
    fn lanes_are_one_or_two_bars_of_known_symbols() {
        for p in PATTERNS {
            for lane in p.lanes {
                assert!(matches!(lane.len(), 0 | 16 | 32), "{}: {lane}", p.name);
                assert!(lane.bytes().all(|b| b"Xxog?h.".contains(&b)), "{}", p.name);
            }
            // Every groove has a pulse and a backbeat of some kind.
            assert!(!p.lanes[Lane::Kick as usize].is_empty(), "{}", p.name);
            let backbeat = [Lane::Snare, Lane::Rim, Lane::Hat, Lane::Shaker];
            assert!(backbeat.iter().any(|&l| !p.lanes[l as usize].is_empty()));
        }
        for f in FILLS {
            assert_eq!(f.len(), 16);
            assert!(f[..8].bytes().all(|b| b == b'.'), "fills start mid-bar");
        }
    }

    #[test]
    fn every_drum_mood_has_several_grooves() {
        for bit in [FOCUS, WORK, ENERGIZE, RELAX] {
            let n = PATTERNS.iter().filter(|p| p.moods & bit != 0).count();
            assert!(n >= 5, "mood {bit}: {n}");
        }
        // Sleep has no drums.
        assert!(PATTERNS.iter().all(|p| p.moods & SLEEP == 0));
        assert!(PATTERNS.len() >= 10);
    }

    #[test]
    fn reading_hits() {
        let lane = "X.g?";
        assert_eq!(hit(lane, 0, 0).unwrap().vel, 1.0);
        assert_eq!(hit(lane, 0, 1), None);
        assert_eq!(hit(lane, 0, 2).unwrap().vel, 0.25);
        assert_eq!(hit(lane, 0, 3).unwrap().chance, 0.5);
        assert_eq!(hit("", 0, 0), None);
        // A two-bar lane reads its second bar on odd bars.
        let two = "X...............x...............";
        assert_eq!(hit(two, 1, 0).unwrap().vel, 0.82);
        assert_eq!(hit(two, 2, 0).unwrap().vel, 1.0);
    }
}
