//! The first scene on the pixel renderer (docs/PLAN2.md U1): the view out
//! of the window. The room around it is `room.rs` (U2). Three layers made once per seed (far hills,
//! mid buildings with lit windows, near roofs) drift a pixel every 4, 2
//! and 1 seconds; lit windows twinkle by palette cycling; the mood is the
//! palette alone.
//!
//! `PixelScene` runs it: a frame is drawn only when the scene moved on a
//! tick (12 a second, `Ticker`) or the mood or seed changed, and nothing
//! moves while the music is paused or the platform asks for less motion.
//! Animation frames stop by themselves while the page is hidden.

use dioxus::prelude::*;
use endless_lofi_core::fx::Place;
use endless_lofi_core::Mood;

use crate::app::HostRef;
use crate::beach::{self, Beach};
use crate::pixels::{Frame, Lcg, Palette, Rgb, Strip, Ticker, COLOURS, FPS, W};
use crate::rooftop::{self, Rooftop};
use crate::room::{self, moon_phase, Light, Room};
use crate::train::{self, Train};

/// The canvas's element id.
const CANVAS: &str = "pixel-scene";
/// How often a still scene looks for a new mood or seed (ms).
const STILL_MS: u32 = 250;
/// Rest after each animation frame before asking for the next (ms): a
/// little under a tick, so the page wakes about twice a tick rather than
/// on every display refresh.
const REST_MS: u32 = (1000.0 / FPS) as u32 - 25;

/// The scenes on the pixel renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneKind {
    Room,
    Train,
    Beach,
    Rooftop,
}

impl SceneKind {
    pub const ALL: [SceneKind; 4] = [
        SceneKind::Room,
        SceneKind::Train,
        SceneKind::Beach,
        SceneKind::Rooftop,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SceneKind::Room => "room",
            SceneKind::Train => "night train",
            SceneKind::Beach => "beach",
            SceneKind::Rooftop => "rooftop",
        }
    }

    /// The scene a mood shows when the listener hasn't picked one: the
    /// night train for focus, the beach for relax, one of the two for
    /// sleep (by the seed), the rooftop for energize, the room for work.
    pub fn for_mood(mood: Mood, seed: u64) -> SceneKind {
        // The engine's place for the mood, so the picture and the room
        // tone agree.
        match Place::for_mood(mood, seed) {
            Place::Room => SceneKind::Room,
            Place::Train => SceneKind::Train,
            Place::Beach => SceneKind::Beach,
            Place::Rooftop => SceneKind::Rooftop,
        }
    }

    /// The place whose sound plays as the room tone in this scene.
    pub fn place(self) -> Place {
        match self {
            SceneKind::Room => Place::Room,
            SceneKind::Train => Place::Train,
            SceneKind::Beach => Place::Beach,
            SceneKind::Rooftop => Place::Rooftop,
        }
    }

    /// What its room tone is called on the slider.
    pub fn sound(self) -> &'static str {
        match self {
            SceneKind::Room => "crickets",
            SceneKind::Train => "train",
            SceneKind::Beach => "sea",
            SceneKind::Rooftop => "city",
        }
    }

    /// The scene's palette.
    pub fn palette(self, mood: Mood, tick: u64, light: &Light) -> crate::pixels::Palette {
        match self {
            SceneKind::Beach => beach::palette(mood, tick, light),
            _ => room::palette(mood, tick, light),
        }
    }

    /// What a tap at frame pixel (`x`, `y`) of a `w` × `h` frame opens.
    pub fn hit(self, w: usize, h: usize, x: i32, y: i32) -> Option<usize> {
        match self {
            SceneKind::Room => room::Layout::new(w, h).hit(x, y),
            SceneKind::Train => train::Layout::new(w, h).hit(x, y),
            SceneKind::Beach => beach::Layout::new(w, h).hit(x, y),
            SceneKind::Rooftop => rooftop::Layout::new(w, h).hit(x, y),
        }
    }
}

/// The size of a scene picker thumbnail: the portrait layout, which shows
/// a whole scene (the landscape one leaves room for the panel).
pub const THUMB: (usize, usize) = (180, 232);

impl SceneKind {
    /// A still of the scene for `seed` in `mood`, as RGBA, `THUMB` in size.
    pub fn thumbnail(self, seed: u64, mood: Mood, light: &Light) -> Vec<u8> {
        let mut frame = Frame::new(THUMB.0, THUMB.1);
        let mut scenes = Scenes {
            seed,
            room: None,
            train: None,
            beach: None,
            rooftop: None,
        };
        // A moment into the scene, so the loops are under way.
        let tick = 40;
        scenes.draw(self, tick, mood, light, &mut frame);
        let mut rgba = Vec::new();
        frame.rgba(&self.palette(mood, tick, light), &mut rgba);
        rgba
    }
}

/// The scene picker (docs/PLAN2.md U4–U6): "auto" (the mood's scene) and
/// a thumbnail of each scene, drawn by the same renderer for this seed and
/// mood. `pick` sets the choice.
#[component]
pub fn ScenePicker(
    host: HostRef,
    seed: ReadSignal<u64>,
    mood: ReadSignal<Mood>,
    scene: ReadSignal<Option<SceneKind>>,
    pick: EventHandler<Option<SceneKind>>,
) -> Element {
    let h = host.0.clone();
    use_effect(move || {
        let (s, m) = (seed(), mood());
        let light = Light {
            hour: h.local_time().map(|t| t.0),
            moon: h.local_time().map_or(4, |t| moon_phase(t.1)),
            textures: [0.0; 3],
            bpm: 80.0,
            glow: 1,
            tunnel: false,
            perk: false,
        };
        for (i, kind) in SceneKind::ALL.into_iter().enumerate() {
            let rgba = kind.thumbnail(s, m, &light);
            h.paint(&format!("thumb-{i}"), &rgba, THUMB.0 as u32, THUMB.1 as u32);
        }
    });
    let auto = SceneKind::for_mood(mood(), seed());
    rsx! {
        div { class: "scenes", role: "group", "aria-label": "Scene",
            button {
                class: if scene().is_none() { "chip small on" } else { "chip small" },
                "aria-pressed": "{scene().is_none()}",
                title: "Follow the mood: {auto.name()} now (S cycles the scenes)",
                onclick: move |_| pick.call(None),
                "auto"
            }
            for (i, kind) in SceneKind::ALL.into_iter().enumerate() {
                button {
                    key: "{kind.name()}",
                    class: if scene() == Some(kind) { "thumb on" } else { "thumb" },
                    "aria-pressed": "{scene() == Some(kind)}",
                    "aria-label": "{kind.name()}",
                    title: "{kind.name()}",
                    onclick: move |_| pick.call(Some(kind)),
                    canvas { id: "thumb-{i}", width: "{THUMB.0}", height: "{THUMB.1}" }
                    span { "{kind.name()}" }
                }
            }
        }
    }
}

/// One seed's scenes, each made when first shown.
struct Scenes {
    seed: u64,
    room: Option<Room>,
    train: Option<Train>,
    beach: Option<Beach>,
    rooftop: Option<Rooftop>,
}

impl Scenes {
    fn draw(&mut self, kind: SceneKind, tick: u64, mood: Mood, light: &Light, frame: &mut Frame) {
        let seed = self.seed;
        match kind {
            SceneKind::Room => self
                .room
                .get_or_insert_with(|| Room::new(seed))
                .draw(tick, mood, light, frame),
            SceneKind::Train => self
                .train
                .get_or_insert_with(|| Train::new(seed))
                .draw(tick, mood, light, frame),
            SceneKind::Beach => self
                .beach
                .get_or_insert_with(|| Beach::new(seed))
                .draw(tick, mood, light, frame),
            SceneKind::Rooftop => self
                .rooftop
                .get_or_insert_with(|| Rooftop::new(seed))
                .draw(tick, mood, light, frame),
        }
    }
}

/// Ticks a tunnel lasts after a section change.
const TUNNEL_TICKS: u64 = 30;

/// The pixel scene on its canvas: the room (`room.rs`) around the view.
/// A tap on the window, the tape deck or the lamp calls `on_tap` with the
/// texture whose slider it opens.
#[component]
pub fn PixelScene(
    host: HostRef,
    seed: ReadSignal<u64>,
    mood: ReadSignal<Mood>,
    moving: ReadSignal<bool>,
    bpm: ReadSignal<f32>,
    rms: ReadSignal<f32>,
    textures: ReadSignal<[f32; 3]>,
    section: ReadSignal<String>,
    /// The listener's pick, or `None` to follow the mood.
    scene: ReadSignal<Option<SceneKind>>,
    /// Show the local time in the corner (C).
    show_clock: ReadSignal<bool>,
    on_tap: EventHandler<usize>,
) -> Element {
    let mut size = use_hook(|| CopyValue::new((W, crate::pixels::H)));
    let tap_host = host.0.clone();
    use_future(move || {
        let host = host.0.clone();
        async move {
            let still = host.reduced_motion();
            let (mut ticker, mut rgba) = (Ticker::default(), Vec::new());
            let mut frame = Frame::default();
            let mut scenes: Option<Scenes> = None;
            // The section seen last, and the tick its tunnel ends.
            let mut last_section = String::new();
            let mut tunnel_end = 0;
            let mut shown = None;
            let mut clock = (f64::NEG_INFINITY, None, 4);
            loop {
                let now = host.next_frame().await;
                let moves = moving() && !still;
                if moves {
                    ticker.advance(now);
                } else {
                    ticker.rest();
                }
                // The clock and the moon, looked at once a second.
                if now.is_nan() || now - clock.0 >= 1000.0 {
                    let t = host.local_time();
                    clock = (now, t.map(|t| t.0), t.map_or(4, |t| moon_phase(t.1)));
                }
                let sec = section();
                if sec != last_section {
                    if !last_section.is_empty() {
                        tunnel_end = ticker.tick + TUNNEL_TICKS;
                    }
                    last_section = sec;
                }
                let kind = scene().unwrap_or_else(|| SceneKind::for_mood(mood(), seed()));
                let light = Light {
                    hour: clock.1,
                    moon: clock.2,
                    textures: textures(),
                    bpm: bpm(),
                    glow: if moving() { Light::glow_for(rms()) } else { 0 },
                    tunnel: kind == SceneKind::Train && ticker.tick < tunnel_end,
                    perk: ticker.tick < tunnel_end,
                };
                let (s, m, t) = (seed(), mood(), ticker.tick);
                let (sw, sh) = host.screen(CANVAS);
                let fresh = Frame::for_screen(sw, sh);
                if (fresh.w, fresh.h) != (frame.w, frame.h) {
                    frame = fresh;
                    size.set((frame.w, frame.h));
                    shown = None;
                }
                if scenes.as_ref().map(|r| r.seed) != Some(s) {
                    scenes = Some(Scenes {
                        seed: s,
                        room: None,
                        train: None,
                        beach: None,
                        rooftop: None,
                    });
                }
                // Levels in 20 steps and the hour in minutes, so a frame is
                // drawn only when something shows a change.
                let key = (
                    s,
                    m,
                    t,
                    light.textures.map(|l| (l * 20.0).round() as u8),
                    light.glow,
                    light.hour.map(|h| (h * 60.0) as u32),
                    light.moon,
                    kind,
                    light.tunnel,
                    light.perk,
                    show_clock(),
                );
                if shown != Some(key) {
                    if let Some(sc) = &mut scenes {
                        sc.draw(kind, t, m, &light, &mut frame);
                    }
                    if let (true, Some(hour)) = (show_clock(), light.hour) {
                        // In the top-right corner of what the screen shows:
                        // the canvas covers its box, centred and resting on
                        // its bottom, so its top and sides may be cut off.
                        let (cw, ch) = host.canvas_size(CANVAS);
                        let (left, top, right) = visible(frame.w, frame.h, (cw, ch), (sw, sh));
                        let x = right - crate::clock::WIDTH - 8;
                        crate::clock::draw(&mut frame, hour, x.max(left), top + 6);
                    }
                    frame.rgba(&kind.palette(m, t, &light), &mut rgba);
                    host.present(CANVAS, &rgba, frame.w as u32, frame.h as u32);
                    shown = Some(key);
                }
                host.sleep_ms(if moves { REST_MS } else { STILL_MS }).await;
            }
        }
    });
    rsx! {
        canvas {
            id: CANVAS,
            class: "pixels",
            "aria-hidden": "true",
            onclick: move |e| {
                let (w, h) = size();
                let (cw, ch) = tap_host.canvas_size(CANVAS);
                if cw <= 0.0 || ch <= 0.0 {
                    return;
                }
                let p = e.element_coordinates();
                let x = (p.x / cw * w as f64) as i32;
                let y = (p.y / ch * h as f64) as i32;
                let kind = scene().unwrap_or_else(|| SceneKind::for_mood(mood(), seed()));
                if let Some(i) = kind.hit(w, h, x, y) {
                    on_tap.call(i);
                }
            },
        }
    }
}

/// The part of a `w` × `h` frame a canvas shown at `canvas` (CSS pixels)
/// lets the screen see in a `screen`-sized box: centred across, resting on
/// the bottom. Its left, top and right edges in frame pixels; the whole
/// frame when the sizes aren't known yet.
fn visible(w: usize, h: usize, canvas: (f64, f64), screen: (f64, f64)) -> (i32, i32, i32) {
    let ((cw, ch), (sw, sh)) = (canvas, screen);
    if cw <= 0.0 || ch <= 0.0 || sw <= 0.0 || sh <= 0.0 {
        return (0, 0, w as i32);
    }
    let seen_w = (sw / cw * w as f64).min(w as f64);
    let seen_h = (sh / ch * h as f64).min(h as f64);
    let left = ((w as f64 - seen_w) / 2.0).ceil() as i32;
    let top = (h as f64 - seen_h).ceil() as i32;
    (left, top, left + seen_w.floor() as i32)
}

/// Palette indices.
const SKY: u8 = 1; // 1..=4, top to horizon
pub(crate) const HILLS: u8 = 5;
pub(crate) const MID: u8 = 6;
const MID_EDGE: u8 = 7;
pub(crate) const NEAR: u8 = 8;
pub(crate) const NEAR_EDGE: u8 = 9;
pub(crate) const DARK_WINDOW: u8 = 10;
/// Lit windows: entries `LIT..LIT + LIT_N` cycle, one of them dimmer.
pub(crate) const LIT: u8 = 20;
pub(crate) const LIT_N: u8 = 5;

/// Sky bands' lower edges, in rows above the bottom of the frame (the
/// last reaches the bottom): the layers stand on the bottom edge, so a
/// portrait frame shows more sky.
const BANDS: [usize; 4] = [120, 80, 50, 0];
/// Ticks per pixel of drift for the far, mid and near layers (12 ticks a
/// second): 4 s, 2 s and 1 s.
const DRIFT: [u64; 3] = [48, 24, 12];
/// Ticks per step of the windows' twinkle.
const TWINKLE: u64 = 18;

/// The view for one seed: its layers, made once.
pub struct View {
    hills: Strip,
    mid: Strip,
    near: Strip,
}

impl View {
    pub fn new(seed: u64) -> View {
        let mut rng = Lcg(seed ^ 0x0b5e_55ed);
        View {
            hills: hills(&mut rng),
            mid: buildings(&mut rng),
            near: roofs(&mut rng),
        }
    }

    /// Draw scene tick `tick` into `frame` (indices only: the palette is
    /// applied apart, by `palette`).
    pub fn draw(&self, tick: u64, frame: &mut Frame) {
        self.draw_sky(frame);
        self.draw_layers(tick, frame);
    }

    /// The sky's bands alone (things in the sky go between the two).
    pub fn draw_sky(&self, frame: &mut Frame) {
        View::sky_bands(frame);
    }

    /// The sky's four bands, standing on the frame's bottom edge.
    pub fn sky_bands(frame: &mut Frame) {
        let h = frame.h;
        let mut top = 0;
        for (i, &above) in BANDS.iter().enumerate() {
            let bottom = h.saturating_sub(above);
            frame.rows(top, bottom, SKY + i as u8);
            top = bottom;
        }
    }

    /// The three layers, standing on the frame's bottom edge.
    pub fn draw_layers(&self, tick: u64, frame: &mut Frame) {
        let h = frame.h;
        let at = |layer: usize| -((tick / DRIFT[layer]) as i32);
        for (layer, strip) in [&self.hills, &self.mid, &self.near].into_iter().enumerate() {
            frame.blit(strip, at(layer), h as i32 - strip.h as i32, true);
        }
    }
}

/// The mood's palette at `tick`: the colours of the room's window
/// (`style.css`), its lit windows twinkling.
pub fn palette(mood: Mood, tick: u64) -> Palette {
    let [s1, s2, s3, s4, wall, frame, lamp] = colours(mood);
    let mut p = Palette([wall; COLOURS]);
    for (i, c) in [s1, s2, s3, s4].into_iter().enumerate() {
        p.0[SKY as usize + i] = c;
    }
    // Farther is closer to the sky; nearer is closer to the room.
    p.0[HILLS as usize] = s3.mix(wall, 0.45);
    p.0[MID as usize] = s2.mix(wall, 0.7);
    p.0[MID_EDGE as usize] = s3.mix(wall, 0.55);
    p.0[NEAR as usize] = wall.mix(Rgb(0, 0, 0), 0.25);
    p.0[NEAR_EDGE as usize] = frame;
    p.0[DARK_WINDOW as usize] = s1.mix(wall, 0.8);
    for i in 0..LIT_N as usize {
        let dim = if i == 2 { 0.55 } else { 0.1 * i as f32 };
        p.0[LIT as usize + i] = lamp.mix(p.0[MID as usize], dim);
    }
    p.cycled(
        LIT as usize,
        (LIT + LIT_N) as usize,
        (tick / TWINKLE) as usize,
    )
}

/// The mood's sky (four bands), wall, window frame and lamp colours: the
/// room's in `style.css`.
fn colours(mood: Mood) -> [Rgb; 7] {
    match mood {
        Mood::Focus => [
            0x2b3a67, 0x3f5a8c, 0x6b7fae, 0xd9a07a, 0x232a3d, 0x3a4360, 0xf2c77a,
        ],
        Mood::Work => [
            0x6fa6d6, 0x93c0e3, 0xc4dcec, 0xf1e4c4, 0x3a3631, 0x5c554c, 0xfff0c8,
        ],
        Mood::Energize => [
            0x4f2a6e, 0xa43e7e, 0xe0607a, 0xf8a35b, 0x2e1d33, 0x4d3058, 0xffd27a,
        ],
        Mood::Relax => [
            0x22423f, 0x3f6f63, 0x7fa58a, 0xd3be8b, 0x1f2b28, 0x34473f, 0xf0d08a,
        ],
        Mood::Sleep => [
            0x070a22, 0x0f1638, 0x19224d, 0x27325e, 0x121528, 0x232845, 0xc9a86a,
        ],
    }
    .map(Rgb::hex)
}

/// The mood's wall, window frame and lamp colours.
pub fn room_colours(mood: Mood) -> [Rgb; 3] {
    let c = colours(mood);
    [c[4], c[5], c[6]]
}

/// Rolling hills, two frames wide so the drift wraps seamlessly: heights
/// every 40 pixels, joined by a smoothstep in integers (no floating point,
/// so every platform draws the same pixels).
pub(crate) fn hills(rng: &mut Lcg) -> Strip {
    const STEP: usize = 40;
    let mut s = Strip::new(2 * W, 110);
    let n = s.w / STEP;
    let tops: Vec<i32> = (0..n).map(|_| 14 + rng.below(34) as i32).collect();
    for x in 0..s.w {
        let (k, t) = (x / STEP, (x % STEP) as i32);
        let (a, b) = (tops[k], tops[(k + 1) % n]);
        // 3t² − 2t³ over 0..STEP, in STEP³ units.
        let d = STEP as i32;
        let ease = t * t * (3 * d - 2 * t);
        let y = a + (b - a) * ease / (d * d * d);
        s.rect(x as i32, y, 1, 110, HILLS);
    }
    s
}

/// A skyline with lit windows, two frames wide.
pub(crate) fn buildings(rng: &mut Lcg) -> Strip {
    let mut s = Strip::new(2 * W, 90);
    let mut x = 0;
    while x < s.w as i32 {
        let w = (14 + rng.below(22) as i32).min(s.w as i32 - x);
        let h = 30 + rng.below(56) as i32;
        let top = s.h as i32 - h;
        s.rect(x, top, w, h, MID);
        s.rect(x, top, w, 1, MID_EDGE);
        for wy in (top + 4..s.h as i32 - 2).step_by(5) {
            for wx in (x + 3..x + w - 3).step_by(4) {
                let c = match rng.below(9) {
                    0..=1 => LIT + rng.below(LIT_N as u32) as u8,
                    2..=5 => DARK_WINDOW,
                    _ => continue,
                };
                s.rect(wx, wy, 2, 2, c);
            }
        }
        x += w + rng.below(4) as i32;
    }
    s
}

/// Near roofs: low, dark shapes along the bottom, two frames wide.
pub(crate) fn roofs(rng: &mut Lcg) -> Strip {
    let mut s = Strip::new(2 * W, 34);
    let mut x = 0;
    while x < s.w as i32 {
        let w = (30 + rng.below(50) as i32).min(s.w as i32 - x);
        let h = 10 + rng.below(20) as i32;
        let top = s.h as i32 - h;
        s.rect(x, top, w, h, NEAR);
        s.rect(x, top, w, 1, NEAR_EDGE);
        if rng.below(3) == 0 {
            // A chimney.
            let cx = x + 4 + rng.below((w - 8).max(1) as u32) as i32;
            s.rect(cx, top - 6, 4, 6, NEAR);
            s.rect(cx, top - 6, 4, 1, NEAR_EDGE);
        }
        x += w;
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(seed: u64, tick: u64) -> Frame {
        let mut f = Frame::default();
        View::new(seed).draw(tick, &mut f);
        f
    }

    /// Golden: the same seed and tick draw the same picture on every
    /// platform. If a change to the scene is meant, update the hashes.
    #[test]
    fn the_view_is_the_same_everywhere() {
        let hashes: Vec<u64> = [(1, 0), (1, 600), (42, 0)]
            .iter()
            .map(|&(s, t)| frame(s, t).hash())
            .collect();
        assert_eq!(hashes, GOLDEN);
    }

    const GOLDEN: [u64; 3] = [
        4_062_227_817_453_100_698,
        15_512_607_595_727_653_119,
        6_958_355_820_034_730_599,
    ];

    #[test]
    fn seeds_differ_and_the_layers_drift() {
        assert_ne!(frame(1, 0), frame(2, 0));
        // Within the slowest layer's period nothing moves; past it, the
        // picture does, and it wraps without a seam (two frames' drift of
        // the near layer brings it back).
        assert_eq!(frame(1, 0), frame(1, DRIFT[2] - 1));
        assert_ne!(frame(1, 0), frame(1, DRIFT[2]));
        let lcm = DRIFT[0] * 2 * W as u64;
        assert_eq!(frame(1, 0), frame(1, lcm));
    }

    #[test]
    fn portrait_frames_show_more_sky_over_the_same_town() {
        let mut tall = Frame::for_screen(9.0, 16.0);
        View::new(1).draw(0, &mut tall);
        let wide = frame(1, 0);
        // The bottom rows hold the same layers, cropped to the narrower
        // frame.
        for y in 0..100 {
            let (a, b) = (tall.h - 1 - y, wide.h - 1 - y);
            assert_eq!(
                &tall.px[a * tall.w..(a + 1) * tall.w],
                &wide.px[b * W..b * W + tall.w]
            );
        }
        assert_eq!(tall.px[0], SKY);
    }

    #[test]
    fn the_visible_part_is_what_the_box_shows() {
        // Unknown sizes: the whole frame.
        assert_eq!(visible(180, 400, (0.0, 0.0), (400.0, 900.0)), (0, 0, 180));
        // A 180 × 400 frame shown at 3× (540 × 1200) in a 400 × 900 box:
        // 70 frame pixels cut off each side, 100 off the top.
        assert_eq!(
            visible(180, 400, (540.0, 1200.0), (400.0, 900.0)),
            (24, 100, 157)
        );
        // A box bigger than the canvas sees all of it.
        assert_eq!(
            visible(180, 400, (180.0, 400.0), (300.0, 500.0)),
            (0, 0, 180)
        );
    }

    #[test]
    fn each_scene_has_its_own_thumbnail() {
        let light = Light {
            hour: Some(21.0),
            moon: 4,
            textures: [0.0; 3],
            bpm: 80.0,
            glow: 1,
            tunnel: false,
            perk: false,
        };
        let thumbs: Vec<Vec<u8>> = SceneKind::ALL
            .iter()
            .map(|k| k.thumbnail(3, Mood::Relax, &light))
            .collect();
        for (k, t) in SceneKind::ALL.iter().zip(&thumbs) {
            assert_eq!(t.len(), THUMB.0 * THUMB.1 * 4, "{k:?}");
            // Not one flat colour.
            assert!(t.chunks(4).any(|p| p != &t[..4]), "{k:?}");
        }
        for i in 0..thumbs.len() {
            for j in i + 1..thumbs.len() {
                assert_ne!(thumbs[i], thumbs[j]);
            }
        }
        // The same seed and mood, the same still.
        assert_eq!(
            SceneKind::Beach.thumbnail(3, Mood::Relax, &light),
            thumbs[2]
        );
    }

    #[test]
    fn moods_are_palettes() {
        let f = frame(3, 100);
        let mut rgba = [Vec::new(), Vec::new()];
        f.rgba(&palette(Mood::Focus, 100), &mut rgba[0]);
        f.rgba(&palette(Mood::Sleep, 100), &mut rgba[1]);
        assert_ne!(rgba[0], rgba[1]);
        // Twinkling changes colours, never the picture.
        assert_ne!(palette(Mood::Focus, 0), palette(Mood::Focus, TWINKLE));
        assert!(f.px.iter().any(|&i| (LIT..LIT + LIT_N).contains(&i)));
    }
}
