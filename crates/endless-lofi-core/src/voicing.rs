//! Chord voicings: which chord tones the keys and pads play, in which
//! octave, and how one chord moves to the next.
//!
//! A style gives the shape (close position, drop 2, rootless, shell, or a
//! wide spread). Each chord then takes the inversion and octave that moves
//! least from the previous voicing (voice leading), stays near the centre
//! of its register, and avoids muddy close intervals low down.
//!
//! Fixed-size buffers only: this runs on the audio thread.

use crate::theory::{Chord, Quality};

/// Most notes a voicing can hold (the largest chord quality has 5).
pub const MAX_VOICING: usize = 6;

/// A chord voicing: sorted MIDI notes in a fixed-size buffer, so voicing a
/// chord on the audio thread never allocates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Voicing {
    notes: [i32; MAX_VOICING],
    len: usize,
}

impl Voicing {
    pub const EMPTY: Voicing = Voicing {
        notes: [0; MAX_VOICING],
        len: 0,
    };

    pub fn notes(&self) -> &[i32] {
        &self.notes[..self.len]
    }

    fn from_sorted(notes: &[i32]) -> Voicing {
        let mut v = Voicing::EMPTY;
        for &n in notes.iter().take(MAX_VOICING) {
            v.notes[v.len] = n;
            v.len += 1;
        }
        v
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Every chord tone inside an octave.
    Close,
    /// Four notes (3rd, 5th, 7th, 9th or root) with the second from the
    /// top dropped an octave: wider and clearer than close position.
    Drop2,
    /// The 3rd, 7th and colour tones without the root, which the bass
    /// plays (jazz piano "A" and "B" forms).
    Rootless,
    /// Just the 3rd, 7th and one colour tone on top: sparse.
    Shell,
    /// Root low, then 7th, 3rd and 9th spread over two octaves: open and
    /// lush, for pads and slow tracks.
    Spread,
    /// The colour shapes of lo-fi keys (docs/PLAN2.md C4), root low: a
    /// minor chord in stacked fourths (1 4 ♭7 ♭3 5) or as 1 | ♭7 ♭3 5 11, a
    /// major chord with its 9th beside the 3rd as a cluster in an inner
    /// voice (1 5 9 3 and 6 or 7), a dominant as 1 ♭7 3 13, a 9sus as the
    /// triad a whole step below over the root (13sus).
    Colour,
}

impl Style {
    /// Where the keys play this style.
    pub fn keys_register(self) -> Register {
        if matches!(self, Style::Spread | Style::Colour) {
            SPREAD_KEYS_REGISTER
        } else {
            KEYS_REGISTER
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Style::Close => "close",
            Style::Drop2 => "drop 2",
            Style::Rootless => "rootless",
            Style::Shell => "shell",
            Style::Spread => "spread",
            Style::Colour => "colour",
        }
    }
}

/// The functional tones of a chord, as intervals above its root.
struct Parts {
    /// 3rd (4th in a sus chord).
    third: i32,
    /// 5th, or what stands in for it (13th, 11th).
    fifth: i32,
    /// 7th (6th in a 6/9 chord or a dim7).
    seventh: i32,
    /// 9th, if the chord takes one.
    ninth: Option<i32>,
}

fn parts(q: Quality) -> Parts {
    use Quality::*;
    let (third, fifth, seventh, ninth) = match q {
        Maj7 => (4, 7, 11, Some(14)),
        Maj9 => (4, 7, 11, Some(14)),
        Maj69 => (4, 7, 9, Some(14)),
        Min7 => (3, 7, 10, Some(14)),
        Min9 => (3, 7, 10, Some(14)),
        Min11 => (3, 17, 10, Some(14)),
        // A natural 9 would clash with these; they keep the root instead.
        Min7b5 => (3, 6, 10, None),
        Dim7 => (3, 6, 9, None),
        Dom7 => (4, 7, 10, Some(14)),
        Dom9 => (4, 7, 10, Some(14)),
        Dom13 => (4, 21, 10, Some(14)),
        Dom7b9 => (4, 7, 10, Some(13)),
        Sus9 => (5, 7, 10, Some(14)),
        // Triads: the root again stands in for the 7th.
        Maj => (4, 7, 12, None),
        Min => (3, 7, 12, None),
    };
    Parts {
        third,
        fifth,
        seventh,
        ninth,
    }
}

/// The pitch classes (intervals 0..12 above the root, sorted, distinct)
/// a style uses for a chord. Spread is handled separately.
fn pitch_set(style: Style, chord: Chord, out: &mut [i32; MAX_VOICING]) -> usize {
    let p = parts(chord.quality);
    let top = p.ninth.unwrap_or(0);
    let mut n = 0;
    let mut add = |iv: i32| {
        let pc = iv.rem_euclid(12);
        if n < MAX_VOICING && !out[..n].contains(&pc) {
            out[n] = pc;
            n += 1;
        }
    };
    match style {
        Style::Close | Style::Spread | Style::Colour => {
            for &iv in chord.quality.intervals() {
                add(iv);
            }
        }
        Style::Drop2 | Style::Rootless => {
            add(p.third);
            add(p.fifth);
            add(p.seventh);
            add(top);
        }
        Style::Shell => {
            add(p.third);
            add(p.seventh);
            add(if p.ninth.is_some() { top } else { p.fifth });
        }
    }
    out[..n].sort_unstable();
    n
}

/// The colour style's shapes for a chord quality, as intervals above the
/// root in the bass of the voicing, lowest first. Each is tried at every
/// octave.
fn colour_shapes(q: Quality) -> &'static [&'static [i32]] {
    use Quality::*;
    match q {
        Min7 | Min9 | Min11 => &[&[0, 5, 10, 15, 19], &[0, 10, 15, 19, 29]],
        Maj7 => &[&[0, 7, 14, 16, 23], &[0, 11, 14, 16, 19]],
        Maj9 => &[&[0, 7, 14, 16, 23]],
        Maj69 => &[&[0, 7, 14, 16, 21]],
        Dom7 | Dom9 | Dom13 => &[&[0, 10, 16, 21], &[0, 10, 14, 16, 21]],
        Dom7b9 => &[&[0, 10, 16, 25]],
        Sus9 => &[&[0, 10, 14, 17], &[0, 10, 14, 17, 21]],
        Min7b5 => &[&[0, 6, 10, 15]],
        Dim7 => &[&[0, 6, 9, 15]],
        Maj => &[&[0, 7, 16, 19]],
        Min => &[&[0, 7, 15, 19]],
    }
}

/// Where a voicing should sit.
#[derive(Clone, Copy, Debug)]
pub struct Register {
    /// Lowest and highest MIDI note allowed.
    pub lo: i32,
    pub hi: i32,
    /// Where the middle of the voicing should hover.
    pub center: i32,
}

/// Keys, in every style but spread.
pub const KEYS_REGISTER: Register = Register {
    lo: 50,
    hi: 79,
    center: 62,
};
/// Keys in the spread style, which spans two octaves.
pub const SPREAD_KEYS_REGISTER: Register = Register {
    lo: 43,
    hi: 81,
    center: 60,
};
/// Pads (always spread).
pub const PAD_REGISTER: Register = Register {
    lo: 41,
    hi: 79,
    center: 58,
};

/// Voice `chord` (root in semitones above `key`) in `style`, leading
/// smoothly from `prev` (empty at the start).
pub fn voice(key: i32, chord: Chord, style: Style, prev: &Voicing, reg: Register) -> Voicing {
    try_voice(key, chord, style, prev, reg).unwrap_or_else(|| {
        // Nothing fits the register (the registers above always fit):
        // close position around the centre.
        let root_pc = (key + chord.root).rem_euclid(12);
        let mut set = [0; MAX_VOICING];
        let k = pitch_set(Style::Close, chord, &mut set);
        let base = reg.center - 6 + (root_pc - (reg.center - 6)).rem_euclid(12);
        let mut notes = set.map(|iv| {
            let n = base + iv;
            if n > reg.center + 7 {
                n - 12
            } else {
                n
            }
        });
        notes[..k].sort_unstable();
        Voicing::from_sorted(&notes[..k])
    })
}

/// `voice`, or `None` if no voicing of the style fits the register.
fn try_voice(
    key: i32,
    chord: Chord,
    style: Style,
    prev: &Voicing,
    reg: Register,
) -> Option<Voicing> {
    let root_pc = (key + chord.root).rem_euclid(12);
    let mut best = Voicing::EMPTY;
    let mut best_cost = f32::MAX;
    let mut consider = |notes: &mut [i32]| {
        notes.sort_unstable();
        if notes[0] < reg.lo || notes[notes.len() - 1] > reg.hi || muddy(notes) {
            return;
        }
        let c = cost(notes, prev, reg.center);
        if c < best_cost {
            best_cost = c;
            best = Voicing::from_sorted(notes);
        }
    };

    if style == Style::Colour {
        for shape in colour_shapes(chord.quality) {
            for octave in 1..8 {
                let base = 12 * octave + root_pc;
                let mut notes = [0; MAX_VOICING];
                for (n, iv) in notes.iter_mut().zip(shape.iter()) {
                    *n = base + iv;
                }
                consider(&mut notes[..shape.len()]);
            }
        }
    } else if style == Style::Spread {
        let p = parts(chord.quality);
        let top = p.ninth.unwrap_or(p.fifth % 12) + 12;
        let shape = [0, p.seventh, p.third + 12, top];
        for octave in 1..8 {
            let base = 12 * octave + root_pc;
            let mut notes = shape.map(|iv| base + iv);
            consider(&mut notes);
        }
    } else {
        let mut set = [0; MAX_VOICING];
        let k = pitch_set(style, chord, &mut set);
        for inv in 0..k {
            // Inversion `inv`: the lowest `inv` tones move up an octave.
            let mut shape = [0; MAX_VOICING];
            for (i, slot) in shape.iter_mut().take(k).enumerate() {
                let j = (i + inv) % k;
                *slot = set[j] + if j < inv { 12 } else { 0 };
            }
            if style == Style::Drop2 && k == 4 {
                // Second voice from the top drops an octave.
                shape[2] -= 12;
            }
            for octave in 1..8 {
                let base = 12 * octave + root_pc;
                let mut notes = shape.map(|iv| base + iv);
                consider(&mut notes[..k]);
            }
        }
    }
    (best.len > 0).then_some(best)
}

/// Seconds and thirds below about E3 turn to mud; low down, only wide
/// intervals sound clear.
fn muddy(notes: &[i32]) -> bool {
    notes.windows(2).any(|w| {
        let gap = w[1] - w[0];
        (w[0] < 52 && gap < 3) || (w[0] < 45 && gap < 7)
    })
}

/// How far the voices move from `prev` (each note to its nearest note in
/// the other chord, both ways), the top voice counted once more, plus a
/// pull back toward the centre of the register.
fn cost(notes: &[i32], prev: &Voicing, center: i32) -> f32 {
    let mid = (notes[0] + notes[notes.len() - 1]) as f32 / 2.0;
    let drift = (mid - center as f32).abs();
    let prev = prev.notes();
    if prev.is_empty() {
        return drift;
    }
    let nearest = |n: i32, set: &[i32]| set.iter().map(|&m| (n - m).abs()).min().unwrap_or(0);
    let there: i32 = notes.iter().map(|&n| nearest(n, prev)).sum();
    let back: i32 = prev.iter().map(|&n| nearest(n, notes)).sum();
    let top = (notes[notes.len() - 1] - prev[prev.len() - 1]).abs();
    (there + back) as f32 / 2.0 + top as f32 * 0.5 + drift * 0.3
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::PROGRESSIONS;

    const STYLES: [Style; 6] = [
        Style::Close,
        Style::Drop2,
        Style::Rootless,
        Style::Shell,
        Style::Spread,
        Style::Colour,
    ];

    fn pcs(key: i32, chord: Chord, v: &Voicing) -> Vec<i32> {
        v.notes()
            .iter()
            .map(|n| (n - key - chord.root).rem_euclid(12))
            .collect()
    }

    #[test]
    fn voicings_fit_their_register_and_use_chord_tones() {
        for p in PROGRESSIONS {
            for key in 0..12 {
                for style in STYLES {
                    for reg in [style.keys_register(), PAD_REGISTER] {
                        let mut prev = Voicing::EMPTY;
                        for _ in 0..3 {
                            for &(ch, _) in p.chords {
                                let v = try_voice(key, ch, style, &prev, reg)
                                    .unwrap_or_else(|| panic!("{style:?} {ch:?} fits nowhere"));
                                let n = v.notes();
                                assert!(n.len() >= 3, "{style:?} {ch:?}: {n:?}");
                                assert!(n.windows(2).all(|w| w[0] < w[1]), "{n:?}");
                                assert!(n[0] >= reg.lo && n[n.len() - 1] <= reg.hi, "{n:?}");
                                assert!(!muddy(n), "{style:?} {ch:?}: {n:?}");
                                let tones: Vec<i32> =
                                    ch.quality.intervals().iter().map(|i| i % 12).collect();
                                for pc in pcs(key, ch, &v) {
                                    // Rootless voicings may add a 9th the
                                    // chord symbol leaves out; the colour
                                    // shapes an 11th or 5th on a minor chord and
                                    // a 6th or 13th on a major, dominant or 9sus.
                                    let q = ch.quality;
                                    let colour = style == Style::Colour
                                        && (((pc == 5 || pc == 7) && q.intervals().contains(&3))
                                            || (pc == 9
                                                && (q.is_major()
                                                    || q.is_dominant()
                                                    || q == Quality::Sus9)));
                                    assert!(
                                        tones.contains(&pc) || pc == 2 || colour,
                                        "{style:?} {ch:?} {pc}"
                                    );
                                }
                                prev = v;
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn rootless_leaves_out_the_root_and_shell_keeps_third_and_seventh() {
        let ch = Chord {
            root: 2,
            quality: Quality::Min9,
        };
        let v = voice(0, ch, Style::Rootless, &Voicing::EMPTY, KEYS_REGISTER);
        assert!(!pcs(0, ch, &v).contains(&0));
        let s = voice(0, ch, Style::Shell, &Voicing::EMPTY, KEYS_REGISTER);
        let s = pcs(0, ch, &s);
        assert!(s.contains(&3) && s.contains(&10) && s.len() == 3);
    }

    #[test]
    fn drop2_spans_more_than_an_octave() {
        let ch = Chord {
            root: 0,
            quality: Quality::Maj7,
        };
        let v = voice(0, ch, Style::Drop2, &Voicing::EMPTY, KEYS_REGISTER);
        let n = v.notes();
        assert_eq!(n.len(), 4);
        assert!(n[3] - n[0] > 12, "{n:?}");
    }

    #[test]
    fn voice_leading_moves_little() {
        // ii-V-I in C, rootless: each change moves each voice at most a
        // few semitones, as in a jazz pianist's left hand.
        let chords = [(2, Quality::Min9), (7, Quality::Dom9), (0, Quality::Maj9)];
        let mut prev = Voicing::EMPTY;
        for (root, quality) in chords.iter().cycle().take(9) {
            let v = voice(
                0,
                Chord {
                    root: *root,
                    quality: *quality,
                },
                Style::Rootless,
                &prev,
                KEYS_REGISTER,
            );
            if !prev.notes().is_empty() {
                for &n in v.notes() {
                    let d = prev.notes().iter().map(|m| (n - m).abs()).min().unwrap();
                    assert!(d <= 3, "{:?} -> {:?}", prev.notes(), v.notes());
                }
            }
            prev = v;
        }
    }

    #[test]
    fn colour_shapes_stack_fourths_and_cluster() {
        let dm = Chord {
            root: 2,
            quality: Quality::Min9,
        };
        let v = voice(0, dm, Style::Colour, &Voicing::EMPTY, SPREAD_KEYS_REGISTER);
        let n = v.notes();
        assert_eq!(n.len(), 5);
        // Root in the bass, then fourths, or the 7th first.
        assert_eq!((n[0] - 2).rem_euclid(12), 0, "{n:?}");
        assert!(n[1] - n[0] == 5 || n[1] - n[0] == 10, "{n:?}");
        let c69 = Chord {
            root: 0,
            quality: Quality::Maj69,
        };
        let v = voice(0, c69, Style::Colour, &Voicing::EMPTY, SPREAD_KEYS_REGISTER);
        // The 9th and the 3rd a whole step apart, inside the voicing.
        let n = v.notes();
        let i = n.iter().position(|&x| x % 12 == 2).unwrap();
        assert!(i > 0 && i + 1 < n.len() && n[i + 1] - n[i] == 2, "{n:?}");
    }

    #[test]
    fn a_held_chord_keeps_its_voicing() {
        let ch = Chord {
            root: 9,
            quality: Quality::Min7,
        };
        for style in STYLES {
            let a = voice(5, ch, style, &Voicing::EMPTY, KEYS_REGISTER);
            let b = voice(5, ch, style, &a, KEYS_REGISTER);
            assert_eq!(a, b, "{style:?}");
        }
    }
}
