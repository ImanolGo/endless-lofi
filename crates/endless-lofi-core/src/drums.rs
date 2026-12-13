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

use crate::groove::Template;
use crate::rng::Rng;
use crate::theory::{ENERGIZE, FOCUS, RELAX, WORK};

/// Where a track's feel comes from: per-instrument timing and velocity,
/// fixed for the whole track (Roger Linn on MPC swing; the analyses of
/// Dilla's beats in docs/RESEARCH.md). Random jitter stays small (±2 ms).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeelRange {
    /// Hat, open hat and shaker swing (0.5 = straight, 0.66 = triplet).
    pub hat_swing: (f32, f32),
    /// Extra offset of the hats against the grid (ms, + = late).
    pub hat_ms: (f32, f32),
    /// How late the snare and rim sit (ms) ...
    pub snare_ms: (f32, f32),
    /// ... or, with this chance, how early (ms).
    pub snare_early: f32,
    pub snare_early_ms: (f32, f32),
    /// How far the bass sits behind the kick (ms).
    pub bass_ms: (f32, f32),
    /// Velocity of off-beat 8th hats relative to the beat.
    pub offbeat: (f32, f32),
}

impl FeelRange {
    /// No drums (sleep): only the bass offset matters.
    pub const NONE: FeelRange = FeelRange {
        hat_swing: (0.5, 0.5),
        hat_ms: (0.0, 0.0),
        snare_ms: (0.0, 0.0),
        snare_early: 0.0,
        snare_early_ms: (0.0, 0.0),
        bass_ms: (3.0, 8.0),
        offbeat: (0.5, 0.5),
    };
}

/// One track's feel, rolled from a `FeelRange`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    pub hat_swing: f32,
    pub hat_ms: f32,
    /// Snare and rim offset (ms, + = late, − = early).
    pub snare_ms: f32,
    pub bass_ms: f32,
    pub offbeat: f32,
    /// A drummer's template (`groove`): per-step velocities and pushes on
    /// top of the above. Set by the engine, not rolled.
    pub groove: Option<&'static Template>,
}

impl Feel {
    pub const STRAIGHT: Feel = Feel {
        hat_swing: 0.5,
        hat_ms: 0.0,
        snare_ms: 0.0,
        bass_ms: 0.0,
        offbeat: 0.5,
        groove: None,
    };

    pub fn roll(rng: &mut Rng, r: &FeelRange) -> Feel {
        let early = rng.chance(r.snare_early);
        let late = rng.range(r.snare_ms.0, r.snare_ms.1);
        let ahead = rng.range(r.snare_early_ms.0, r.snare_early_ms.1);
        Feel {
            hat_swing: rng.range(r.hat_swing.0, r.hat_swing.1),
            hat_ms: rng.range(r.hat_ms.0, r.hat_ms.1),
            snare_ms: if early { -ahead } else { late },
            bass_ms: rng.range(r.bass_ms.0, r.bass_ms.1),
            offbeat: rng.range(r.offbeat.0, r.offbeat.1),
            groove: None,
        }
    }

    /// Timing of a drum hit on 16th `step`: swing as a fraction of a step,
    /// and a fixed offset in ms. The kick sits on the grid, give or take
    /// the template's pushes.
    pub fn timing(&self, lane: Lane, step: u32) -> (f32, f32) {
        let odd = step % 2 == 1;
        let swing = |s: f32| if odd { (s - 0.5) * 2.0 } else { 0.0 };
        let push = self.groove.map_or(0.0, |g| g.deviation(lane, step));
        match lane {
            Lane::Kick => (0.0, push),
            // Ghost notes on odd 16ths swing with the hats.
            Lane::Snare | Lane::Rim => (swing(self.hat_swing), self.snare_ms + push),
            Lane::Hat | Lane::OpenHat | Lane::Shaker => (swing(self.hat_swing), self.hat_ms + push),
            // Hand percussion swings with the hats.
            Lane::Tambourine | Lane::Conga | Lane::Tumba => {
                (swing(self.hat_swing), self.hat_ms + push)
            }
        }
    }

    /// Velocity shape of a lane over the bar, as a ceiling on the
    /// pattern's own velocity. From the template where it has the step
    /// (the kick's range narrowed, so it keeps its weight); otherwise hats
    /// accent the beat, off-beat 8ths sit at `offbeat` and 16ths below
    /// that, and beat 1 is the strongest hit of the bar for the kick and
    /// the hats. Snares keep the pattern's backbeats and ghosts (0.25).
    pub fn velocity(&self, lane: Lane, step: u32) -> f32 {
        if let Some(v) = self.groove.and_then(|g| g.velocity(lane, step)) {
            return if lane == Lane::Kick { 0.4 + 0.6 * v } else { v };
        }
        let beat_one = if step == 0 { 1.0 } else { 0.9 };
        match lane {
            Lane::Kick => beat_one,
            Lane::Snare | Lane::Rim => 1.0,
            Lane::Hat | Lane::OpenHat | Lane::Shaker | Lane::Tambourine => match step % 4 {
                0 => beat_one,
                2 => self.offbeat,
                _ => self.offbeat * 0.7,
            },
            // Hand drums keep their pattern's accents and ghosts.
            Lane::Conga | Lane::Tumba => 1.0,
        }
    }
}

/// The drum instruments a pattern can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Kick = 0,
    Snare = 1,
    Rim = 2,
    Hat = 3,
    OpenHat = 4,
    Shaker = 5,
    /// Hand percussion (PLAN2 I3): played from `PERCUSSION`, not from the
    /// kit's grooves. The conga is the high drum, the tumba the low one.
    Tambourine = 6,
    Conga = 7,
    Tumba = 8,
}

impl Lane {
    pub const ALL: [Lane; 9] = [
        Lane::Kick,
        Lane::Snare,
        Lane::Rim,
        Lane::Hat,
        Lane::OpenHat,
        Lane::Shaker,
        Lane::Tambourine,
        Lane::Conga,
        Lane::Tumba,
    ];
    /// The lanes of a kit's grooves (`Pattern::lanes`).
    pub const KIT: [Lane; 6] = [
        Lane::Kick,
        Lane::Snare,
        Lane::Rim,
        Lane::Hat,
        Lane::OpenHat,
        Lane::Shaker,
    ];
    /// The lanes of a percussion part (`Percussion::lanes`).
    pub const PERC: [Lane; 3] = [Lane::Tambourine, Lane::Conga, Lane::Tumba];
}

pub struct Pattern {
    pub name: &'static str,
    /// Moods that may use it, as `theory::FOCUS | ...`.
    pub moods: u8,
    /// One string per `Lane::KIT` lane, in order; "" for an unused lane.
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
    // B2: grooves that leave the bass room.
    p(
        "two-step",
        W,
        [
            "X......x..x.....X.........x.....",
            "....X.......X.......X.......X..h",
            "",
            "x.x.x.o.x.x.x.o.",
            "",
            "",
        ],
    ),
    p(
        "half-time push",
        F | W | R,
        [
            "X.............x.X..........x....",
            "........X...............X.......",
            "",
            "x.o.x.o.x.o.x.o.",
            "",
            "",
        ],
    ),
];

/// A hand-percussion part, played over the groove on some tracks (PLAN2
/// I3), in the same notation.
pub struct Percussion {
    pub name: &'static str,
    pub moods: u8,
    /// One string per `Lane::PERC` lane (tambourine, conga, tumba), in
    /// order; "" for an unused lane. No chance hits: every pass plays the
    /// same part, and the part takes nothing from the random streams.
    pub lanes: [&'static str; 3],
}

const fn perc(name: &'static str, moods: u8, lanes: [&'static str; 3]) -> Percussion {
    Percussion { name, moods, lanes }
}

/// Lanes: tambourine, conga, tumba. Sparse on purpose: a layer the ear
/// finds a few bars in, never a second drummer.
pub const PERCUSSION: &[Percussion] = &[
    perc(
        "tambourine backbeat",
        F | W | E,
        ["....x.......x...", "", ""],
    ),
    perc("tambourine offbeats", W | E, ["..o...o...o...o.", "", ""]),
    perc("tambourine shuffle", W | E, ["..o.x.o...o.x.o.", "", ""]),
    perc("tumbao", F | W | R, ["", "g...x...g...x.x.", ""]),
    perc(
        "conga and tumba",
        F | W | R | E,
        ["", "......x.........", "..........o.x..."],
    ),
    perc(
        "hand drums, sparse",
        F | R,
        [
            "",
            "................x..o............",
            "x.....................o.........",
        ],
    ),
    perc(
        "congas, busy",
        W | E,
        ["", "..x...x.g.x...x.", "x..........x...."],
    ),
    perc(
        "tambourine and congas",
        W | E,
        ["....x.......x...", "......x.......x.", "x.........o....."],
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
        for p in PERCUSSION {
            assert!(p.lanes.iter().any(|l| !l.is_empty()), "{}", p.name);
            for lane in p.lanes {
                assert!(matches!(lane.len(), 0 | 16 | 32), "{}: {lane}", p.name);
                // No chance hits (see `Percussion::lanes`).
                assert!(lane.bytes().all(|b| b"Xxog.".contains(&b)), "{}", p.name);
            }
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
        // Sleep has no drums, nor percussion.
        assert!(PATTERNS.iter().all(|p| p.moods & SLEEP == 0));
        assert!(PERCUSSION.iter().all(|p| p.moods & SLEEP == 0));
        for bit in [FOCUS, WORK, ENERGIZE, RELAX] {
            let n = PERCUSSION.iter().filter(|p| p.moods & bit != 0).count();
            assert!(n >= 3, "mood {bit}: {n} percussion parts");
        }
        assert!(PATTERNS.len() >= 10);
    }

    #[test]
    fn feel_puts_the_kick_on_the_grid_and_shapes_the_hats() {
        let mut rng = Rng::new(3);
        let range = FeelRange {
            hat_swing: (0.56, 0.6),
            hat_ms: (-4.0, 6.0),
            snare_ms: (10.0, 25.0),
            snare_early: 0.0,
            snare_early_ms: (5.0, 12.0),
            bass_ms: (2.0, 6.0),
            offbeat: (0.4, 0.6),
        };
        for _ in 0..50 {
            let f = Feel::roll(&mut rng, &range);
            assert!((10.0..=25.0).contains(&f.snare_ms));
            for s in 0..16 {
                assert_eq!(f.timing(Lane::Kick, s), (0.0, 0.0));
            }
            // Swung odd 16ths, straight 8ths.
            assert_eq!(f.timing(Lane::Hat, 2).0, 0.0);
            let (swing, _) = f.timing(Lane::Hat, 3);
            assert!((0.12..=0.2).contains(&swing), "{swing}");
            // Hats: beat 1 > other beats > off-beats > 16ths.
            let v = |s| f.velocity(Lane::Hat, s);
            assert!(v(0) > v(4) && v(4) > v(2) && v(2) > v(1));
            assert!((0.4..=0.6).contains(&v(2)));
        }
        // Sometimes the snare is early.
        let early = FeelRange {
            snare_early: 1.0,
            ..range
        };
        let f = Feel::roll(&mut rng, &early);
        assert!((-12.0..=-5.0).contains(&f.snare_ms));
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
