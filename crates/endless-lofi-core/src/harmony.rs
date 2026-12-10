//! Harmony plan: the chord in every half bar of a track.
//!
//! A track plays its progression in sections A, A' and A'', and section B
//! may switch to a contrasting progression. Each track picks a harmonic
//! rhythm (chords as written, or twice as long) and may reharmonise:
//! dominants that resolve down a fifth become tritone substitutes, and the
//! last half bar before a new section becomes an approach chord (the
//! dominant of the chord that starts it). The plan is fixed per track, so
//! every loop of the progression sounds the same, the way a produced
//! track's would.

use crate::rng::Rng;
use crate::theory::{Chord, Quality, PROGRESSIONS};

/// Half bars in a track (32 bars).
pub const SLOTS: usize = 64;
/// Half bars in a section (8 bars).
pub const SECTION_SLOTS: usize = 16;
const SECTIONS: usize = SLOTS / SECTION_SLOTS;

#[derive(Clone, Copy, Debug)]
pub struct Harmony {
    chords: [Chord; SLOTS],
    /// Bit `i` is set when a chord starts in slot `i`.
    onsets: u64,
    /// Index into `PROGRESSIONS` for each section.
    progs: [usize; SECTIONS],
    /// Each written chord lasts this many times its written length.
    pub rate: u32,
}

/// How a track reharmonises its progressions.
#[derive(Clone, Copy, Debug, Default)]
pub struct Reharm {
    /// Replace dominants that resolve down a fifth with the dominant a
    /// tritone away (G7 → C becomes D♭7 → C).
    pub tritone: bool,
    /// Lead into sections A', B and A'' with the new chord's dominant.
    pub approach: bool,
}

impl Harmony {
    pub fn empty() -> Self {
        Harmony {
            chords: [Chord {
                root: 0,
                quality: Quality::Maj7,
            }; SLOTS],
            onsets: 1,
            progs: [0; SECTIONS],
            rate: 1,
        }
    }

    /// Plan a track: progression `a` for sections A, A', A'' and `b` for
    /// section B.
    pub fn plan(rng: &mut Rng, a: usize, b: usize, rate: u32, reharm: Reharm) -> Self {
        let mut h = Harmony {
            progs: [a, a, b, a],
            rate: rate.max(1),
            ..Harmony::empty()
        };
        h.onsets = 0;
        // Which eligible dominants take a tritone substitute: fixed per
        // written chord, so every loop is the same.
        let subs = [rng.next_u64(), rng.next_u64()];

        let mut run_start = 0;
        for sec in 0..SECTIONS {
            let p = h.progs[sec];
            if sec == 0 || p != h.progs[sec - 1] {
                run_start = sec * SECTION_SLOTS;
            }
            let prog = &PROGRESSIONS[p];
            let len = prog.halves() as usize;
            for slot in sec * SECTION_SLOTS..(sec + 1) * SECTION_SLOTS {
                let rel = slot - run_start;
                let written = (rel / h.rate as usize) % len;
                // Find the written chord sounding at `written`.
                let mut start = 0;
                let mut idx = 0;
                for (i, &(_, halves)) in prog.chords.iter().enumerate() {
                    if written < start + halves as usize {
                        idx = i;
                        break;
                    }
                    start += halves as usize;
                }
                let mut chord = prog.chords[idx].0;
                let next = prog.chords[(idx + 1) % prog.chords.len()].0;
                let sub_bits = subs[usize::from(p != a)];
                if reharm.tritone
                    && chord.quality.is_dominant()
                    && (chord.root + 5).rem_euclid(12) == next.root.rem_euclid(12)
                    && sub_bits >> (idx % 64) & 1 == 1
                {
                    chord = Chord {
                        root: (chord.root + 6).rem_euclid(12),
                        quality: Quality::Dom9,
                    };
                }
                h.chords[slot] = chord;
                if written == start && rel % h.rate as usize == 0 {
                    h.onsets |= 1 << slot;
                }
            }
        }

        if reharm.approach {
            // The last half bar of sections A, A' and B.
            for sec in 1..SECTIONS {
                let e = sec * SECTION_SLOTS - 1;
                let target = h.chords[e + 1];
                let approach = if reharm.tritone {
                    Chord {
                        root: (target.root + 1).rem_euclid(12),
                        quality: Quality::Dom9,
                    }
                } else {
                    let minor = matches!(
                        target.quality,
                        Quality::Min7 | Quality::Min9 | Quality::Min11 | Quality::Min7b5
                    );
                    Chord {
                        root: (target.root + 7).rem_euclid(12),
                        quality: if minor {
                            Quality::Dom7b9
                        } else {
                            Quality::Dom9
                        },
                    }
                };
                // Only where the new section starts on a new chord, and the
                // progression doesn't already approach it.
                if h.is_onset(e + 1) && h.chords[e] != approach && h.chords[e] != target {
                    h.chords[e] = approach;
                    h.onsets |= 1 << e;
                }
            }
        }
        h
    }

    pub fn chord(&self, slot: usize) -> Chord {
        self.chords[slot.min(SLOTS - 1)]
    }

    /// True if a chord starts in `slot`.
    pub fn is_onset(&self, slot: usize) -> bool {
        slot < SLOTS && self.onsets >> slot & 1 == 1
    }

    /// First slot and length in slots of the chord sounding in `slot`.
    pub fn span(&self, slot: usize) -> (usize, usize) {
        let slot = slot.min(SLOTS - 1);
        let mut start = slot;
        while start > 0 && !self.is_onset(start) {
            start -= 1;
        }
        let mut end = slot + 1;
        while end < SLOTS && !self.is_onset(end) {
            end += 1;
        }
        (start, end - start)
    }

    /// Index into `PROGRESSIONS` for section `sec`.
    pub fn progression(&self, sec: usize) -> usize {
        self.progs[sec.min(SECTIONS - 1)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::Quality::*;

    fn index(name: &str) -> usize {
        PROGRESSIONS.iter().position(|p| p.name == name).unwrap()
    }

    #[test]
    fn plays_the_progression_as_written() {
        let p = index("ii-V-I-vi");
        let h = Harmony::plan(&mut Rng::new(1), p, p, 1, Reharm::default());
        let roots: Vec<i32> = (0..16).step_by(2).map(|s| h.chord(s).root).collect();
        assert_eq!(roots, [2, 7, 0, 9, 2, 7, 0, 9]);
        for s in 0..SLOTS {
            assert_eq!(h.is_onset(s), s % 2 == 0, "slot {s}");
        }
        assert_eq!(h.span(5), (4, 2));
    }

    #[test]
    fn half_bar_chords_and_slower_rates() {
        let p = index("IV-III7-vi-v-I7");
        let h = Harmony::plan(&mut Rng::new(1), p, p, 1, Reharm::default());
        // Last bar of each loop splits into v and I7.
        assert!(h.is_onset(6) && h.is_onset(7));
        assert_eq!(h.chord(7).root, 0);
        let slow = Harmony::plan(&mut Rng::new(1), p, p, 2, Reharm::default());
        // Twice as slow: each bar chord lasts two bars.
        assert_eq!(slow.span(0), (0, 4));
        assert_eq!(slow.span(13), (12, 2));
    }

    #[test]
    fn section_b_switches_progression_and_a_returns() {
        let a = index("ii-V-I-vi");
        let b = index("IV-ivm-iii-vi");
        let h = Harmony::plan(&mut Rng::new(1), a, b, 1, Reharm::default());
        assert_eq!(h.chord(32).root, 5);
        assert_eq!(h.chord(48).root, 2);
        assert_eq!(h.progression(2), b);
    }

    #[test]
    fn tritone_subs_and_approach_chords() {
        let p = index("ii-V-I-vi");
        let mut found_sub = false;
        for seed in 0..20 {
            let r = Reharm {
                tritone: true,
                approach: false,
            };
            let h = Harmony::plan(&mut Rng::new(seed), p, p, 1, r);
            // V (G9, root 7) either stays or becomes Db9 (root 1).
            let v = h.chord(2);
            assert!(v.root == 7 || (v.root == 1 && v.quality == Dom9), "{v:?}");
            found_sub |= v.root == 1;
            // The same written chord gets the same treatment in every loop.
            assert_eq!(h.chord(2), h.chord(10));
        }
        assert!(found_sub);

        let r = Reharm {
            tritone: false,
            approach: true,
        };
        let h = Harmony::plan(&mut Rng::new(1), p, p, 1, r);
        // Section A' starts on ii (Dm9): approached by A7♭9 in the half bar before.
        assert_eq!(
            h.chord(15),
            Chord {
                root: 9,
                quality: Dom7b9
            }
        );
        assert!(h.is_onset(15) && h.is_onset(16));
        assert_eq!(h.span(14), (14, 1));
    }

    #[test]
    fn every_plan_is_consistent() {
        let mut rng = Rng::new(7);
        for a in 0..PROGRESSIONS.len() {
            for rate in [1, 2] {
                let b = rng.below(PROGRESSIONS.len());
                let r = Reharm {
                    tritone: rng.chance(0.5),
                    approach: rng.chance(0.5),
                };
                let h = Harmony::plan(&mut rng, a, b, rate, r);
                assert!(h.is_onset(0));
                // Sections start on a chord onset unless a long chord runs on.
                let mut covered = 0;
                let mut s = 0;
                while s < SLOTS {
                    let (start, len) = h.span(s);
                    assert_eq!(start, s);
                    assert!((1..=8).contains(&len), "{len}");
                    covered += len;
                    s += len;
                }
                assert_eq!(covered, SLOTS);
            }
        }
    }
}
