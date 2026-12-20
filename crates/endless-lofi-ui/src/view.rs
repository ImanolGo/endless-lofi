//! The pixel scene on its canvas (docs/PLAN2.md U1, U8): the parametric
//! scenes of `stage` run by the clock, the mood and the music, a scene
//! picker, and, with `?debug`, a panel that pins any of a scene's knobs.
//!
//! `PixelScene` draws a frame when the scene moved on a tick (12 a
//! second, `Ticker`), when something it shows changed, or while a fade
//! runs: a mood, place, view or
//! seed crossfades from the last picture. Nothing moves while the music
//! is paused or the platform asks for less motion, and animation frames
//! stop by themselves while the page is hidden.

use dioxus::prelude::*;
use endless_lofi_core::fx::Place as Sound;
use endless_lofi_core::Mood;

use crate::app::HostRef;
use crate::pixels::{Frame, Ticker, FPS};
use crate::stage::auto::{self, Auto, Inputs, Overrides};
use crate::stage::{
    self,
    espresso::{self, Targets},
    Knob, Params, View,
};

/// A scene, as the app and the picker call it: a place of `stage`.
pub type SceneKind = stage::Place;

/// The canvas's element id.
const CANVAS: &str = "pixel-scene";
/// How often a still scene looks for a change (ms).
const STILL_MS: u32 = 250;
/// Rest after each animation frame before asking for the next (ms): a
/// little under a tick, so the page wakes about twice a tick rather than
/// on every display refresh.
const REST_MS: u32 = (1000.0 / FPS) as u32 - 25;
/// How long a mood's colours or a new scene take to fade in (ms).
const FADE_MS: f64 = 1500.0;
/// Ticks the plant perks up for after a section change.
const PERK_TICKS: u64 = 30;

impl SceneKind {
    /// Sleep uses the campsite in the graphical player for every seed.
    pub fn for_mood(mood: Mood, seed: u64) -> SceneKind {
        if mood == Mood::Sleep {
            return SceneKind::Forest;
        }
        match Sound::for_mood(mood, seed) {
            Sound::Room => SceneKind::Bedroom,
            Sound::Train => SceneKind::Train,
            Sound::Beach => SceneKind::Beach,
            Sound::Rooftop => SceneKind::Rooftop,
        }
    }

    /// Let the engine choose its usual ambience except for the campsite
    /// and explicit scene choices. Leaving Sleep clears the override.
    pub fn ambience(choice: Option<Self>, mood: Mood) -> Option<Sound> {
        choice
            .or((mood == Mood::Sleep).then_some(Self::Forest))
            .map(Self::place)
    }

    /// The place whose sound plays as the room tone here: the forest
    /// has the room's crickets.
    pub fn place(self) -> Sound {
        match self {
            SceneKind::Bedroom | SceneKind::Forest => Sound::Room,
            SceneKind::Train => Sound::Train,
            SceneKind::Beach => Sound::Beach,
            SceneKind::Rooftop => Sound::Rooftop,
        }
    }

    /// What its room tone is called on the slider.
    pub fn sound(self) -> &'static str {
        match self.place() {
            Sound::Room => "crickets",
            Sound::Train => "train",
            Sound::Beach => "sea",
            Sound::Rooftop => "city",
        }
    }
}

/// The size of a scene picker thumbnail: a portrait frame, which shows a
/// whole scene (a landscape one leaves room for the panel).
pub const THUMB: (usize, usize) = (360, 464);

/// A still of `kind` for `seed` in `mood`, as RGBA, `THUMB` in size.
pub fn thumbnail(kind: SceneKind, seed: u64, mood: Mood, hour: Option<f32>) -> Vec<u8> {
    let inputs = Inputs {
        mood,
        seed,
        track: 1,
        place: kind,
        hour,
        moon: 4,
        rain: 0.0,
        rms: 0.0,
        bpm: 80.0,
        music: false,
        track_elapsed: 0.0,
        perk: false,
    };
    let p = auto::settled(&inputs, &Overrides::default());
    let mut rgba = Vec::new();
    espresso::render(&p, mood, 40, (THUMB.0 / 2, THUMB.1 / 2), 0, &mut rgba);
    rgba
}

/// The scene picker: "auto" (the mood's scene) and a thumbnail of each
/// place, drawn for this seed and mood. `pick` sets the choice.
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
        let hour = h.local_time().map(|t| t.0);
        for (i, kind) in SceneKind::ALL.into_iter().enumerate() {
            let rgba = thumbnail(kind, s, m, hour);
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

/// A fade under way: what it fades from, and when it started (ms).
struct Fade<T> {
    from: T,
    start: f64,
}

impl<T> Fade<T> {
    /// How far along it is at `now`, eased, or `None` once it is over.
    fn at(&self, now: f64) -> Option<f32> {
        let k = ((now - self.start) / FADE_MS) as f32;
        (k < 1.0).then(|| stage_ease(k.max(0.0)))
    }
}

fn stage_ease(k: f32) -> f32 {
    k * k * (3.0 - 2.0 * k)
}

/// The pixel scene on its canvas. A tap on the sky or the window, the
/// radio, or the lamp, mug or plant calls `on_tap` with the texture whose
/// slider it opens. `debug` pins knobs; `shown` receives the scene drawn
/// (for the debug panel), when given.
#[component]
pub fn PixelScene(
    host: HostRef,
    seed: ReadSignal<u64>,
    mood: ReadSignal<Mood>,
    moving: ReadSignal<bool>,
    bpm: ReadSignal<f32>,
    rms: ReadSignal<f32>,
    /// The rain texture's level (the slider's, else the station's).
    rain: ReadSignal<f32>,
    section: ReadSignal<String>,
    track: ReadSignal<u64>,
    track_elapsed: ReadSignal<f32>,
    /// The listener's pick, or `None` to follow the mood.
    scene: ReadSignal<Option<SceneKind>>,
    /// Show the local time in the corner (C).
    show_clock: ReadSignal<bool>,
    debug: ReadSignal<Overrides>,
    shown: Option<Signal<Option<Params>>>,
    on_tap: EventHandler<usize>,
) -> Element {
    let mut layout = use_hook(|| CopyValue::new(None::<Targets>));
    let tap_host = host.0.clone();
    use_future(move || {
        let host = host.0.clone();
        async move {
            let still = host.reduced_motion();
            let (mut ticker, mut rgba) = (Ticker::default(), Vec::new());
            let mut size = (0, 0);
            let mut auto = Auto::default();
            let mut last_section = String::new();
            let mut perk_end = 0;
            let mut clock = (f64::NEG_INFINITY, None, 4);
            let mut last_now = None::<f64>;
            // What was drawn last: a key of what it showed, the mood, the
            // scene (place, view, seed) and its palette.
            let mut drawn = None;
            let mut last_scene = None;
            let mut scene_fade: Option<Fade<Vec<u8>>> = None;
            loop {
                let now = host.next_frame().await;
                let dt = last_now.map_or(0.0, |l| ((now - l) / 1000.0) as f32);
                last_now = Some(now);
                let moves = moving() && !still;
                if moves {
                    ticker.advance(now);
                } else {
                    ticker.rest();
                }
                // The clock and the moon, looked at once a second.
                if now.is_nan() || now - clock.0 >= 1000.0 {
                    let t = host.local_time();
                    clock = (now, t.map(|t| t.0), t.map_or(4, |t| stage::moon_phase(t.1)));
                }
                let sec = section();
                if sec != last_section {
                    if !last_section.is_empty() {
                        perk_end = ticker.tick + PERK_TICKS;
                    }
                    last_section = sec;
                }
                let m = mood();
                let kind = scene().unwrap_or_else(|| SceneKind::for_mood(m, seed()));
                let inputs = Inputs {
                    mood: m,
                    seed: seed(),
                    track: track(),
                    place: kind,
                    hour: clock.1,
                    moon: clock.2,
                    rain: rain(),
                    rms: rms(),
                    bpm: bpm(),
                    music: moving(),
                    track_elapsed: track_elapsed(),
                    perk: ticker.tick < perk_end,
                };
                let p = auto.step(&inputs, &debug(), dt);
                let (sw, sh) = host.screen(CANVAS);
                let (fresh, panel) = composition(sw, sh);
                let resized = fresh != size;
                if resized {
                    size = fresh;
                    drawn = None;
                    scene_fade = None;
                }
                let this_scene = (p.place, p.view, p.seed, m);
                if last_scene.is_some_and(|s| s != this_scene) && !resized && !rgba.is_empty() {
                    scene_fade = Some(Fade {
                        from: rgba.clone(),
                        start: now,
                    });
                }
                last_scene = Some(this_scene);
                let fading = scene_fade.as_ref().and_then(|f| f.at(now)).is_some();
                // Knobs in 50 steps and the hour in minutes, so a still
                // scene is drawn again only when something shows a change.
                let key = (
                    (panel, sw as u32, sh as u32),
                    p.music,
                    ticker.tick,
                    m,
                    this_scene,
                    p.knobs.map(|k| (k * 50.0).round() as u8),
                    (p.hour * 60.0) as u32,
                    (p.energy * 20.0).round() as u8,
                    p.moon,
                    p.perk,
                    show_clock(),
                );
                if drawn != Some(key) || fading {
                    let l = espresso::render(&p, m, ticker.tick, size, panel, &mut rgba);
                    layout.set(Some(l));
                    if let (true, Some(hour)) = (show_clock(), clock.1) {
                        overlay_clock(&mut rgba, l.w as usize, hour);
                    }
                    let mut out = std::borrow::Cow::Borrowed(&rgba);
                    match scene_fade.as_ref().and_then(|f| f.at(now).map(|k| (f, k))) {
                        Some((f, k)) if f.from.len() == rgba.len() => {
                            out = std::borrow::Cow::Owned(crossfade(&f.from, &rgba, k));
                        }
                        _ => scene_fade = None,
                    }
                    host.present(CANVAS, &out, l.w as u32, l.h as u32);
                    if let Some(mut s) = shown {
                        s.set(Some(p));
                    }
                    drawn = Some(key);
                }
                host.sleep_ms(if moves || fading { REST_MS } else { STILL_MS })
                    .await;
            }
        }
    });
    rsx! {
        canvas {
            id: CANVAS,
            class: "pixels",
            "aria-hidden": "true",
            onclick: move |e| {
                let Some(l) = layout() else { return };
                let (cw, ch) = tap_host.canvas_size(CANVAS);
                if cw <= 0.0 || ch <= 0.0 {
                    return;
                }
                let p = e.element_coordinates();
                let x = (p.x / cw * l.w as f64) as i32;
                let y = (p.y / ch * l.h as f64) as i32;
                if let Some(i) = l.hit(x, y) {
                    on_tap.call(i);
                }
            },
        }
    }
}

/// `a` a fraction `k` of the way to `b`, byte by byte (RGBA).
fn crossfade(a: &[u8], b: &[u8], k: f32) -> Vec<u8> {
    let k = (k * 256.0) as u32;
    a.iter()
        .zip(b)
        .map(|(&x, &y)| ((x as u32 * (256 - k) + y as u32 * k) >> 8) as u8)
        .collect()
}

/// The debug panel (`?debug`): each knob's value as the scene draws it,
/// with a box to pin it to the slider; the view; the hour.
#[component]
pub fn StageDebug(mut pins: Signal<Overrides>, shown: ReadSignal<Option<Params>>) -> Element {
    let p = shown().unwrap_or_default();
    let o = pins();
    rsx! {
        aside { class: "stage-debug",
            h2 { "scene · {p.place.name()} · {p.view.name()}" }
            label { class: "dbg-row",
                span { "view" }
                select {
                    onchange: move |e| {
                        let v = e.value();
                        pins.write().view = View::ALL.into_iter().find(|k| k.name() == v);
                    },
                    option { value: "auto", selected: o.view.is_none(), "auto" }
                    for v in View::ALL {
                        option { key: "{v.name()}", value: "{v.name()}", selected: o.view == Some(v), "{v.name()}" }
                    }
                }
            }
            label { class: "dbg-row",
                span { "hour" }
                input {
                    r#type: "range", min: "0", max: "24", step: "0.1",
                    value: "{p.hour}",
                    oninput: move |e| pins.write().hour = e.value().parse().ok(),
                }
                span { class: "v", "{p.hour:.1}" }
                input {
                    r#type: "checkbox", title: "pin",
                    checked: o.hour.is_some(),
                    onchange: move |e| pins.write().hour = e.checked().then_some(p.hour),
                }
            }
            for k in Knob::ALL {
                label { key: "{k.name()}", class: "dbg-row",
                    span { "{k.name()}" }
                    input {
                        r#type: "range", min: "0", max: "1", step: "0.01",
                        value: "{p.k(k)}",
                        oninput: move |e| pins.write().knobs[k as usize] = e.value().parse().ok(),
                    }
                    span { class: "v", "{p.k(k):.2}" }
                    input {
                        r#type: "checkbox", title: "pin",
                        checked: o.knobs[k as usize].is_some(),
                        onchange: move |e| pins.write().knobs[k as usize] = e.checked().then_some(p.k(k)),
                    }
                }
            }
            p { class: "dim", "energy {p.energy:.2} · moon {p.moon} · ticked boxes are pinned" }
        }
    }
}

/// Reserve room for the controls on wide screens. Keep at least 150
/// composition pixels free for the props even on a small laptop.
fn composition(sw: f64, sh: f64) -> ((usize, usize), usize) {
    let aspect = if sh > 0. {
        (sw / sh).clamp(0.45, 2.4)
    } else {
        16. / 9.
    };
    let fraction = if sw >= 760. && sw > sh { 480. / sw } else { 0. };
    let w = (180. * aspect).max(180.).max(150. / (1. - fraction)).ceil() as usize;
    let h = (w as f64 / aspect).round() as usize;
    ((w, h), (fraction * w as f64).floor() as usize)
}

fn overlay_clock(out: &mut [u8], w: usize, hour: f32) {
    let mut f = Frame::new(crate::clock::WIDTH as usize + 1, 6);
    crate::clock::draw(&mut f, hour, 0, 0);
    for (i, &ink) in f.px.iter().enumerate() {
        if ink == 0 {
            continue;
        }
        let value = if ink == stage::ink::STEAM { 240 } else { 26 };
        let x = w - 2 * f.w - 16 + (i % f.w) * 2;
        let y = 12 + i / f.w * 2;
        for offset in [0, 1, w, w + 1] {
            let start = (y * w + x + offset) * 4;
            out[start..start + 3].fill(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_card_leaves_space_for_every_radio() {
        for (sw, sh) in [
            (760., 520.),
            (960., 640.),
            (1280., 720.),
            (412., 531.),
            (3840., 1080.),
        ] {
            let ((w, h), panel) = composition(sw, sh);
            assert!(w - panel >= 150);
            assert!(h >= 180);
            if sw >= 760. {
                assert!((panel + 1) as f64 * sw / w as f64 >= 480.);
            }
        }
    }

    #[test]
    fn each_scene_has_its_own_thumbnail() {
        let thumbs: Vec<Vec<u8>> = SceneKind::ALL
            .iter()
            .map(|&k| thumbnail(k, 3, Mood::Relax, Some(21.0)))
            .collect();
        for (k, t) in SceneKind::ALL.iter().zip(&thumbs) {
            assert_eq!(t.len(), THUMB.0 * THUMB.1 * 4, "{k:?}");
            assert!(t.chunks(4).any(|p| p != &t[..4]), "{k:?}");
        }
        for i in 0..thumbs.len() {
            for j in i + 1..thumbs.len() {
                assert_ne!(thumbs[i], thumbs[j]);
            }
        }
        assert_eq!(
            thumbnail(SceneKind::Beach, 3, Mood::Relax, Some(21.0)),
            thumbs[3]
        );
    }

    #[test]
    fn scenes_and_their_room_tones_agree() {
        for m in Mood::ALL {
            for seed in 0..4 {
                let k = SceneKind::for_mood(m, seed);
                let sound =
                    SceneKind::ambience(None, m).unwrap_or_else(|| Sound::for_mood(m, seed));
                assert_eq!(k.place(), sound);
                assert_eq!(k == SceneKind::Forest, m == Mood::Sleep);
                assert_eq!(
                    SceneKind::ambience(Some(SceneKind::Train), m),
                    Some(Sound::Train)
                );
            }
        }
        assert_eq!(SceneKind::Forest.sound(), "crickets");
    }

    #[test]
    fn a_crossfade_runs_from_one_picture_to_the_other() {
        let (a, b) = ([0u8, 100, 255, 255], [200u8, 100, 0, 255]);
        assert_eq!(crossfade(&a, &b, 0.0), a);
        assert_eq!(crossfade(&a, &b, 0.5), [100, 100, 127, 255]);
        let f = Fade {
            from: (),
            start: 0.0,
        };
        assert_eq!(f.at(0.0), Some(0.0));
        assert!(f.at(FADE_MS / 2.0).is_some_and(|k| (k - 0.5).abs() < 1e-6));
        assert_eq!(f.at(FADE_MS), None);
    }
}
