//! The night train (docs/PLAN2.md U4), the second scene: a window seat
//! looking out at night, with a table and a cup under the window. Stars
//! and far hills, villages with lit windows, the near ground and
//! telegraph poles pass at speeds from the tempo: a pole a bar. A tunnel
//! on a section change; rain runs diagonally across the glass.
//!
//! It shares the room's palette (`room::palette`), so the mood and the
//! clock colour it the same way.

use endless_lofi_core::Mood;

use crate::companion::{self, Pose};
use crate::pixels::{Frame, Lcg, Strip};
use crate::room::{
    count, fill, is_dark, mix, paste, set, stars, Light, BULB, DESK, DESK_TOP, FRAME, METAL, MUG,
    RAIN, STEAM,
};
use crate::view::{self, DARK_WINDOW, HILLS, LIT, LIT_N, MID, NEAR, NEAR_EDGE};

/// Rows of glass the near ground takes.
const GROUND_H: i32 = 10;
/// The most rain drops at a level of 1.
const DROPS: usize = 60;

/// Where things are in a frame of a given size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// The glass: x0, y0, x1, y1 (exclusive).
    win: (i32, i32, i32, i32),
    /// The table's top, and the cup's left edge.
    table: i32,
    cup: i32,
}

impl Layout {
    pub fn new(w: usize, h: usize) -> Layout {
        let (w, h) = (w as i32, h as i32);
        if h > w {
            // Portrait: margins for the whole-pixel crop (`room::Layout`).
            let table = h - 52;
            Layout {
                win: (22, 14.max(table - 150), w - 22, table - 14),
                table,
                cup: w / 2 + 10,
            }
        } else {
            // Landscape: right of the panel, as in the room.
            let table = h - 50;
            Layout {
                win: (w * 2 / 5, 14, w - 20, table - 12),
                table,
                cup: w * 2 / 5 + 40,
            }
        }
    }

    /// What a tap at frame pixel (`x`, `y`) opens: the window the rain,
    /// the table the room tone.
    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        let (x0, y0, x1, y1) = self.win;
        if (x0 - 4..x1 + 4).contains(&x) && (y0 - 4..y1 + 4).contains(&y) {
            Some(crate::room::WINDOW_RAIN)
        } else if (x0 - 10..x1 + 4).contains(&x) && (self.table..self.table + 8).contains(&y) {
            Some(crate::room::LAMP_ROOM)
        } else {
            None
        }
    }
}

/// The night train for one seed.
pub struct Train {
    seed: u64,
    hills: Strip,
    villages: Strip,
    glass: Frame,
}

impl Train {
    pub fn new(seed: u64) -> Train {
        let mut rng = Lcg(seed ^ 0x7a1_17a1);
        Train {
            seed,
            hills: view::hills(&mut rng),
            villages: villages(&mut rng),
            glass: Frame::new(1, 1),
        }
    }

    pub fn draw(&mut self, tick: u64, mood: Mood, light: &Light, frame: &mut Frame) {
        let l = Layout::new(frame.w, frame.h);
        let (x0, y0, x1, y1) = l.win;
        frame.clear(0);
        // The carriage: a darker band under the window, the table, its leg.
        fill(frame, 0, y1 + 6, frame.w as i32, frame.h as i32, NEAR);
        let (gw, gh) = ((x1 - x0).max(1) as usize, (y1 - y0).max(1) as usize);
        if (self.glass.w, self.glass.h) != (gw, gh) {
            self.glass = Frame::new(gw, gh);
        }
        let dark = is_dark(mood, light.hour);
        self.outside(tick, dark, light);
        // A rounded frame around the glass.
        fill(frame, x0 - 4, y0 - 4, x1 - x0 + 8, y1 - y0 + 8, FRAME);
        paste(frame, &self.glass, x0, y0);
        for (cx, cy) in [(x0, y0), (x1 - 1, y0), (x0, y1 - 1), (x1 - 1, y1 - 1)] {
            set(frame, cx, cy, FRAME);
        }
        fill(frame, x0 - 6, y1 + 4, x1 - x0 + 12, 2, FRAME);
        // The table and the cup, its steam on the room's 5-tick step.
        fill(frame, x0 - 10, l.table, x1 - x0 + 14, 3, DESK_TOP);
        fill(frame, x0 - 10, l.table + 3, x1 - x0 + 14, 3, DESK);
        let leg = (x0 + x1) / 2;
        fill(frame, leg - 2, l.table + 6, 4, frame.h as i32, DESK);
        fill(frame, l.cup, l.table - 7, 6, 7, MUG);
        fill(frame, l.cup + 6, l.table - 5, 2, 3, MUG);
        let step = tick / 5;
        for (dx, phase) in [(1, 0u64), (3, 3)] {
            let k = ((step + phase) % 5) as i32;
            fill(frame, l.cup + dx, l.table - 10 - 2 * k, 1, 2, STEAM);
        }
        // A curtain gathered at the window's left edge, in folds.
        for (i, x) in (x0 - 12..x0 + 2).enumerate() {
            let c = if i % 3 == 0 { DESK } else { DESK_TOP };
            let sag = [0, 1, 2, 2, 1, 0][i % 6];
            fill(frame, x, y0 - 6, 1, y1 - y0 + 4 - sag, c);
        }
        // The cat asleep on the table, past the cup.
        let cat_x = l.cup + 14;
        companion::cat(frame, cat_x, l.table, Pose::Curl, tick, light.perk, dark);
        // The carriage's light: a lamp over the window, steady.
        fill(frame, x0 + 8, y0 - 9, 10, 3, METAL);
        fill(frame, x0 + 10, y0 - 6, 6, 1, BULB);
    }

    /// The view out: sky, stars, hills, villages, ground and poles, all
    /// passing at the train's speed; or the tunnel.
    fn outside(&mut self, tick: u64, dark: bool, light: &Light) {
        let g = &mut self.glass;
        let (w, h) = (g.w as i32, g.h as i32);
        if light.tunnel {
            g.clear(NEAR);
            // Lamps on the tunnel wall rush past, two a second.
            let x = w - ((tick as i32 * 23) % (w + 30));
            fill(g, x, h / 3, 8, 2, BULB);
            fill(g, x - 12, h / 3 + 1, 12, 1, DARK_WINDOW);
            return;
        }
        view::View::sky_bands(g);
        if dark {
            stars(self.seed, light, g);
        }
        // Pixels per tick of the near ground: a pole every bar, the poles
        // a glass-width apart. A bar is 12 · 240 / bpm ticks.
        let bpm = light.bpm.clamp(40.0, 200.0) as u64;
        let pos = |div: u64| -((tick * w as u64 * bpm / (2880 * div)) as i32);
        g.blit(
            &self.hills,
            pos(16),
            h - GROUND_H - self.hills.h as i32 + 40,
            true,
        );
        g.blit(
            &self.villages,
            pos(4),
            h - GROUND_H - self.villages.h as i32,
            true,
        );
        fill(g, 0, h - GROUND_H, w, GROUND_H, NEAR);
        fill(g, 0, h - GROUND_H, w, 1, NEAR_EDGE);
        // The near ground's tufts pass at full speed.
        let near = pos(1);
        for i in 0..(w / 6 + 2) {
            let x = (near + i * 6).rem_euclid(w + 6) - 3;
            set(g, x, h - GROUND_H + 2 + (i % 3), NEAR_EDGE);
        }
        // A pole every glass width, with its cross-arm, and the wire.
        let x = near.rem_euclid(w + 20) - 10;
        fill(g, x, 6, 2, h - 6, METAL);
        fill(g, x - 4, 8, 10, 1, METAL);
        fill(g, 0, 10, w, 1, METAL);
        // Rain streaks down and back across the glass.
        let (gw, gh) = (w as u64, h as u64);
        for i in 0..count(light.textures[0], DROPS) as u64 {
            let r = mix(self.seed ^ 3, i) as u64;
            let y = ((r >> 12) + tick * 4) % (gh + 4);
            let x = ((r % gw) + gw * 4 - (tick * 3) % gw) % gw;
            for k in 0..3 {
                set(g, x as i32 + k, y as i32 - k, RAIN);
            }
        }
    }
}

/// Villages: a dark band of houses with lit windows, here and there, two
/// frames wide so it wraps.
fn villages(rng: &mut Lcg) -> Strip {
    let mut s = Strip::new(2 * crate::pixels::W, 24);
    let mut x = 0;
    while x < s.w as i32 {
        // Fields, then a village of a few houses.
        x += 30 + rng.below(70) as i32;
        for _ in 0..2 + rng.below(5) {
            let (w, h) = (6 + rng.below(8) as i32, 5 + rng.below(8) as i32);
            let top = s.h as i32 - h;
            s.rect(x, top, w, h, MID);
            s.rect(x + 1, top - 2, w - 2, 2, MID);
            if rng.below(3) > 0 {
                let c = LIT + rng.below(LIT_N as u32) as u8;
                s.rect(x + 2, top + 2, 2, 2, c);
            }
            x += w + 1 + rng.below(4) as i32;
        }
    }
    // The ground they stand on.
    s.rect(0, s.h as i32 - 2, s.w as i32, 2, HILLS);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(seed: u64, tick: u64, light: &Light, w: usize, h: usize) -> Frame {
        let mut f = Frame::new(w, h);
        Train::new(seed).draw(tick, Mood::Sleep, light, &mut f);
        f
    }

    fn light() -> Light {
        Light {
            hour: Some(23.0),
            moon: 5,
            textures: [0.5, 0.2, 0.3],
            bpm: 90.0,
            glow: 0,
            tunnel: false,
            perk: false,
        }
    }

    #[test]
    fn the_train_is_the_same_everywhere() {
        let hashes: Vec<u64> = [(1, 0, 320, 180), (1, 77, 320, 180), (9, 5, 180, 232)]
            .iter()
            .map(|&(s, t, w, h)| draw(s, t, &light(), w, h).hash())
            .collect();
        assert_eq!(hashes, GOLDEN);
    }

    const GOLDEN: [u64; 3] = [
        10_624_919_520_411_977_542,
        10_645_291_819_175_768_641,
        8_913_105_183_946_009_884,
    ];

    #[test]
    fn the_land_passes_with_the_tempo_and_a_tunnel_hides_it() {
        // Faster music, faster train: more of the frame changes per tick.
        let moved = |bpm: f32| {
            let l = Light {
                bpm,
                textures: [0.0; 3],
                ..light()
            };
            let (a, b) = (draw(1, 100, &l, 320, 180), draw(1, 101, &l, 320, 180));
            a.px.iter().zip(&b.px).filter(|(x, y)| x != y).count()
        };
        assert!(moved(120.0) > 0 && moved(60.0) > 0);
        // A pole a bar: after a bar's ticks, the pole is back where it was.
        let l = Light {
            bpm: 90.0,
            textures: [0.0; 3],
            ..light()
        };
        let bar = 12 * 240 / 90;
        let glass = |t| {
            let f = draw(1, t, &l, 320, 180);
            let (x0, y0, x1, _) = Layout::new(320, 180).win;
            (x0..x1)
                .map(|x| f.px[(y0 as usize + 30) * 320 + x as usize])
                .collect::<Vec<_>>()
        };
        let row_has_pole = |t| glass(t).contains(&METAL);
        assert!((0..bar).any(row_has_pole));
        let tunnel = Light { tunnel: true, ..l };
        assert_ne!(draw(1, 3, &tunnel, 320, 180), draw(1, 3, &l, 320, 180));
    }

    #[test]
    fn taps_find_the_window_and_the_table() {
        for (w, h) in [(320, 180), (180, 232), (400, 180), (180, 400)] {
            let l = Layout::new(w, h);
            let (x0, y0, x1, y1) = l.win;
            assert!(x0 > 0 && y0 > 0 && x1 < w as i32 && y1 < l.table, "{w}×{h}");
            assert_eq!(
                l.hit((x0 + x1) / 2, (y0 + y1) / 2),
                Some(crate::room::WINDOW_RAIN)
            );
            assert_eq!(l.hit(x0, l.table + 2), Some(crate::room::LAMP_ROOM));
            assert_eq!(l.hit(1, 1), None);
        }
    }
}
