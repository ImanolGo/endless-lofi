//! Minimal music theory: chord qualities, progressions, voicing, scales.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Maj7,
    Maj9,
    /// 6/9: a softer tonic than maj7.
    Maj69,
    Min7,
    Min9,
    Min11,
    /// Half-diminished (m7♭5): the ii of a minor ii-V.
    Min7b5,
    Dom7,
    Dom9,
    Dom13,
    /// 7♭9: a dominant that resolves to a minor chord.
    Dom7b9,
    /// 9sus4: a dominant without the third, floating.
    Sus9,
    /// Diminished 7th, as a passing chord.
    Dim7,
}

impl Quality {
    pub const ALL: [Quality; 13] = [
        Maj7, Maj9, Maj69, Min7, Min9, Min11, Min7b5, Dom7, Dom9, Dom13, Dom7b9, Sus9, Dim7,
    ];

    pub fn intervals(self) -> &'static [i32] {
        match self {
            Maj7 => &[0, 4, 7, 11],
            Maj9 => &[0, 4, 7, 11, 14],
            Maj69 => &[0, 4, 7, 9, 14],
            Min7 => &[0, 3, 7, 10],
            Min9 => &[0, 3, 7, 10, 14],
            Min11 => &[0, 3, 10, 14, 17],
            Min7b5 => &[0, 3, 6, 10],
            Dom7 => &[0, 4, 7, 10],
            Dom9 => &[0, 4, 7, 10, 14],
            Dom13 => &[0, 4, 10, 14, 21],
            Dom7b9 => &[0, 4, 7, 10, 13],
            Sus9 => &[0, 5, 7, 10, 14],
            Dim7 => &[0, 3, 6, 9],
        }
    }

    /// A dominant-function chord (major third and minor seventh).
    pub fn is_dominant(self) -> bool {
        matches!(self, Dom7 | Dom9 | Dom13 | Dom7b9)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    /// Semitones above the key root.
    pub root: i32,
    pub quality: Quality,
}

/// Mood tags for progressions (see `Mood::bit`).
pub const FOCUS: u8 = 1;
pub const WORK: u8 = 1 << 1;
pub const ENERGIZE: u8 = 1 << 2;
pub const RELAX: u8 = 1 << 3;
pub const SLEEP: u8 = 1 << 4;

pub struct Progression {
    pub name: &'static str,
    /// Chords with their length in half bars (2 = one bar). A progression
    /// lasts 4 or 8 bars (8 or 16 half bars).
    pub chords: &'static [(Chord, u8)],
    /// Scale used for melodies over this progression (semitones from key root).
    pub scale: &'static [i32],
    /// Moods that may use it, as `FOCUS | WORK | ...`.
    pub moods: u8,
}

impl Progression {
    /// Length in half bars.
    pub fn halves(&self) -> u32 {
        self.chords.iter().map(|&(_, h)| h as u32).sum()
    }
}

/// A one-bar chord.
const fn c(root: i32, quality: Quality) -> (Chord, u8) {
    (Chord { root, quality }, 2)
}

/// A half-bar chord.
const fn h(root: i32, quality: Quality) -> (Chord, u8) {
    (Chord { root, quality }, 1)
}

/// A two-bar chord.
const fn w(root: i32, quality: Quality) -> (Chord, u8) {
    (Chord { root, quality }, 4)
}

pub const MAJOR: &[i32] = &[0, 2, 4, 5, 7, 9, 11];
pub const DORIAN: &[i32] = &[0, 2, 3, 5, 7, 9, 10];
pub const AEOLIAN: &[i32] = &[0, 2, 3, 5, 7, 8, 10];
pub const LYDIAN: &[i32] = &[0, 2, 4, 6, 7, 9, 11];

use Quality::*;

const F: u8 = FOCUS;
const WK: u8 = WORK;
const E: u8 = ENERGIZE;
const R: u8 = RELAX;
const S: u8 = SLEEP;

const fn p(
    name: &'static str,
    chords: &'static [(Chord, u8)],
    scale: &'static [i32],
    moods: u8,
) -> Progression {
    Progression {
        name,
        chords,
        scale,
        moods,
    }
}

/// Progression library. Roots are in semitones above the key.
pub const PROGRESSIONS: &[Progression] = &[
    // The diatonic staples.
    p(
        "ii-V-I-vi",
        &[c(2, Min9), c(7, Dom9), c(0, Maj9), c(9, Min7)],
        MAJOR,
        F | WK | R,
    ),
    p(
        "I-vi-ii-V",
        &[c(0, Maj7), c(9, Min7), c(2, Min7), c(7, Dom7)],
        MAJOR,
        F | WK | E,
    ),
    p(
        "IV-iii-ii-I",
        &[c(5, Maj7), c(4, Min7), c(2, Min9), c(0, Maj9)],
        MAJOR,
        F | WK | E,
    ),
    p(
        "vi-IV-I-V",
        &[c(9, Min9), c(5, Maj7), c(0, Maj9), c(7, Dom9)],
        MAJOR,
        WK | E,
    ),
    p(
        "I-iii-IV-iii",
        &[c(0, Maj9), c(4, Min7), c(5, Maj69), c(4, Min7)],
        MAJOR,
        R | S,
    ),
    p(
        "I-IV 6/9 float",
        &[c(0, Maj69), c(5, Maj9), c(0, Maj69), c(5, Maj9)],
        MAJOR,
        R | S,
    ),
    // Secondary dominants and passing chords.
    p(
        "ii-V-iii-VI7",
        &[c(2, Min9), c(7, Dom9), c(4, Min7), c(9, Dom7b9)],
        MAJOR,
        F | WK,
    ),
    p(
        "I-VI7-ii-V",
        &[c(0, Maj9), c(9, Dom7b9), c(2, Min9), c(7, Dom9)],
        MAJOR,
        F | WK | E,
    ),
    p(
        "iii-VI7-ii-V",
        &[c(4, Min7), c(9, Dom9), c(2, Min9), c(7, Dom13)],
        MAJOR,
        WK | E,
    ),
    p(
        "I-#idim-ii-V",
        &[c(0, Maj9), c(1, Dim7), c(2, Min9), c(7, Dom9)],
        MAJOR,
        F | WK,
    ),
    p(
        "I-II7-IV-I",
        &[c(0, Maj7), c(2, Dom9), c(5, Maj7), c(0, Maj9)],
        MAJOR,
        WK | E,
    ),
    p(
        "IV-III7-vi-v-I7",
        &[c(5, Maj7), c(4, Dom7b9), c(9, Min9), h(7, Min7), h(0, Dom9)],
        MAJOR,
        F | WK | E | R,
    ),
    p(
        "IV-ii/vi-V/vi-vi",
        &[c(5, Maj9), h(11, Min7b5), h(4, Dom7b9), w(9, Min9)],
        MAJOR,
        F | WK | R,
    ),
    p(
        "ii-V-I + turnaround",
        &[c(2, Min9), c(7, Dom9), c(0, Maj9), h(4, Min7), h(9, Dom7b9)],
        MAJOR,
        WK | E,
    ),
    // Tritone substitution.
    p(
        "ii-bII7-I",
        &[c(2, Min9), c(1, Dom9), w(0, Maj9)],
        MAJOR,
        F | WK | R,
    ),
    // Borrowed from the parallel minor.
    p(
        "IV-ivm-iii-vi",
        &[c(5, Maj7), c(5, Min7), c(4, Min7), c(9, Min9)],
        MAJOR,
        F | WK | R,
    ),
    p(
        "I-iii-IV-ivm",
        &[c(0, Maj9), c(4, Min7), c(5, Maj7), c(5, Min9)],
        MAJOR,
        F | R | S,
    ),
    p(
        "I-vi-iv-bVII9 backdoor",
        &[c(0, Maj9), c(9, Min9), c(5, Min9), c(10, Dom9)],
        MAJOR,
        F | WK | R,
    ),
    p(
        "I-vi-bVI-bVII",
        &[c(0, Maj9), c(9, Min9), c(8, Maj7), c(10, Dom9)],
        MAJOR,
        F | WK | E,
    ),
    // Minor and modal.
    p(
        "i-IV dorian vamp",
        &[c(0, Min9), c(5, Dom9), c(0, Min9), c(5, Dom7)],
        DORIAN,
        F | R | S,
    ),
    p(
        "i-IV-bVII-sus",
        &[c(0, Min11), c(5, Dom9), c(10, Maj9), c(7, Sus9)],
        DORIAN,
        F | R | S,
    ),
    p(
        "i-bVII-bVI-V",
        &[c(0, Min9), c(10, Dom9), c(8, Maj7), c(7, Dom7b9)],
        AEOLIAN,
        E,
    ),
    p(
        "i-bIII-iv-v",
        &[c(0, Min9), c(3, Maj7), c(5, Min9), c(7, Min7)],
        AEOLIAN,
        F | E | R,
    ),
    p(
        "minor ii-V-i",
        &[c(2, Min7b5), c(7, Dom7b9), w(0, Min9)],
        AEOLIAN,
        F | R,
    ),
    p(
        "I-II lydian float",
        &[c(0, Maj9), c(2, Dom9), c(0, Maj9), c(2, Dom7)],
        LYDIAN,
        R | S,
    ),
    p(
        "I-II-iii-II lydian",
        &[c(0, Maj9), c(2, Dom9), c(4, Min7), c(2, Dom9)],
        LYDIAN,
        R | S,
    ),
    // 8-bar forms.
    p(
        "I-vi-ii-V / iii-VI-ii-bII",
        &[
            c(0, Maj9),
            c(9, Min9),
            c(2, Min9),
            c(7, Dom9),
            c(4, Min7),
            c(9, Dom7b9),
            c(2, Min9),
            h(7, Dom9),
            h(1, Dom9),
        ],
        MAJOR,
        WK | E,
    ),
    p(
        "IV-iii-ii-I / IV-ivm-I",
        &[
            c(5, Maj9),
            c(4, Min7),
            c(2, Min9),
            c(0, Maj9),
            c(5, Maj9),
            c(5, Min9),
            w(0, Maj69),
        ],
        MAJOR,
        F | R | S,
    ),
    p(
        "i-bVI-iv-V / i-bVI-iiø-V",
        &[
            c(0, Min9),
            c(8, Maj7),
            c(5, Min9),
            c(7, Dom7b9),
            c(0, Min9),
            c(8, Maj7),
            c(2, Min7b5),
            c(7, Dom7b9),
        ],
        AEOLIAN,
        F | E,
    ),
];

/// The scale a melody uses over `chord`: the progression's scale, with
/// each chord tone that falls outside it replacing the scale note it alters
/// (A becomes A♭ over a borrowed Fm7, C becomes C♯ over A7). A melody over
/// a secondary dominant or a borrowed chord then doesn't rub against it.
/// Pitch classes relative to the key, ascending.
#[derive(Clone, Copy, Debug)]
pub struct Scale {
    pcs: [i32; 12],
    len: usize,
}

impl Scale {
    pub fn pcs(&self) -> &[i32] {
        &self.pcs[..self.len]
    }
}

/// Scale degree (1–7) of an interval above a chord root.
fn degree(iv: i32) -> u8 {
    [1, 2, 2, 3, 3, 4, 5, 5, 6, 6, 7, 7][iv.rem_euclid(12) as usize]
}

pub fn chord_scale(chord: Chord, scale: &[i32]) -> Scale {
    let mut tone = [false; 12];
    for &iv in chord.quality.intervals() {
        tone[(chord.root + iv).rem_euclid(12) as usize] = true;
    }
    let mut keep = [false; 12];
    for &pc in scale {
        keep[pc.rem_euclid(12) as usize] = true;
    }
    for t in 0..12i32 {
        if !tone[t as usize] || keep[t as usize] {
            continue;
        }
        let below = (t + 11) % 12;
        let above = (t + 1) % 12;
        let free = |n: i32| keep[n as usize] && !tone[n as usize];
        let same = |n: i32| degree(n - chord.root) == degree(t - chord.root);
        // Drop the neighbour that is the same chord degree (the note this
        // tone alters); failing that, the one below (a raised note).
        let drop = [below, above]
            .into_iter()
            .find(|&n| free(n) && same(n))
            .or_else(|| [below, above].into_iter().find(|&n| free(n)));
        if let Some(n) = drop {
            keep[n as usize] = false;
        }
        keep[t as usize] = true;
    }
    let mut out = Scale {
        pcs: [0; 12],
        len: 0,
    };
    for (pc, &k) in keep.iter().enumerate() {
        if k {
            out.pcs[out.len] = pc as i32;
            out.len += 1;
        }
    }
    out
}

/// Most notes a voicing can hold (the largest chord quality has 5).
pub const MAX_VOICING: usize = 6;

/// A chord voicing: sorted MIDI notes in a fixed-size buffer, so voicing a
/// chord on the audio thread never allocates.
#[derive(Clone, Copy, Debug)]
pub struct Voicing {
    notes: [i32; MAX_VOICING],
    len: usize,
}

impl Voicing {
    pub fn notes(&self) -> &[i32] {
        &self.notes[..self.len]
    }
}

/// Voice a chord around `center` (MIDI note), keeping all notes within an
/// octave-ish window so consecutive chords voice-lead smoothly.
pub fn voice(key: i32, chord: Chord, center: i32) -> Voicing {
    let lo = center - 6;
    let mut v = Voicing {
        notes: [0; MAX_VOICING],
        len: 0,
    };
    for &iv in chord.quality.intervals() {
        let pc = (key + chord.root + iv).rem_euclid(12);
        let mut n = lo + (pc - lo).rem_euclid(12);
        if n > center + 7 {
            n -= 12;
        }
        if v.len < MAX_VOICING && !v.notes().contains(&n) {
            v.notes[v.len] = n;
            v.len += 1;
        }
    }
    v.notes[..v.len].sort_unstable();
    v
}

/// Bass note for a chord: the root in octave 2 (MIDI 36..47).
pub fn bass_note(key: i32, chord: Chord) -> i32 {
    36 + (key + chord.root).rem_euclid(12)
}

/// The nearest chord tone strictly above (`dir` > 0) or below (`dir` < 0)
/// `prev`, within `lo..=hi`. `None` if the line has run out of range.
pub fn next_chord_tone(
    key: i32,
    chord: Chord,
    prev: i32,
    dir: i32,
    lo: i32,
    hi: i32,
) -> Option<i32> {
    let mut best = None;
    let mut best_d = i32::MAX;
    for &iv in chord.quality.intervals() {
        let pc = (key + chord.root + iv).rem_euclid(12);
        let mut n = lo + (pc - lo).rem_euclid(12);
        while n <= hi {
            let d = (n - prev) * dir.signum();
            if d > 0 && d < best_d {
                best = Some(n);
                best_d = d;
            }
            n += 12;
        }
    }
    best
}

pub fn midi_to_hz(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}

/// Move `steps` scale steps up (positive) or down from `note`.
pub fn scale_walk(note: i32, key: i32, scale: &[i32], steps: i32) -> i32 {
    let dir = steps.signum();
    let mut n = note;
    for _ in 0..steps.abs() {
        n += dir;
        for _ in 0..12 {
            if scale.contains(&(n - key).rem_euclid(12)) {
                break;
            }
            n += dir;
        }
    }
    n
}

/// Snap a MIDI note to the nearest scale tone.
pub fn snap_to_scale(note: i32, key: i32, scale: &[i32]) -> i32 {
    for d in 0..6 {
        for cand in [note - d, note + d] {
            if scale.contains(&(cand - key).rem_euclid(12)) {
                return cand;
            }
        }
    }
    note
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voicing_stays_in_window() {
        for p in PROGRESSIONS {
            for &(ch, _) in p.chords {
                for key in 0..12 {
                    let v = voice(key, ch, 62);
                    let v = v.notes();
                    assert!(!v.is_empty());
                    assert!(v.iter().all(|&n| (55..=70).contains(&n)), "{v:?}");
                }
            }
        }
    }

    #[test]
    fn chord_tone_lines_move_and_stop_at_the_edge() {
        let cmaj7 = c(0, Maj7).0;
        assert_eq!(next_chord_tone(0, cmaj7, 76, 1, 74, 91), Some(79));
        assert_eq!(next_chord_tone(0, cmaj7, 76, -1, 74, 91), None);
        assert_eq!(next_chord_tone(0, cmaj7, 79, -1, 74, 91), Some(76));
        assert_eq!(next_chord_tone(0, cmaj7, 88, 1, 74, 91), Some(91));
    }

    #[test]
    fn scale_walks_count_scale_steps() {
        assert_eq!(scale_walk(60, 0, MAJOR, 2), 64);
        assert_eq!(scale_walk(60, 0, MAJOR, -1), 59);
        assert_eq!(scale_walk(62, 0, DORIAN, 7), 74);
        assert_eq!(scale_walk(64, 0, MAJOR, 0), 64);
    }

    #[test]
    fn progressions_are_whole_phrases_and_every_mood_has_some() {
        for p in PROGRESSIONS {
            assert!(
                matches!(p.halves(), 8 | 16),
                "{} lasts {}",
                p.name,
                p.halves()
            );
            assert!(p.moods != 0, "{} has no mood", p.name);
        }
        assert!(PROGRESSIONS.len() >= 25);
        for bit in [FOCUS, WORK, ENERGIZE, RELAX, SLEEP] {
            let n = PROGRESSIONS.iter().filter(|p| p.moods & bit != 0).count();
            assert!(n >= 6, "mood {bit} has {n} progressions");
        }
    }

    #[test]
    fn chord_scales_follow_altered_chords() {
        let ch = |root, quality| Chord { root, quality };
        // Borrowed iv (Fm7) in C major: A becomes Ab and E becomes Eb;
        // G and D stay.
        assert_eq!(
            chord_scale(ch(5, Min7), MAJOR).pcs(),
            &[0, 2, 3, 5, 7, 8, 11]
        );
        // VI7 (A7) in C major: C becomes C#, D stays.
        assert_eq!(
            chord_scale(ch(9, Dom7), MAJOR).pcs(),
            &[1, 2, 4, 5, 7, 9, 11]
        );
        // A7b9: Bb replaces B as well.
        assert_eq!(
            chord_scale(ch(9, Dom7b9), MAJOR).pcs(),
            &[1, 2, 4, 5, 7, 9, 10]
        );
        // Diatonic chords leave the scale alone.
        assert_eq!(chord_scale(ch(7, Dom13), MAJOR).pcs(), MAJOR);
        for p in PROGRESSIONS {
            for &(c, _) in p.chords {
                let sc = chord_scale(c, p.scale);
                assert!(sc.pcs().len() >= 6, "{}: {c:?} {:?}", p.name, sc.pcs());
                for &iv in c.quality.intervals() {
                    assert!(sc.pcs().contains(&(c.root + iv).rem_euclid(12)));
                }
            }
        }
    }

    #[test]
    fn snapping_lands_in_scale() {
        for n in 48..84 {
            let s = snap_to_scale(n, 3, DORIAN);
            assert!(DORIAN.contains(&(s - 3).rem_euclid(12)));
        }
    }
}
