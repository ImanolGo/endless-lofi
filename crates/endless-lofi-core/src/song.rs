//! Song form: how a track arranges its loop.
//!
//! A track is one loop of 4 or 8 bars (chords, bass, a two-bar groove and a
//! hook), played for 2 to 3 minutes. Variety comes from taking layers away
//! and bringing them back, not from writing new material:
//!
//! intro (4 bars, filtered) → groove (the loop with drums) → hook (the lead
//! enters) → B (occasional: a contrasting progression) → breakdown (no drums
//! or bass) → return (everything, sometimes a second layer) → outro (4 bars,
//! closing filter).
//!
//! Every section starts the loop from its first bar, so each pass of a
//! section plays the same chords and the same hook pitches. The plan is
//! fixed-size: it is made on the audio thread at every new track.

use crate::arrange::Layers;
use crate::mood::MoodParams;
use crate::rng::Rng;

pub const MAX_SECTIONS: usize = 7;

/// What a section does in the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Intro,
    Groove,
    Hook,
    B,
    Breakdown,
    Return,
    Outro,
}

impl Part {
    pub fn name(self) -> &'static str {
        match self {
            Part::Intro => "intro",
            Part::Groove => "groove",
            Part::Hook => "hook",
            Part::B => "B",
            Part::Breakdown => "breakdown",
            Part::Return => "return",
            Part::Outro => "outro",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    pub part: Part,
    /// First bar of the section in the track.
    pub start: u32,
    pub bars: u32,
    pub layers: Layers,
    /// The hook plays an octave away in this section.
    pub hook_octave: bool,
}

impl Section {
    /// Plays the track's contrasting progression, groove, bass line and
    /// comping (the B section).
    pub fn is_b(&self) -> bool {
        self.part == Part::B
    }

    pub fn end(&self) -> u32 {
        self.start + self.bars
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Song {
    sections: [Section; MAX_SECTIONS],
    len: usize,
    /// Total bars of the track.
    pub bars: u32,
}

const K: u8 = Layers::KEYS;
const BS: u8 = Layers::BASS;
const DR: u8 = Layers::DRUMS;
const P: u8 = Layers::PAD;
const L: u8 = Layers::LEAD;
const C: u8 = Layers::COUNTER;

impl Song {
    pub fn sections(&self) -> &[Section] {
        &self.sections[..self.len]
    }

    /// Index of the section playing at `bar` (the last one past the end).
    pub fn index(&self, bar: u32) -> usize {
        self.sections()
            .iter()
            .position(|s| bar < s.end())
            .unwrap_or(self.len - 1)
    }

    pub fn at(&self, bar: u32) -> &Section {
        &self.sections[self.index(bar)]
    }

    /// A one-section placeholder (before the first track is planned).
    pub fn empty() -> Song {
        let s = Section {
            part: Part::Groove,
            start: 0,
            bars: 4,
            layers: Layers(K),
            hook_octave: false,
        };
        Song {
            sections: [s; MAX_SECTIONS],
            len: 1,
            bars: 4,
        }
    }

    /// Plan a track around a loop of `loop_bars` (4 or 8), about
    /// `target_bars` long. `counter` says whether the track has a
    /// counter-melody (answers in the hook's rests) to bring in.
    pub fn plan(
        rng: &mut Rng,
        p: &MoodParams,
        loop_bars: u32,
        target_bars: u32,
        counter: bool,
    ) -> Song {
        let unit = loop_bars.clamp(4, 8);
        // Intro: the keys alone, or the hook alone, over the noise bed.
        let intro = if rng.chance(0.4) { L } else { K };
        let mut with_b = rng.chance(0.3);
        // Breakdown: keys with the hook (an octave away), or with the
        // counter's answers, over the pad.
        let brk_hook = rng.chance(0.5);
        let breakdown = if brk_hook { K | L | P } else { K | C | P };
        let brk_bars = if unit == 4 && rng.chance(0.5) { 4 } else { 8 };
        // The return sometimes adds a second layer.
        let second = if rng.chance(0.6) {
            if counter {
                C
            } else {
                P
            }
        } else {
            0
        };
        let outro = if rng.chance(0.4) { K | L } else { K };

        let mut parts = [
            (Part::Intro, 4, intro, false),
            (Part::Groove, 8, K | BS | DR, false),
            (Part::Hook, 8, K | BS | DR | L, false),
            (Part::B, 8, K | BS | DR | P, false),
            (Part::Breakdown, brk_bars, breakdown, brk_hook),
            (Part::Return, 8, K | BS | DR | L | second, false),
            (Part::Outro, 4, outro, false),
        ];
        // Grow the return, then the hook, then the groove, a loop at a time,
        // toward the target length.
        let mut total: u32 = parts
            .iter()
            .filter(|s| s.0 != Part::B || with_b)
            .map(|s| s.1)
            .sum();
        // At slow tempos, shrink instead: no B, a 4-bar breakdown and a
        // single pass of a 4-bar loop before the hook.
        if total > target_bars && with_b {
            with_b = false;
            total -= parts[3].1;
        }
        for idx in [4, 1] {
            if total > target_bars && parts[idx].1 > unit {
                total -= parts[idx].1 - unit;
                parts[idx].1 = unit;
            }
        }
        for (idx, max) in [(5, 24), (2, 16), (1, 16), (5, 32)] {
            while total + unit <= target_bars && parts[idx].1 + unit <= max {
                parts[idx].1 += unit;
                total += unit;
            }
        }

        let counter_ok = counter;
        let mut song = Song::empty();
        song.len = 0;
        let mut start = 0;
        for (part, bars, bits, octave) in parts {
            if part == Part::B && !with_b {
                continue;
            }
            let mut l = bits;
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
            // Never leave a section without harmony, except a hook-alone intro.
            if l & (K | P) == 0 && part != Part::Intro {
                l |= K;
            }
            song.sections[song.len] = Section {
                part,
                start,
                bars,
                layers: Layers(l),
                hook_octave: octave,
            };
            song.len += 1;
            start += bars;
        }
        song.bars = start;
        song
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mood::Mood;

    #[test]
    fn plans_fit_the_mood_and_the_form() {
        let mut rng = Rng::new(3);
        for mood in Mood::ALL {
            let p = mood.params();
            for i in 0..300 {
                let unit = if i % 2 == 0 { 4 } else { 8 };
                let target = 36 + rng.below(30) as u32;
                let counter = rng.chance(0.5);
                let s = Song::plan(&mut rng, &p, unit, target, counter);
                let secs = s.sections();
                assert_eq!(secs[0].part, Part::Intro);
                assert_eq!(secs[0].bars, 4);
                assert_eq!(secs.last().unwrap().part, Part::Outro);
                assert_eq!(secs.last().unwrap().bars, 4);
                let mut start = 0;
                for sec in secs {
                    assert_eq!(sec.start, start, "sections are contiguous");
                    start = sec.end();
                    let l = sec.layers;
                    if !p.drums {
                        assert!(!l.any(Layers::DRUMS), "{mood:?} got drums");
                    }
                    if p.pad <= 0.0 {
                        assert!(!l.any(Layers::PAD), "{mood:?} got a pad");
                    }
                    if p.pad >= 0.9 {
                        assert!(l.has(Layers::PAD), "{mood:?} lost its pad");
                    }
                    match sec.part {
                        // The loop must come round whole.
                        Part::Groove | Part::Hook | Part::Return => {
                            assert_eq!(sec.bars % unit, 0, "{sec:?}")
                        }
                        Part::Breakdown => {
                            assert!(!l.any(Layers::DRUMS | Layers::BASS), "{sec:?}")
                        }
                        _ => {}
                    }
                    assert!(l.0 != 0);
                }
                assert_eq!(s.bars, start);
                assert!(s.bars >= 36 && s.bars <= 76, "{}", s.bars);
                // The hook is there, in the hook section and the return.
                assert!(secs.iter().any(|s| s.part == Part::Hook && s.layers.has(L)));
                assert_eq!(s.at(0).part, Part::Intro);
                assert_eq!(s.at(s.bars + 5).part, Part::Outro);
            }
        }
    }

    #[test]
    fn grows_toward_the_target() {
        let p = Mood::Focus.params();
        let short = Song::plan(&mut Rng::new(1), &p, 4, 30, false);
        let long = Song::plan(&mut Rng::new(1), &p, 4, 70, false);
        assert!(
            long.bars > short.bars + 20,
            "{} vs {}",
            long.bars,
            short.bars
        );
        assert!(long.bars <= 70);
    }
}
