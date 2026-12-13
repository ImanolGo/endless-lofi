//! The companion (docs/PLAN2.md U7): a small black cat in every scene, in
//! a pose of its own there. No person at a desk; the cat keeps the
//! listener company instead.
//!
//! Its loops have lengths that share no factor with the scenes' (the tail
//! 11 ticks a step, a blink every 53, breathing 13 a step), so it never
//! moves in step with the steam or the plant. On a section change it
//! perks up: ears taller, head raised, eyes open, for the 2.5 seconds the
//! night train spends in its tunnel.

use crate::pixels::Frame;
use crate::room::{set, BULB, METAL};

/// The cat's poses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    /// Sitting, facing out of the picture, the tail swishing.
    Sit,
    /// Sitting with its back to us, looking at the view.
    Back,
    /// Curled up asleep, breathing.
    Curl,
}

/// Ticks per step of the tail, between blinks, and per breath step.
const TAIL_STEP: u64 = 11;
const BLINK_EVERY: u64 = 53;
const BREATH_STEP: u64 = 13;

/// Sitting, 9 × 11: `#` body, `o` an eye.
const SIT: [&str; 11] = [
    ".#.....#.",
    ".##...##.",
    ".#######.",
    ".#o###o#.",
    ".#######.",
    "..#####..",
    "..#####..",
    ".#######.",
    ".#######.",
    "#########",
    ".#######.",
];

/// Curled up, 14 × 6, the head at the left.
const CURL: [&str; 6] = [
    ".#.#..........",
    ".###..######..",
    "####.########.",
    "##############",
    "##############",
    ".############.",
];

/// The tail of a sitting cat, from its base at the bottom right, in four
/// steps of a slow swish.
const TAIL: [[(i32, i32); 4]; 4] = [
    [(1, 0), (2, -1), (3, -2), (3, -3)],
    [(1, 0), (2, 0), (3, -1), (4, -2)],
    [(1, 0), (2, 0), (3, 0), (4, -1)],
    [(1, 0), (2, -1), (3, -2), (4, -2)],
];

/// Draws the cat with its feet (or its belly) on row `floor` and its left
/// edge at `x`.
pub fn cat(f: &mut Frame, x: i32, floor: i32, pose: Pose, tick: u64, perk: bool, dark: bool) {
    match pose {
        Pose::Sit | Pose::Back => {
            let top = floor - SIT.len() as i32;
            let blink = tick % BLINK_EVERY >= BLINK_EVERY - 2 && !perk;
            for (dy, row) in SIT.iter().enumerate() {
                for (dx, c) in row.bytes().enumerate() {
                    let (px, py) = (x + dx as i32, top + dy as i32);
                    match c {
                        b'#' => set(f, px, py, METAL),
                        // Eyes catch the light at night; from behind
                        // there are none, and a blink is a closed eye.
                        b'o' if pose == Pose::Sit && dark && !blink => set(f, px, py, BULB),
                        b'o' => set(f, px, py, METAL),
                        _ => {}
                    }
                }
            }
            if perk {
                // Ears up a pixel.
                set(f, x + 1, top - 1, METAL);
                set(f, x + 7, top - 1, METAL);
            }
            let step = if perk {
                0
            } else {
                (tick / TAIL_STEP) as usize % 4
            };
            for (dx, dy) in TAIL[step] {
                set(f, x + 8 + dx, floor - 1 + dy, METAL);
            }
        }
        Pose::Curl => {
            let top = floor - CURL.len() as i32;
            // The back rises a pixel on every other breath step.
            let breath = (tick / BREATH_STEP) % 2 == 1;
            for (dy, row) in CURL.iter().enumerate() {
                for (dx, c) in row.bytes().enumerate() {
                    let head = dx < 5;
                    // A perked cat lifts its head.
                    let lift = if head && perk { 2 } else { 0 };
                    if c == b'#' {
                        set(f, x + dx as i32, top + dy as i32 - lift, METAL);
                    }
                }
            }
            if breath {
                for dx in 6..12 {
                    set(f, x + dx, top, METAL);
                }
            }
            if perk {
                // Head up, ears up, eyes open.
                for (dx, dy) in [(1, -3), (3, -3), (1, -2), (2, -2), (3, -2)] {
                    set(f, x + dx, top + dy, METAL);
                }
                if dark {
                    set(f, x + 1, top, BULB);
                }
            }
        }
    }
}

/// The width of the cat in a pose, without its tail.
pub fn width(pose: Pose) -> i32 {
    match pose {
        Pose::Sit | Pose::Back => SIT[0].len() as i32,
        Pose::Curl => CURL[0].len() as i32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(pose: Pose, tick: u64, perk: bool) -> Frame {
        let mut f = Frame::new(30, 20);
        cat(&mut f, 4, 18, pose, tick, perk, true);
        f
    }

    #[test]
    fn the_cat_moves_on_its_own_loops_and_perks_up() {
        for pose in [Pose::Sit, Pose::Back, Pose::Curl] {
            let still = draw(pose, 2, false);
            assert!(still.px.contains(&METAL));
            // It moves within a minute, and perks up on a section change.
            assert!((0..720).any(|t| draw(pose, t, false) != still), "{pose:?}");
            assert_ne!(draw(pose, 2, true), still, "{pose:?}");
        }
        // Eyes at night when it faces us; none from behind.
        assert!(draw(Pose::Sit, 5, false).px.contains(&BULB));
        assert!(!draw(Pose::Back, 5, false).px.contains(&BULB));
        // A blink closes them.
        assert!(!draw(Pose::Sit, BLINK_EVERY - 1, false).px.contains(&BULB));
        let rows = |p: &[&str]| p.iter().all(|r| r.len() == p[0].len());
        assert!(rows(&SIT) && rows(&CURL));
        assert_eq!(width(Pose::Curl), 14);
    }
}
