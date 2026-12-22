//! The one screen (docs/PLAN.md section 5): play, five moods, the scene, a
//! now-playing line, the seed and its share link, a sleep timer, and a
//! drawer with the texture sliders and the volume.
//!
//! Every action goes through `Ui::act`, whether it comes from a tap, a key,
//! media controls or the engine, so they all behave the same. The platform
//! is behind `Host`.

use std::rc::Rc;

use dioxus::prelude::*;
use endless_lofi_core::fx::Texture;
use endless_lofi_core::{Command, Mood, ReplayVersion};
use futures_channel::mpsc::UnboundedReceiver;
use futures_util::StreamExt;

use crate::host::{Event, Host, Sound};
use crate::link::{Link, MAX_TEXTURE, TEXTURE_KEYS};
use crate::scene::Scene;
use crate::stage::auto::Overrides;
use crate::status::{clock, Status};
use crate::tapes;
use crate::view::{PixelScene, SceneKind, ScenePicker, StageDebug};

/// The platform, as the root component's prop. Equal when it is the same
/// host.
#[derive(Clone)]
pub struct HostRef(pub Rc<dyn Host>);

impl PartialEq for HostRef {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Sleep timer choices (minutes), and how long the fade at its end lasts.
const SLEEP_MINUTES: [u32; 3] = [15, 30, 60];
const SLEEP_FADE_S: f32 = 45.0;
/// Wait this long after a pause before stopping the audio clock, so the
/// engine's 0.3 s fade is heard.
const SUSPEND_AFTER_MS: u32 = 500;
/// In zen mode, the controls fade after this many seconds without input
/// while the music plays, and come back on any (PLAN2 U3).
const ZEN_AFTER_S: u32 = 8;
/// What a texture key (R, H, T) turns a silent texture up to.
const TEXTURE_KEY_LEVEL: f32 = 0.5;

#[derive(Clone, Debug, PartialEq)]
enum Phase {
    /// Before the first tap on play.
    Idle,
    Starting,
    Running,
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    /// The play button, Space, and the media keys' play/pause.
    Toggle,
    Play,
    Pause,
    Skip,
    Mood(Mood),
    NewSeed,
    /// Minutes, or `None` to cancel.
    Sleep(Option<u32>),
    /// A texture's level, or `None` to hand it back to the mood.
    Texture(usize, Option<f32>),
    /// Volume in percent.
    Volume(u32),
    Share,
    /// Zen mode on or off (Z).
    Zen,
    /// Full screen on or off (F), with the screen kept awake in it.
    FullScreen,
    /// A texture's key (R, H, T): silence it if it is heard, otherwise
    /// give it back to the mood, or turn it up if the mood has it off.
    TextureKey(usize),
    /// The next scene (S): follow the mood, then each scene in turn.
    Scene,
    /// A scene from the picker, or `None` to follow the mood.
    PickScene(Option<SceneKind>),
    /// The clock in the scene on or off (C).
    Clock,
    /// Keep what plays as a tape on the shelf.
    KeepTape,
    /// Play a tape from the shelf, or take it off.
    PlayTape(usize),
    DropTape(usize),
}

/// Shows a short notice for a while; none for an empty one.
async fn show_notice(
    host: Rc<dyn Host>,
    mut notice: Signal<Option<&'static str>>,
    done: &'static str,
) {
    if !done.is_empty() {
        notice.set(Some(done));
        host.sleep_ms(2500).await;
        notice.set(None);
    }
}

/// The screen's state. Every field is a `Copy` handle, so `Ui` is too.
#[derive(Clone, Copy)]
struct Ui {
    link: Signal<Link>,
    phase: Signal<Phase>,
    /// The user's intent: false from a pause until the next play.
    playing: Signal<bool>,
    status: Signal<Option<Status>>,
    sleep: Signal<Option<u32>>,
    volume: Signal<u32>,
    notice: Signal<Option<&'static str>>,
    audio: Signal<Option<Rc<dyn Sound>>>,
    host: Signal<HostRef>,
    events: Coroutine<Event>,
    /// Zen mode, and whether its controls have faded.
    zen: Signal<bool>,
    faded: Signal<bool>,
    /// The scene the listener picked, or `None` to follow the mood.
    scene: Signal<Option<SceneKind>>,
    /// Whether every track since the seed began was in the mood playing
    /// now: then this track can be saved (`Command::SetTrack` composes the
    /// seed's tracks in one mood). A mood change ends it until a new seed.
    one_mood: Signal<bool>,
    /// The clock in the scene's corner.
    show_clock: Signal<bool>,
    /// The tapes on the shelf, or `None` where the host keeps none.
    tapes: Signal<Option<Vec<Link>>>,
    /// Seconds since the last input: no signal, so pointer moves don't
    /// redraw anything.
    quiet: CopyValue<u32>,
}

impl Ui {
    fn send(&self, command: Command) {
        if let Some(a) = self.audio.peek().as_ref() {
            a.send(command);
        }
    }

    fn host(&self) -> Rc<dyn Host> {
        self.host.peek().0.clone()
    }

    fn running(&self) -> bool {
        *self.phase.peek() == Phase::Running
    }

    /// Any input: the controls come back, and the zen count starts over.
    fn wake(mut self) {
        self.quiet.set(0);
        if *self.faded.peek() {
            self.faded.set(false);
        }
    }

    /// A second without input: in zen mode, fade the controls once enough
    /// have passed while the music plays.
    fn quiet_second(mut self) {
        let q = *self.quiet.peek() + 1;
        self.quiet.set(q);
        let fade = *self.zen.peek() && *self.playing.peek() && self.running() && q >= ZEN_AFTER_S;
        if fade && !*self.faded.peek() {
            self.faded.set(true);
        }
    }

    /// The level texture `i` plays at: the user's, or the mood's.
    fn texture_level(&self, i: usize) -> f32 {
        self.link.peek().textures[i]
            .or_else(|| self.status.peek().as_ref().map(|s| s.textures[i]))
            .unwrap_or(0.0)
    }

    fn scene_command(&self) -> Command {
        Command::SetPlace(SceneKind::ambience(
            *self.scene.peek(),
            self.link.peek().mood,
        ))
    }

    fn act(mut self, action: Action) {
        match action {
            Action::Toggle => {
                if *self.playing.peek() && self.running() {
                    self.act(Action::Pause)
                } else {
                    self.act(Action::Play)
                }
            }
            Action::Play => {
                // Bound first: a temporary in a `match` scrutinee would keep
                // the signal borrowed through the arms, and `start` writes it.
                let phase = self.phase.peek().clone();
                self.play(phase)
            }
            Action::Pause => {
                if self.running() && *self.playing.peek() {
                    self.send(Command::Pause);
                    self.playing.set(false);
                    self.suspend_later();
                }
            }
            Action::Skip => self.send(Command::Skip),
            Action::Mood(mood) => {
                if mood != self.link.peek().mood {
                    self.one_mood.set(false);
                    self.link.write().track = None;
                }
                self.link.write().mood = mood;
                self.send(Command::SetMood(mood));
                self.send(self.scene_command());
                self.save_link();
            }
            Action::NewSeed => {
                let seed = self.host().random_seed();
                self.link.write().seed = Some(seed);
                self.link.write().track = None;
                self.link.write().version = ReplayVersion::CURRENT;
                self.one_mood.set(true);
                self.send(Command::SetReplay {
                    seed,
                    track: 1,
                    version: ReplayVersion::CURRENT,
                });
                self.save_link();
            }
            Action::Sleep(minutes) => {
                self.sleep.set(minutes);
                self.send(sleep_command(minutes));
            }
            Action::Texture(i, level) => {
                self.link.write().textures[i] = level;
                self.send(Command::SetTexture(Texture::ALL[i], level));
                self.save_link();
            }
            Action::Volume(percent) => {
                self.volume.set(percent);
                self.send(Command::SetVolume(volume_gain(percent)));
            }
            Action::Zen => {
                let on = !*self.zen.peek();
                self.zen.set(on);
                self.wake();
            }
            Action::FullScreen => self.host().full_screen(),
            Action::Scene => {
                let all = SceneKind::ALL;
                let next = match *self.scene.peek() {
                    None => Some(all[0]),
                    Some(k) => all
                        .iter()
                        .position(|&a| a == k)
                        .and_then(|i| all.get(i + 1).copied()),
                };
                self.scene.set(next);
                self.send(self.scene_command());
            }
            Action::PickScene(k) => {
                self.scene.set(k);
                self.send(self.scene_command());
            }
            Action::Clock => {
                let on = !*self.show_clock.peek();
                self.show_clock.set(on);
            }
            Action::TextureKey(i) => {
                let mood_level = self.status.peek().as_ref().map_or(0.0, |s| s.textures[i]);
                let level = if self.texture_level(i) > 0.01 {
                    Some(0.0)
                } else if mood_level > 0.01 {
                    None
                } else {
                    Some(TEXTURE_KEY_LEVEL)
                };
                self.act(Action::Texture(i, level));
            }
            Action::Share => {
                let link = self.here();
                let host = self.host();
                // The share card says what the cassette label says.
                let title = match self.status.peek().as_ref() {
                    Some(st) => format!("endless-lofi · {} · {}", st.mood, st.label()),
                    None => "endless-lofi".to_string(),
                };
                let notice = self.notice;
                spawn(async move {
                    let done = host.share(&link.fragment(), &title).await;
                    show_notice(host, notice, done).await;
                });
            }
            Action::KeepTape => {
                let link = self.here();
                let Some(shelf) = self.tapes.peek().clone() else {
                    return;
                };
                if link.seed.is_none() {
                    return;
                }
                let shelf = tapes::keep(&shelf, link);
                self.host().save_tapes(&tapes::write(&shelf));
                self.tapes.set(Some(shelf));
                let (host, notice) = (self.host(), self.notice);
                spawn(async move { show_notice(host, notice, "kept on the shelf").await });
            }
            Action::PlayTape(i) => {
                let Some(tape) = self.tapes.peek().as_ref().and_then(|t| t.get(i).copied()) else {
                    return;
                };
                self.link.set(tape);
                self.one_mood.set(true);
                if self.running() {
                    self.send(Command::SetMood(tape.mood));
                    self.send(self.scene_command());
                    if let Some(seed) = tape.seed {
                        self.send(Command::SetReplay {
                            seed,
                            track: tape.track.unwrap_or(1),
                            version: tape.version,
                        });
                    }
                    for (i, level) in tape.textures.into_iter().enumerate() {
                        self.send(Command::SetTexture(Texture::ALL[i], level));
                    }
                }
                self.save_link();
                if !*self.playing.peek() || !self.running() {
                    self.act(Action::Play);
                }
            }
            Action::DropTape(i) => {
                let Some(mut shelf) = self.tapes.peek().clone() else {
                    return;
                };
                if i < shelf.len() {
                    shelf.remove(i);
                    self.host().save_tapes(&tapes::write(&shelf));
                    self.tapes.set(Some(shelf));
                }
            }
        }
    }

    fn play(mut self, phase: Phase) {
        match phase {
            Phase::Idle | Phase::Failed(_) => self.start(),
            Phase::Starting => {}
            Phase::Running => {
                if let Some(a) = self.audio.peek().as_ref() {
                    a.resume();
                    a.send(Command::Play);
                }
                self.playing.set(true);
            }
        }
    }

    /// Start the sound. Its synchronous part runs here, inside the tap
    /// (on the web, creating the audio context); the rest continues after.
    fn start(mut self) {
        let host = self.host();
        let link = *self.link.peek();
        let seed = link.seed.unwrap_or_else(|| host.random_seed());
        let starting = match host.start(seed, link.mood, link.version, self.events.tx()) {
            Ok(s) => s,
            Err(e) => return self.phase.set(Phase::Failed(e)),
        };
        self.phase.set(Phase::Starting);
        self.playing.set(true);
        self.link.write().seed = Some(seed);
        self.save_link();
        spawn(async move {
            match starting.await {
                Ok(a) => {
                    // A saved track: on to it before the first bar ends.
                    if let Some(track) = link.track {
                        a.send(Command::SetTrack { seed, track });
                    }
                    for (i, level) in link.textures.iter().enumerate() {
                        if level.is_some() {
                            a.send(Command::SetTexture(Texture::ALL[i], *level));
                        }
                    }
                    a.send(Command::SetVolume(volume_gain(*self.volume.peek())));
                    a.send(self.scene_command());
                    if self.sleep.peek().is_some() {
                        a.send(sleep_command(*self.sleep.peek()));
                    }
                    self.audio.set(Some(a));
                    self.phase.set(Phase::Running);
                }
                Err(e) => self.phase.set(Phase::Failed(e)),
            }
        });
    }

    /// Stop the audio clock once a pause has faded, unless play came first.
    fn suspend_later(self) {
        let host = self.host();
        spawn(async move {
            host.sleep_ms(SUSPEND_AFTER_MS).await;
            if !*self.playing.peek() {
                if let Some(a) = self.audio.peek().as_ref() {
                    a.suspend();
                }
            }
        });
    }

    /// What plays now, as a link: with the track, once past the first, if
    /// it can be saved (see `one_mood`).
    fn here(&self) -> Link {
        let mut link = *self.link.peek();
        let track = self.status.peek().as_ref().map(|s| s.track);
        link.track = match track {
            Some(t) if *self.one_mood.peek() && link.seed.is_some() => Some(t).filter(|t| *t > 1),
            _ => None,
        };
        link
    }

    fn save_link(&self) {
        self.host().save_link(&self.link.peek().fragment());
    }

    /// Something from outside the buttons.
    fn handle(mut self, event: Event) {
        if matches!(event, Event::Key(_)) {
            self.wake();
        }
        match event {
            Event::Status(json) => {
                let Some(st) = Status::parse(&json) else {
                    return;
                };
                let old = self.status.peek().clone();
                let changed = old.as_ref().map_or(true, |o| {
                    o.track != st.track || o.mood != st.mood || o.playing != st.playing
                });
                if changed {
                    self.host().now_playing(&st);
                }
                // The sleep timer ran out: show it, and let the clock rest.
                if !st.playing && *self.playing.peek() && st.sleep.is_none() {
                    self.playing.set(false);
                    self.sleep.set(None);
                    self.suspend_later();
                }
                if st.sleep.is_none()
                    && self.sleep.peek().is_some()
                    && old.is_some_and(|o| o.sleep.is_some())
                {
                    self.sleep.set(None);
                }
                self.status.set(Some(st));
            }
            Event::MediaPlay => self.act(Action::Play),
            Event::MediaPause => self.act(Action::Pause),
            Event::MediaToggle => self.act(Action::Toggle),
            Event::MediaNext => self.act(Action::Skip),
            Event::Mood(m) => self.act(Action::Mood(m)),
            Event::Raise => self.host().raise(),
            Event::Quit => self.host().quit(),
            Event::Key(key) => match key.to_lowercase().as_str() {
                " " | "k" => self.act(Action::Toggle),
                "n" => self.act(Action::Skip),
                "z" => self.act(Action::Zen),
                "s" => self.act(Action::Scene),
                "c" => self.act(Action::Clock),
                "f" => self.act(Action::FullScreen),
                "r" => self.act(Action::TextureKey(0)),
                "h" => self.act(Action::TextureKey(1)),
                "t" => self.act(Action::TextureKey(2)),
                k => {
                    if let Some(m) = k
                        .parse::<usize>()
                        .ok()
                        .and_then(|d| Mood::ALL.get(d.wrapping_sub(1)))
                    {
                        self.act(Action::Mood(*m));
                    }
                }
            },
            Event::Hidden(hidden) => {
                if let Some(a) = self.audio.peek().as_ref() {
                    a.set_hidden(hidden);
                }
            }
        }
    }
}

fn sleep_command(minutes: Option<u32>) -> Command {
    Command::SleepTimer {
        seconds: minutes.map_or(0.0, |m| m as f32 * 60.0),
        fade_seconds: SLEEP_FADE_S,
    }
}

/// A slider position in percent to a gain: squared, so the slider feels
/// even to the ear.
fn volume_gain(percent: u32) -> f32 {
    let v = percent.min(100) as f32 / 100.0;
    v * v
}

/// Words under each mood chip.
fn mood_hint(mood: Mood) -> &'static str {
    match mood {
        Mood::Focus => "steady, unobtrusive",
        Mood::Work => "a little more motion",
        Mood::Energize => "brighter, faster",
        Mood::Relax => "slow and warm",
        Mood::Sleep => "no drums, very soft",
    }
}

/// The screen, on `host`.
#[component]
pub fn App(host: HostRef) -> Element {
    let h = host.0.clone();
    // A link without a seed gets one now, so it shows before play.
    let link = use_signal(|| {
        let mut link = Link::parse(&h.saved_link());
        link.seed.get_or_insert_with(|| h.random_seed());
        link
    });
    let host = use_signal(|| host);
    let phase = use_signal(|| Phase::Idle);
    let playing = use_signal(|| false);
    let status = use_signal(|| None::<Status>);
    let sleep = use_signal(|| None::<u32>);
    let volume = use_signal(|| 100u32);
    let notice = use_signal(|| None);
    let audio = use_signal(|| None::<Rc<dyn Sound>>);

    // `ui` is needed inside the coroutine, and the coroutine inside `ui`:
    // the coroutine waits for it through a signal set right below.
    let mut ui_cell = use_signal(|| None::<Ui>);
    let events = use_coroutine(move |mut rx: UnboundedReceiver<Event>| async move {
        while let Some(event) = rx.next().await {
            if let Some(ui) = *ui_cell.peek() {
                ui.handle(event);
            }
        }
    });
    let zen = use_signal(|| false);
    let faded = use_signal(|| false);
    let scene = use_signal(|| None);
    let one_mood = use_signal(|| true);
    let show_clock = use_signal(|| false);
    let pins = use_signal(Overrides::default);
    let shown = use_signal(|| None);
    let tapes = use_signal(|| host.peek().0.tapes().map(|t| tapes::parse(&t)));
    let quiet = use_hook(|| CopyValue::new(0u32));
    let ui = Ui {
        link,
        phase,
        playing,
        status,
        sleep,
        volume,
        notice,
        audio,
        host,
        events,
        zen,
        faded,
        scene,
        one_mood,
        show_clock,
        tapes,
        quiet,
    };
    if ui_cell.peek().is_none() {
        ui_cell.set(Some(ui));
    }

    let keys_here = !host.peek().0.keys_from_page();
    use_hook(move || {
        let h = host.peek().0.clone();
        h.listen(events.tx());
        h.save_link(&link.peek().fragment());
    });
    // Zen mode's clock: a second at a time.
    use_future(move || async move {
        loop {
            ui.host().sleep_ms(1000).await;
            ui.quiet_second();
        }
    });
    // Without the page's own key listener, the root takes the keys, and is
    // focused so it gets them from the start. Buttons and sliders keep
    // theirs (`own_keys`).
    let on_key = move |e: KeyboardEvent| {
        let m = e.modifiers();
        if m.ctrl() || m.alt() || m.meta() {
            return;
        }
        if let Key::Character(k) = e.key() {
            if k == " " {
                e.prevent_default();
            }
            events.send(Event::Key(k));
        }
    };

    let link_now = link();
    let st = status();
    let mood = link_now.mood;
    let is_playing = playing() && phase() == Phase::Running;
    let seed = link_now.seed.unwrap_or(0);
    let rain = match link_now.textures[0] {
        Some(l) => l,
        None => st.as_ref().map_or(0.0, |s| s.textures[0]),
    };
    let rms = st.as_ref().map_or(0.0, |s| s.rms);
    let bpm = st.as_ref().map_or(80.0, |s| s.bpm);
    let section = st.as_ref().map(|s| s.section.clone()).unwrap_or_default();
    let track_no = st.as_ref().map_or(1, |s| s.track);
    let track_elapsed = st.as_ref().map_or(0.0, |s| s.track_elapsed);
    let debug = ui.host().debug();
    let pixel_scene = ui.host().pixel_scene();
    let line_is_message = matches!(phase(), Phase::Failed(_) | Phase::Starting);
    let line = match (&phase(), &st) {
        (Phase::Failed(msg), _) => msg.clone(),
        (Phase::Starting, _) => "Starting…".to_string(),
        (_, Some(s)) => s.now_playing(),
        _ => "Music made on your device, as it plays. No account, no network.".to_string(),
    };
    let track = st.as_ref().map(|s| s.track);

    rsx! {
        main {
            class: if faded() { "app mood-{mood.name()} faded" } else { "app mood-{mood.name()}" },
            onpointermove: move |_| ui.wake(),
            onpointerdown: move |_| ui.wake(),
            tabindex: if keys_here { "-1" } else { "" },
            onkeydown: move |e| {
                if keys_here {
                    on_key(e)
                }
            },
            onmounted: move |e| async move {
                if keys_here {
                    let _ = e.set_focus(true).await;
                }
            },
            div { class: if pixel_scene { "backdrop pixel" } else { "backdrop" },
                if pixel_scene {
                    PixelScene {
                        host: ui.host.peek().clone(),
                        seed,
                        mood,
                        moving: is_playing,
                        bpm,
                        rms,
                        rain,
                        section,
                        track: track_no,
                        track_elapsed,
                        scene,
                        show_clock,
                        debug: pins(),
                        shown: debug.then_some(shown),
                        // A tap on the sky or window, the radio, or the lamp,
                        // mug or plant opens its texture's slider.
                        on_tap: move |i: usize| {
                            ui.wake();
                            ui.host().reveal(&format!("tex-{}", TEXTURE_KEYS[i]));
                        },
                    }
                } else {
                    Scene { seed, rms, rain, playing: is_playing }
                }
            }
            if pixel_scene && debug {
                StageDebug { pins, shown }
            }
            div { class: "panel",
                header { class: "brand",
                    h1 { "endless-lofi" }
                }
                section { class: "transport",
                    button {
                        class: "play",
                        "aria-label": if is_playing { "Pause" } else { "Play" },
                        disabled: phase() == Phase::Starting,
                        onclick: move |_| ui.act(Action::Toggle),
                        onkeydown: own_click_keys,
                        if is_playing { PauseIcon {} } else { PlayIcon {} }
                    }
                    button {
                        class: "skip",
                        "aria-label": "Next track",
                        title: "Next track (N)",
                        disabled: phase() != Phase::Running,
                        onclick: move |_| ui.act(Action::Skip),
                        onkeydown: own_click_keys,
                        SkipIcon {}
                    }
                }
                if let (Some(s), false) = (&st, line_is_message) {
                    div { class: if is_playing { "cassette playing" } else { "cassette" },
                        "aria-live": "polite",
                        div { class: "tape-label",
                            span { class: "side", "{s.mood} · track {s.track}" }
                            span { class: "hand", "{s.label()}" }
                        }
                        div { class: "tape-window", "aria-hidden": "true",
                            span { class: "tape-reel" }
                            span { class: "tape-reel" }
                        }
                        p { class: "now", "{s.contents()}" }
                    }
                } else {
                    p { class: "now", "aria-live": "polite", "{line}" }
                }
                nav { class: "moods", "aria-label": "Mood",
                    for (i, m) in Mood::ALL.into_iter().enumerate() {
                        button {
                            key: "{m.name()}",
                            class: if m == mood { "chip on" } else { "chip" },
                            "aria-pressed": "{m == mood}",
                            title: "{mood_hint(m)} ({i + 1})",
                            onclick: move |_| ui.act(Action::Mood(m)),
                            onkeydown: own_click_keys,
                            "{m.name()}"
                        }
                    }
                }
                section { class: "row seed",
                    span { class: "label", "seed" }
                    span { class: "value", "{seed}" }
                    if let Some(t) = track {
                        span { class: "dim", "track {t}" }
                    }
                    button { class: "text", onclick: move |_| ui.act(Action::NewSeed), onkeydown: own_click_keys, "new" }
                    button { class: "text", onclick: move |_| ui.act(Action::Share), onkeydown: own_click_keys, "share" }
                    if tapes().is_some() && track.is_some() {
                        button {
                            class: "text",
                            title: "Keep this mood and seed as a tape on the shelf",
                            onclick: move |_| ui.act(Action::KeepTape),
                            onkeydown: own_click_keys,
                            "keep"
                        }
                    }
                    if let Some(n) = notice() {
                        span { class: "notice", role: "status", "{n}" }
                    }
                }
                if let Some(shelf) = tapes().filter(|t| !t.is_empty()) {
                    section { class: "row tapes", "aria-label": "Tapes",
                        span { class: "label", "tapes" }
                        for (i, t) in shelf.iter().enumerate() {
                            span { key: "{t.fragment()}", class: "tape",
                                button {
                                    class: "spine mood-{t.mood.name()}",
                                    title: "Play {tapes::spine(t)}",
                                    onclick: move |_| ui.act(Action::PlayTape(i)),
                                    onkeydown: own_click_keys,
                                    "{tapes::spine(t)}"
                                }
                                button {
                                    class: "drop",
                                    "aria-label": "Take {tapes::spine(t)} off the shelf",
                                    onclick: move |_| ui.act(Action::DropTape(i)),
                                    onkeydown: own_click_keys,
                                    "×"
                                }
                            }
                        }
                    }
                }
                section { class: "row sleep",
                    span { class: "label", "sleep" }
                    for m in SLEEP_MINUTES {
                        button {
                            key: "{m}",
                            class: if sleep() == Some(m) { "chip small on" } else { "chip small" },
                            "aria-pressed": "{sleep() == Some(m)}",
                            onclick: move |_| ui.act(Action::Sleep(if sleep() == Some(m) { None } else { Some(m) })),
                            onkeydown: own_click_keys,
                            "{m} min"
                        }
                    }
                    if let Some(left) = st.as_ref().and_then(|s| s.sleep) {
                        span { class: "dim", "{clock(left)} left" }
                    }
                }
                details { class: "drawer",
                    summary { onkeydown: own_click_keys, "sound" }
                    for i in 0..3 {
                        TextureSlider { key: "{i}", i, ui_link: link, status: st.clone(), place: pixel_scene.then(|| scene().unwrap_or_else(|| SceneKind::for_mood(mood, seed)).sound()), on_change: move |level| ui.act(Action::Texture(i, level)) }
                    }
                    label { class: "slider",
                        span { class: "name", "volume" }
                        input {
                            r#type: "range",
                            min: "0",
                            max: "100",
                            value: "{volume()}",
                            oninput: move |e| ui.act(Action::Volume(e.value().parse().unwrap_or(100))),
                            onkeydown: own_keys,
                        }
                        span { class: "dim", "{volume()}%" }
                    }
                    section { class: "row",
                        button {
                            class: if zen() { "chip small on" } else { "chip small" },
                            "aria-pressed": "{zen()}",
                            title: "The controls fade while the music plays; any touch, move or key brings them back",
                            onclick: move |_| ui.act(Action::Zen),
                            onkeydown: own_click_keys,
                            "zen"
                        }
                        button {
                            class: "chip small",
                            title: "Full screen, keeping the screen awake",
                            onclick: move |_| ui.act(Action::FullScreen),
                            onkeydown: own_click_keys,
                            "full screen"
                        }
                        if pixel_scene {
                            button {
                                class: if show_clock() { "chip small on" } else { "chip small" },
                                "aria-pressed": "{show_clock()}",
                                title: "The time in the picture's corner (C)",
                                onclick: move |_| ui.act(Action::Clock),
                                onkeydown: own_click_keys,
                                "clock"
                            }
                        }
                    }
                    if pixel_scene {
                        ScenePicker {
                            host: ui.host.peek().clone(),
                            seed,
                            mood,
                            scene,
                            pick: move |k: Option<SceneKind>| ui.act(Action::PickScene(k)),
                        }
                    }
                    p { class: "keys dim",
                        "Keys: Space play/pause · N next · 1–5 moods · R rain · H hiss · T room · S scene · C clock · F full screen · Z zen"
                    }
                    details { class: "credits dim",
                        summary { onkeydown: own_click_keys, "About and credits" }
                        p { "endless-lofi contributors · MIT OR Apache-2.0" }
                        p { "Music is generated on your device. No account or analytics. After the web app finishes loading and caching, it can play offline. Online, it downloads app updates, sampled instruments and recorded room sounds. Synthesized sounds cover uncached recordings offline." }
                        ul {
                            for credit in endless_lofi_assets::credits::rows() {
                                li { key: "{credit.asset}",
                                    a { href: credit.source, target: "_blank", rel: "noopener",
                                        strong { "{credit.title}" }
                                    }
                                    " · {credit.author} · "
                                    match credit.license {
                                        "CC-BY-3.0" => rsx! { a { href: "https://creativecommons.org/licenses/by/3.0/", target: "_blank", rel: "noopener", "CC BY 3.0" } },
                                        "CC-BY-4.0" => rsx! { a { href: "https://creativecommons.org/licenses/by/4.0/", target: "_blank", rel: "noopener", "CC BY 4.0" } },
                                        license => rsx! { "{license}" },
                                    }
                                    div { "{credit.changes}" }
                                }
                            }
                        }
                        a {
                            href: "https://github.com/ImanolGo/endless-lofi/blob/main/CREDITS.md",
                            target: "_blank",
                            rel: "noopener",
                            "Full credits and references"
                        }
                    }
                }
            }
        }
    }
}

/// A slider keeps its keys from the root's shortcuts.
fn own_keys(e: KeyboardEvent) {
    e.stop_propagation();
}

/// A button keeps Space and Enter, which click it.
fn own_click_keys(e: KeyboardEvent) {
    if matches!(e.key(), Key::Enter) || e.key() == Key::Character(" ".into()) {
        e.stop_propagation();
    }
}

#[component]
fn TextureSlider(
    i: usize,
    ui_link: Signal<Link>,
    status: Option<Status>,
    /// With the pixel scenes, what the room tone is in the scene shown.
    place: Option<&'static str>,
    on_change: EventHandler<Option<f32>>,
) -> Element {
    let user = ui_link().textures[i];
    let target = status.as_ref().map_or(0.0, |s| s.textures[i]);
    let level = user.unwrap_or(target);
    let name = match (Texture::ALL[i], place) {
        (Texture::Room, Some(p)) => p,
        (t, _) => t.name(),
    };
    let id = TEXTURE_KEYS[i];
    rsx! {
        div { class: "slider",
            label { class: "name", r#for: "tex-{id}", "{name}" }
            input {
                id: "tex-{id}",
                r#type: "range",
                min: "0",
                max: "{MAX_TEXTURE}",
                step: "0.05",
                value: "{level}",
                class: if user.is_none() { "auto" } else { "" },
                oninput: move |e| on_change.call(e.value().parse::<f32>().ok()),
                onkeydown: own_keys,
            }
            button {
                class: if user.is_none() { "chip small on" } else { "chip small" },
                "aria-pressed": "{user.is_none()}",
                title: "Let the mood decide",
                onclick: move |_| on_change.call(if user.is_none() { Some(target) } else { None }),
                onkeydown: own_click_keys,
                "auto"
            }
        }
    }
}

#[component]
fn PlayIcon() -> Element {
    rsx! {
        svg { view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M8 5v14l11-7z" }
        }
    }
}

#[component]
fn PauseIcon() -> Element {
    rsx! {
        svg { view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M7 5h4v14H7zM13 5h4v14h-4z" }
        }
    }
}

#[component]
fn SkipIcon() -> Element {
    rsx! {
        svg { view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: "M6 6l9 6-9 6zM16 6h2v12h-2z" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_is_squared_and_clamped() {
        assert_eq!(volume_gain(100), 1.0);
        assert_eq!(volume_gain(50), 0.25);
        assert_eq!(volume_gain(250), 1.0);
    }

    #[test]
    fn sleep_off_cancels() {
        assert_eq!(
            sleep_command(None),
            Command::SleepTimer {
                seconds: 0.0,
                fade_seconds: SLEEP_FADE_S
            }
        );
        assert_eq!(
            sleep_command(Some(15)),
            Command::SleepTimer {
                seconds: 900.0,
                fade_seconds: SLEEP_FADE_S
            }
        );
    }
}
