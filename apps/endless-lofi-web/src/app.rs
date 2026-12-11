//! The one screen (docs/PLAN.md section 5): play, five moods, the scene, a
//! now-playing line, the seed and its share link, a sleep timer, and a
//! drawer with the texture sliders and the volume.
//!
//! Every action goes through `Ui::act`, whether it comes from a tap, a key,
//! the media session or the worklet, so they all behave the same.

use std::rc::Rc;

use dioxus::prelude::*;
use endless_lofi_core::fx::Texture;
use endless_lofi_core::{Command, Mood};
use futures_channel::mpsc::UnboundedReceiver;
use futures_util::StreamExt;
use js_sys::ArrayBuffer;

use crate::audio::{self, Audio};
use crate::link::{Link, MAX_TEXTURE, TEXTURE_KEYS};
use crate::scene::Scene;
use crate::status::{clock, Status};
use crate::web::{self, Event};

/// Sleep timer choices (minutes), and how long the fade at its end lasts.
const SLEEP_MINUTES: [u32; 3] = [15, 30, 60];
const SLEEP_FADE_S: f32 = 45.0;
/// Wait this long after a pause before stopping the audio clock, so the
/// engine's 0.3 s fade is heard.
const SUSPEND_AFTER_MS: i32 = 500;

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
    audio: Signal<Option<Rc<Audio>>>,
    wasm: Signal<Option<ArrayBuffer>>,
    events: Coroutine<Event>,
}

impl Ui {
    fn send(&self, command: Command) {
        if let Some(a) = self.audio.peek().as_ref() {
            a.send(command);
        }
    }

    fn running(&self) -> bool {
        *self.phase.peek() == Phase::Running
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
                self.link.write().mood = mood;
                self.send(Command::SetMood(mood));
                self.save_link();
            }
            Action::NewSeed => {
                let seed = web::random_seed();
                self.link.write().seed = Some(seed);
                self.send(Command::SetSeed(seed));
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
            Action::Share => {
                let link = *self.link.peek();
                let url = web::share_url(&link.fragment());
                let mut notice = self.notice;
                spawn(async move {
                    let done = web::share(&url, "endless-lofi").await;
                    if !done.is_empty() {
                        notice.set(Some(done));
                        web::sleep_ms(2500).await;
                        notice.set(None);
                    }
                });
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

    /// Start the sound. The context is created here, inside the tap;
    /// loading the worklet and the engine continues after it.
    fn start(mut self) {
        let opening = match audio::open(web::wants_direct_audio()) {
            Ok(o) => o,
            Err(e) => return self.phase.set(Phase::Failed(describe(&e))),
        };
        self.phase.set(Phase::Starting);
        self.playing.set(true);
        let link = *self.link.peek();
        let seed = link.seed.unwrap_or_else(web::random_seed);
        self.link.write().seed = Some(seed);
        self.save_link();
        spawn(async move {
            let cached = self.wasm.peek().clone();
            let wasm = match cached {
                Some(w) => w,
                None => match web::fetch_bytes("engine.wasm").await {
                    Ok(w) => w,
                    Err(e) => return self.phase.set(Phase::Failed(describe(&e))),
                },
            };
            match opening
                .connect(wasm, seed, link.mood, self.events.tx())
                .await
            {
                Ok(a) => {
                    for (i, level) in link.textures.iter().enumerate() {
                        if level.is_some() {
                            a.send(Command::SetTexture(Texture::ALL[i], *level));
                        }
                    }
                    a.send(Command::SetVolume(volume_gain(*self.volume.peek())));
                    if self.sleep.peek().is_some() {
                        a.send(sleep_command(*self.sleep.peek()));
                    }
                    let a = Rc::new(a);
                    self.audio.set(Some(a.clone()));
                    self.phase.set(Phase::Running);
                    // The sampled instruments, after the music has started.
                    if let Err(e) = a.load_keys().await {
                        web::log(&format!("sampled instruments not loaded: {}", describe(&e)));
                    }
                }
                Err(e) => self.phase.set(Phase::Failed(describe(&e))),
            }
        });
    }

    /// Stop the audio clock once a pause has faded, unless play came first.
    fn suspend_later(self) {
        spawn(async move {
            web::sleep_ms(SUSPEND_AFTER_MS).await;
            if !*self.playing.peek() {
                if let Some(a) = self.audio.peek().as_ref() {
                    a.suspend();
                }
            }
        });
    }

    fn save_link(&self) {
        web::set_hash(&self.link.peek().fragment());
    }

    /// Something from outside the buttons.
    fn handle(mut self, event: Event) {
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
                    web::set_media_metadata(
                        &format!("{} · track {}", capitalise(&st.mood), st.track),
                        &format!("seed {}", st.seed),
                        st.playing,
                    );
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
            Event::MediaNext => self.act(Action::Skip),
            Event::Key(key) => match key.as_str() {
                " " | "k" => self.act(Action::Toggle),
                "n" => self.act(Action::Skip),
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

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

fn describe(e: &wasm_bindgen::JsValue) -> String {
    let text = e
        .as_string()
        .or_else(|| {
            js_sys::Reflect::get(e, &"message".into())
                .ok()
                .and_then(|m| m.as_string())
        })
        .unwrap_or_else(|| format!("{e:?}"));
    format!("Could not start the sound: {text}")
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

#[component]
pub fn App() -> Element {
    // A link without a seed gets one now, so it shows before play.
    let link = use_signal(|| {
        let mut link = Link::parse(&web::hash());
        link.seed.get_or_insert_with(web::random_seed);
        link
    });
    let phase = use_signal(|| Phase::Idle);
    let playing = use_signal(|| false);
    let status = use_signal(|| None::<Status>);
    let sleep = use_signal(|| None::<u32>);
    let volume = use_signal(|| 100u32);
    let notice = use_signal(|| None);
    let audio = use_signal(|| None::<Rc<Audio>>);
    let mut wasm = use_signal(|| None::<ArrayBuffer>);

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
    let ui = Ui {
        link,
        phase,
        playing,
        status,
        sleep,
        volume,
        notice,
        audio,
        wasm,
        events,
    };
    if ui_cell.peek().is_none() {
        ui_cell.set(Some(ui));
    }

    use_hook(move || {
        web::listen_page(events.tx());
        web::listen_media_session(events.tx());
        web::register_service_worker();
        web::set_hash(&link.peek().fragment());
        // Fetch the engine while the listener decides to press play.
        spawn(async move {
            if let Ok(bytes) = web::fetch_bytes("engine.wasm").await {
                wasm.set(Some(bytes));
            }
        });
    });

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
    let line = match (&phase(), &st) {
        (Phase::Failed(msg), _) => msg.clone(),
        (Phase::Starting, _) => "Starting…".to_string(),
        (_, Some(s)) => s.now_playing(),
        _ => "Music made on your device, as it plays. No account, no network.".to_string(),
    };
    let track = st.as_ref().map(|s| s.track);

    rsx! {
        main { class: "app mood-{mood.name()}",
            div { class: "backdrop",
                Scene { seed, rms, rain, playing: is_playing }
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
                        if is_playing { PauseIcon {} } else { PlayIcon {} }
                    }
                    button {
                        class: "skip",
                        "aria-label": "Next track",
                        title: "Next track (N)",
                        disabled: phase() != Phase::Running,
                        onclick: move |_| ui.act(Action::Skip),
                        SkipIcon {}
                    }
                }
                p { class: "now", "aria-live": "polite", "{line}" }
                nav { class: "moods", "aria-label": "Mood",
                    for (i, m) in Mood::ALL.into_iter().enumerate() {
                        button {
                            key: "{m.name()}",
                            class: if m == mood { "chip on" } else { "chip" },
                            "aria-pressed": "{m == mood}",
                            title: "{mood_hint(m)} ({i + 1})",
                            onclick: move |_| ui.act(Action::Mood(m)),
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
                    button { class: "text", onclick: move |_| ui.act(Action::NewSeed), "new" }
                    button { class: "text", onclick: move |_| ui.act(Action::Share), "share" }
                    if let Some(n) = notice() {
                        span { class: "notice", role: "status", "{n}" }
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
                            "{m} min"
                        }
                    }
                    if let Some(left) = st.as_ref().and_then(|s| s.sleep) {
                        span { class: "dim", "{clock(left)} left" }
                    }
                }
                details { class: "drawer",
                    summary { "sound" }
                    for i in 0..3 {
                        TextureSlider { key: "{i}", i, ui_link: link, status: st.clone(), on_change: move |level| ui.act(Action::Texture(i, level)) }
                    }
                    label { class: "slider",
                        span { class: "name", "volume" }
                        input {
                            r#type: "range",
                            min: "0",
                            max: "100",
                            value: "{volume()}",
                            oninput: move |e| ui.act(Action::Volume(e.value().parse().unwrap_or(100))),
                        }
                        span { class: "dim", "{volume()}%" }
                    }
                    p { class: "keys dim", "Keys: Space play/pause · N next · 1–5 moods" }
                    p { class: "credits dim",
                        "Drums: Karoryfer Samples (CC0). Wurlitzer: Greg Sullivan, SFZ by kinwie (CC BY 3.0). Upright piano: VCSL, Simon Dalzell (CC0). Upright bass: Karoryfer Samples (CC0). Vibraphone: VCSL (CC0). Nylon guitar: FreePats (CC0). "
                        a {
                            href: "https://github.com/ImanolGo/endless-lofi/blob/main/CREDITS.md",
                            target: "_blank",
                            rel: "noopener",
                            "Credits"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn TextureSlider(
    i: usize,
    ui_link: Signal<Link>,
    status: Option<Status>,
    on_change: EventHandler<Option<f32>>,
) -> Element {
    let user = ui_link().textures[i];
    let target = status.as_ref().map_or(0.0, |s| s.textures[i]);
    let level = user.unwrap_or(target);
    let name = Texture::ALL[i].name();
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
            }
            button {
                class: if user.is_none() { "chip small on" } else { "chip small" },
                "aria-pressed": "{user.is_none()}",
                title: "Let the mood decide",
                onclick: move |_| on_change.call(if user.is_none() { Some(target) } else { None }),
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
