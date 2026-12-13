//! The rooftop at dusk (docs/PLAN2.md U6), the fourth scene: standing on
//! a roof across from the city. A string of lights sags over the
//! parapet and glows with the music's level; moths circle the bulbs for
//! room tone; a radio on the ledge blinks on the beat; plants and a mug
//! share the ledge. Beyond it the seed's skyline and its roofs, the sky
//! by the clock, and now and then a plane's light blinking across.
//!
//! It uses the room's palette (`room::palette`) and the view's skyline
//! strips (`view::buildings`, `view::roofs`), standing still.

use endless_lofi_core::Mood;

use crate::beach::{rain, tri};
use crate::companion::{self, Pose};
use crate::pixels::{Frame, Lcg, Strip};
use crate::room::{
    self, count, fill, grain, is_dark, mix, plant, set, stars, Light, BULB, DECK, DESK, DESK_TOP,
    FRAME, GLOW, METAL, MUG, SPARK, STEAM,
};
use crate::view::{self, View};

/// Bulbs on the string, a bulb every this many pixels.
const BULB_GAP: i32 = 9;
/// Moths at a room-tone level of 1.
const MOTHS: usize = 10;
/// A plane crosses in one window of this many ticks (40 s) in three.
const PLANE_WINDOW: u64 = 480;

/// Where things are in a frame of a given size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// The parapet's top row.
    ledge: i32,
    /// The string of lights: from x0 to x1, hung at `top`, sagging `sag`.
    lights: (i32, i32, i32, i32),
    /// The radio's left edge, on the ledge.
    radio: i32,
}

impl Layout {
    pub fn new(w: usize, h: usize) -> Layout {
        let (w, h) = (w as i32, h as i32);
        let ledge = h - h / 4;
        let left = if h > w { 6 } else { w * 2 / 5 + 4 };
        Layout {
            ledge,
            lights: (left, w - 6, 14, (h / 7).max(10)),
            radio: if h > w { w - 52 } else { w - 70 },
        }
    }

    /// Where the string hangs at `x`: a parabola through both ends.
    fn string_y(&self, x: i32) -> i32 {
        let (x0, x1, top, sag) = self.lights;
        let span = (x1 - x0).max(1);
        let t = x - x0;
        top + 4 * sag * t * (span - t) / (span * span)
    }

    /// What a tap opens: the radio the hiss, the lights the room tone,
    /// the sky the rain.
    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        let (x0, x1, ..) = self.lights;
        if (self.radio - 4..self.radio + 30).contains(&x)
            && (self.ledge - 20..self.ledge + 2).contains(&y)
        {
            Some(room::DECK_HISS)
        } else if (x0..x1).contains(&x) && (y - self.string_y(x)).abs() <= 6 {
            Some(room::LAMP_ROOM)
        } else if y < self.ledge {
            Some(room::WINDOW_RAIN)
        } else {
            None
        }
    }
}

/// The rooftop for one seed.
pub struct Rooftop {
    seed: u64,
    buildings: Strip,
    roofs: Strip,
    /// Where the skyline strips start, so each seed shows its own stretch.
    pan: i32,
}

impl Rooftop {
    pub fn new(seed: u64) -> Rooftop {
        let mut rng = Lcg(seed ^ 0x0200_770f);
        Rooftop {
            seed,
            buildings: view::buildings(&mut rng),
            roofs: view::roofs(&mut rng),
            pan: rng.below(300) as i32,
        }
    }

    pub fn draw(&mut self, tick: u64, mood: Mood, light: &Light, f: &mut Frame) {
        let l = Layout::new(f.w, f.h);
        let (w, h) = (f.w as i32, f.h as i32);
        View::sky_bands(f);
        if is_dark(mood, light.hour) {
            stars(self.seed, light, f);
        }
        self.plane(tick, f);
        // The city: its towers, then the nearer roofs, standing on the
        // parapet.
        f.blit(
            &self.buildings,
            -self.pan,
            l.ledge - self.buildings.h as i32 + 6,
            true,
        );
        f.blit(
            &self.roofs,
            -self.pan / 2,
            l.ledge - self.roofs.h as i32 + 4,
            true,
        );
        // The parapet and the roof we stand on.
        fill(f, 0, l.ledge, w, 3, DESK_TOP);
        fill(f, 0, l.ledge + 3, w, 6, FRAME);
        fill(f, 0, l.ledge + 9, w, h, DESK);
        for x in (0..w).step_by(14) {
            fill(f, x, l.ledge + 3, 1, 6, DESK);
        }
        // Poles for the string of lights, and the string.
        let (x0, x1, top, _) = l.lights;
        for x in [x0, x1 - 2] {
            fill(f, x, top - 2, 2, l.ledge - top + 2, METAL);
        }
        for x in x0..x1 {
            set(f, x, l.string_y(x), METAL);
        }
        // Bulbs hang under it, each with a halo that grows with the level.
        for (i, x) in (x0 + 5..x1 - 3).step_by(BULB_GAP as usize).enumerate() {
            let y = l.string_y(x) + 2;
            if light.glow > 0 || i % 3 != (tick / 36) as usize % 3 {
                fill(f, x - 2, y - 1, 5, 4, GLOW);
            }
            fill(f, x - 1, y, 3, 2, BULB);
        }
        self.moths(tick, light.textures[2], &l, f);
        // On the ledge: plants at either end of the radio, a mug.
        plant(tick, l.radio - 18, l.ledge, f);
        self.radio(tick, light, &l, f);
        plant(tick + 3, l.radio + 34, l.ledge, f);
        let mug = l.radio - 30;
        fill(f, mug, l.ledge - 8, 6, 8, MUG);
        fill(f, mug + 6, l.ledge - 6, 2, 3, MUG);
        for (dx, phase) in [(1, 0u64), (4, 2)] {
            let k = ((tick / 5 + phase) % 5) as i32;
            fill(f, mug + dx, l.ledge - 11 - 2 * k, 1, 2, STEAM);
        }
        // The cat on the parapet, under the lights.
        let dark = is_dark(mood, light.hour);
        companion::cat(f, l.radio - 46, l.ledge, Pose::Sit, tick, light.perk, dark);
        rain(tick, self.seed, light.textures[0], f);
        grain(tick, self.seed, light.textures[1], f);
    }

    /// A radio with an antenna, its light blinking on the beat.
    fn radio(&self, tick: u64, light: &Light, l: &Layout, f: &mut Frame) {
        let (x, top) = (l.radio, l.ledge - 14);
        fill(f, x, top, 26, 14, DECK);
        for gy in (top + 3..top + 12).step_by(2) {
            fill(f, x + 3, gy, 11, 1, METAL);
        }
        fill(f, x + 17, top + 3, 6, 3, METAL);
        fill(f, x + 22, top - 12, 1, 12, METAL);
        // 720 ticks a minute: a beat is 720 / bpm ticks; lit for its first
        // third.
        let beat = (720.0 / light.bpm.clamp(40.0, 200.0)) as u64;
        if beat > 0 && tick % beat < beat.div_ceil(3) {
            fill(f, x + 18, top + 8, 2, 2, SPARK);
        }
    }

    /// Moths circling the bulbs.
    fn moths(&self, tick: u64, level: f32, l: &Layout, f: &mut Frame) {
        let (x0, x1, ..) = l.lights;
        let span = (x1 - x0 - 10).max(1);
        for i in 0..count(level, MOTHS) as u64 {
            let r = mix(self.seed ^ 0x0a07, i);
            let bx = x0 + 5 + (r as i32 % span) / BULB_GAP * BULB_GAP;
            let by = l.string_y(bx) + 3;
            let dx = tri(tick + i * 7, 5) - 2;
            let dy = tri(tick / 2 + i * 3, 3) - 1;
            set(f, bx + 2 * dx - 2, by + dy - 2, STEAM);
        }
    }

    /// In some 40-second windows a plane's light blinks across the sky.
    fn plane(&self, tick: u64, f: &mut Frame) {
        let window = tick / PLANE_WINDOW;
        if mix(self.seed ^ 0x91ae, window) % 3 != 0 {
            return;
        }
        let t = (tick % PLANE_WINDOW) as i32;
        let w = f.w as i32;
        let x = w + 10 - t * (w + 20) / PLANE_WINDOW as i32;
        let y = 8 + (mix(self.seed, window) % 20) as i32;
        if t % 12 < 3 {
            set(f, x, y, SPARK);
        }
        set(f, x + 1, y, STEAM);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light() -> Light {
        Light {
            hour: Some(19.5),
            moon: 2,
            textures: [0.0, 0.2, 0.7],
            bpm: 96.0,
            glow: 1,
            tunnel: false,
            perk: false,
        }
    }

    fn draw(seed: u64, tick: u64, light: &Light, w: usize, h: usize) -> Frame {
        let mut f = Frame::new(w, h);
        Rooftop::new(seed).draw(tick, Mood::Energize, light, &mut f);
        f
    }

    #[test]
    fn the_rooftop_is_the_same_everywhere() {
        let hashes: Vec<u64> = [(1, 0, 320, 180), (1, 61, 320, 180), (4, 9, 180, 232)]
            .iter()
            .map(|&(s, t, w, h)| draw(s, t, &light(), w, h).hash())
            .collect();
        assert_eq!(hashes, GOLDEN);
    }

    const GOLDEN: [u64; 3] = [
        13_933_750_082_967_694_186,
        8_405_812_045_455_041_560,
        2_955_297_527_346_489_904,
    ];

    #[test]
    fn the_radio_blinks_on_the_beat_and_planes_pass_rarely() {
        let l = light();
        let beat = (720.0 / l.bpm) as u64;
        let lay = Layout::new(320, 180);
        let led = ((lay.ledge - 6) * 320 + lay.radio + 18) as usize;
        let lit = (0..beat)
            .filter(|&t| draw(1, t, &l, 320, 180).px[led] == SPARK)
            .count() as u64;
        assert!(lit > 0 && lit < beat, "{lit} of {beat}");
        let r = Rooftop::new(1);
        let windows = (0..90u64)
            .filter(|&k| {
                (0..PLANE_WINDOW).step_by(4).any(|t| {
                    let mut f = Frame::new(320, 180);
                    r.plane(k * PLANE_WINDOW + t, &mut f);
                    f.px.contains(&STEAM)
                })
            })
            .count();
        assert!((10..=60).contains(&windows), "{windows} of 90");
    }

    #[test]
    fn taps_find_the_radio_the_lights_and_the_sky() {
        for (w, h) in [(320, 180), (180, 232), (400, 180)] {
            let l = Layout::new(w, h);
            assert_eq!(
                l.hit(l.radio + 8, l.ledge - 6),
                Some(room::DECK_HISS),
                "{w}×{h}"
            );
            let x = (l.lights.0 + l.lights.1) / 2;
            assert_eq!(l.hit(x, l.string_y(x) + 1), Some(room::LAMP_ROOM));
            assert_eq!(l.hit(x, l.ledge - 2), Some(room::WINDOW_RAIN));
            assert_eq!(l.hit(x, h as i32 - 2), None);
        }
    }
}
