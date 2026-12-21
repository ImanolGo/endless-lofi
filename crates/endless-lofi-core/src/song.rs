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
//! Since PLAN2 C3 that is one of several form templates (`FORMS`), each
//! tagged with the moods that use it: a cold open on the hook, a long
//! filtered bridge instead of the breakdown, two short breakdowns, a build
//! one layer per 8 bars, A–B–A, and a short beat tape.
//!
//! Every section starts the loop from its first bar, so each pass of a
//! section plays the same chords and the same hook pitches. The plan is
//! fixed-size: it is made on the audio thread at every new track.

use crate::arrange::Layers;
use crate::mood::MoodParams;
use crate::rng::Rng;
use crate::theory::{ENERGIZE, FOCUS, RELAX, SLEEP, WORK};

pub const MAX_SECTIONS: usize = 9;

/// A form template: its name and the moods (bits) that use it.
pub struct FormKind {
    pub name: &'static str,
    pub moods: u8,
}

/// The form templates, in `Song::form` order.
pub const FORMS: [FormKind; 7] = [
    FormKind {
        name: "classic",
        moods: FOCUS | WORK | ENERGIZE | RELAX | SLEEP,
    },
    FormKind {
        name: "cold open",
        moods: FOCUS | WORK | ENERGIZE,
    },
    FormKind {
        name: "bridge",
        moods: FOCUS | WORK | RELAX | SLEEP,
    },
    FormKind {
        name: "two breakdowns",
        // Not work or energize: at their tempos its eight sections change
        // every 10 to 20 s, too often for the loop to come round (K3).
        moods: FOCUS,
    },
    FormKind {
        name: "build",
        // Not sleep: without drums its stages would repeat each other.
        moods: FOCUS | ENERGIZE | RELAX,
    },
    FormKind {
        name: "A-B-A",
        moods: FOCUS | WORK | ENERGIZE | RELAX | SLEEP,
    },
    FormKind {
        name: "beat tape",
        moods: FOCUS | WORK | ENERGIZE,
    },
];

/// How many form templates mood `bit` uses.
pub fn forms_for(bit: u8) -> usize {
    FORMS.iter().filter(|f| f.moods & bit != 0).count()
}

/// Something a section does beyond its layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    None,
    /// The master filter stays closed and opens over the last bar.
    Filtered,
    /// The bass holds the tonic under the first half (a breakdown).
    Pedal,
    /// The drums come back on the kick alone for the first bar.
    KickIn,
}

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
    pub device: Device,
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
    /// Index into `FORMS`.
    pub form: usize,
}

const K: u8 = Layers::KEYS;
const BS: u8 = Layers::BASS;
const DR: u8 = Layers::DRUMS;
const P: u8 = Layers::PAD;
const L: u8 = Layers::LEAD;
const C: u8 = Layers::COUNTER;

impl Song {
    /// The six Focus spans share the loop, with a fade during the last span.
    pub(crate) fn focus() -> Self {
        let mut song = Self::empty();
        song.len = crate::focus::SPANS;
        song.bars = crate::focus::BARS as u32;
        for (i, section) in song.sections[..song.len].iter_mut().enumerate() {
            *section = Section {
                part: if i == crate::focus::SPANS - 1 {
                    Part::Outro
                } else {
                    Part::Groove
                },
                start: (i * crate::focus::SPAN_BARS) as u32,
                bars: crate::focus::SPAN_BARS as u32,
                layers: Layers(K | BS | DR | P),
                hook_octave: false,
                device: Device::None,
            };
        }
        song
    }

    pub(crate) fn relax() -> Self {
        let mut song = Self::empty();
        song.bars = crate::relax::FORM_BARS as u32;
        let spans = [
            (0, 8, Part::Intro),
            (8, 40, Part::Groove),
            (48, 8, Part::Breakdown),
            (56, 24, Part::Groove),
            (80, 8, Part::Breakdown),
            (88, 32, Part::Return),
            (120, 8, Part::Outro),
        ];
        song.len = spans.len();
        for (slot, (start, bars, part)) in song.sections.iter_mut().zip(spans) {
            *slot = Section {
                part,
                start,
                bars,
                layers: Layers(K | BS | DR | L),
                hook_octave: false,
                device: Device::None,
            };
        }
        song
    }

    pub(crate) fn energize() -> Self {
        let mut song = Self::empty();
        song.bars = crate::energize::FORM_BARS as u32;
        let spans = [
            (0, 4, Part::Intro, BS | DR),
            (4, 28, Part::Groove, BS | DR | L),
            (32, 16, Part::Breakdown, BS | DR | L),
            (48, 16, Part::Return, BS | DR | L),
            (64, 16, Part::Breakdown, BS | DR | L),
            (80, 44, Part::Return, BS | DR | L),
            (124, 4, Part::Outro, BS | DR),
        ];
        song.len = spans.len();
        for (slot, (start, bars, part, layers)) in song.sections.iter_mut().zip(spans) {
            *slot = Section {
                part,
                start,
                bars,
                layers: Layers(layers),
                hook_octave: false,
                device: Device::None,
            };
        }
        song
    }

    /// Add space before the existing outro in the longer Work form.
    /// Every added section contains whole passes of the existing harmony.
    pub(crate) fn add_work_reprise(&mut self, target: u32, loop_bars: u32) {
        let passes = target.saturating_sub(self.bars).div_ceil(loop_bars);
        let count = (passes * loop_bars)
            .div_ceil(32)
            .max(2)
            .min(passes)
            .min((MAX_SECTIONS - self.len) as u32);
        if count == 0 {
            return;
        }
        let outro = self.sections[self.len - 1];
        let mut start = outro.start;
        let mut remaining = passes;
        for i in 0..count {
            let section_passes = remaining.div_ceil(count - i);
            let bars = section_passes * loop_bars;
            let (part, layers) = if i % 2 == 0 {
                (Part::Groove, K | BS | DR)
            } else {
                (Part::Return, K | BS | DR | L)
            };
            self.sections[self.len - 1 + i as usize] = Section {
                part,
                start,
                bars,
                layers: Layers(layers),
                hook_octave: false,
                device: Device::None,
            };
            remaining -= section_passes;
            start += bars;
        }
        self.len += count as usize;
        self.sections[self.len - 1] = Section { start, ..outro };
        self.bars = start + outro.bars;
    }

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
            device: Device::None,
        };
        Song {
            sections: [s; MAX_SECTIONS],
            len: 1,
            bars: 4,
            form: 0,
        }
    }

    /// Plan a track around a loop of `loop_bars` (4 or 8), about
    /// `target_bars` long, on one of mood `bit`'s form templates. `counter`
    /// says whether the track has a counter-melody (answers in the hook's
    /// rests) to bring in.
    pub fn plan(
        rng: &mut Rng,
        p: &MoodParams,
        bit: u8,
        loop_bars: u32,
        target_bars: u32,
        counter: bool,
    ) -> Song {
        Self::plan_form(rng, p, bit, loop_bars, target_bars, counter, None)
    }

    /// `plan`, on template `only` (an index into `FORMS`) if given: the
    /// template is still drawn, so the stream moves as it would.
    pub fn plan_form(
        rng: &mut Rng,
        p: &MoodParams,
        bit: u8,
        loop_bars: u32,
        target_bars: u32,
        counter: bool,
        only: Option<usize>,
    ) -> Song {
        let unit = loop_bars.clamp(4, 8);
        let n = forms_for(bit).max(1);
        let k = rng.below(n);
        let form = FORMS
            .iter()
            .enumerate()
            .filter(|(_, f)| f.moods & bit != 0)
            .nth(k)
            .map_or(0, |(i, _)| i);
        let form = only.unwrap_or(form);
        // Intro: the keys alone, or the hook alone, over the noise bed.
        let intro = if rng.chance(0.4) { L } else { K };
        // Not in work or energize: the classic form with a B section changes
        // too often for them (K3). Drawn either way.
        let mut with_b = rng.chance(0.3) && bit & (WORK | ENERGIZE) == 0;
        // Breakdown: keys with the hook (an octave away), or with the
        // counter's answers, over the pad.
        let brk_hook = rng.chance(0.5);
        let breakdown = if brk_hook { K | L | P } else { K | C | P };
        let other_breakdown = if brk_hook { K | C | P } else { K | L | P };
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
        // Devices: a pedal under the breakdown, the drums back on the kick.
        let pedal = if rng.chance(0.4) {
            Device::Pedal
        } else {
            Device::None
        };
        let kick_in = if rng.chance(0.3) {
            Device::KickIn
        } else {
            Device::None
        };

        let full = K | BS | DR;
        let hook = full | L;
        let ret = full | L | second;
        type Row = (Part, u32, u8, bool, Device);
        let row = |part, bars, bits, octave| -> Row { (part, bars, bits, octave, Device::None) };
        let mut parts = [row(Part::Outro, 0, 0, false); MAX_SECTIONS];
        // The sections, which of them may go (the B section), and the
        // order to grow them in (index, most bars).
        let (rows, optional, grow): (&[Row], Option<usize>, &[(usize, u32)]) = match form {
            // Cold open: straight in on the hook.
            1 => (
                &[
                    row(Part::Hook, 8, hook, false),
                    row(Part::Groove, 8, full, false),
                    (Part::Breakdown, brk_bars, breakdown, brk_hook, pedal),
                    (Part::Return, 8, ret, false, kick_in),
                    row(Part::Outro, 4, outro, false),
                ],
                None,
                &[(3, 24), (0, 16), (1, 16), (3, 32)],
            ),
            // No breakdown: a long filtered bridge over the pad.
            2 => (
                &[
                    row(Part::Intro, 4, intro, false),
                    row(Part::Groove, 8, full, false),
                    row(Part::Hook, 8, hook, false),
                    (Part::Groove, 8, full | P, false, Device::Filtered),
                    row(Part::Return, 8, ret, false),
                    row(Part::Outro, 4, outro, false),
                ],
                None,
                &[(4, 24), (3, 16), (2, 16), (4, 32)],
            ),
            // Two short breakdowns, the second with the other voice.
            3 => (
                &[
                    row(Part::Intro, 4, intro, false),
                    row(Part::Groove, 8, full, false),
                    row(Part::Hook, 8, hook, false),
                    (Part::Breakdown, 4, breakdown, brk_hook, pedal),
                    row(Part::Return, 8, ret, false),
                    row(Part::Breakdown, 4, other_breakdown, !brk_hook),
                    (Part::Return, 8, ret, false, kick_in),
                    row(Part::Outro, 4, outro, false),
                ],
                None,
                &[(6, 16), (2, 16), (1, 16), (4, 16)],
            ),
            // A build: one layer per 8 bars, the hook late.
            4 => (
                &[
                    row(Part::Intro, 4, K, false),
                    row(Part::Groove, 8, K | P, false),
                    row(Part::Groove, 8, K | P | BS, false),
                    row(Part::Groove, 8, full | P, false),
                    row(Part::Hook, 8, hook, false),
                    (Part::Breakdown, brk_bars, breakdown, brk_hook, pedal),
                    (Part::Return, 8, ret, false, kick_in),
                    row(Part::Outro, 4, outro, false),
                ],
                // Too long (slow tempos): the middle stage goes.
                Some(2),
                &[(6, 16), (4, 16)],
            ),
            // A–B–A: the hook, the B progression, the hook again.
            5 => (
                &[
                    row(Part::Intro, 4, intro, false),
                    row(Part::Hook, 8, hook, false),
                    row(Part::B, 8, full | P, false),
                    row(Part::Return, 8, ret, false),
                    row(Part::Outro, 4, outro, false),
                ],
                None,
                &[(3, 16), (1, 16), (2, 16), (3, 24)],
            ),
            // Beat tape: one loop, about half the length, a hard stop.
            6 => (
                &[
                    row(Part::Groove, unit, full, false),
                    row(Part::Hook, 8, hook, false),
                    row(Part::Outro, 1, K, false),
                ],
                None,
                &[(1, 32)],
            ),
            // Classic: intro, groove, hook, (B), breakdown, return, outro.
            _ => (
                &[
                    row(Part::Intro, 4, intro, false),
                    row(Part::Groove, 8, full, false),
                    row(Part::Hook, 8, hook, false),
                    row(Part::B, 8, full | P, false),
                    (Part::Breakdown, brk_bars, breakdown, brk_hook, pedal),
                    (Part::Return, 8, ret, false, kick_in),
                    row(Part::Outro, 4, outro, false),
                ],
                Some(3),
                &[(5, 24), (2, 16), (1, 16), (5, 32)],
            ),
        };
        let len = rows.len();
        parts[..len].copy_from_slice(rows);
        // The optional section: the classic form's B on 30% of tracks; in
        // the others it stays unless the track runs too long.
        if form != 0 {
            with_b = true;
        }
        let target_bars = if form == 6 {
            (target_bars / 2).max(16)
        } else {
            target_bars
        };
        let skip = |i: usize, with_b: bool| optional == Some(i) && !with_b;
        let mut total: u32 = (0..len)
            .filter(|&i| !skip(i, with_b))
            .map(|i| parts[i].1)
            .sum();
        // At slow tempos, shrink instead: no optional section, then
        // breakdowns and grooves down to a single pass of the loop.
        if total > target_bars && with_b && optional.is_some() {
            with_b = false;
            total -= parts[optional.unwrap_or(0)].1;
        }
        for part in parts[..len].iter_mut() {
            let shrinkable = matches!(part.0, Part::Breakdown | Part::Groove);
            if total > target_bars && shrinkable && part.1 > unit {
                total -= part.1 - unit;
                part.1 = unit;
            }
        }
        // Loop sections come round whole.
        for &(i, max) in grow {
            while total + unit <= target_bars && parts[i].1 + unit <= max {
                parts[i].1 += unit;
                total += unit;
            }
        }

        let mut song = Song::empty();
        song.len = 0;
        song.form = form;
        let mut start = 0;
        for (i, &(part, bars, bits, octave, device)) in parts[..len].iter().enumerate() {
            if skip(i, with_b) {
                continue;
            }
            let mut l = bits;
            if !p.drums {
                l &= !DR;
            }
            if !counter {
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
            // A device needs what it works on.
            let device = match device {
                Device::KickIn if l & DR == 0 => Device::None,
                d => d,
            };
            song.sections[song.len] = Section {
                part,
                start,
                bars,
                layers: Layers(l),
                hook_octave: octave,
                device,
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
                let s = Song::plan(&mut rng, &p, mood.bit(), unit, target, counter);
                assert!(
                    FORMS[s.form].moods & mood.bit() != 0,
                    "{mood:?} {}",
                    FORMS[s.form].name
                );
                let secs = s.sections();
                let cold = matches!(FORMS[s.form].name, "cold open" | "beat tape");
                assert_eq!(secs[0].part == Part::Intro, !cold, "{}", FORMS[s.form].name);
                if !cold {
                    assert_eq!(secs[0].bars, 4);
                }
                assert_eq!(secs.last().unwrap().part, Part::Outro);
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
                let low = if FORMS[s.form].name == "beat tape" {
                    16
                } else {
                    32
                };
                assert!(
                    s.bars >= low && s.bars <= 76,
                    "{} {}",
                    FORMS[s.form].name,
                    s.bars
                );
                // The hook is there, in the hook section.
                assert!(secs.iter().any(|s| s.part == Part::Hook && s.layers.has(L)));
                assert_eq!(s.at(s.bars + 5).part, Part::Outro);
            }
        }
    }

    #[test]
    fn every_mood_uses_several_forms() {
        for mood in Mood::ALL {
            let p = mood.params();
            let mut rng = Rng::new(9);
            let mut seen = [false; FORMS.len()];
            for _ in 0..200 {
                seen[Song::plan(&mut rng, &p, mood.bit(), 4, 60, true).form] = true;
            }
            let n = seen.iter().filter(|&&s| s).count();
            assert_eq!(n, forms_for(mood.bit()), "{mood:?}");
            assert!(n >= 3, "{mood:?}");
        }
    }

    #[test]
    fn grows_toward_the_target() {
        let p = Mood::Focus.params();
        let short = Song::plan(&mut Rng::new(1), &p, FOCUS, 4, 30, false);
        let long = Song::plan(&mut Rng::new(1), &p, FOCUS, 4, 70, false);
        assert!(
            long.bars > short.bars + 20,
            "{} vs {}",
            long.bars,
            short.bars
        );
        assert!(long.bars <= 70);
    }
}
