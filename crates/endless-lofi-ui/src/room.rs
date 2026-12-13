//! The room on the pixel renderer (docs/PLAN2.md U2): a window onto the
//! seed's view (`view.rs`), with a sill and a plant, and a desk with a
//! lamp, a mug and a tape deck. The sky follows the local clock and the
//! mood; the moon shows its phase at night. The controls are visible in
//! the picture: rain streaks at two depths for the rain slider, grain and
//! turning reels for hiss, dust motes in the lamp light for room tone.
//!
//! Loops have lengths that share no factor (steam 5 ticks a step, the
//! plant 7, the reels with the tempo), so the picture never visibly
//! repeats. The lamp glows a palette step brighter with the music's level.
//! Everything is integer pixels: the same picture on every platform.

use endless_lofi_core::Mood;

use crate::companion::{self, Pose};
use crate::pixels::{Frame, Lcg, Palette, Rgb};
use crate::view::{self, View};

/// Palette indices of the room (the view keeps 1–10 and 20–24; 0 is the
/// wall).
const WALL_SHADE: u8 = 11;
pub(crate) const FRAME: u8 = 12;
pub(crate) const DESK: u8 = 13;
pub(crate) const DESK_TOP: u8 = 14;
pub(crate) const METAL: u8 = 15;
pub(crate) const BULB: u8 = 16;
pub(crate) const GLOW: u8 = 17;
pub(crate) const MUG: u8 = 18;
pub(crate) const STEAM: u8 = 19;
pub(crate) const DECK: u8 = 25;
const REEL: u8 = 26;
const LEAF: u8 = 27;
const POT: u8 = 28;
pub(crate) const RAIN: u8 = 29;
pub(crate) const SPARK: u8 = 30;
/// Stars and the moon: bright at night, the sky's colour by day.
pub(crate) const NIGHT: u8 = 31;

/// Rows of desk at the bottom of the frame.
const DESK_H: usize = 40;
/// Most rain drops (far, near), grain dots and dust motes at a level of 1.
const FAR_DROPS: usize = 70;
const NEAR_DROPS: usize = 28;
const GRAIN: usize = 40;
const MOTES: usize = 16;
/// Ticks per step of the steam and the plant: 5 and 7 share no factor.
const STEAM_STEP: u64 = 5;
const PLANT_STEP: u64 = 7;
/// The cat may move to the sill for a window of this many ticks (2 min).
const SILL_WINDOW: u64 = 1440;

/// What the room shows besides the seed and the tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Local time in hours (0..24), or `None` where the platform has no
    /// clock: the mood's sky alone.
    pub hour: Option<f32>,
    /// Phase of the moon, 0..8 (0 new, 4 full).
    pub moon: u8,
    /// Texture levels (rain, hiss, room tone), 0..1.
    pub textures: [f32; 3],
    /// The music's tempo, for the reels.
    pub bpm: f32,
    /// The lamp's glow, 0..=2 palette steps above its rest.
    pub glow: u8,
    /// In a tunnel (the night train, on a section change).
    pub tunnel: bool,
    /// Just after a section change: the companion perks up.
    pub perk: bool,
}

impl Default for Light {
    fn default() -> Self {
        Light {
            hour: None,
            moon: 4,
            textures: [0.0; 3],
            bpm: 80.0,
            glow: 0,
            tunnel: false,
            perk: false,
        }
    }
}

impl Light {
    /// The lamp's step for an output level (RMS, about 0.03 to 0.12 while
    /// music plays).
    pub fn glow_for(rms: f32) -> u8 {
        match rms {
            r if r < 0.05 => 0,
            r if r < 0.085 => 1,
            _ => 2,
        }
    }
}

/// The moon's phase (0..8, 0 new, 4 full) on `days` since 1970 (UTC).
pub fn moon_phase(days: f64) -> u8 {
    // A new moon on 2000-01-06 18:14 UTC; a synodic month of 29.53 days.
    const NEW: f64 = 10_962.76;
    const MONTH: f64 = 29.530_588;
    let age = (days - NEW).rem_euclid(MONTH) / MONTH;
    ((age * 8.0 + 0.5) as u8) % 8
}

/// Where things are in a frame of a given size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    w: i32,
    h: i32,
    desk: i32,
    /// The window's glass: x0, y0, x1, y1 (exclusive).
    win: (i32, i32, i32, i32),
    lamp: i32,
    deck: i32,
    mug: i32,
}

/// What a tap on the picture opens: the slider of a texture.
pub const WINDOW_RAIN: usize = 0;
pub const DECK_HISS: usize = 1;
pub const LAMP_ROOM: usize = 2;

impl Layout {
    pub fn new(w: usize, h: usize) -> Layout {
        let (w, h) = (w as i32, h as i32);
        let desk = h - DESK_H as i32;
        if h > w {
            // Portrait: the window across the top, the desk things below.
            // Margins of 22: a whole-pixel scale can crop a little of
            // each side (`present`).
            let win = (22, 14.max(desk - 150), w - 22, desk - 30);
            Layout {
                w,
                h,
                desk,
                win,
                lamp: w - 52,
                deck: 18,
                mug: 76,
            }
        } else {
            // Landscape: the window on the right, and the lamp, the mug
            // and the deck on the right half too, clear of the panel at
            // the bottom left.
            let win = (w * 2 / 5, 12, w - 20, desk - 28);
            Layout {
                w,
                h,
                desk,
                win,
                lamp: w - 66,
                deck: win.0 + 4,
                mug: win.0 + 58,
            }
        }
    }

    /// What a tap at frame pixel (`x`, `y`) opens, if anything.
    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        let inside =
            |x0: i32, y0: i32, x1: i32, y1: i32| (x0..x1).contains(&x) && (y0..y1).contains(&y);
        if inside(self.lamp - 4, self.desk - 50, self.lamp + 30, self.desk + 2) {
            Some(LAMP_ROOM)
        } else if inside(self.deck - 2, self.desk - 22, self.deck + 46, self.desk + 2) {
            Some(DECK_HISS)
        } else if inside(
            self.win.0 - 3,
            self.win.1 - 3,
            self.win.2 + 3,
            self.win.3 + 3,
        ) {
            Some(WINDOW_RAIN)
        } else {
            None
        }
    }
}

/// The room for one seed.
pub struct Room {
    view: View,
    seed: u64,
    /// The view, drawn into the window's size, then copied in.
    glass: Frame,
}

impl Room {
    pub fn new(seed: u64) -> Room {
        Room {
            view: View::new(seed),
            seed,
            glass: Frame::new(1, 1),
        }
    }

    pub fn draw(&mut self, tick: u64, mood: Mood, light: &Light, frame: &mut Frame) {
        let l = Layout::new(frame.w, frame.h);
        frame.clear(0);
        // The wall darkens a little towards the desk.
        frame.rows((l.desk - 8) as usize, l.desk as usize, WALL_SHADE);
        self.window(tick, is_dark(mood, light.hour), light, &l, frame);
        frame.rows(l.desk as usize, l.h as usize, DESK);
        frame.rows(l.desk as usize, l.desk as usize + 1, DESK_TOP);
        deck(tick, light, &l, frame);
        mug(tick, &l, frame);
        lamp(tick, light, &l, frame);
        // The cat sits on the desk; in one two-minute window in four it
        // has moved to the sill and curled up there.
        let dark = is_dark(mood, light.hour);
        if self.cat_on_sill(tick) {
            let x = l.win.2 - 6 - companion::width(Pose::Curl);
            companion::cat(frame, x, l.win.3 + 3, Pose::Curl, tick, light.perk, dark);
        } else {
            companion::cat(frame, l.mug + 16, l.desk, Pose::Sit, tick, light.perk, dark);
        }
        grain(tick, self.seed, light.textures[1], frame);
    }

    /// Whether the cat is on the sill (a rare event, seeded).
    pub(crate) fn cat_on_sill(&self, tick: u64) -> bool {
        mix(self.seed ^ 0x5111, tick / SILL_WINDOW) % 4 == 0
    }

    fn window(&mut self, tick: u64, night: bool, light: &Light, l: &Layout, frame: &mut Frame) {
        let (x0, y0, x1, y1) = l.win;
        let (gw, gh) = ((x1 - x0).max(1) as usize, (y1 - y0).max(1) as usize);
        if (self.glass.w, self.glass.h) != (gw, gh) {
            self.glass = Frame::new(gw, gh);
        }
        let g = &mut self.glass;
        self.view.draw_sky(g);
        if night {
            stars(self.seed, light, g);
        }
        self.view.draw_layers(tick, g);
        rain(tick, self.seed, light.textures[0], g);
        // The frame around the glass, its cross bars, and the sill.
        fill(frame, x0 - 3, y0 - 3, x1 - x0 + 6, y1 - y0 + 6, FRAME);
        paste(frame, g, x0, y0);
        let mid = (x0 + x1) / 2;
        fill(frame, mid - 1, y0, 2, y1 - y0, FRAME);
        let bar = y0 + (y1 - y0) * 2 / 5;
        fill(frame, x0, bar, x1 - x0, 2, FRAME);
        fill(frame, x0 - 6, y1 + 3, x1 - x0 + 12, 3, FRAME);
        plant(tick, x0 + 6, y1 + 3, frame);
    }
}

/// Fill a rectangle of the frame, clipped.
pub(crate) fn fill(f: &mut Frame, x: i32, y: i32, w: i32, h: i32, c: u8) {
    let (x0, x1) = (x.clamp(0, f.w as i32), (x + w).clamp(0, f.w as i32));
    for row in y.max(0)..(y + h).min(f.h as i32) {
        let r = row as usize * f.w;
        f.px[r + x0 as usize..r + x1.max(x0) as usize].fill(c);
    }
}

pub(crate) fn set(f: &mut Frame, x: i32, y: i32, c: u8) {
    if (0..f.w as i32).contains(&x) && (0..f.h as i32).contains(&y) {
        f.px[y as usize * f.w + x as usize] = c;
    }
}

/// Copy all of `src` into `f` at (`x`, `y`), clipped.
pub(crate) fn paste(f: &mut Frame, src: &Frame, x: i32, y: i32) {
    for sy in 0..src.h {
        let fy = y + sy as i32;
        if !(0..f.h as i32).contains(&fy) {
            continue;
        }
        for sx in 0..src.w {
            let fx = x + sx as i32;
            if (0..f.w as i32).contains(&fx) {
                f.px[fy as usize * f.w + fx as usize] = src.px[sy * src.w + sx];
            }
        }
    }
}

/// A hash of a few numbers, for positions that need no state.
pub(crate) fn mix(a: u64, b: u64) -> u32 {
    let mut z = a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (z ^ (z >> 31)) as u32
}

/// How many of `most` a level (0..1) asks for.
pub(crate) fn count(level: f32, most: usize) -> usize {
    ((level.clamp(0.0, 1.0) * most as f32).round() as usize).min(most)
}

/// Stars in the upper sky, and the moon in its phase.
pub(crate) fn stars(seed: u64, light: &Light, g: &mut Frame) {
    let (w, h) = (g.w as u32, (g.h as u32 * 2 / 5).max(1));
    let mut rng = Lcg(seed ^ 0x57a2);
    for _ in 0..(g.w / 8) {
        let (x, y) = (rng.below(w) as i32, rng.below(h) as i32);
        set(g, x, y, NIGHT);
    }
    // High in the sky, where the buildings seldom reach.
    let (cx, cy) = (g.w as i32 * 3 / 4, 6);
    // Half-widths of a 9-pixel disc, row by row.
    const DISC: [i32; 9] = [2, 3, 4, 4, 4, 4, 4, 3, 2];
    for (row, &hw) in DISC.iter().enumerate() {
        let y = cy - 4 + row as i32;
        for dx in -hw..=hw {
            // The terminator: the lit side grows from the right while
            // waxing (phases 1–4) and shrinks to the left while waning.
            let lit = match light.moon {
                0 => false,
                1 => 2 * dx > hw,
                2 => dx > 0,
                3 => 2 * dx > -hw,
                4 => true,
                5 => 2 * dx < hw,
                6 => dx < 0,
                _ => 2 * dx < -hw,
            };
            if lit {
                set(g, cx + dx, y, NIGHT);
            }
        }
    }
}

/// Rain on the glass at two depths: far drops short and slow, near ones
/// long and fast, as many as the rain slider asks.
fn rain(tick: u64, seed: u64, level: f32, g: &mut Frame) {
    let (w, h) = (g.w as u64, g.h as u64);
    for (most, len, speed, salt) in [(FAR_DROPS, 2, 3, 1u64), (NEAR_DROPS, 4, 7, 2)] {
        for i in 0..count(level, most) as u64 {
            let r = mix(seed ^ salt, i);
            let x = (r as u64 % w) as i32;
            let y = ((r as u64 >> 12) + tick * speed) % (h + len);
            for k in 0..len {
                set(g, x, y as i32 - k as i32, RAIN);
            }
        }
    }
}

/// Tape grain for hiss: a few sparks that move every tick.
pub(crate) fn grain(tick: u64, seed: u64, level: f32, f: &mut Frame) {
    let (w, h) = (f.w as u32, f.h as u32);
    for i in 0..count(level, GRAIN) as u64 {
        let r = mix(seed ^ tick.wrapping_mul(0x2545_F491), i);
        set(f, (r % w) as i32, ((r >> 16) % h) as i32, SPARK);
    }
}

/// A plant on the sill, its leaves swaying a pixel on a 7-step loop.
pub(crate) fn plant(tick: u64, x: i32, sill: i32, f: &mut Frame) {
    const SWAY: [i32; 7] = [0, 0, 1, 1, 0, 0, -1];
    let step = (tick / PLANT_STEP) as usize;
    fill(f, x, sill - 7, 12, 7, POT);
    // (x offset, height, phase)
    for (dx, hgt, phase) in [(1, 9, 0), (4, 13, 3), (7, 11, 5), (10, 7, 2)] {
        let s = SWAY[(step + phase) % 7];
        fill(f, x + dx, sill - 7 - hgt, 2, hgt - 3, LEAF);
        fill(f, x + dx + s, sill - 7 - hgt, 2, 3, LEAF);
    }
}

/// A mug, its steam rising on a 5-step loop.
fn mug(tick: u64, l: &Layout, f: &mut Frame) {
    let (x, top) = (l.mug, l.desk - 10);
    fill(f, x, top, 8, 10, MUG);
    fill(f, x + 8, top + 2, 2, 5, MUG);
    let step = tick / STEAM_STEP;
    for (dx, phase) in [(1, 0u64), (3, 2), (5, 4)] {
        let k = ((step + phase) % 5) as i32;
        let sway = [0, 1, 0, -1, 0][k as usize];
        fill(f, x + dx + sway, top - 3 - 2 * k, 1, 2, STEAM);
    }
}

/// The tape deck: two reels that turn with the tempo, and a level meter
/// in sparks.
fn deck(tick: u64, light: &Light, l: &Layout, f: &mut Frame) {
    let (x, top) = (l.deck, l.desk - 20);
    fill(f, x, top, 44, 20, DECK);
    fill(f, x + 4, top + 3, 28, 11, METAL);
    // A turn of the spokes every half beat (12 ticks a second).
    let per = (360.0 / light.bpm.clamp(40.0, 200.0)).max(1.0) as u64;
    let turn = (tick / per) % 2;
    for cx in [x + 10, x + 26] {
        let cy = top + 8;
        fill(f, cx - 3, cy - 3, 7, 7, REEL);
        fill(f, cx - 1, cy - 1, 3, 3, METAL);
        let spokes: [(i32, i32); 4] = if turn == 0 {
            [(0, -3), (0, 3), (-3, 0), (3, 0)]
        } else {
            [(-2, -2), (2, 2), (-2, 2), (2, -2)]
        };
        for (dx, dy) in spokes {
            set(f, cx + dx, cy + dy, METAL);
        }
    }
    // Speaker grille.
    for gy in (top + 4..top + 14).step_by(3) {
        for gx in (x + 35..x + 41).step_by(3) {
            set(f, gx, gy, METAL);
        }
    }
    // The meter: as many sparks as the lamp's glow, plus one.
    fill(f, x + 4, top + 16, 28, 1, METAL);
    fill(f, x + 4, top + 16, 6 + 8 * light.glow as i32, 1, SPARK);
}

/// The lamp: base, stem and shade, its bulb, a dithered cone of light, a
/// pool of it on the desk, and dust motes in it for room tone.
fn lamp(tick: u64, light: &Light, l: &Layout, f: &mut Frame) {
    let (x, desk) = (l.lamp, l.desk);
    let shade = desk - 46;
    // The cone, dithered over whatever is behind it.
    for (row, y) in (shade + 8..desk).enumerate() {
        let half = 6 + row as i32 / 3;
        for dx in -half..=half {
            if (dx + y) % 2 == 0 && y % 2 == 0 {
                set(f, x + 12 + dx, y, GLOW);
            }
        }
    }
    fill(f, x + 2, desk, 22, 1, GLOW);
    fill(f, x - 6, desk + 1, 38, 1, GLOW);
    fill(f, x, desk - 2, 12, 2, METAL);
    fill(f, x + 5, shade + 6, 2, desk - shade - 8, METAL);
    fill(f, x + 5, shade + 4, 6, 2, METAL);
    fill(f, x + 4, shade, 16, 2, METAL);
    fill(f, x + 2, shade + 2, 20, 5, METAL);
    fill(f, x + 8, shade + 7, 8, 1, BULB);
    // Dust in the light, drifting down slowly and swaying.
    let cone_h = (desk - shade - 10).max(1) as u64;
    for i in 0..count(light.textures[2], MOTES) as u64 {
        let r = mix(0x6d07e5, i);
        let y = shade + 9 + (((r as u64 >> 8) + tick / 6) % cone_h) as i32;
        let half = 5 + (y - shade - 8) / 3;
        let sway = [0, 1, 1, 0, -1, -1][((tick / 9 + i) % 6) as usize];
        let dx = (r % (2 * half.max(1) as u32 + 1)) as i32 - half + sway;
        set(f, x + 12 + dx, y, BULB);
    }
}

/// The sky by the clock: night, dawn, day and dusk, top to horizon.
const NIGHT_SKY: [u32; 4] = [0x0a0f2c, 0x141c45, 0x222c5c, 0x34406e];
const DAWN_SKY: [u32; 4] = [0x3a4a7a, 0x8a7aa8, 0xe8a0a0, 0xf6c99a];
const DAY_SKY: [u32; 4] = [0x5d9bd6, 0x86b7e2, 0xb3d3ee, 0xdbe9f2];
const DUSK_SKY: [u32; 4] = [0x2f2a5e, 0x7a3f74, 0xd8676e, 0xf2a65e];

/// The clock's sky at `hour`, and how bright the stars are (0..1).
fn clock_sky(hour: f32) -> ([Rgb; 4], f32) {
    // (hour, sky, stars)
    const KEYS: [(f32, [u32; 4], f32); 8] = [
        (0.0, NIGHT_SKY, 1.0),
        (5.0, NIGHT_SKY, 1.0),
        (6.5, DAWN_SKY, 0.3),
        (8.0, DAY_SKY, 0.0),
        (17.0, DAY_SKY, 0.0),
        (18.5, DUSK_SKY, 0.3),
        (20.0, NIGHT_SKY, 1.0),
        (24.0, NIGHT_SKY, 1.0),
    ];
    let h = hour.rem_euclid(24.0);
    let i = KEYS
        .iter()
        .rposition(|k| k.0 <= h)
        .unwrap_or(0)
        .min(KEYS.len() - 2);
    let (a, b) = (KEYS[i], KEYS[i + 1]);
    let t = ((h - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    let sky = std::array::from_fn(|k| Rgb::hex(a.1[k]).mix(Rgb::hex(b.1[k]), t));
    (sky, a.2 + (b.2 - a.2) * t)
}

/// Whether the stars and the moon are out.
pub(crate) fn is_dark(mood: Mood, hour: Option<f32>) -> bool {
    starlight(mood, hour) > 0.05
}

/// How bright the stars and the moon are (0..1): by the clock, or by the
/// mood where there is none. Sleep is always night.
fn starlight(mood: Mood, hour: Option<f32>) -> f32 {
    match (hour, mood) {
        (_, Mood::Sleep) => 1.0,
        (Some(h), _) => clock_sky(h).1,
        (None, Mood::Focus) => 1.0,
        (None, Mood::Relax) => 0.5,
        (None, _) => 0.0,
    }
}

/// The room's palette: the view's for the mood (its sky turned towards the
/// clock's), and the room's colours from the mood's wall, frame and lamp.
pub fn palette(mood: Mood, tick: u64, light: &Light) -> Palette {
    let mut p = view::palette(mood, tick);
    let [wall, frame, lamp] = view::room_colours(mood);
    // Sleep is night whatever the clock says; the others lean to it.
    if let (Some(h), false) = (light.hour, mood == Mood::Sleep) {
        for (k, c) in clock_sky(h).0.into_iter().enumerate() {
            let i = 1 + k;
            p.0[i] = p.0[i].mix(c, 0.55);
        }
    }
    let stars = starlight(mood, light.hour);
    let ink = Rgb::hex(0xf4efd8);
    p.0[NIGHT as usize] = p.0[1].mix(ink, stars * 0.85);
    let black = Rgb(0, 0, 0);
    p.0[WALL_SHADE as usize] = wall.mix(black, 0.18);
    p.0[FRAME as usize] = frame;
    p.0[DESK as usize] = frame.mix(black, 0.35);
    p.0[DESK_TOP as usize] = frame.mix(lamp, 0.25);
    p.0[METAL as usize] = wall.mix(black, 0.45);
    p.0[BULB as usize] = lamp;
    p.0[GLOW as usize] = lamp.mix(wall, 0.72 - 0.12 * light.glow.min(2) as f32);
    p.0[MUG as usize] = frame.mix(Rgb::hex(0xd9cbb8), 0.55);
    p.0[STEAM as usize] = wall.mix(ink, 0.35);
    p.0[DECK as usize] = frame.mix(black, 0.15);
    p.0[REEL as usize] = wall.mix(ink, 0.2);
    p.0[LEAF as usize] = Rgb::hex(0x4f7a4a).mix(wall, 0.35);
    p.0[POT as usize] = Rgb::hex(0xa8603e).mix(wall, 0.4);
    p.0[RAIN as usize] = p.0[3].mix(ink, 0.35);
    p.0[SPARK as usize] = lamp.mix(ink, 0.5);
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(seed: u64, tick: u64, light: &Light, w: usize, h: usize) -> Frame {
        let mut f = Frame::new(w, h);
        Room::new(seed).draw(tick, Mood::Focus, light, &mut f);
        f
    }

    fn lit() -> Light {
        Light {
            hour: Some(21.5),
            moon: 3,
            textures: [0.6, 0.4, 0.5],
            bpm: 84.0,
            glow: 1,
            tunnel: false,
            perk: false,
        }
    }

    /// Golden: the same inputs draw the same room on every platform. If a
    /// change to the room is meant, update the hashes.
    #[test]
    fn the_room_is_the_same_everywhere() {
        let hashes: Vec<u64> = [(1, 0, 320, 180), (1, 600, 320, 180), (42, 7, 180, 232)]
            .iter()
            .map(|&(s, t, w, h)| draw(s, t, &lit(), w, h).hash())
            .collect();
        assert_eq!(hashes, GOLDEN);
    }

    const GOLDEN: [u64; 3] = [
        13_395_369_709_944_811_889,
        3_067_255_677_621_233_736,
        3_882_506_783_335_303_749,
    ];

    #[test]
    fn the_textures_show_and_the_loops_move() {
        let quiet = Light {
            textures: [0.0; 3],
            bpm: 40.0,
            ..lit()
        };
        let has = |f: &Frame, c: u8| f.px.contains(&c);
        let f = draw(1, 10, &lit(), 320, 180);
        assert!(has(&f, RAIN) && has(&f, SPARK) && has(&f, BULB));
        let q = draw(1, 10, &quiet, 320, 180);
        assert!(!has(&q, RAIN));
        // Grain is off with the hiss; the meter's sparks stay.
        let sparks = |f: &Frame| f.px.iter().filter(|&&c| c == SPARK).count();
        assert!(sparks(&f) > sparks(&q));
        // With the textures off and before the view drifts (12 ticks),
        // the steam moves on its own, then the plant joins it.
        let at = |t| draw(1, t, &quiet, 320, 180);
        assert_eq!(at(0), at(STEAM_STEP - 1));
        assert_ne!(at(0), at(STEAM_STEP));
        assert_ne!(at(STEAM_STEP), at(PLANT_STEP));
    }

    #[test]
    fn the_cat_moves_to_the_sill_now_and_then() {
        let r = Room::new(1);
        let on = (0..80).filter(|&k| r.cat_on_sill(k * SILL_WINDOW)).count();
        assert!((8..=40).contains(&on), "{on} of 80");
        // The same seed, the same windows: a link shows the same cat.
        let again = Room::new(1);
        assert!(
            (0..80).all(|k| r.cat_on_sill(k * SILL_WINDOW) == again.cat_on_sill(k * SILL_WINDOW))
        );
    }

    #[test]
    fn taps_find_the_window_the_deck_and_the_lamp() {
        for (w, h) in [(320, 180), (180, 232), (400, 180), (180, 400)] {
            let l = Layout::new(w, h);
            let (x0, y0, x1, y1) = l.win;
            assert!(
                x0 >= 0 && y0 >= 0 && x1 <= w as i32 && y1 < l.desk,
                "{w}×{h}"
            );
            assert_eq!(l.hit((x0 + x1) / 2, (y0 + y1) / 2), Some(WINDOW_RAIN));
            assert_eq!(l.hit(l.deck + 10, l.desk - 8), Some(DECK_HISS));
            assert_eq!(l.hit(l.lamp + 12, l.desk - 40), Some(LAMP_ROOM));
            assert_eq!(l.hit(1, h as i32 - 1), None);
            // The desk things stay apart and inside the frame.
            assert!(l.deck + 44 < l.mug && l.mug + 10 < l.lamp - 6, "{w}×{h}");
            assert!(l.lamp + 32 <= w as i32);
        }
        // In landscape they sit right of the panel (its 440 CSS px of a
        // 1280-wide screen is about the left third of the frame).
        let l = Layout::new(320, 180);
        assert!(l.deck > 320 / 3 && l.win.0 > 320 / 3);
    }

    #[test]
    fn the_sky_follows_the_clock_and_the_moon_its_phase() {
        let p = |hour| palette(Mood::Work, 0, &Light { hour, ..lit() });
        assert_ne!(p(Some(13.0)).0[1], p(Some(23.0)).0[1]);
        assert_eq!(clock_sky(2.0).1, 1.0);
        assert_eq!(clock_sky(12.0).1, 0.0);
        // Sleep stays night at noon.
        let sleep = |hour| palette(Mood::Sleep, 0, &Light { hour, ..lit() });
        assert_eq!(sleep(Some(12.0)), sleep(Some(0.0)));
        // A known full moon (2024-01-25, 17:54 UTC) and new moon
        // (2024-01-11, 11:57 UTC), as days since 1970.
        assert_eq!(moon_phase(19_747.75), 4);
        assert_eq!(moon_phase(19_733.5), 0);
        let lit_px = |moon| {
            let mut g = Frame::new(100, 80);
            stars(1, &Light { moon, ..lit() }, &mut g);
            g.px.iter().filter(|&&c| c == NIGHT).count()
        };
        assert!(lit_px(0) < lit_px(2) && lit_px(2) < lit_px(4));
        assert_eq!(lit_px(2), lit_px(6));
        assert_eq!(Light::glow_for(0.02), 0);
        assert_eq!(Light::glow_for(0.2), 2);
    }
}
