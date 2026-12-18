//! The Android app as the screen's `Host`. The app shows this same page in
//! a WebView and adds a bridge object, `AndroidLofi` (Kotlin's
//! `Bridge`, apps/endless-lofi-android): the engine plays natively on
//! AAudio, commands go to it as `Command::encode`'s five numbers, and the
//! page polls its status JSON. The link is kept in the WebView's
//! `localStorage`, and sharing opens Android's share sheet.

use std::rc::Rc;

use endless_lofi_core::{Command, Mood, ReplayVersion};
use endless_lofi_ui::status::Status;
use endless_lofi_ui::{Event, Host, Later, Sound, Started};
use futures_channel::mpsc::UnboundedSender;
use wasm_bindgen::prelude::*;

use crate::web;

#[wasm_bindgen]
extern "C" {
    /// `null`, or why the sound could not start. The seed is a decimal
    /// string: a `u64` doesn't fit a JavaScript number.
    #[wasm_bindgen(js_namespace = AndroidLofi, js_name = startVersioned)]
    fn bridge_start(seed: &str, mood: u32, version: u32) -> Option<String>;
    #[wasm_bindgen(js_namespace = AndroidLofi, js_name = apply)]
    fn bridge_apply(op: u32, a: u32, b: u32, x: f32, y: f32);
    #[wasm_bindgen(js_namespace = AndroidLofi, js_name = suspend)]
    fn bridge_suspend();
    #[wasm_bindgen(js_namespace = AndroidLofi, js_name = resume)]
    fn bridge_resume();
    #[wasm_bindgen(js_namespace = AndroidLofi, js_name = status)]
    fn bridge_status() -> String;
    #[wasm_bindgen(js_namespace = AndroidLofi, js_name = share)]
    fn bridge_share(url: &str);
    #[wasm_bindgen(js_namespace = AndroidLofi, js_name = nowPlaying)]
    fn bridge_now_playing(title: &str, detail: &str, playing: bool);
}

/// Whether the page runs inside the Android app.
pub fn present() -> bool {
    js_sys::Reflect::has(&js_sys::global(), &"AndroidLofi".into()).unwrap_or(false)
}

/// How often the page reads the status (ms).
const POLL_MS: i32 = 100;
const LINK_KEY: &str = "endless-lofi-link";
/// Where shared links open: the page's own address is the app's.
const WEB_APP: &str = "https://imanolgo.github.io/endless-lofi/";

pub struct AndroidHost;

struct AndroidSound;

impl Sound for AndroidSound {
    fn send(&self, command: Command) {
        let w = command.encode();
        bridge_apply(w.op, w.a, w.b, w.x, w.y);
    }

    fn resume(&self) {
        bridge_resume()
    }

    fn suspend(&self) {
        bridge_suspend()
    }
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

impl Host for AndroidHost {
    fn start(
        &self,
        seed: u64,
        mood: Mood,
        version: ReplayVersion,
        events: UnboundedSender<Event>,
    ) -> Result<Started, String> {
        let index = Mood::ALL.iter().position(|m| *m == mood).unwrap_or(0);
        if let Some(e) = bridge_start(&seed.to_string(), index as u32, version as u32) {
            return Err(format!("Could not start the sound: {e}"));
        }
        // Hand the screen each new status until it stops listening.
        wasm_bindgen_futures::spawn_local(async move {
            let mut last = String::new();
            loop {
                web::sleep_ms(POLL_MS).await;
                let json = bridge_status();
                if json.is_empty() || json == last {
                    continue;
                }
                if events.unbounded_send(Event::Status(json.clone())).is_err() {
                    return;
                }
                last = json;
            }
        });
        Ok(Box::pin(async {
            Ok(Rc::new(AndroidSound) as Rc<dyn Sound>)
        }))
    }

    fn random_seed(&self) -> u64 {
        web::random_seed()
    }

    fn saved_link(&self) -> String {
        storage()
            .and_then(|s| s.get_item(LINK_KEY).ok().flatten())
            .unwrap_or_default()
    }

    fn save_link(&self, fragment: &str) {
        if let Some(s) = storage() {
            let _ = s.set_item(LINK_KEY, fragment);
        }
    }

    fn tapes(&self) -> Option<String> {
        web::stored(web::TAPES_KEY)
    }

    fn save_tapes(&self, tapes: &str) {
        web::store(web::TAPES_KEY, tapes)
    }

    fn share(&self, fragment: &str, _title: &str) -> Later<&'static str> {
        bridge_share(&format!("{WEB_APP}{fragment}"));
        Box::pin(async { "" })
    }

    fn sleep_ms(&self, ms: u32) -> Later<()> {
        Box::pin(web::sleep_ms(ms.min(i32::MAX as u32) as i32))
    }

    fn now_playing(&self, st: &Status) {
        bridge_now_playing(&st.title(), &st.details(), st.playing)
    }

    fn listen(&self, events: UnboundedSender<Event>) {
        // The app's media session (notification, lock screen, headset)
        // calls `lofiMedia("play" | "pause" | "next")`.
        let media = Closure::<dyn Fn(String)>::new(move |command: String| {
            let event = match command.as_str() {
                "play" => Event::MediaPlay,
                "pause" => Event::MediaPause,
                "next" => Event::MediaNext,
                _ => return,
            };
            let _ = events.unbounded_send(event);
        });
        let _ = js_sys::Reflect::set(&js_sys::global(), &"lofiMedia".into(), media.as_ref());
        // Lives as long as the page.
        media.forget();
    }

    fn keys_from_page(&self) -> bool {
        false
    }

    // The scene on the pixel renderer, as on the web: the app is the same
    // page in a WebView.
    fn pixel_scene(&self) -> bool {
        web::wants_pixel_scene()
    }

    fn debug(&self) -> bool {
        web::query_has("debug")
    }

    fn present(&self, canvas: &str, rgba: &[u8], w: u32, h: u32) {
        web::present(canvas, rgba, w, h)
    }

    fn paint(&self, canvas: &str, rgba: &[u8], w: u32, h: u32) {
        web::paint(canvas, rgba, w, h);
    }

    fn screen(&self, canvas: &str) -> (f64, f64) {
        web::screen(canvas)
    }

    fn next_frame(&self) -> Later<f64> {
        Box::pin(web::next_frame())
    }

    fn reduced_motion(&self) -> bool {
        web::reduced_motion()
    }

    fn local_time(&self) -> Option<(f32, f64)> {
        Some(web::local_time())
    }

    fn canvas_size(&self, canvas: &str) -> (f64, f64) {
        web::canvas_size(canvas)
    }

    fn reveal(&self, id: &str) {
        web::reveal(id)
    }
}
