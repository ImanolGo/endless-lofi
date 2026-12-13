//! The beach at night (docs/PLAN2.md U5), the third scene: stars and the
//! moon over a horizon, the sea in palette-cycled bands with the moon's
//! glints on it, foam along the shore that glows with the music's level,
//! sand and palm silhouettes, fireflies for room tone, a far boat light,
//! and now and then a shooting star, seeded so a link shows it again.
//!
//! Its sky, stars and rain colours come from the room's palette
//! (`room::palette`); the sea, sand and palms are its own.

use endless_lofi_core::Mood;

use crate::companion::{self, Pose};
use crate::pixels::{Frame, Lcg, Palette, Rgb};
use crate::room::{self, count, fill, grain, is_dark, mix, set, stars, Light, NIGHT, RAIN, SPARK};
use crate::view::View;

/// Palette indices of the beach (it draws no view, so it takes over the
/// view's 5–10 and 20).
const SEA: u8 = 5; // 5..9, cycled
const SEA_N: u8 = 4;
const SAND: u8 = 9;
const PALM: u8 = 10;
const FOAM: u8 = 17;
const FIREFLY: u8 = 16;
const BOAT: u8 = 20;
const SAND_DARK: u8 = 21;

/// Ticks per step of the sea's bands moving in.
const WAVE_STEP: u64 = 6;
/// Fireflies at a room-tone level of 1.
const FIREFLIES: usize = 14;
/// A shooting star may cross in each window of this many ticks (20 s),
/// one window in `SHOOTING_ONE_IN`.
const SHOOTING_WINDOW: u64 = 240;
const SHOOTING_ONE_IN: u32 = 6;

/// Where things are in a frame of a given size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    horizon: i32,
    shore: i32,
    /// Landscape: the panel covers the left two fifths.
    wide: bool,
}

impl Layout {
    pub fn new(w: usize, h: usize) -> Layout {
        let h = h as i32;
        let horizon = if h > w as i32 {
            h * 9 / 20
        } else {
            h * 11 / 20
        };
        Layout {
            horizon,
            shore: h - h / 5,
            wide: h <= w as i32,
        }
    }

    /// What a tap opens: the sky the rain, the sea the hiss, the sand the
    /// room tone (its fireflies).
    pub fn hit(&self, _x: i32, y: i32) -> Option<usize> {
        Some(if y < self.horizon {
            room::WINDOW_RAIN
        } else if y < self.shore {
            room::DECK_HISS
        } else {
            room::LAMP_ROOM
        })
    }
}

/// The beach for one seed.
pub struct Beach {
    seed: u64,
    /// Palm trunks (x at the sand, lean per row) and the boat's start.
    palms: Vec<(i32, i32)>,
    boat: u32,
}

impl Beach {
    pub fn new(seed: u64) -> Beach {
        let mut rng = Lcg(seed ^ 0x000b_eac4);
        let palms = (0..3).map(|i| (i, rng.below(3) as i32 - 1)).collect();
        Beach {
            seed,
            palms,
            boat: rng.below(1000),
        }
    }

    pub fn draw(&mut self, tick: u64, mood: Mood, light: &Light, f: &mut Frame) {
        let l = Layout::new(f.w, f.h);
        let (w, h) = (f.w as i32, f.h as i32);
        // The sky: the view's bands, over the horizon only.
        let mut sky = Frame::new(f.w, l.horizon.max(1) as usize);
        View::sky_bands(&mut sky);
        if is_dark(mood, light.hour) {
            stars(self.seed, light, &mut sky);
            self.shooting_star(tick, &mut sky);
        }
        f.px[..sky.px.len()].copy_from_slice(&sky.px);
        // The sea: bands that grow wider towards the shore, each column
        // wobbling a little, coloured by a cycling palette range.
        let mut band = 0u8;
        let mut y = l.horizon;
        let mut width = 1;
        while y < l.shore {
            for x in 0..w {
                let wob = (mix(self.seed, x as u64 / 7 + y as u64 * 131) % 3) as i32 - 1;
                let yy = (y + wob).clamp(l.horizon, l.shore - 1);
                fill(f, x, yy, 1, width, SEA + band % SEA_N);
            }
            y += width;
            band += 1;
            width = 1 + (y - l.horizon) / 8;
        }
        // The far boat light, blinking, crossing in about ten minutes.
        let bx = ((self.boat as u64 + tick / 24) % (w as u64 + 40)) as i32 - 20;
        if (tick / 18) % 4 != 0 {
            set(f, bx, l.horizon - 1, BOAT);
        }
        // The moon's glints under it, on the water.
        if is_dark(mood, light.hour) && light.moon != 0 {
            let cx = w * 3 / 4;
            for gy in l.horizon + 1..l.shore {
                let r = mix(self.seed ^ tick, gy as u64);
                if r % 3 == 0 {
                    let spread = 1 + (gy - l.horizon) / 6;
                    let dx = (r >> 8) as i32 % (2 * spread + 1) - spread;
                    fill(f, cx + dx, gy, 2, 1, NIGHT);
                }
            }
        }
        // The sand, its dark edge, and the foam where the waves end.
        fill(f, 0, l.shore, w, h - l.shore, SAND);
        for x in 0..w {
            let reach = tri(tick / 2 + x as u64 / 3, 12) / 3;
            fill(f, x, l.shore - 1 + reach, 1, 2, FOAM);
            if mix(self.seed, x as u64) % 5 == 0 {
                set(f, x, l.shore + 6 + (x % 7), SAND_DARK);
            }
        }
        self.palms(l, w, f);
        self.fireflies(tick, light.textures[2], l, w, f);
        // The cat sits on the sand with its back to us, watching the sea.
        let dark = is_dark(mood, light.hour);
        companion::cat(
            f,
            w * 3 / 5,
            l.shore + 14,
            Pose::Back,
            tick,
            light.perk,
            dark,
        );
        rain(tick, self.seed, light.textures[0], f);
        grain(tick, self.seed, light.textures[1], f);
    }

    /// A shooting star in some 20-second windows: six ticks of a streak
    /// down across the upper sky.
    fn shooting_star(&self, tick: u64, sky: &mut Frame) {
        let window = tick / SHOOTING_WINDOW;
        let r = mix(self.seed ^ 0x5_7a2, window);
        if r % SHOOTING_ONE_IN != 0 {
            return;
        }
        let start = (r >> 8) as u64 % (SHOOTING_WINDOW - 8);
        let t = tick % SHOOTING_WINDOW;
        if !(start..start + 6).contains(&t) {
            return;
        }
        let k = (t - start) as i32;
        let (x0, y0) = ((r >> 16) as i32 % sky.w as i32, 4 + (r >> 24) as i32 % 10);
        for j in 0..4 {
            set(sky, x0 - 3 * k - j, y0 + k + j / 2, SPARK);
        }
    }

    /// Palm silhouettes: one at the right, two more at the left in
    /// portrait, or right of the panel on a wide screen.
    fn palms(&self, l: Layout, w: i32, f: &mut Frame) {
        let bases = if l.wide {
            [w - 30, w * 2 / 5 + 24, w * 2 / 5 + 52]
        } else {
            [w - 30, 18, 46]
        };
        let heights = [
            l.shore - l.horizon + 30,
            l.shore - l.horizon + 10,
            l.shore - l.horizon,
        ];
        for (&(i, lean), (&x, &hgt)) in self.palms.iter().zip(bases.iter().zip(&heights)) {
            let top = l.shore + 4 - hgt;
            let mut tx = x;
            for (k, y) in (top..l.shore + 4).rev().enumerate() {
                if k % 9 == 8 {
                    tx += if i == 0 { -1 } else { lean.max(0) + 1 };
                }
                fill(f, tx, y, 3, 1, PALM);
            }
            // Fronds: each rises from the crown to `rise` pixels above it a
            // third of the way out, then droops to 4 below it.
            for dir in [-1, 1] {
                for (len, rise) in [(18, 5), (15, 2), (11, 0)] {
                    let apex = len / 3;
                    for s in 0..len {
                        let d = s - apex;
                        let dy = -rise + d * d * (rise + 4) / (4 * len * len / 9).max(1);
                        set(f, tx + 1 + dir * s, top + dy, PALM);
                        if s < len - 3 {
                            set(f, tx + 1 + dir * s, top + dy + 1, PALM);
                        }
                    }
                }
            }
            // Coconuts under the crown.
            fill(f, tx, top + 1, 2, 2, PALM);
            fill(f, tx + 2, top + 2, 2, 2, PALM);
        }
    }

    /// Fireflies over the sand, blinking, as many as room tone asks.
    fn fireflies(&self, tick: u64, level: f32, l: Layout, w: i32, f: &mut Frame) {
        for i in 0..count(level, FIREFLIES) as u64 {
            let r = mix(self.seed ^ 0xf1ef1, i);
            if (tick / 4 + i * 3) % 9 >= 6 {
                continue;
            }
            let x = (r as i32 % w + tri(tick / 6 + i * 5, 8)).rem_euclid(w);
            let y = l.shore - 18 + ((r >> 12) % 26) as i32 - tri(tick / 8 + i, 4);
            set(f, x, y, FIREFLY);
        }
    }
}

/// A triangle wave over `0..=n` (period `2n`), for back-and-forth motion
/// without floating point.
pub(crate) fn tri(t: u64, n: u64) -> i32 {
    let p = t % (2 * n);
    (if p <= n { p } else { 2 * n - p }) as i32
}

/// Rain over the whole picture, slanting.
pub(crate) fn rain(tick: u64, seed: u64, level: f32, f: &mut Frame) {
    let (w, h) = (f.w as u64, f.h as u64);
    for i in 0..count(level, 90) as u64 {
        let r = mix(seed ^ 9, i) as u64;
        let y = ((r >> 12) + tick * 6) % (h + 4);
        let x = (r % w + w * 8 - (tick * 2) % w) % w;
        for k in 0..3 {
            set(f, x as i32 + k / 2, y as i32 - k, RAIN);
        }
    }
}

/// The beach's palette: the room's, with the sea, sand, palms, foam,
/// fireflies and the boat's light.
pub fn palette(mood: Mood, tick: u64, light: &Light) -> Palette {
    let mut p = room::palette(mood, tick, light);
    let sky = [p.0[1], p.0[2], p.0[3], p.0[4]];
    let black = Rgb(0, 0, 0);
    let deep = sky[0].mix(Rgb::hex(0x0b2a3a), 0.5);
    for k in 0..SEA_N as usize {
        let c = deep.mix(sky[3], 0.12 + 0.1 * k as f32);
        p.0[SEA as usize + k] = if k == 1 {
            c.mix(Rgb::hex(0xffffff), 0.08)
        } else {
            c
        };
    }
    let p = p.cycled(
        SEA as usize,
        (SEA + SEA_N) as usize,
        (tick / WAVE_STEP) as usize,
    );
    let mut p = p;
    let sand = Rgb::hex(0xc9b48a).mix(sky[0], 0.55);
    p.0[SAND as usize] = sand;
    p.0[SAND_DARK as usize] = sand.mix(black, 0.2);
    p.0[PALM as usize] = sky[0].mix(black, 0.6);
    p.0[FOAM as usize] = sand.mix(Rgb::hex(0xf4f4ec), 0.35 + 0.2 * light.glow.min(2) as f32);
    p.0[FIREFLY as usize] = Rgb::hex(0xd8f07a);
    p.0[BOAT as usize] = Rgb::hex(0xffc870);
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light() -> Light {
        Light {
            hour: Some(23.5),
            moon: 4,
            textures: [0.3, 0.2, 0.8],
            bpm: 72.0,
            glow: 1,
            tunnel: false,
            perk: false,
        }
    }

    fn draw(seed: u64, tick: u64, w: usize, h: usize) -> Frame {
        let mut f = Frame::new(w, h);
        Beach::new(seed).draw(tick, Mood::Relax, &light(), &mut f);
        f
    }

    #[test]
    fn the_beach_is_the_same_everywhere() {
        let hashes: Vec<u64> = [(1, 0, 320, 180), (1, 99, 320, 180), (5, 3, 180, 232)]
            .iter()
            .map(|&(s, t, w, h)| draw(s, t, w, h).hash())
            .collect();
        assert_eq!(hashes, GOLDEN);
    }

    const GOLDEN: [u64; 3] = [
        16_867_630_581_104_312_892,
        988_087_780_298_733_445,
        18_030_037_189_198_767_559,
    ];

    #[test]
    fn waves_cycle_fireflies_blink_and_stars_shoot_rarely() {
        // The sea moves by palette alone.
        let l = light();
        assert_ne!(
            palette(Mood::Relax, 0, &l),
            palette(Mood::Relax, WAVE_STEP, &l)
        );
        let f = draw(1, 10, 320, 180);
        assert!(f.px.contains(&FIREFLY) && f.px.contains(&FOAM) && f.px.contains(&PALM));
        // Shooting stars: in some windows of an hour, not in most.
        let b = Beach::new(1);
        let windows = (0..180u64)
            .filter(|&k| {
                (0..SHOOTING_WINDOW).any(|t| {
                    let mut sky = Frame::new(320, 90);
                    b.shooting_star(k * SHOOTING_WINDOW + t, &mut sky);
                    sky.px.contains(&SPARK)
                })
            })
            .count();
        assert!((10..=60).contains(&windows), "{windows} of 180");
    }

    #[test]
    fn taps_find_the_sky_the_sea_and_the_sand() {
        for (w, h) in [(320, 180), (180, 232)] {
            let l = Layout::new(w, h);
            assert_eq!(l.hit(10, 5), Some(room::WINDOW_RAIN));
            assert_eq!(l.hit(10, l.horizon + 2), Some(room::DECK_HISS));
            assert_eq!(l.hit(10, h as i32 - 2), Some(room::LAMP_ROOM));
        }
    }
}
