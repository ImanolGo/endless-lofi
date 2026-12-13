//! Groove templates measured from human drummers (the Groove MIDI
//! Dataset, `groove_table.rs`, written by `cargo xtask groove`).
//!
//! A template gives the kick, the snare and the hats, on each 16th step
//! of the bar, a velocity and a small timing deviation. The track's
//! `drums::Feel` keeps the mood's swing and lateness; a template adds
//! which steps the drummer leans on and which hits they push or drag.

use crate::drums::Lane;
pub use crate::groove_table::TEMPLATES;

/// The style a performance was played in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    HipHop,
    Soul,
    Funk,
}

impl Style {
    /// As a bit, for a mood's set of styles.
    pub const fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// One performance, as a table per lane (kick, snare, hats) and 16th step.
#[derive(Debug, PartialEq)]
pub struct Template {
    /// The dataset's id of the performance (`drummer1/session1/12`).
    pub id: &'static str,
    pub style: Style,
    pub bpm: u32,
    /// Velocity in percent of the lane's loudest step; 0 where the
    /// drummer seldom plays that step.
    pub vel: [[u8; 16]; 3],
    /// Timing deviation in ms (+ = late), from the lane's own average on
    /// steps of the same parity.
    pub dev: [[i8; 16]; 3],
}

impl Template {
    fn row(lane: Lane) -> usize {
        match lane {
            Lane::Kick => 0,
            Lane::Snare | Lane::Rim => 1,
            Lane::Hat | Lane::OpenHat | Lane::Shaker => 2,
            Lane::Tambourine | Lane::Conga | Lane::Tumba => 2,
        }
    }

    /// The template's velocity for `lane` on 16th `step` (0..1), where it
    /// has one.
    pub fn velocity(&self, lane: Lane, step: u32) -> Option<f32> {
        let v = self.vel[Self::row(lane)][step as usize % 16];
        (v > 0).then_some(v as f32 / 100.0)
    }

    /// The template's timing deviation for `lane` on 16th `step` (ms).
    pub fn deviation(&self, lane: Lane, step: u32) -> f32 {
        self.dev[Self::row(lane)][step as usize % 16] as f32
    }
}

/// The `pick`-th template (wrapping) among those in `styles` (a set of
/// `Style::bit`s), or none if no template is in them.
pub fn pick(styles: u8, pick: u32) -> Option<&'static Template> {
    let n = TEMPLATES
        .iter()
        .filter(|t| styles & t.style.bit() != 0)
        .count();
    if n == 0 {
        return None;
    }
    TEMPLATES
        .iter()
        .filter(|t| styles & t.style.bit() != 0)
        .nth(pick as usize % n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_sound() {
        assert!(TEMPLATES.len() >= 20, "{} templates", TEMPLATES.len());
        for t in &TEMPLATES {
            for row in 0..3 {
                // Each lane's loudest step is the reference.
                assert_eq!(t.vel[row].iter().max(), Some(&100), "{}", t.id);
                for s in 0..16 {
                    assert!(t.dev[row][s].unsigned_abs() <= 15, "{}", t.id);
                    if t.vel[row][s] == 0 {
                        assert_eq!(t.dev[row][s], 0, "{}", t.id);
                    }
                }
            }
            assert!((60..=100).contains(&t.bpm));
        }
        for style in [Style::HipHop, Style::Soul, Style::Funk] {
            assert!(TEMPLATES.iter().any(|t| t.style == style), "{style:?}");
        }
    }

    #[test]
    fn hats_accent_the_beat() {
        // Across the drummers, the hats are louder on the beat than on
        // the 16ths in between: the shape the hand-written rule guessed.
        let (mut on, mut between) = (0.0, 0.0);
        for t in &TEMPLATES {
            for s in 0..16u32 {
                let v = t.velocity(Lane::Hat, s).unwrap_or(0.0);
                if s % 4 == 0 {
                    on += v;
                } else if s % 2 == 1 {
                    between += v / 2.0;
                }
            }
        }
        assert!(on > between * 1.3, "on {on} between {between}");
    }

    #[test]
    fn picks_wrap_within_the_styles() {
        let hip = Style::HipHop.bit();
        let first = pick(hip, 0).unwrap();
        assert_eq!(first.style, Style::HipHop);
        let n = TEMPLATES
            .iter()
            .filter(|t| t.style == Style::HipHop)
            .count();
        assert_eq!(pick(hip, n as u32), Some(first));
        assert_eq!(pick(0, 3), None);
    }
}
