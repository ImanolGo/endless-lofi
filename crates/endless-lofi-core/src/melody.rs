//! Melody: motifs, how they develop over a phrase, and call and response
//! between the lead and the counter-melody. The engine writes a track's hook
//! from them once (see `song`), so the hook repeats as written.
//!
//! A motif is one bar of rhythm and contour, written in scale steps from an
//! anchor. Each bar the anchor lands on a chord tone of the current chord, so
//! the same motif follows the harmony (a sequence) and stays recognisable.
//! A phrase form says, bar by bar, whether the lead plays the motif, a
//! variation of it, or rests so the counter-melody can answer.
//!
//! Everything here works on fixed-size buffers: it runs on the audio thread.

use crate::rng::Rng;
use crate::theory::{self, Chord};

/// Most notes in one bar of melody (a full bar of 16ths).
pub const MAX_NOTES: usize = 16;
const STEPS: u8 = 16;

/// One motif note: when it starts, its pitch in scale steps from the
/// anchor, and how long it lasts (in 16th steps).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Note {
    pub step: u8,
    pub degree: i8,
    pub len: u8,
}

/// One bar of melody in scale steps, sorted by `step`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Motif {
    notes: [Note; MAX_NOTES],
    len: usize,
}

/// How a bar develops the phrase's motif.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dev {
    /// As written. Over a new chord this becomes a sequence.
    Repeat,
    /// Contour upside down.
    Invert,
    /// The first half, ending on a held note.
    Fragment,
    /// The same opening with a new second half.
    NewTail,
    /// Shifted an 8th later.
    Displace,
    /// Passing and neighbour notes filled in.
    Ornament,
    /// The opening, then a long note on a chord tone.
    Cadence,
    // Development operators for later passes of the hook (docs/PLAN2.md
    // C1): each changes either the pitches or the rhythm, not both.
    /// Every note a scale step higher: a diatonic sequence.
    SeqUp,
    /// Every note a scale step lower.
    SeqDown,
    /// Each interval from the first note widened by a step.
    Expand,
    /// The first half at half speed (outros, sleep).
    Augment,
    /// One upper-neighbour grace note before the longest note.
    Grace,
}

impl Dev {
    /// True if the variation keeps the motif's rhythm.
    pub fn keeps_rhythm(self) -> bool {
        matches!(self, Repeat | Invert | SeqUp | SeqDown | Expand)
    }
}

/// What the lead does in one bar of a phrase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bar {
    Play(Dev),
    /// The lead rests; the counter-melody (if playing) answers.
    Rest,
}

/// A 4-bar phrase form.
pub struct Form {
    pub name: &'static str,
    pub bars: [Bar; 4],
}

use Bar::{Play, Rest};
use Dev::*;

/// Phrase forms. The first two leave the lead playing every bar; the rest
/// leave bars open for an answer.
pub const FORMS: &[Form] = &[
    Form {
        // Statement, sequence, break it up, close.
        name: "sentence",
        bars: [Play(Repeat), Play(Repeat), Play(Fragment), Play(Cadence)],
    },
    Form {
        // Question and answer, both started by the motif.
        name: "period",
        bars: [Play(Repeat), Play(NewTail), Play(Ornament), Play(Cadence)],
    },
    Form {
        name: "call and response",
        bars: [Play(Repeat), Rest, Play(Displace), Rest],
    },
    Form {
        name: "echo",
        bars: [Play(Repeat), Rest, Play(Invert), Play(Cadence)],
    },
    Form {
        name: "breathing",
        bars: [Play(Repeat), Rest, Play(Fragment), Rest],
    },
];

/// Index of the first form with rests in it.
pub const FIRST_ANSWERING_FORM: usize = 2;

impl Motif {
    pub const EMPTY: Motif = Motif {
        notes: [Note {
            step: 0,
            degree: 0,
            len: 0,
        }; MAX_NOTES],
        len: 0,
    };

    pub fn notes(&self) -> &[Note] {
        &self.notes[..self.len]
    }

    fn push(&mut self, n: Note) {
        if self.len < MAX_NOTES && n.step < STEPS {
            self.notes[self.len] = n;
            self.len += 1;
        }
    }

    /// Fit each note's length to the next onset (and the bar), and hold
    /// the last note at least `last` steps.
    fn fit_lengths(&mut self, last: u8) {
        for i in 0..self.len {
            let end = if i + 1 < self.len {
                self.notes[i + 1].step
            } else {
                STEPS
            };
            let room = end - self.notes[i].step;
            let want = if i + 1 == self.len {
                self.notes[i].len.max(last)
            } else {
                self.notes[i].len
            };
            self.notes[i].len = want.clamp(1, room.max(1));
        }
    }

    /// A new motif of about `count` notes on the 8th-note grid, starting
    /// on the anchor and moving mostly by step, with a leap now and then
    /// that the next note fills back in.
    /// The motif's rhythm: one bit per 16th step that starts a note.
    pub fn rhythm(&self) -> u16 {
        self.notes[..self.len]
            .iter()
            .fold(0, |r, n| r | 1 << (n.step & 15))
    }

    pub fn generate(rng: &mut Rng, count: usize) -> Motif {
        let count = count.clamp(1, 7);
        // Choose onsets among the 8 eighths. Lean on the first half of the
        // bar so the motif leaves room to breathe before the next one.
        let mut on = [false; 8];
        on[if rng.chance(0.75) { 0 } else { 1 }] = true;
        let mut placed = 1;
        let mut guard = 0;
        while placed < count && guard < 64 {
            guard += 1;
            let slot = rng.below(8);
            let p = [1.0, 0.8, 0.9, 0.7, 0.8, 0.55, 0.6, 0.35][slot];
            if !on[slot] && rng.chance(p) {
                on[slot] = true;
                placed += 1;
            }
        }
        let mut m = Motif::EMPTY;
        let mut degree: i8 = 0;
        let mut last_leap: i8 = 0;
        for (slot, &hit) in on.iter().enumerate() {
            if !hit {
                continue;
            }
            if m.len > 0 {
                let step = if last_leap.abs() >= 3 {
                    // Gap fill: step back against the leap.
                    -last_leap.signum()
                } else if rng.chance(0.2) {
                    *rng.pick(&[-4i8, -3, 3, 4])
                } else {
                    *rng.pick(&[-2i8, -1, -1, 1, 1, 2, 0])
                };
                degree = (degree + step).clamp(-5, 7);
                last_leap = step;
            }
            m.push(Note {
                step: slot as u8 * 2,
                degree,
                len: *rng.pick(&[2u8, 3, 4]),
            });
        }
        m.fit_lengths(4);
        m
    }

    /// A variation of this motif.
    pub fn develop(&self, dev: Dev, rng: &mut Rng) -> Motif {
        let mut m = *self;
        match dev {
            Repeat => {}
            Invert => {
                for n in &mut m.notes[..m.len] {
                    n.degree = -n.degree;
                }
            }
            Fragment => {
                m.len = self.notes().iter().filter(|n| n.step < 8).count().max(1);
                m.fit_lengths(6);
            }
            NewTail => {
                let fresh = Motif::generate(rng, self.len.max(2));
                m.len = self.notes().iter().filter(|n| n.step < 8).count().max(1);
                let base = m.notes[m.len - 1].degree;
                for n in fresh.notes().iter().filter(|n| n.step >= 8) {
                    m.push(Note {
                        degree: (base + n.degree - fresh.notes[0].degree).clamp(-5, 7),
                        ..*n
                    });
                }
                m.fit_lengths(4);
            }
            Displace => {
                m = Motif::EMPTY;
                for n in self.notes() {
                    m.push(Note {
                        step: n.step + 2,
                        ..*n
                    });
                }
                m.fit_lengths(2);
            }
            Ornament => {
                m = Motif::EMPTY;
                let notes = self.notes();
                for (i, n) in notes.iter().enumerate() {
                    m.push(*n);
                    let Some(next) = notes.get(i + 1) else {
                        continue;
                    };
                    let gap = next.step - n.step;
                    let diff = next.degree - n.degree;
                    if gap >= 2 && rng.chance(0.7) {
                        // A 16th just before the next note: a passing tone
                        // across a third, otherwise a neighbour from above.
                        let degree = if diff.abs() == 2 {
                            n.degree + diff.signum()
                        } else {
                            next.degree + 1
                        };
                        m.push(Note {
                            step: next.step - 1,
                            degree,
                            len: 1,
                        });
                    }
                }
                m.fit_lengths(4);
            }
            Cadence => {
                m.len = self.notes().iter().filter(|n| n.step < 8).count().max(1);
                let last = m.notes[m.len - 1].step;
                m.push(Note {
                    step: (last + 2).max(8),
                    degree: 0,
                    len: 8,
                });
                m.fit_lengths(8);
            }
            SeqUp | SeqDown => {
                let d = if dev == SeqUp { 1 } else { -1 };
                for n in &mut m.notes[..m.len] {
                    n.degree = (n.degree + d).clamp(-5, 8);
                }
            }
            Expand => {
                let first = self.notes().first().map_or(0, |n| n.degree);
                for n in &mut m.notes[..m.len] {
                    let iv = n.degree - first;
                    n.degree = (first + iv + iv.signum()).clamp(-5, 8);
                }
            }
            Augment => {
                m = Motif::EMPTY;
                for n in self.notes().iter().filter(|n| n.step < 8) {
                    m.push(Note {
                        step: n.step * 2,
                        len: n.len * 2,
                        ..*n
                    });
                }
                m.fit_lengths(8);
            }
            Grace => {
                // Before the longest note with room for a 16th ahead that leaves
                // the note before it at least an 8th.
                let notes = self.notes();
                let target = (0..notes.len())
                    .filter(|&i| {
                        let n = notes[i];
                        if n.step == 0 {
                            return false;
                        }
                        let Some(prev) = i.checked_sub(1).map(|j| notes[j]) else {
                            return true;
                        };
                        // Shortened, the note before keeps at least an 8th,
                        // and stays strong (on the beat or 4 steps long) if
                        // it was, so `realize` gives it the same pitch.
                        let room = n.step - 1 - prev.step;
                        let strong = prev.step % 4 == 0 || room >= 4 || prev.len < 4;
                        room >= 2 && strong
                    })
                    .max_by_key(|&i| (notes[i].len, std::cmp::Reverse(i)));
                if let Some(t) = target {
                    m = Motif::EMPTY;
                    for (i, n) in notes.iter().enumerate() {
                        if i == t {
                            m.push(Note {
                                step: n.step - 1,
                                degree: n.degree + 1,
                                len: 1,
                            });
                        }
                        m.push(*n);
                    }
                    // Only the note before the grace gives up its tail.
                    for i in 0..m.len {
                        let end = m
                            .notes
                            .get(i + 1)
                            .filter(|_| i + 1 < m.len)
                            .map_or(STEPS, |n| n.step);
                        let room = end - m.notes[i].step;
                        m.notes[i].len = m.notes[i].len.clamp(1, room.max(1));
                    }
                }
            }
        }
        m
    }

    /// The direction of each move from note to note (−1, 0 or 1), leaving
    /// out 16th-note graces and passing notes.
    pub fn contour(&self) -> ([i8; MAX_NOTES], usize) {
        let mut out = [0i8; MAX_NOTES];
        let mut len = 0;
        let mut last: Option<i8> = None;
        for n in self.notes().iter().filter(|n| n.len > 1) {
            if let Some(l) = last {
                out[len] = (n.degree - l).signum();
                len += 1;
            }
            last = Some(n.degree);
        }
        (out, len)
    }
}

/// A bar of melody in MIDI notes, ready to play.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    notes: [(u8, i32, u8); MAX_NOTES],
    len: usize,
}

impl Line {
    pub const EMPTY: Line = Line {
        notes: [(0, 0, 0); MAX_NOTES],
        len: 0,
    };

    /// A line of `(step, midi note, length in steps)`, sorted by step (at
    /// most `MAX_NOTES`).
    pub fn from_notes(notes: &[(u8, i32, u8)]) -> Line {
        let mut line = Line::EMPTY;
        for &n in notes.iter().take(MAX_NOTES) {
            line.notes[line.len] = n;
            line.len += 1;
        }
        line
    }

    /// The note sounding at `step` (started there or still held).
    pub fn sounding(&self, step: u32) -> Option<i32> {
        self.notes()
            .iter()
            .find(|&&(s, _, len)| (s as u32..s as u32 + len as u32).contains(&step))
            .map(|n| n.1)
    }

    /// `(step, midi note, length in steps)`, sorted by step.
    pub fn notes(&self) -> &[(u8, i32, u8)] {
        &self.notes[..self.len]
    }

    /// The note starting at `step`, if any.
    pub fn at(&self, step: u32) -> Option<(i32, u8)> {
        self.notes()
            .iter()
            .find(|n| n.0 as u32 == step)
            .map(|n| (n.1, n.2))
    }

    /// True if a note sounds at `step` (started there or still held).
    pub fn sounds(&self, step: u32) -> bool {
        self.notes()
            .iter()
            .any(|&(s, _, len)| (s as u32..s as u32 + len as u32).contains(&step))
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The highest note, if any.
    pub fn highest(&self) -> Option<i32> {
        self.notes().iter().map(|n| n.1).max()
    }
}

/// The chord tone of `chord` nearest to `target`, inside `lo..=hi`.
pub fn anchor(key: i32, chord: Chord, target: i32, lo: i32, hi: i32) -> i32 {
    let mut best = target;
    let mut best_d = i32::MAX;
    for &iv in chord.quality.intervals() {
        let pc = (key + chord.root + iv).rem_euclid(12);
        let mut n = lo + (pc - lo).rem_euclid(12);
        while n <= hi {
            let d = (n - target).abs();
            if d < best_d {
                best = n;
                best_d = d;
            }
            n += 12;
        }
    }
    best
}

fn is_chord_tone(key: i32, chord: Chord, note: i32) -> bool {
    let pc = (note - key - chord.root).rem_euclid(12);
    chord.quality.intervals().iter().any(|&iv| iv % 12 == pc)
}

/// Turn a motif into notes over the bar's chords (one per half bar),
/// starting from `anchor`, a tone of the first chord. Each note walks the
/// chord scale of its half bar (see `theory::chord_scale`); notes on the
/// beat that clash with the chord move to the nearest chord tone, and the
/// whole bar shifts by octaves to stay in `lo..=hi`.
pub fn realize(
    m: &Motif,
    key: i32,
    chords: [Chord; 2],
    scale: &[i32],
    anchor: i32,
    lo: i32,
    hi: i32,
) -> Line {
    let mut line = Line::EMPTY;
    let scales = chords.map(|c| theory::chord_scale(c, scale));
    for n in m.notes() {
        let half = usize::from(n.step >= STEPS / 2);
        let (chord, sc) = (chords[half], scales[half].pcs());
        let base = theory::snap_to_scale(anchor, key, sc);
        let mut note = theory::scale_walk(base, key, sc, n.degree as i32);
        let strong = n.step % 4 == 0 || n.len >= 4;
        if strong && !is_chord_tone(key, chord, note) {
            for d in [1, -1, 2, -2] {
                if is_chord_tone(key, chord, note + d) {
                    note += d;
                    break;
                }
            }
        }
        line.notes[line.len] = (n.step, note, n.len);
        line.len += 1;
    }
    let notes = &mut line.notes[..line.len];
    let max = notes.iter().map(|n| n.1).max().unwrap_or(lo);
    let min = notes.iter().map(|n| n.1).min().unwrap_or(hi);
    let shift = if max > hi && min - 12 >= lo - 5 {
        -12
    } else if min < lo && max + 12 <= hi + 5 {
        12
    } else {
        0
    };
    for n in notes.iter_mut() {
        n.1 += shift;
        while n.1 > hi {
            n.1 -= 12;
        }
        while n.1 < lo {
            n.1 += 12;
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::{Quality, MAJOR};

    fn check(m: &Motif) {
        let notes = m.notes();
        assert!(!notes.is_empty());
        for w in notes.windows(2) {
            assert!(w[0].step < w[1].step, "{notes:?}");
            assert!(w[0].step + w[0].len <= w[1].step, "{notes:?}");
        }
        for n in notes {
            assert!(n.step < STEPS && n.len >= 1 && n.step + n.len <= STEPS);
        }
    }

    #[test]
    fn motifs_and_variations_are_well_formed() {
        let mut rng = Rng::new(3);
        for count in 1..=7 {
            for _ in 0..200 {
                let m = Motif::generate(&mut rng, count);
                check(&m);
                assert_eq!(m.notes()[0].degree, 0);
                for dev in [
                    Repeat, Invert, Fragment, NewTail, Displace, Ornament, Cadence,
                ] {
                    check(&m.develop(dev, &mut rng));
                }
            }
        }
    }

    #[test]
    fn cadences_end_long_on_the_anchor() {
        let mut rng = Rng::new(5);
        for _ in 0..100 {
            let m = Motif::generate(&mut rng, 4).develop(Cadence, &mut rng);
            let last = m.notes().last().unwrap();
            assert_eq!(last.degree, 0);
            assert!(last.len >= 4, "{m:?}");
        }
    }

    #[test]
    fn local_snapping_keeps_a_held_attack_over_the_next_chord() {
        let chords = [
            Chord {
                root: 7,
                quality: Quality::Dom13,
            },
            Chord {
                root: 2,
                quality: Quality::Min9,
            },
        ];
        let mut motif = Motif::EMPTY;
        motif.push(Note {
            step: 6,
            degree: 0,
            len: 4,
        });
        let line = realize(&motif, 3, chords, MAJOR, 62, 55, 82);
        assert_eq!(line.sounding(8), Some(62));
        assert!(is_chord_tone(3, chords[0], 62));
        assert!(!is_chord_tone(3, chords[1], 62));
    }

    #[test]
    fn realized_lines_stay_in_range_and_on_chord_tones_on_the_beat() {
        let mut rng = Rng::new(9);
        let chords = [
            Chord {
                root: 2,
                quality: Quality::Min9,
            },
            Chord {
                root: 7,
                quality: Quality::Dom7,
            },
        ];
        for _ in 0..300 {
            let count = 1 + rng.below(7);
            let m = Motif::generate(&mut rng, count);
            for key in 0..12 {
                for &ch in &chords {
                    let a = anchor(key, ch, 74, 69, 81);
                    assert!(is_chord_tone(key, ch, a));
                    let line = realize(&m, key, [ch, ch], MAJOR, a, 65, 86);
                    for &(step, n, _) in line.notes() {
                        assert!((65..=86).contains(&n), "{n}");
                        if step == 0 {
                            assert!(is_chord_tone(key, ch, n), "{line:?}");
                        }
                    }
                }
            }
        }
    }

    /// Every development operator keeps the motif's rhythm or its contour
    /// (as a prefix, for those that keep only the first half), and stays a
    /// well-formed bar.
    #[test]
    fn operators_keep_the_rhythm_or_the_contour() {
        let mut rng = Rng::new(11);
        for _ in 0..300 {
            let count = 2 + rng.below(3);
            let m = Motif::generate(&mut rng, count);
            for dev in [SeqUp, SeqDown, Expand, Augment, Grace, Displace, Fragment] {
                let v = m.develop(dev, &mut rng);
                check(&v);
                let (c0, n0) = m.contour();
                let (c1, n1) = v.contour();
                let n = n0.min(n1);
                let contour = n1 > 0 && c0[..n] == c1[..n];
                let rhythm = v.rhythm() == m.rhythm();
                assert!(
                    rhythm || contour || n1 == 0,
                    "{dev:?}: {:?} -> {:?}",
                    m.notes(),
                    v.notes()
                );
                if dev.keeps_rhythm() {
                    assert_eq!(v.rhythm(), m.rhythm(), "{dev:?}");
                }
            }
        }
    }

    #[test]
    fn each_operator_does_what_it_says() {
        let mut m = Motif::EMPTY;
        for (step, degree, len) in [(0, 0, 4), (4, 2, 2), (8, 1, 4), (12, 4, 4)] {
            m.push(Note { step, degree, len });
        }
        let mut rng = Rng::new(1);
        let up = m.develop(SeqUp, &mut rng);
        assert!(up
            .notes()
            .iter()
            .zip(m.notes())
            .all(|(a, b)| a.degree == b.degree + 1));
        let wide = m.develop(Expand, &mut rng);
        let degrees: Vec<i8> = wide.notes().iter().map(|n| n.degree).collect();
        assert_eq!(degrees, [0, 3, 2, 5]);
        let slow = m.develop(Augment, &mut rng);
        let steps: Vec<u8> = slow.notes().iter().map(|n| n.step).collect();
        assert_eq!(steps, [0, 8]);
        let grace = m.develop(Grace, &mut rng);
        assert_eq!(grace.notes().len(), 5);
        let g = grace.notes().iter().find(|n| n.len == 1).unwrap();
        assert_eq!(
            (g.step, g.degree),
            (7, 2),
            "a grace from above before the third note"
        );
    }

    #[test]
    fn a_repeated_motif_keeps_its_rhythm() {
        let mut rng = Rng::new(1);
        let m = Motif::generate(&mut rng, 4);
        let ch = Chord {
            root: 0,
            quality: Quality::Maj7,
        };
        let a = realize(&m, 0, [ch, ch], MAJOR, 76, 65, 86);
        let b = realize(&m.develop(Repeat, &mut rng), 0, [ch, ch], MAJOR, 76, 65, 86);
        assert_eq!(a.notes(), b.notes());
    }
}
