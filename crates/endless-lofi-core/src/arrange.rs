//! Arrangement: which layers play in each 4-bar phrase of a track, and how
//! the keys accompany the harmony (comping).
//!
//! A track is 8 phrases of 4 bars (4 sections × 2 halves). Each track picks
//! an arrangement template, adapts it to the mood (no drums in sleep, no pad
//! where the mood has none) and sprinkles in a little randomness, so layers
//! enter and leave the way they do in a produced lo-fi track: intros, builds,
//! breakdowns and full choruses.

use crate::mood::MoodParams;
use crate::rng::Rng;

/// A set of instrument layers, as a bit mask.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Layers(pub u8);

impl Layers {
    pub const KEYS: u8 = 1;
    pub const BASS: u8 = 1 << 1;
    pub const KICK: u8 = 1 << 2;
    pub const SNARE: u8 = 1 << 3;
    pub const HATS: u8 = 1 << 4;
    pub const PAD: u8 = 1 << 5;
    pub const LEAD: u8 = 1 << 6;
    pub const COUNTER: u8 = 1 << 7;
    pub const DRUMS: u8 = Self::KICK | Self::SNARE | Self::HATS;

    /// True if every layer in `mask` is on.
    pub fn has(self, mask: u8) -> bool {
        self.0 & mask == mask
    }

    /// True if any layer in `mask` is on.
    pub fn any(self, mask: u8) -> bool {
        self.0 & mask != 0
    }
}

/// Phrases per track: 4 sections × 2 halves of 4 bars.
pub const PHRASES: usize = 8;
pub const BARS_PER_PHRASE: u32 = 4;

pub struct Template {
    pub name: &'static str,
    pub phrases: [u8; PHRASES],
}

const K: u8 = Layers::KEYS;
const B: u8 = Layers::BASS;
const KI: u8 = Layers::KICK;
const SN: u8 = Layers::SNARE;
const HT: u8 = Layers::HATS;
const DR: u8 = Layers::DRUMS;
const P: u8 = Layers::PAD;
const L: u8 = Layers::LEAD;
const C: u8 = Layers::COUNTER;

/// Arrangement templates, written for the full ensemble. Sections are
/// A (phrases 0–1), A' (2–3), B (4–5) and A'' (6–7).
pub const TEMPLATES: &[Template] = &[
    Template {
        // Keys and pad alone, then hats, then the full beat. B drops the drums.
        name: "slow build",
        phrases: [
            K | P,
            K | B | HT | P,
            K | B | DR | L,
            K | B | DR | L | C,
            K | B | P | L,
            K | B | HT | SN | L | C,
            K | B | DR | L,
            K | B | DR | L | C,
        ],
    },
    Template {
        // The beat comes in alone, the band joins. B is a pad-and-counter breakdown.
        name: "beat first",
        phrases: [
            DR,
            K | B | DR,
            K | B | DR | L,
            K | B | DR | L | C,
            K | P | C,
            K | B | HT | SN | P | C,
            K | B | DR | L | C,
            K | B | DR | L,
        ],
    },
    Template {
        // The counter-line carries the first half; the lead arrives in B.
        name: "late lead",
        phrases: [
            K,
            K | B | HT | SN,
            K | B | DR | C,
            K | B | DR | C,
            K | B | HT | L | P,
            K | B | DR | L,
            K | B | DR | L | C,
            K | B | DR | L | P,
        ],
    },
    Template {
        // Close to the original engine: full band, kick-less first half of B.
        name: "straight",
        phrases: [
            K | B | DR | L,
            K | B | DR | L,
            K | B | DR | L | C,
            K | B | DR | L,
            K | B | HT | SN | L,
            K | B | DR | L | C,
            K | B | DR | L,
            K | B | DR | L | C,
        ],
    },
    Template {
        // A sparse duet up front, a stripped-down B, and the biggest ending.
        name: "duet",
        phrases: [
            K | L,
            K | B | L | C,
            K | B | DR | L,
            K | B | DR | C,
            K | B | KI | P | L,
            K | B | DR | L,
            K | B | DR | L | C,
            K | B | DR | L | C | P,
        ],
    },
];

/// Plan the layers of a track: pick a template and adapt it to the mood.
pub fn plan(rng: &mut Rng, p: &MoodParams) -> (usize, [Layers; PHRASES]) {
    let t = rng.below(TEMPLATES.len());
    let counter_ok = rng.chance(p.counter);
    let mut out = [Layers::default(); PHRASES];
    for (i, &bits) in TEMPLATES[t].phrases.iter().enumerate() {
        let mut l = bits;
        // Small per-phrase variation: sometimes add or drop the counter-line.
        if rng.chance(0.15) {
            l ^= C;
        }
        if !p.drums {
            l &= !DR;
        }
        if !counter_ok {
            l &= !C;
        }
        if p.pad <= 0.0 {
            l &= !P;
        } else if p.pad >= 0.9 {
            // Pad-led moods (sleep) keep the pad as a constant bed.
            l |= P;
        }
        // Never leave a phrase without harmony unless the drums carry it.
        if l & (K | P | DR) == 0 || (l & (K | P) == 0 && i > 0) {
            l |= K;
        }
        out[i] = Layers(l);
    }
    (t, out)
}

/// Turn `section` (0..4) into a solo: the lead plays both phrases and the
/// counter-melody steps aside.
pub fn add_solo(plan: &mut [Layers; PHRASES], section: usize) {
    for l in &mut plan[section * 2..section * 2 + 2] {
        l.0 = (l.0 | L) & !C;
    }
}

/// Which chord tones a comping hit plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    All,
    /// Lowest note of the voicing.
    Bottom,
    /// Everything above the lowest note.
    Upper,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    /// 16th step within the bar.
    pub step: u32,
    pub pick: Pick,
    pub vel: f32,
    /// Note length in 16th steps.
    pub len: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum Comp {
    /// Block chord held for the whole chord, with an occasional re-stab.
    Hold,
    /// The same rhythmic hits in every bar.
    Rhythm(&'static [Hit]),
    /// Chord tones one at a time, every `every` 16th steps.
    Arp { every: u32, updown: bool },
}

pub struct CompStyle {
    pub name: &'static str,
    pub comp: Comp,
}

const fn h(step: u32, pick: Pick, vel: f32, len: f32) -> Hit {
    Hit {
        step,
        pick,
        vel,
        len,
    }
}

/// Comping library. Indices are referenced from `mood.rs`.
pub const COMPS: &[CompStyle] = &[
    CompStyle {
        name: "held chords",
        comp: Comp::Hold,
    },
    CompStyle {
        // Beat 1 and the "and" of 2.
        name: "charleston",
        comp: Comp::Rhythm(&[h(0, Pick::All, 0.32, 5.0), h(6, Pick::All, 0.26, 3.0)]),
    },
    CompStyle {
        // Hold, then anticipate beat 4 on the "and" of 3.
        name: "push",
        comp: Comp::Rhythm(&[h(0, Pick::All, 0.31, 9.0), h(10, Pick::All, 0.25, 5.0)]),
    },
    CompStyle {
        // Bass note of the voicing, then the upper notes answer.
        name: "broken",
        comp: Comp::Rhythm(&[
            h(0, Pick::Bottom, 0.30, 15.0),
            h(4, Pick::Upper, 0.24, 11.0),
            h(10, Pick::Upper, 0.20, 5.0),
        ]),
    },
    CompStyle {
        name: "half notes",
        comp: Comp::Rhythm(&[h(0, Pick::All, 0.30, 7.5), h(8, Pick::Upper, 0.24, 7.5)]),
    },
    CompStyle {
        name: "8th arpeggio",
        comp: Comp::Arp {
            every: 2,
            updown: true,
        },
    },
    CompStyle {
        name: "quarter arpeggio",
        comp: Comp::Arp {
            every: 4,
            updown: false,
        },
    },
    CompStyle {
        name: "off-beat stabs",
        comp: Comp::Rhythm(&[
            h(2, Pick::All, 0.22, 1.5),
            h(6, Pick::All, 0.20, 1.5),
            h(10, Pick::All, 0.22, 1.5),
            h(14, Pick::All, 0.20, 1.5),
        ]),
    },
];

/// Rhythmic style used when a mood's list offers only held chords to an
/// instrument that can't hold them (index of "charleston").
pub const FALLBACK_RHYTHM: usize = 1;

/// Index into an arpeggio of `n` notes at position `pos`.
pub fn arp_index(pos: u32, n: usize, updown: bool) -> usize {
    let n = n.max(1) as u32;
    if !updown || n < 3 {
        return (pos % n) as usize;
    }
    // Up then down without repeating the ends: 0 1 2 3 2 1 | 0 1 ...
    let period = 2 * (n - 1);
    let i = pos % period;
    (if i < n { i } else { period - i }) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mood::Mood;

    #[test]
    fn plans_fit_the_mood() {
        let mut rng = Rng::new(3);
        for mood in Mood::ALL {
            let p = mood.params();
            for _ in 0..200 {
                let (t, phrases) = plan(&mut rng, &p);
                assert!(t < TEMPLATES.len());
                for (i, l) in phrases.iter().enumerate() {
                    if !p.drums {
                        assert!(!l.any(Layers::DRUMS), "{mood:?} got drums");
                    }
                    if p.pad <= 0.0 {
                        assert!(!l.any(Layers::PAD), "{mood:?} got a pad");
                    }
                    if p.pad >= 0.9 {
                        assert!(l.has(Layers::PAD), "{mood:?} lost its pad");
                    }
                    // Something always plays, and after the intro there is harmony.
                    assert!(l.0 != 0);
                    if i > 0 {
                        assert!(l.any(Layers::KEYS | Layers::PAD), "{mood:?}: {l:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_template_has_a_lead_line() {
        for t in TEMPLATES {
            assert!(
                t.phrases.iter().any(|&l| l & (L | C) != 0),
                "{} has no melody",
                t.name
            );
        }
    }

    #[test]
    fn comp_hits_stay_in_the_bar() {
        for c in COMPS {
            if let Comp::Rhythm(hits) = c.comp {
                for hit in hits {
                    assert!(hit.step < 16 && hit.len > 0.0, "{}", c.name);
                }
            }
        }
    }

    #[test]
    fn fallback_is_rhythmic() {
        assert!(matches!(COMPS[FALLBACK_RHYTHM].comp, Comp::Rhythm(_)));
    }

    #[test]
    fn arpeggio_bounces() {
        let up: Vec<usize> = (0..8).map(|i| arp_index(i, 4, true)).collect();
        assert_eq!(up, [0, 1, 2, 3, 2, 1, 0, 1]);
        let plain: Vec<usize> = (0..5).map(|i| arp_index(i, 4, false)).collect();
        assert_eq!(plain, [0, 1, 2, 3, 0]);
    }
}
