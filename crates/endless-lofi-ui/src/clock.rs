//! An optional clock in the scene (docs/PLAN2.md U3): the local time in a
//! small pixel font of our own (digits and a colon, 3 × 5), drawn into the
//! frame with a one-pixel shadow so it reads on any sky.

use crate::pixels::Frame;
use crate::stage::{ink::METAL_D as METAL, ink::STEAM, set};

/// The digits 0–9, 3 × 5, a row a string.
const DIGITS: [[&str; 5]; 10] = [
    ["###", "#.#", "#.#", "#.#", "###"],
    [".#.", "##.", ".#.", ".#.", "###"],
    ["###", "..#", "###", "#..", "###"],
    ["###", "..#", ".##", "..#", "###"],
    ["#.#", "#.#", "###", "..#", "..#"],
    ["###", "#..", "###", "..#", "###"],
    ["###", "#..", "###", "#.#", "###"],
    ["###", "..#", ".#.", ".#.", ".#."],
    ["###", "#.#", "###", "#.#", "###"],
    ["###", "#.#", "###", "..#", "###"],
];

/// The clock's width in pixels: four digits, a colon and the gaps.
pub const WIDTH: i32 = 4 * 4 + 2;

/// "hh:mm" for `hour` (0..24), with its top-left corner at (`x`, `y`).
pub fn draw(f: &mut Frame, hour: f32, x: i32, y: i32) {
    let minutes = (hour.rem_euclid(24.0) * 60.0) as u32;
    let (h, m) = (minutes / 60, minutes % 60);
    let digits = [h / 10, h % 10, m / 10, m % 10];
    // The shadow first, then the ink over it.
    for (dx, dy, ink) in [(1, 1, METAL), (0, 0, STEAM)] {
        let mut cx = x + dx;
        for (i, d) in digits.iter().enumerate() {
            glyph(f, &DIGITS[*d as usize], cx, y + dy, ink);
            cx += 4;
            if i == 1 {
                set(f, cx, y + dy + 1, ink);
                set(f, cx, y + dy + 3, ink);
                cx += 2;
            }
        }
    }
}

fn glyph(f: &mut Frame, rows: &[&str; 5], x: i32, y: i32, ink: u8) {
    for (dy, row) in rows.iter().enumerate() {
        for (dx, c) in row.bytes().enumerate() {
            if c == b'#' {
                set(f, x + dx as i32, y + dy as i32, ink);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ink pixels of a drawn clock, as rows of `#` and `.`.
    fn ink(hour: f32) -> Vec<String> {
        let mut f = Frame::new(WIDTH as usize + 1, 7);
        draw(&mut f, hour, 0, 0);
        (0..6)
            .map(|y| {
                (0..WIDTH as usize)
                    .map(|x| if f.px[y * f.w + x] == STEAM { '#' } else { '.' })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn it_reads_the_time() {
        let rows = ink(9.0 + 41.0 / 60.0 + 0.001);
        // 09:41: a zero, a nine, the colon, a four and a one.
        assert_eq!(&rows[0][..8], "###.###.");
        assert_eq!(&rows[2][..8], "#.#.###.");
        assert_eq!(&rows[1][8..9], "#", "the colon");
        assert_eq!(&rows[0][10..], "#.#..#..");
        // Midnight wraps, and every glyph is 3 × 5.
        assert_eq!(ink(24.0), ink(0.0));
        assert!(DIGITS.iter().flatten().all(|r| r.len() == 3));
    }
}
