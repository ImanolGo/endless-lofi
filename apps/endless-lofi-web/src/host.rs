//! The browser as the screen's `Host`: the engine in an AudioWorklet
//! (`audio.rs`), the link in the URL's fragment, the Media Session, the
//! share sheet or clipboard, and the page's own key listener (`web.rs`).

use std::cell::RefCell;
use std::rc::Rc;

use endless_lofi_core::{Mood, ReplayVersion};
use endless_lofi_ui::status::Status;
use endless_lofi_ui::{Event, Host, Later, Sound, Started};
use futures_channel::mpsc::UnboundedSender;
use js_sys::ArrayBuffer;
use wasm_bindgen::JsValue;

use crate::{audio, web};

#[derive(Default)]
pub struct WebHost {
    /// `engine.wasm`, fetched while the listener decides to press play.
    wasm: Rc<RefCell<Option<ArrayBuffer>>>,
}

impl Host for WebHost {
    fn start(
        &self,
        seed: u64,
        mood: Mood,
        version: ReplayVersion,
        events: UnboundedSender<Event>,
    ) -> Result<Started, String> {
        // The audio context, inside the tap.
        let opening = audio::open(web::wants_direct_audio()).map_err(|e| describe(&e))?;
        let cached = self.wasm.borrow().clone();
        Ok(Box::pin(async move {
            let wasm = match cached {
                Some(w) => w,
                None => web::fetch_bytes("engine.wasm")
                    .await
                    .map_err(|e| describe(&e))?,
            };
            let a = Rc::new(
                opening
                    .connect(wasm, seed, mood, version, events)
                    .await
                    .map_err(|e| describe(&e))?,
            );
            // The sampled instruments, after the music has started.
            let keys = a.clone();
            wasm_bindgen_futures::spawn_local(async move {
                if let Err(e) = keys.load_keys().await {
                    web::log(&format!("sampled instruments not loaded: {}", describe(&e)));
                }
            });
            Ok(a as Rc<dyn Sound>)
        }))
    }

    fn random_seed(&self) -> u64 {
        web::random_seed()
    }

    fn saved_link(&self) -> String {
        web::hash()
    }

    fn save_link(&self, fragment: &str) {
        web::set_hash(fragment)
    }

    fn share(&self, fragment: &str, title: &str) -> Later<&'static str> {
        let url = web::share_url(fragment);
        let title = title.to_string();
        Box::pin(async move { web::share(&url, &title).await })
    }

    fn tapes(&self) -> Option<String> {
        web::stored(web::TAPES_KEY)
    }

    fn save_tapes(&self, tapes: &str) {
        web::store(web::TAPES_KEY, tapes)
    }

    fn sleep_ms(&self, ms: u32) -> Later<()> {
        Box::pin(web::sleep_ms(ms.min(i32::MAX as u32) as i32))
    }

    fn now_playing(&self, st: &Status) {
        web::set_media_metadata(&st.title(), &format!("seed {}", st.seed), st.playing)
    }

    fn listen(&self, events: UnboundedSender<Event>) {
        web::listen_page(events.clone());
        web::listen_media_session(events);
        web::register_service_worker();
        let wasm = self.wasm.clone();
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(bytes) = web::fetch_bytes("engine.wasm").await {
                *wasm.borrow_mut() = Some(bytes);
            }
        });
    }

    fn keys_from_page(&self) -> bool {
        true
    }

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

    fn full_screen(&self) {
        web::toggle_full_screen()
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

fn describe(e: &JsValue) -> String {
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
