//! Minimal music theory: chord qualities, progressions, voicing, scales.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Maj7,
    Maj9,
    Min7,
    Min9,
    Dom7,
    Dom9,
}

impl Quality {
    pub fn intervals(self) -> &'static [i32] {
        match self {
            Quality::Maj7 => &[0, 4, 7, 11],
            Quality::Maj9 => &[0, 4, 7, 11, 14],
            Quality::Min7 => &[0, 3, 7, 10],
            Quality::Min9 => &[0, 3, 7, 10, 14],
            Quality::Dom7 => &[0, 4, 7, 10],
            Quality::Dom9 => &[0, 4, 7, 10, 14],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Chord {
    /// Semitones above the key root.
    pub root: i32,
    pub quality: Quality,
}

pub struct Progression {
    pub name: &'static str,
    pub chords: &'static [Chord],
    /// Scale used for melodies over this progression (semitones from key root).
    pub scale: &'static [i32],
}

const fn c(root: i32, quality: Quality) -> Chord {
    Chord { root, quality }
}

pub const MAJOR: &[i32] = &[0, 2, 4, 5, 7, 9, 11];
pub const DORIAN: &[i32] = &[0, 2, 3, 5, 7, 9, 10];
pub const LYDIAN: &[i32] = &[0, 2, 4, 6, 7, 9, 11];

use Quality::*;

/// Progression library. Indices are referenced from `mood.rs`.
pub const PROGRESSIONS: &[Progression] = &[
    Progression {
        name: "ii-V-I-vi",
        chords: &[c(2, Min9), c(7, Dom9), c(0, Maj9), c(9, Min7)],
        scale: MAJOR,
    },
    Progression {
        name: "I-vi-ii-V",
        chords: &[c(0, Maj7), c(9, Min7), c(2, Min7), c(7, Dom7)],
        scale: MAJOR,
    },
    Progression {
        name: "IV-iii-ii-I",
        chords: &[c(5, Maj7), c(4, Min7), c(2, Min9), c(0, Maj9)],
        scale: MAJOR,
    },
    Progression {
        name: "vi-IV-I-V",
        chords: &[c(9, Min9), c(5, Maj7), c(0, Maj9), c(7, Dom9)],
        scale: MAJOR,
    },
    Progression {
        name: "IV-ivm-iii-vi",
        chords: &[c(5, Maj7), c(5, Min7), c(4, Min7), c(9, Min9)],
        scale: MAJOR,
    },
    Progression {
        name: "i-IV dorian vamp",
        chords: &[c(0, Min9), c(5, Dom9), c(0, Min9), c(5, Dom7)],
        scale: DORIAN,
    },
    Progression {
        name: "i-bVII-bVI-V",
        chords: &[c(0, Min9), c(10, Dom9), c(8, Maj7), c(7, Dom7)],
        scale: DORIAN,
    },
    Progression {
        name: "I-II lydian float",
        chords: &[c(0, Maj9), c(2, Dom9), c(0, Maj9), c(2, Dom7)],
        scale: LYDIAN,
    },
];

/// Voice a chord around `center` (MIDI note), keeping all notes within an
/// octave-ish window so consecutive chords voice-lead smoothly.
pub fn voice(key: i32, chord: Chord, center: i32) -> Vec<i32> {
    let lo = center - 6;
    let mut notes: Vec<i32> = chord
        .quality
        .intervals()
        .iter()
        .map(|&iv| {
            let pc = (key + chord.root + iv).rem_euclid(12);
            let mut n = lo + (pc - lo).rem_euclid(12);
            if n > center + 7 {
                n -= 12;
            }
            n
        })
        .collect();
    notes.sort_unstable();
    notes.dedup();
    notes
}

/// Bass note for a chord: the root in octave 2 (MIDI 36..47).
pub fn bass_note(key: i32, chord: Chord) -> i32 {
    36 + (key + chord.root).rem_euclid(12)
}

pub fn midi_to_hz(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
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
            for &ch in p.chords {
                for key in 0..12 {
                    let v = voice(key, ch, 62);
                    assert!(!v.is_empty());
                    assert!(v.iter().all(|&n| (55..=70).contains(&n)), "{v:?}");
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
