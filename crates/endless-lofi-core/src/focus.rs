//! Musical plan shared by the Focus audition and a future playback candidate.
//! Times are in bars or beats and can be scheduled at any sample rate.

use crate::rng::Rng;

pub const SPAN_BARS: usize = 32;
pub const SPANS: usize = 6;
pub const BARS: usize = SPAN_BARS * SPANS;
pub const BASS_GATE_BEATS: f64 = 0.28;
pub const FADE_BARS: usize = 8;

const SECTIONS: [&str; SPANS] = [
    "establish pulse",
    "add bass detail",
    "open chord colour",
    "remove bass detail",
    "return bass detail",
    "dissolve",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusPlan {
    pub bpm: u8,
    pub transpose: i8,
    pub reply_beat: u8,
    pub moving: bool,
}

impl FocusPlan {
    pub fn new(seed: u64, moving: bool) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            bpm: 108 + rng.below(9) as u8,
            transpose: *rng.pick(&[-3, -2, 0, 2, 3]),
            reply_beat: 1 + rng.below(2) as u8,
            moving,
        }
    }

    pub fn spans(self) -> impl Iterator<Item = (usize, &'static str)> {
        SECTIONS.into_iter().enumerate().map(move |(span, label)| {
            let name = if self.moving || span == 0 || span == SPANS - 1 {
                label
            } else {
                "steady"
            };
            (span * SPAN_BARS, name)
        })
    }

    pub fn keys_cutoff(self, bar: usize) -> f32 {
        let progress = bar.saturating_sub(2 * SPAN_BARS).min(SPAN_BARS - 1);
        let opening = if self.moving {
            850.0 * progress as f32 / (SPAN_BARS - 1) as f32
        } else {
            0.0
        };
        1150.0 + opening
    }

    pub fn octave_reply(self, beat: usize) -> bool {
        let bar = beat / 4;
        self.moving
            && matches!(bar / SPAN_BARS, 1 | 2 | 4)
            && bar % 8 == 6
            && beat % 4 == usize::from(self.reply_beat)
    }
}

/// Two bars each of Dm9 and G13 before transposition. F, A and E stay put.
pub fn chord_notes(bar: usize) -> [f32; 4] {
    let third_voice = if bar % 4 < 2 { 60.0 } else { 59.0 };
    [53.0, 57.0, third_voice, 64.0]
}

pub fn bass_root(bar: usize) -> f32 {
    if bar % 4 < 2 {
        38.0
    } else {
        31.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_span_changes_match_the_audition_score() {
        let moving = FocusPlan::new(1_704_262_489, true);
        let steady = FocusPlan::new(1_704_262_489, false);
        assert_eq!((moving.bpm, moving.transpose), (109, -2));
        assert_eq!(
            (moving.bpm, moving.transpose),
            (steady.bpm, steady.transpose)
        );
        assert_eq!(moving.spans().last(), Some((160, "dissolve")));
        assert_eq!(moving.keys_cutoff(64), 1150.0);
        assert_eq!(moving.keys_cutoff(95), 2000.0);
        assert_eq!(moving.keys_cutoff(191), 2000.0);
        assert_eq!(steady.keys_cutoff(95), 1150.0);
        let reply_bars: Vec<_> = (0..BARS * 4)
            .filter(|&beat| moving.octave_reply(beat))
            .map(|beat| beat / 4)
            .collect();
        assert_eq!(
            reply_bars,
            [38, 46, 54, 62, 70, 78, 86, 94, 134, 142, 150, 158]
        );
        assert!((0..BARS * 4).all(|beat| !steady.octave_reply(beat)));
    }
}
