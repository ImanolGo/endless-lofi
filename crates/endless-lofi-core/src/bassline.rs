//! Bass lines: patterns of chord degrees per bar, approach notes into the
//! next chord, and walk-ups into a new section.
//!
//! A pattern is 16 characters, one per 16th step of a bar:
//!
//! | char | note |
//! |---|---|
//! | `R` | root |
//! | `5` | fifth (below the root when that sits better) |
//! | `8` | root an octave up |
//! | `3` | third |
//! | `7` | seventh |
//! | `a` | approach: a note leading into the next chord's root if the chord changes within a beat, otherwise the fifth |
//! | `g` | ghost root: quiet and short |
//! | `.` | rest (the note before rings on) |
//!
//! Chord changes always land on the root, whatever the pattern says.

use crate::theory::{self, Chord, ENERGIZE, FOCUS, RELAX, SLEEP, WORK};

/// Lowest note the bass may play (G1) and the octave its roots sit in.
pub const LOWEST: i32 = 31;
pub const ROOT_OCTAVE: i32 = 36;

pub struct Pattern {
    pub name: &'static str,
    pub moods: u8,
    pub steps: &'static str,
}

const F: u8 = FOCUS;
const W: u8 = WORK;
const E: u8 = ENERGIZE;
const R: u8 = RELAX;
const S: u8 = SLEEP;

const fn p(name: &'static str, moods: u8, steps: &'static str) -> Pattern {
    Pattern { name, moods, steps }
}

pub const PATTERNS: &[Pattern] = &[
    p("held", F | R | S, "R..............."),
    p("breathing", R | S, "R...........5..."),
    p("pulse", F | W | E | R, "R.........R....."),
    p("two-feel", F | W | R, "R.......5......."),
    p("dotted", F | W | E | R, "R.....5.....8..."),
    p("walking", F | W, "R...3...5...a..."),
    p("pushed", W | E, "R.....R...5...a."),
    p("syncopated", W | E, "R..R......5..a.."),
    p("octaves", E, "R...8...R.g.8..."),
];

/// How approach notes lead into the next root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Approach {
    /// A semitone below.
    Below,
    /// A semitone above.
    Above,
    /// The next chord's dominant (a fifth above, played a fourth below).
    Dominant,
}

impl Approach {
    pub const ALL: [Approach; 3] = [Approach::Below, Approach::Above, Approach::Dominant];

    pub fn note(self, target: i32) -> i32 {
        match self {
            Approach::Below => target - 1,
            Approach::Above => target + 1,
            Approach::Dominant => target - 5,
        }
    }
}

/// A walk-up into a new section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkUp {
    /// Three scale steps up to the new root.
    Scale,
    /// Three semitones up to the new root.
    Chromatic,
    /// The new chord's dominant twice, then a semitone below the root.
    Fifth,
}

impl WalkUp {
    pub const ALL: [WalkUp; 3] = [WalkUp::Scale, WalkUp::Chromatic, WalkUp::Fifth];
}

/// Most notes in a walk-up.
pub const WALK_NOTES: usize = 3;

/// The notes of a walk-up to `target` (a MIDI root) in the second half of
/// a bar, as `(step, note)`. Walks down from above instead when walking up
/// would go below `LOWEST`.
pub fn walk_up(kind: WalkUp, target: i32, key: i32, scale: &[i32]) -> [(u32, i32); WALK_NOTES] {
    let up = |t: i32, dir: i32| -> [(u32, i32); WALK_NOTES] {
        match kind {
            WalkUp::Scale => [
                (10, theory::scale_walk(t, key, scale, -3 * dir)),
                (12, theory::scale_walk(t, key, scale, -2 * dir)),
                (14, theory::scale_walk(t, key, scale, -dir)),
            ],
            WalkUp::Chromatic => [(10, t - 3 * dir), (12, t - 2 * dir), (14, t - dir)],
            WalkUp::Fifth => [(10, t - 5 * dir), (12, t - 5 * dir), (14, t - dir)],
        }
    };
    let notes = up(target, 1);
    if notes.iter().all(|&(_, n)| n >= LOWEST) {
        notes
    } else {
        up(target, -1)
    }
}

/// The root of `chord` in the bass register.
pub fn root(key: i32, chord: Chord) -> i32 {
    ROOT_OCTAVE + (key + chord.root).rem_euclid(12)
}

/// The note a pattern character asks for over `chord`, or `None` for a
/// rest. `next` is the next chord's root when the chord changes within a
/// beat. Returns `(note, ghost)`.
pub fn note(
    c: u8,
    key: i32,
    chord: Chord,
    next: Option<i32>,
    approach: Approach,
) -> Option<(i32, bool)> {
    let r = root(key, chord);
    let iv = |want: &[i32]| -> i32 {
        chord
            .quality
            .intervals()
            .iter()
            .copied()
            .find(|i| want.contains(i))
            .unwrap_or(want[0])
    };
    // A fifth below the root when the root sits high, so the line stays low.
    let fifth = |r: i32| {
        let f = r + iv(&[7, 6]);
        if f > ROOT_OCTAVE + 12 {
            f - 12
        } else {
            f
        }
    };
    let n = match c {
        b'R' => r,
        b'g' => return Some((r, true)),
        b'5' => fifth(r),
        b'8' => r + 12,
        b'3' => r + iv(&[4, 3, 5]),
        b'7' => r + iv(&[10, 11, 9]),
        b'a' => match next {
            Some(t) => approach.note(t),
            None => fifth(r),
        },
        _ => return None,
    };
    Some((n, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::{Quality, MAJOR};

    #[test]
    fn patterns_are_one_bar_of_known_symbols_starting_on_the_root() {
        for p in PATTERNS {
            assert_eq!(p.steps.len(), 16, "{}", p.name);
            assert!(
                p.steps.bytes().all(|b| b"R58373ag.".contains(&b)),
                "{}",
                p.name
            );
            assert_eq!(p.steps.as_bytes()[0], b'R', "{}", p.name);
            assert!(p.moods != 0);
        }
        for bit in [FOCUS, WORK, ENERGIZE, RELAX, SLEEP] {
            let n = PATTERNS.iter().filter(|p| p.moods & bit != 0).count();
            assert!(n >= 2, "mood {bit}: {n}");
        }
    }

    #[test]
    fn degrees_follow_the_chord() {
        let am7b5 = Chord {
            root: 9,
            quality: Quality::Min7b5,
        };
        // A is MIDI 45 in the root octave.
        assert_eq!(
            note(b'R', 0, am7b5, None, Approach::Below),
            Some((45, false))
        );
        // Diminished fifth, below the root since the root sits high.
        assert_eq!(
            note(b'5', 0, am7b5, None, Approach::Below),
            Some((39, false))
        );
        assert_eq!(
            note(b'3', 0, am7b5, None, Approach::Below),
            Some((48, false))
        );
        assert_eq!(
            note(b'7', 0, am7b5, None, Approach::Below),
            Some((55, false))
        );
        assert_eq!(note(b'.', 0, am7b5, None, Approach::Below), None);
        assert_eq!(
            note(b'g', 0, am7b5, None, Approach::Below),
            Some((45, true))
        );
        // Approach notes lead into the next root, or fall back to the fifth.
        assert_eq!(
            note(b'a', 0, am7b5, Some(38), Approach::Below),
            Some((37, false))
        );
        assert_eq!(
            note(b'a', 0, am7b5, Some(38), Approach::Above),
            Some((39, false))
        );
        assert_eq!(
            note(b'a', 0, am7b5, Some(38), Approach::Dominant),
            Some((33, false))
        );
        assert_eq!(
            note(b'a', 0, am7b5, None, Approach::Dominant),
            Some((39, false))
        );
    }

    #[test]
    fn walk_ups_arrive_from_a_step_away_and_stay_in_range() {
        for target in 33..48 {
            for kind in WalkUp::ALL {
                let w = walk_up(kind, target, 0, MAJOR);
                let last = w[WALK_NOTES - 1].1;
                assert!((last - target).abs() <= 2, "{kind:?} {w:?} -> {target}");
                assert!(w.iter().all(|&(s, n)| (8..16).contains(&s) && n >= LOWEST));
                assert!(w.windows(2).all(|p| p[0].0 < p[1].0));
            }
        }
        // C major into C (36): G, A, B.
        let w = walk_up(WalkUp::Scale, 36, 0, MAJOR);
        assert_eq!(w.map(|(_, n)| n), [31, 33, 35]);
        // Into A1 (33), walking up would start below G1, so the line comes
        // down from above instead: D, C, B.
        let w = walk_up(WalkUp::Scale, 33, 0, MAJOR);
        assert_eq!(w.map(|(_, n)| n), [38, 36, 35]);
    }
}
