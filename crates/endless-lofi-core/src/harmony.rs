//! Harmony: the chords of a track's loop, in half bars.
//!
//! A track loops one progression for 4 or 8 bars (see `song`). Each track
//! picks a harmonic rhythm (chords as written, or twice as long, as long as
//! the loop stays within 8 bars) and may reharmonise: dominants that resolve
//! down a fifth become tritone substitutes (fixed per written chord, so every
//! pass of the loop sounds the same), and the last half bar before a new
//! section may become an approach chord into it (`approach`, applied by the
//! engine at section ends only, so the loop itself stays as written).
//!
//! Colour (docs/PLAN2.md C4), fixed in the loop so every pass plays it the
//! same: a side-slip, the next chord a half step above or below for the
//! half bar before it arrives, on a share of changes; and on some tracks
//! planing, the loop's last bar sliding into the first chord in parallel,
//! a whole step and a half step above it.

use crate::rng::Rng;
use crate::theory::{Chord, Quality, PROGRESSIONS};

/// Most half bars in a loop (8 bars).
pub const MAX_SLOTS: usize = 16;

#[derive(Clone, Copy, Debug)]
pub struct Harmony {
    chords: [Chord; MAX_SLOTS],
    /// Bit `i` is set when a chord starts in slot `i`.
    onsets: u16,
    /// Length of the loop in half bars (8 or 16).
    pub slots: usize,
    /// Index into `PROGRESSIONS`.
    pub progression: usize,
    /// Each written chord lasts this many times its written length.
    pub rate: u32,
}

/// How a track reharmonises its progressions.
#[derive(Clone, Copy, Debug, Default)]
pub struct Reharm {
    /// Replace dominants that resolve down a fifth with the dominant a
    /// tritone away (G7 → C becomes D♭7 → C).
    pub tritone: bool,
    /// Lead into each new section with the dominant of its first chord.
    pub approach: bool,
    /// Chance (0..1) that a change of chord is side-slipped into.
    pub slip: f32,
    /// Plane into the loop's first chord from its last bar.
    pub planing: bool,
}

impl Harmony {
    /// Two bars each of ii9 and V13, as voiced by the Focus score.
    pub(crate) fn focus() -> Self {
        let mut harmony = Self::empty();
        let ii = Chord {
            root: 2,
            quality: Quality::Min9,
        };
        let v = Chord {
            root: 7,
            quality: Quality::Dom13,
        };
        harmony.chords[..4].fill(ii);
        harmony.chords[4..8].fill(v);
        harmony.onsets = 0b0001_0001;
        harmony.progression = PROGRESSIONS
            .iter()
            .position(|p| p.name == "ii9-V13 vamp")
            .unwrap_or(0);
        harmony
    }

    pub(crate) fn relax() -> Self {
        let mut harmony = Self::empty();
        for (bar, (root, quality)) in [
            (0, Quality::Maj7),
            (9, Quality::Min7),
            (5, Quality::Maj7),
            (7, Quality::Maj),
        ]
        .into_iter()
        .enumerate()
        {
            harmony.chords[bar * 2..bar * 2 + 2].fill(Chord { root, quality });
        }
        harmony.onsets = 0b0101_0101;
        harmony
    }

    pub fn empty() -> Self {
        Harmony {
            chords: [Chord {
                root: 0,
                quality: Quality::Maj7,
            }; MAX_SLOTS],
            onsets: 1,
            slots: 8,
            progression: 0,
            rate: 1,
        }
    }

    /// The loop of progression `prog` at harmonic rhythm `rate` (dropped to
    /// 1 if the loop would last more than 8 bars). The side-slips and the
    /// planing draw from `colour`, always the same number of draws.
    pub fn plan(rng: &mut Rng, prog: usize, rate: u32, reharm: Reharm, colour: &mut Rng) -> Self {
        let p = &PROGRESSIONS[prog];
        let len = p.halves() as usize;
        let mut rate = rate.max(1);
        if len * rate as usize > MAX_SLOTS {
            rate = 1;
        }
        let mut h = Harmony {
            slots: (len * rate as usize).min(MAX_SLOTS),
            progression: prog,
            rate,
            onsets: 0,
            ..Harmony::empty()
        };
        // Which eligible dominants take a tritone substitute.
        let subs = rng.next_u64();
        for slot in 0..h.slots {
            let written = slot / rate as usize;
            // Find the written chord sounding at `written`.
            let mut start = 0;
            let mut idx = 0;
            for (i, &(_, halves)) in p.chords.iter().enumerate() {
                if written < start + halves as usize {
                    idx = i;
                    break;
                }
                start += halves as usize;
            }
            let mut chord = p.chords[idx].0;
            let next = p.chords[(idx + 1) % p.chords.len()].0;
            if reharm.tritone
                && chord.quality.is_dominant()
                && (chord.root + 5).rem_euclid(12) == next.root.rem_euclid(12)
                && subs >> (idx % 64) & 1 == 1
            {
                chord = Chord {
                    root: (chord.root + 6).rem_euclid(12),
                    quality: Quality::Dom9,
                };
            }
            h.chords[slot] = chord;
            if written == start && slot % rate as usize == 0 {
                h.onsets |= 1 << slot;
            }
        }
        h.colour(reharm, colour);
        h
    }

    /// Add the side-slips and the planing (see the module notes).
    fn colour(&mut self, reharm: Reharm, colour: &mut Rng) {
        let n = self.slots;
        let written = *self;
        // Side-slips: at each change whose chord before lasts a bar or more.
        for slot in 0..MAX_SLOTS {
            let slip = colour.chance(reharm.slip);
            let up = colour.chance(0.7);
            if slot >= n || !written.is_onset(slot) {
                continue;
            }
            let before = (slot + n - 1) % n;
            let (_, len) = written.span(before);
            let target = written.chords[slot];
            if !slip || len < 2 || written.chords[before] == target {
                continue;
            }
            self.chords[before] = Chord {
                root: (target.root + if up { 1 } else { 11 }) % 12,
                quality: target.quality,
            };
            self.onsets |= 1 << before;
        }
        // Planing: the last bar, if one chord fills it and it isn't a
        // dominant (a turnaround keeps its pull).
        let (start, len) = written.span(n - 1);
        let last = written.chords[n - 1];
        if reharm.planing && start + len == n && len >= 2 && !last.quality.is_dominant() {
            let first = written.chords[0];
            for (slot, step) in [(n - 2, 2), (n - 1, 1)] {
                self.chords[slot] = Chord {
                    root: (first.root + step) % 12,
                    quality: first.quality,
                };
                self.onsets |= 1 << slot;
            }
        }
    }

    /// Bars in the loop.
    pub fn bars(&self) -> u32 {
        (self.slots / 2) as u32
    }

    /// The chord in half bar `slot`, counted from the start of a section
    /// (the loop repeats).
    pub fn chord(&self, slot: usize) -> Chord {
        self.chords[slot % self.slots]
    }

    /// True if a chord starts in `slot`.
    pub fn is_onset(&self, slot: usize) -> bool {
        self.onsets >> (slot % self.slots) & 1 == 1
    }

    /// First slot and length in slots of the chord sounding in `slot`
    /// (counted like `slot`, within its pass of the loop).
    pub fn span(&self, slot: usize) -> (usize, usize) {
        let base = slot - slot % self.slots;
        let local = slot % self.slots;
        let mut start = local;
        while start > 0 && !self.is_onset(start) {
            start -= 1;
        }
        let mut end = local + 1;
        while end < self.slots && !self.is_onset(end) {
            end += 1;
        }
        (base + start, end - start)
    }
}

/// The approach chord into `target`: its dominant (♭9 over a minor
/// target), or with `tritone`, the dominant a half step above.
pub fn approach(target: Chord, tritone: bool) -> Chord {
    if tritone {
        return Chord {
            root: (target.root + 1).rem_euclid(12),
            quality: Quality::Dom9,
        };
    }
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::Quality::*;

    fn index(name: &str) -> usize {
        PROGRESSIONS.iter().position(|p| p.name == name).unwrap()
    }

    #[test]
    fn plays_the_progression_as_a_loop() {
        let p = index("ii-V-I-vi");
        let h = Harmony::plan(&mut Rng::new(1), p, 1, Reharm::default(), &mut Rng::new(2));
        assert_eq!((h.slots, h.bars()), (8, 4));
        let roots: Vec<i32> = (0..16).step_by(2).map(|s| h.chord(s).root).collect();
        assert_eq!(roots, [2, 7, 0, 9, 2, 7, 0, 9]);
        for s in 0..32 {
            assert_eq!(h.is_onset(s), s % 2 == 0, "slot {s}");
        }
        assert_eq!(h.span(5), (4, 2));
        // The second pass counts on from the first.
        assert_eq!(h.span(13), (12, 2));
    }

    #[test]
    fn half_bar_chords_and_slower_rates() {
        let p = index("IV-III7-vi-v-I7");
        let h = Harmony::plan(&mut Rng::new(1), p, 1, Reharm::default(), &mut Rng::new(2));
        // Last bar of each loop splits into v and I7.
        assert!(h.is_onset(6) && h.is_onset(7));
        assert_eq!(h.chord(7).root, 0);
        let slow = Harmony::plan(&mut Rng::new(1), p, 2, Reharm::default(), &mut Rng::new(2));
        // Twice as slow: each bar chord lasts two bars, and the loop 8 bars.
        assert_eq!(slow.bars(), 8);
        assert_eq!(slow.span(0), (0, 4));
        assert_eq!(slow.span(13), (12, 2));
    }

    #[test]
    fn loops_never_pass_eight_bars() {
        for (i, p) in PROGRESSIONS.iter().enumerate() {
            for rate in [1, 2] {
                let h = Harmony::plan(
                    &mut Rng::new(1),
                    i,
                    rate,
                    Reharm::default(),
                    &mut Rng::new(2),
                );
                assert!(h.bars() == 4 || h.bars() == 8, "{} at {rate}", p.name);
            }
        }
    }

    #[test]
    fn tritone_subs_and_approach_chords() {
        let p = index("ii-V-I-vi");
        let mut found_sub = false;
        for seed in 0..20 {
            let r = Reharm {
                tritone: true,
                ..Reharm::default()
            };
            let h = Harmony::plan(&mut Rng::new(seed), p, 1, r, &mut Rng::new(2));
            // V (G9, root 7) either stays or becomes Db9 (root 1).
            let v = h.chord(2);
            assert!(v.root == 7 || (v.root == 1 && v.quality == Dom9), "{v:?}");
            found_sub |= v.root == 1;
            // The same written chord gets the same treatment in every loop.
            assert_eq!(h.chord(2), h.chord(10));
        }
        assert!(found_sub);
        let dm9 = Chord {
            root: 2,
            quality: Min9,
        };
        assert_eq!(
            approach(dm9, false),
            Chord {
                root: 9,
                quality: Dom7b9
            }
        );
        assert_eq!(approach(dm9, true).root, 3);
    }

    #[test]
    fn side_slips_and_planing_lead_into_the_next_chord() {
        let p = index("ii-V-I-vi");
        let all = Reharm {
            slip: 1.0,
            ..Reharm::default()
        };
        let plain = Harmony::plan(&mut Rng::new(1), p, 1, Reharm::default(), &mut Rng::new(2));
        let h = Harmony::plan(&mut Rng::new(1), p, 1, all, &mut Rng::new(2));
        // Every change: the second half of the bar before holds the next
        // chord a half step off, in its quality.
        for bar in 0..4 {
            let target = plain.chord(bar * 2 + 2);
            let slip = h.chord(bar * 2 + 1);
            assert!(h.is_onset(bar * 2 + 1));
            assert_eq!(slip.quality, target.quality);
            let d = (slip.root - target.root).rem_euclid(12);
            assert!(d == 1 || d == 11, "{slip:?} into {target:?}");
            assert_eq!(h.chord(bar * 2), plain.chord(bar * 2));
        }
        // Planing: the last bar slides from a whole step above the first
        // chord (I-iii-IV-iii ends on a minor chord, not a dominant).
        let p = index("I-iii-IV-iii");
        let r = Reharm {
            planing: true,
            ..Reharm::default()
        };
        let h = Harmony::plan(&mut Rng::new(1), p, 1, r, &mut Rng::new(2));
        let first = h.chord(0);
        assert_eq!(h.chord(6).root, (first.root + 2) % 12);
        assert_eq!(h.chord(7).root, (first.root + 1) % 12);
        assert!(h.is_onset(6) && h.is_onset(7));
        // Never over a closing dominant.
        let p = index("I-vi-ii-V");
        let h = Harmony::plan(&mut Rng::new(1), p, 1, r, &mut Rng::new(2));
        assert_eq!(h.chord(6).root, 7);
    }

    #[test]
    fn every_loop_is_consistent() {
        let mut rng = Rng::new(7);
        for a in 0..PROGRESSIONS.len() {
            for rate in [1, 2] {
                let r = Reharm {
                    tritone: rng.chance(0.5),
                    approach: rng.chance(0.5),
                    slip: 0.3,
                    planing: rng.chance(0.5),
                };
                let h = Harmony::plan(&mut rng, a, rate, r, &mut Rng::new(a as u64));
                assert!(h.is_onset(0));
                let mut s = 0;
                while s < h.slots {
                    let (start, len) = h.span(s);
                    assert_eq!(start, s);
                    assert!((1..=8).contains(&len), "{len}");
                    s += len;
                }
                assert_eq!(s, h.slots);
            }
        }
    }
}
