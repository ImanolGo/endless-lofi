//! Parametric scenes (docs/PLAN2.md U8): every scene is a **place** (the
//! foreground: a surface and a mid layer) in front of a **view** (the
//! background, generated from the seed), under a sky that follows the
//! clock, with four props that stand at the same spot in every place: a
//! radio whose meter follows the music, a lamp, a mug and a plant.
//!
//! Nothing is a picture: every pixel is drawn by code from the seed and a
//! few numbers (`Params`), into the indexed frame of `pixels.rs`. The mood
//! is the palette alone (`palette`), so any mood shows on any place and
//! view. Positions come from the frame's size and the part of it the
//! screen shows (`Layout`), so a scene fits a desktop, a phone, or a wide
//! monitor. `auto.rs` turns what the app knows (mood, track, clock,
//! textures, the music's level) into those numbers; a debug panel can
//! override each of them.
//!
//! Palette: 64 base colours (`ink`), each in four steps of lamplight (the
//! two high bits of an index), so the lamp's glow is a few rings of
//! indices and its brightness is the palette alone.

mod draw;
pub mod espresso;
mod layout;
mod palette;
mod places;
mod props;
mod sky;
mod views;

pub mod auto;

pub use draw::set;
pub use layout::{LampKind, Layout};
pub use palette::{blend, colours, ink, palette};

use crate::pixels::{Frame, FPS};

/// The foreground of a scene: what you sit at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    Bedroom,
    Train,
    Rooftop,
    Beach,
    Forest,
}

impl Place {
    pub const ALL: [Place; 5] = [
        Place::Bedroom,
        Place::Train,
        Place::Rooftop,
        Place::Beach,
        Place::Forest,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Place::Bedroom => "room",
            Place::Train => "train",
            Place::Rooftop => "rooftop",
            Place::Beach => "beach",
            Place::Forest => "forest",
        }
    }

    /// Seen through a window, or out in the open.
    pub fn indoor(self) -> bool {
        matches!(self, Place::Bedroom | Place::Train)
    }

    /// The views a seed can put behind this place, the first the most
    /// likely (it appears twice).
    pub fn views(self) -> &'static [View] {
        match self {
            Place::Bedroom => &[View::City, View::City, View::Sea, View::Forest, View::Hills],
            Place::Train => &[
                View::Hills,
                View::Hills,
                View::Sea,
                View::Forest,
                View::City,
            ],
            Place::Rooftop => &[View::City],
            Place::Beach => &[View::Sea],
            Place::Forest => &[View::Forest],
        }
    }
}

/// The background, generated from the seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    City,
    Hills,
    Sea,
    Forest,
}

impl View {
    pub const ALL: [View; 4] = [View::City, View::Hills, View::Sea, View::Forest];

    pub fn name(self) -> &'static str {
        match self {
            View::City => "city",
            View::Hills => "hills",
            View::Sea => "sea",
            View::Forest => "forest",
        }
    }
}

/// The numbers a scene is drawn from, each 0..1 (`Knob`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Knob {
    /// The lamp: off to full (bulb, glow, shadows).
    Lamp,
    /// The plant: drooping to upright.
    Plant,
    /// Steam from the mug.
    Steam,
    Clouds,
    Rain,
    /// Sways trees, palms, curtains, steam; slants the rain.
    Wind,
    /// Mist over the view.
    Fog,
    /// Birds by day; fireflies and moths at night.
    Critters,
    /// How many buildings, trees, islands the view has.
    Density,
    /// How tall they are.
    Height,
    /// How fast the view passes the train.
    Speed,
}

pub const KNOBS: usize = 11;

impl Knob {
    pub const ALL: [Knob; KNOBS] = [
        Knob::Lamp,
        Knob::Plant,
        Knob::Steam,
        Knob::Clouds,
        Knob::Rain,
        Knob::Wind,
        Knob::Fog,
        Knob::Critters,
        Knob::Density,
        Knob::Height,
        Knob::Speed,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Knob::Lamp => "lamp",
            Knob::Plant => "plant",
            Knob::Steam => "steam",
            Knob::Clouds => "clouds",
            Knob::Rain => "rain",
            Knob::Wind => "wind",
            Knob::Fog => "fog",
            Knob::Critters => "critters",
            Knob::Density => "density",
            Knob::Height => "height",
            Knob::Speed => "speed",
        }
    }
}

/// Everything a frame is drawn from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    pub place: Place,
    pub view: View,
    pub seed: u64,
    /// Local time in hours, 0..24.
    pub hour: f32,
    /// Phase of the moon, 0..8 (0 new, 4 full).
    pub moon: u8,
    pub knobs: [f32; KNOBS],
    /// The music's energy now, 0..1 (the radio's meter).
    pub energy: f32,
    /// The radio is on.
    pub music: bool,
    /// Where the radio's tuner needle sits, 0..1: each mood its own
    /// station.
    pub station: f32,
    pub bpm: f32,
    /// Just after a section change: the plant perks up.
    pub perk: bool,
}

impl Params {
    pub fn k(&self, k: Knob) -> f32 {
        self.knobs[k as usize]
    }
}

impl Default for Params {
    fn default() -> Self {
        Params {
            place: Place::Bedroom,
            view: View::City,
            seed: 1,
            hour: 14.0,
            moon: 4,
            knobs: [0.0, 1.0, 1.0, 0.4, 0.0, 0.3, 0.0, 0.5, 0.7, 0.7, 0.5],
            energy: 0.0,
            music: false,
            station: 0.5,
            bpm: 80.0,
            perk: false,
        }
    }
}

/// The sun's height and what it makes of the day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    /// −1 (midnight) to 1 (noon).
    pub elev: f32,
    /// 1 by day, 0 by night, smooth at dawn and dusk.
    pub day: f32,
    /// 1 − day.
    pub night: f32,
    /// Near 1 at sunrise and sunset.
    pub dusk: f32,
}

impl Sun {
    pub fn at(hour: f32) -> Sun {
        let elev = ((hour - 6.0) / 12.0 * std::f32::consts::PI).sin();
        let day = smooth(-0.12, 0.22, elev);
        let d = (elev - 0.02) / 0.17;
        Sun {
            elev,
            day,
            night: 1.0 - day,
            dusk: (-(d * d)).exp(),
        }
    }
}

/// What a scene keeps between frames: the radio meter's peaks, and the
/// background (sky, view, mist, the place) as last drawn, with what it
/// was drawn from.
#[derive(Clone, Debug, Default)]
pub struct Memory {
    pub peaks: [f32; 5],
    back: Option<(BackKey, Frame)>,
}

/// What the background is drawn from: if it matches, the last one is
/// copied instead of drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BackKey {
    tick: u64,
    place: Place,
    view: View,
    seed: u64,
    seen: (i32, i32, i32),
    size: (usize, usize),
    knobs: [u8; KNOBS],
    minute: u32,
    moon: u8,
}

/// Ticks per background frame: the train's view passes too fast for
/// less than every tick; elsewhere the sky, the view and the place move
/// slowly enough for 6 frames a second, which halves the cost.
fn back_rate(place: Place) -> u64 {
    if place == Place::Train {
        1
    } else {
        2
    }
}

/// Draw tick `tick` of the scene `p` into `frame`. `seen` is the part of
/// the frame the screen shows (left, top, right), so the props stay in
/// sight. Returns the layout, for taps.
///
/// The background is drawn at `back_rate` and kept in `mem`; the props,
/// the rain and the lamp's light every tick over a copy of it.
pub fn draw(
    p: &Params,
    tick: u64,
    seen: (i32, i32, i32),
    mem: &mut Memory,
    frame: &mut Frame,
) -> Layout {
    let l = Layout::new(p.place, frame.w, frame.h, seen);
    let sun = Sun::at(p.hour);
    let back_tick = tick - tick % back_rate(p.place);
    let key = BackKey {
        tick: back_tick,
        place: p.place,
        view: p.view,
        seed: p.seed,
        seen,
        size: (frame.w, frame.h),
        knobs: p.knobs.map(|k| (k * 100.0).round() as u8),
        minute: (p.hour * 60.0) as u32,
        moon: p.moon,
    };
    match &mut mem.back {
        Some((k, back)) if *k == key => frame.px.copy_from_slice(&back.px),
        cache => {
            background(p, back_tick, &l, &sun, frame);
            *cache = Some((key, frame.clone()));
        }
    }
    let t = seconds(tick);
    if let Some((x0, y0, x1, y1)) = l.win {
        // Rain behind the glass: inside the window, not on its bars or
        // the curtains.
        let glass = move |f: &Frame, x: i32, y: i32| {
            x >= x0
                && x < x1
                && y >= y0
                && y < y1
                && !matches!(
                    draw::get(f, x, y),
                    ink::FRAME | ink::CLOTH | ink::CLOTH_D | ink::WALL
                )
        };
        sky::rain(frame, &l, p, t, Some(&glass));
        sky::drops_on_glass(frame, &l, p, t);
    }
    props::draw(frame, &l, p, t, &sun, mem);
    if !p.place.indoor() {
        sky::rain(frame, &l, p, t, None);
    }
    l
}

/// Seconds for the oscillations at `tick`, wrapping hourly (a jump nobody
/// sees).
fn seconds(tick: u64) -> f32 {
    (tick % (FPS as u64 * 3600)) as f32 / FPS as f32
}

/// The sky, the view, the mist and the place, down to the surface.
fn background(p: &Params, tick: u64, l: &Layout, sun: &Sun, frame: &mut Frame) {
    let t = seconds(tick);
    // The train's scroll counts from the start.
    let scroll = if p.place == Place::Train {
        tick as f64 / FPS * p.k(Knob::Speed) as f64 * 60.0
    } else {
        0.0
    };
    let s = sky::sky(frame, l, p, t, sun);
    sky::clouds(frame, l, p, t);
    sky::critters(frame, l, p, t, sun);
    views::draw(frame, l, p, t, scroll, &s, sun);
    if let Some((x0, y0, x1, y1)) = l.win {
        let clip = |x: i32, y: i32| x >= x0 && x < x1 && y >= y0 && y < y1;
        sky::fog(frame, l, p, t, Some(&clip));
    } else {
        sky::fog(frame, l, p, t, None);
    }
    places::mid(frame, l, p, t);
    places::surface(frame, l, p);
}

/// The moon's phase (0..8, 0 new, 4 full) on `days` since 1970 (UTC).
pub fn moon_phase(days: f64) -> u8 {
    // A new moon on 2000-01-06 18:14 UTC; a synodic month of 29.53 days.
    const NEW: f64 = 10_962.76;
    const MONTH: f64 = 29.530_588;
    let age = (days - NEW).rem_euclid(MONTH) / MONTH;
    ((age * 8.0 + 0.5) as u8) % 8
}

// ---- small helpers shared by the drawing modules ----

pub(crate) fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

pub(crate) fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp01((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

/// A hash of a few integers, 0..1: the same everywhere.
pub(crate) fn hash(v: &[i32]) -> f32 {
    let mut h: u32 = 2_166_136_261;
    for &x in v {
        h ^= (x as u32).wrapping_add(0x9e37_79b9);
        h = (h ^ (h >> 16)).wrapping_mul(0x85eb_ca6b);
        h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
        h ^= h >> 16;
    }
    h as f32 / 4_294_967_296.0
}

/// The seed folded to an `i32` for `hash`.
pub(crate) fn seed32(seed: u64) -> i32 {
    (seed ^ (seed >> 32)) as i32
}

/// Value noise along x, 0..1.
pub(crate) fn noise(x: f32, s: i32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let u = f * f * (3.0 - 2.0 * f);
    let (a, b) = (hash(&[i as i32, s]), hash(&[i as i32 + 1, s]));
    a + (b - a) * u
}

/// Two octaves of `noise`.
pub(crate) fn fbm(x: f32, s: i32) -> f32 {
    noise(x, s) * 0.65 + noise(x * 2.3, s + 9) * 0.35
}

#[cfg(test)]
mod tests;
