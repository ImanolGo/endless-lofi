//! Bass lines: patterns of chord degrees per bar, approach notes into the
//! next chord, and walk-ups into a new section.
//!
//! A pattern is 16 characters, one per 16th step of a bar, or 32 for a
//! two-bar shape (a call in bar 1 and its answer in bar 2):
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
//! | `x` | dead note: a muted, nearly pitchless thump |
//! | `o` | octave pop: the root an octave up, short and accented |
//! | `>` | anticipation: the next chord's root, an 8th or 16th early, ringing over the change |
//! | `w` | walking tone: a scale step above the root (walking lines) |
//! | `.` | rest (the note before rings on) |
//!
//! Chord changes always land on the root, whatever the pattern says.

use crate::rng::Rng;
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
    // B2: dead notes, pops, anticipations, two-bar shapes, half-time.
    p("dead notes", F | W | E, "R.x...5.R.x...a."),
    p("octave pop", W | E, "R.....o...R...o."),
    p("anticipate", F | W | R, "R.......5.....>."),
    p("late anticipation", R | S, "R..............>"),
    p("call and answer", F | W, "R.....5.........R...5...8.7.5..."),
    p("half-time", F | R | S, "R...............5..............."),
    p("lazy fifth", F | R, "R......5........"),
    p("boom", F | W | E, "R.........R.x..."),
    p("bounce", E, "R.x.R...5.x.R..."),
    p("sevenths", F | R, "R.......7.....5."),
    p("tenth up", F | W | R, "R.......3.....5."),
    p("push and pop", E, "R..R...o..R...o."),
    p("dotted dead", F | W, "R.....5.x...8..."),
    p("soul", F | W | E, "R..5..R...5.x.a."),
    p("long answer", R | S, "R.......................5......."),
    p("two-bar walk", F | W, "R...3...5...a...R...5...3...>..."),
];

/// How a pattern note is touched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Normal,
    /// Quiet and short (`g`).
    Ghost,
    /// Muted, nearly pitchless (`x`).
    Dead,
    /// An accented octave (`o`).
    Pop,
}

/// What the bass plays against the drums on a track (B2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lock {
    /// The pattern, drawn apart from the groove.
    Pattern,
    /// The notes land with the kick.
    Kick,
    /// The notes fill the kick's gaps.
    Gaps,
}

/// A bar locked to the kick: a note on each strong kick (root, fifth,
/// root, octave in turn), or on the 8th off-beats the kick leaves free
/// (fifth, octave, approach), always with the root on the downbeat.
pub fn lock(kick: impl Fn(u32) -> bool, lock: Lock) -> [u8; 16] {
    let mut bar = [b'.'; 16];
    bar[0] = b'R';
    match lock {
        Lock::Pattern => {}
        Lock::Kick => {
            let mut i = 0;
            for s in 1..16 {
                if kick(s) {
                    i += 1;
                    bar[s as usize] = b"R5R8"[i % 4];
                }
            }
        }
        Lock::Gaps => {
            let mut i = 0;
            for s in [2u32, 6, 10, 14] {
                if !kick(s - 1) && !kick(s) && !kick((s + 1) % 16) {
                    bar[s as usize] = b"58a"[i];
                    i += 1;
                    if i == 3 {
                        break;
                    }
                }
            }
        }
    }
    bar
}

/// A track's bass riff (B2): a two-bar figure, a call of two or three notes
/// after the root and an answer of three or four, on 8ths and some 16ths.
pub fn riff(r: &mut Rng) -> [u8; 32] {
    let mut x = [b'.'; 32];
    x[0] = b'R';
    x[16] = b'R';
    const CALL: [usize; 6] = [3, 6, 8, 10, 11, 14];
    const ANSWER: [usize; 7] = [19, 22, 24, 26, 27, 28, 30];
    const NOTES: &[u8; 7] = b"5837oxa";
    let call = 2 + r.below(2);
    let answer = 3 + r.below(2);
    let mut place = |x: &mut [u8; 32], steps: &[usize], n: usize| {
        let mut placed = 0;
        while placed < n {
            let s = steps[r.below(steps.len())];
            if x[s] == b'.' && x[s - 1] == b'.' && x[s + 1] == b'.' {
                x[s] = NOTES[r.below(NOTES.len())];
                placed += 1;
            }
        }
    };
    place(&mut x, &CALL, call);
    place(&mut x, &ANSWER, answer);
    x
}

/// The riff varied for one repeat: one of its notes (not the roots)
/// takes another symbol.
pub fn vary(riff: &[u8; 32], r: &mut Rng) -> [u8; 32] {
    let mut x = *riff;
    let notes: usize = x
        .iter()
        .skip(1)
        .filter(|&&c| c != b'.' && c != b'R')
        .count();
    if notes == 0 {
        return x;
    }
    let k = r.below(notes);
    if let Some(c) = x
        .iter_mut()
        .skip(1)
        .filter(|c| **c != b'.' && **c != b'R')
        .nth(k)
    {
        *c = match *c {
            b'5' => b'8',
            b'8' => b'7',
            b'7' => b'5',
            b'3' => b'5',
            b'o' => b'x',
            b'x' => b'a',
            _ => b'3',
        };
    }
    x
}

/// The walking bar's beats 2 and 3 (beat 1 is the root, beat 4 an
/// approach into the next chord); a track never walks the same bar twice
/// in a row.
pub const WALKS: [(u8, u8); 6] = [
    (b'w', b'3'),
    (b'w', b'5'),
    (b'5', b'3'),
    (b'8', b'5'),
    (b'3', b'5'),
    (b'w', b'7'),
];

/// A walking bar from one of `WALKS`.
pub fn walking(walk: usize) -> [u8; 16] {
    let (two, three) = WALKS[walk % WALKS.len()];
    let mut bar = [b'.'; 16];
    bar[0] = b'R';
    bar[4] = two;
    bar[8] = three;
    bar[12] = b'a';
    bar
}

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
/// rest (and for `w`, which needs the scale: see the engine). `next` is the
/// next chord's root when the chord changes within a beat.
pub fn note(
    c: u8,
    key: i32,
    chord: Chord,
    next: Option<i32>,
    approach: Approach,
) -> Option<(i32, Touch)> {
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
        b'g' => return Some((r, Touch::Ghost)),
        b'x' => return Some((r, Touch::Dead)),
        b'o' => return Some((r + 12, Touch::Pop)),
        b'>' => next.unwrap_or(r),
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
    Some((n, Touch::Normal))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::{Quality, MAJOR};

    #[test]
    fn every_mood_has_a_wide_choice_of_patterns_and_names_are_unique() {
        assert!(PATTERNS.len() >= 25);
        for (i, p) in PATTERNS.iter().enumerate() {
            assert!(PATTERNS[..i].iter().all(|q| q.name != p.name), "{}", p.name);
        }
        for bit in [FOCUS, WORK, ENERGIZE, RELAX] {
            let n = PATTERNS.iter().filter(|p| p.moods & bit != 0).count();
            assert!(n >= 9, "mood {bit}: {n}");
        }
    }

    #[test]
    fn the_new_symbols_touch_as_they_say() {
        let c = Chord {
            root: 0,
            quality: Quality::Maj7,
        };
        let n = |ch, next| note(ch, 0, c, next, Approach::Below);
        assert_eq!(n(b'x', None), Some((36, Touch::Dead)));
        assert_eq!(n(b'o', None), Some((48, Touch::Pop)));
        assert_eq!(n(b'>', Some(41)), Some((41, Touch::Normal)));
        assert_eq!(n(b'>', None), Some((36, Touch::Normal)));
        assert_eq!(n(b'w', None), None);
    }

    /// Locked to the kick, the notes land on its hits; filling its gaps,
    /// never next to one.
    #[test]
    fn locked_bars_follow_or_avoid_the_kick() {
        let kicks = [0u32, 7, 10];
        let kick = |s: u32| kicks.contains(&s);
        let on = lock(kick, Lock::Kick);
        for s in 0..16u32 {
            assert_eq!(on[s as usize] != b'.', kick(s), "{s}");
        }
        let gaps = lock(kick, Lock::Gaps);
        assert_eq!(gaps[0], b'R');
        for s in 1..16u32 {
            if gaps[s as usize] != b'.' {
                assert!(!kick(s - 1) && !kick(s) && !kick((s + 1) % 16), "{s}");
            }
        }
        assert!(gaps.iter().filter(|&&c| c != b'.').count() >= 2);
    }

    #[test]
    fn riffs_call_and_answer_and_vary_by_one_note() {
        let mut r = Rng::new(7);
        for _ in 0..200 {
            let x = riff(&mut r);
            assert_eq!((x[0], x[16]), (b'R', b'R'));
            let count = |h: &[u8]| h.iter().filter(|&&c| c != b'.').count();
            assert!((3..=4).contains(&count(&x[..16])));
            assert!((4..=5).contains(&count(&x[16..])));
            // No two notes on adjacent 16ths.
            assert!(x.windows(2).all(|w| w[0] == b'.' || w[1] == b'.'));
            let v = vary(&x, &mut r);
            let diff = x.iter().zip(&v).filter(|(a, b)| a != b).count();
            assert_eq!(diff, 1);
        }
    }

    #[test]
    fn walking_bars_land_on_the_beats() {
        for w in 0..WALKS.len() {
            let b = walking(w);
            for (s, &c) in b.iter().enumerate() {
                assert_eq!(c != b'.', s % 4 == 0, "{w} {s}");
            }
            assert_eq!((b[0], b[12]), (b'R', b'a'));
        }
    }

    #[test]
    fn patterns_are_one_bar_of_known_symbols_starting_on_the_root() {
        for p in PATTERNS {
            assert!(matches!(p.steps.len(), 16 | 32), "{}", p.name);
            assert!(
                p.steps.bytes().all(|b| b"R5837ag.xo>w".contains(&b)),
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
            Some((45, Touch::Normal))
        );
        // Diminished fifth, below the root since the root sits high.
        assert_eq!(
            note(b'5', 0, am7b5, None, Approach::Below),
            Some((39, Touch::Normal))
        );
        assert_eq!(
            note(b'3', 0, am7b5, None, Approach::Below),
            Some((48, Touch::Normal))
        );
        assert_eq!(
            note(b'7', 0, am7b5, None, Approach::Below),
            Some((55, Touch::Normal))
        );
        assert_eq!(note(b'.', 0, am7b5, None, Approach::Below), None);
        assert_eq!(
            note(b'g', 0, am7b5, None, Approach::Below),
            Some((45, Touch::Ghost))
        );
        // Approach notes lead into the next root, or fall back to the fifth.
        assert_eq!(
            note(b'a', 0, am7b5, Some(38), Approach::Below),
            Some((37, Touch::Normal))
        );
        assert_eq!(
            note(b'a', 0, am7b5, Some(38), Approach::Above),
            Some((39, Touch::Normal))
        );
        assert_eq!(
            note(b'a', 0, am7b5, Some(38), Approach::Dominant),
            Some((33, Touch::Normal))
        );
        assert_eq!(
            note(b'a', 0, am7b5, None, Approach::Dominant),
            Some((39, Touch::Normal))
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
