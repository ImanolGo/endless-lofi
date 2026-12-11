//! Arrangement: the instrument layers a section can switch on and off
//! (which ones play where is `song`'s job), and how the keys accompany the
//! harmony (comping).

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
