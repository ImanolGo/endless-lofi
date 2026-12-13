//! Small browser helpers: the URL, the media session, keys, visibility and
//! the service worker. Everything degrades to doing nothing where an API is
//! missing.

use futures_channel::mpsc::UnboundedSender;
use js_sys::{Array, ArrayBuffer, Function, Object, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

pub use endless_lofi_ui::Event;

fn window() -> Option<web_sys::Window> {
    web_sys::window()
}

fn get(target: &JsValue, key: &str) -> Option<JsValue> {
    Reflect::get(target, &key.into())
        .ok()
        .filter(|v| !v.is_undefined() && !v.is_null())
}

/// The URL fragment, with its `#`.
pub fn hash() -> String {
    window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default()
}

/// Replace the fragment without adding a history entry.
pub fn set_hash(fragment: &str) {
    if let Some(history) = window().and_then(|w| w.history().ok()) {
        let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(fragment));
    }
}

/// The page's address with `fragment`, for sharing.
pub fn share_url(fragment: &str) -> String {
    let location = window().map(|w| w.location());
    let base = location
        .and_then(|l| Some(format!("{}{}", l.origin().ok()?, l.pathname().ok()?)))
        .unwrap_or_default();
    format!("{base}{fragment}")
}

/// Where the tapes on the shelf are kept.
pub const TAPES_KEY: &str = "endless-lofi-tapes";

/// A value kept in local storage: `Some("")` if there is none yet, `None`
/// if the page may not keep anything.
pub fn stored(key: &str) -> Option<String> {
    let s = window()?.local_storage().ok()??;
    Some(s.get_item(key).ok().flatten().unwrap_or_default())
}

pub fn store(key: &str, value: &str) {
    if let Some(Ok(Some(s))) = window().map(|w| w.local_storage()) {
        let _ = s.set_item(key, value);
    }
}

/// `?audio=direct` skips the media element route (see `audio.rs`).
pub fn wants_direct_audio() -> bool {
    window()
        .and_then(|w| w.location().search().ok())
        .is_some_and(|s| s.contains("audio=direct"))
}

/// A short random seed, easy to read out and type.
pub fn random_seed() -> u64 {
    1 + (js_sys::Math::random() * 999_999.0) as u64
}

/// A line in the browser console.
pub fn log(message: &str) {
    web_sys::console::warn_1(&JsValue::from_str(message));
}

/// Fetch a file as bytes.
pub async fn fetch_bytes(url: &str) -> Result<ArrayBuffer, JsValue> {
    let w = window().ok_or("no window")?;
    let response: web_sys::Response = JsFuture::from(w.fetch_with_str(url)).await?.dyn_into()?;
    if !response.ok() {
        return Err(format!("{url}: HTTP {}", response.status()).into());
    }
    JsFuture::from(response.array_buffer()?).await?.dyn_into()
}

/// Share a link: the share sheet where there is one (phones), else the
/// clipboard. Returns what happened, for a short notice.
pub async fn share(url: &str, title: &str) -> &'static str {
    let Some(navigator) = window().map(|w| JsValue::from(w.navigator())) else {
        return "could not share";
    };
    if let Some(share) = get(&navigator, "share").and_then(|f| f.dyn_into::<Function>().ok()) {
        let data = Object::new();
        let _ = Reflect::set(&data, &"title".into(), &title.into());
        let _ = Reflect::set(&data, &"url".into(), &url.into());
        if let Ok(p) = share.call1(&navigator, &data) {
            if let Ok(p) = p.dyn_into::<js_sys::Promise>() {
                return match JsFuture::from(p).await {
                    Ok(_) => "shared",
                    Err(_) => "",
                };
            }
        }
    }
    let write = get(&navigator, "clipboard")
        .and_then(|c| Some((get(&c, "writeText")?.dyn_into::<Function>().ok()?, c)));
    if let Some((write, clipboard)) = write {
        if let Ok(p) = write.call1(&clipboard, &url.into()) {
            if let Ok(p) = p.dyn_into::<js_sys::Promise>() {
                if JsFuture::from(p).await.is_ok() {
                    return "link copied";
                }
            }
        }
    }
    "could not share"
}

/// On iOS, ask for the playback audio session, which plays with the
/// silent switch on and keeps playing when the screen locks.
pub fn prefer_playback_session() {
    if let Some(session) = window().and_then(|w| get(&w.navigator(), "audioSession")) {
        let _ = Reflect::set(&session, &"type".into(), &"playback".into());
    }
}

fn media_session() -> Option<JsValue> {
    window().and_then(|w| get(&w.navigator(), "mediaSession"))
}

/// Route media keys and lock-screen controls to `events`. Call once.
pub fn listen_media_session(events: UnboundedSender<Event>) {
    let Some(session) = media_session() else {
        return;
    };
    let Some(set) = get(&session, "setActionHandler").and_then(|f| f.dyn_into::<Function>().ok())
    else {
        return;
    };
    let actions = [
        ("play", Event::MediaPlay),
        ("pause", Event::MediaPause),
        ("nexttrack", Event::MediaNext),
    ];
    for (action, event) in actions {
        let events = events.clone();
        let handler = Closure::<dyn FnMut()>::new(move || {
            let _ = events.unbounded_send(event.clone());
        });
        let _ = set.call2(&session, &action.into(), handler.as_ref());
        // The handler lives as long as the page.
        handler.forget();
    }
}

/// What the lock screen and the browser's media controls show.
pub fn set_media_metadata(title: &str, album: &str, playing: bool) {
    let Some(session) = media_session() else {
        return;
    };
    let _ = Reflect::set(
        &session,
        &"playbackState".into(),
        &(if playing { "playing" } else { "paused" }).into(),
    );
    let Some(class) = window()
        .and_then(|w| get(&w, "MediaMetadata"))
        .and_then(|c| c.dyn_into::<Function>().ok())
    else {
        return;
    };
    let init = Object::new();
    let _ = Reflect::set(&init, &"title".into(), &title.into());
    let _ = Reflect::set(&init, &"artist".into(), &"endless-lofi".into());
    let _ = Reflect::set(&init, &"album".into(), &album.into());
    let art = Object::new();
    let _ = Reflect::set(&art, &"src".into(), &"icon-512.png".into());
    let _ = Reflect::set(&art, &"sizes".into(), &"512x512".into());
    let _ = Reflect::set(&art, &"type".into(), &"image/png".into());
    let _ = Reflect::set(&init, &"artwork".into(), &Array::of1(&art));
    if let Ok(metadata) = Reflect::construct(&class, &Array::of1(&init)) {
        let _ = Reflect::set(&session, &"metadata".into(), &metadata);
    }
}

/// Keys pressed outside form fields, the page being hidden or shown, and
/// a new link in the address bar. Call once.
pub fn listen_page(events: UnboundedSender<Event>) {
    let Some(document) = window().and_then(|w| w.document()) else {
        return;
    };
    let keys = events.clone();
    let on_key =
        Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |e: web_sys::KeyboardEvent| {
            let tag = e
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .map(|el| el.tag_name())
                .unwrap_or_default();
            let key = e.key();
            // Form fields keep their keys; a focused button already answers
            // Space and Enter by clicking itself.
            let in_field = matches!(tag.as_str(), "INPUT" | "TEXTAREA" | "SELECT");
            let clicks =
                matches!(tag.as_str(), "BUTTON" | "SUMMARY") && (key == " " || key == "Enter");
            if in_field || clicks || e.ctrl_key() || e.meta_key() || e.alt_key() {
                return;
            }
            if key == " " {
                e.prevent_default();
            }
            let _ = keys.unbounded_send(Event::Key(key));
        });
    let _ = document.add_event_listener_with_callback("keydown", on_key.as_ref().unchecked_ref());
    on_key.forget();

    // A new link pasted into the address bar: start over from it. The
    // app's own updates use `replaceState`, which fires no `hashchange`.
    let on_hash = Closure::<dyn FnMut()>::new(|| {
        if let Some(w) = window() {
            let _ = w.location().reload();
        }
    });
    if let Some(w) = window() {
        let _ = w.add_event_listener_with_callback("hashchange", on_hash.as_ref().unchecked_ref());
    }
    on_hash.forget();

    let doc = document.clone();
    let on_visibility = Closure::<dyn FnMut()>::new(move || {
        let _ = events.unbounded_send(Event::Hidden(doc.hidden()));
    });
    let _ = document.add_event_listener_with_callback(
        "visibilitychange",
        on_visibility.as_ref().unchecked_ref(),
    );
    on_visibility.forget();
}

/// Register the service worker that makes the app work offline.
pub fn register_service_worker() {
    if let Some(w) = window() {
        if get(&w.navigator(), "serviceWorker").is_some() {
            let _ = w.navigator().service_worker().register("sw.js");
        }
    }
}

/// Wait `ms` milliseconds.
pub async fn sleep_ms(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(w) = window() {
            let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        }
    });
    let _ = JsFuture::from(promise).await;
}

/// Resolves at the next animation frame with its timestamp (ms). Browsers
/// hold animation frames while the page is hidden, so a scene waiting on
/// this stops by itself.
pub async fn next_frame() -> f64 {
    let (tx, rx) = futures_channel::oneshot::channel();
    let Some(w) = window() else {
        return f64::NAN;
    };
    let cb = Closure::once_into_js(move |t: f64| {
        let _ = tx.send(t);
    });
    if w.request_animation_frame(cb.unchecked_ref()).is_err() {
        return f64::NAN;
    }
    rx.await.unwrap_or(f64::NAN)
}

/// The scene on the pixel renderer (PLAN2 U1), unless the page was opened
/// with `?svg`: the earlier SVG room, kept for comparison.
pub fn wants_pixel_scene() -> bool {
    !query_has("svg")
}

/// The page's query has the bare word `word` (`?svg`, `?debug`).
pub fn query_has(word: &str) -> bool {
    window()
        .and_then(|w| w.location().search().ok())
        .is_some_and(|q| q.trim_start_matches('?').split('&').any(|p| p == word))
}

/// The `prefers-reduced-motion` media query.
pub fn reduced_motion() -> bool {
    window()
        .and_then(|w| {
            w.match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|q| q.matches())
}

thread_local! {
    /// The canvas's last CSS size, so its style is only set on a change.
    static CANVAS_CSS: std::cell::Cell<(f64, f64)> = const { std::cell::Cell::new((0.0, 0.0)) };
}

/// The size in CSS pixels of the element holding the element with id
/// `id` (the area a canvas covers); the window's if there is none.
pub fn screen(id: &str) -> (f64, f64) {
    let Some(w) = window() else {
        return (16.0, 9.0);
    };
    let parent = w
        .document()
        .and_then(|d| d.get_element_by_id(id))
        .and_then(|e| e.parent_element());
    if let Some(p) = parent {
        let (cw, ch) = (p.client_width(), p.client_height());
        if cw > 0 && ch > 0 {
            return (cw as f64, ch as f64);
        }
    }
    let size = |v: Result<JsValue, JsValue>| v.ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
    (size(w.inner_width()), size(w.inner_height()))
}

/// Put an RGBA frame of `w` × `h` on the canvas with id `id`, and size the
/// canvas to cover its parent by a whole number of device pixels per scene
/// pixel (CSS keeps it at the bottom, centred, and crops the rest).
pub fn present(id: &str, rgba: &[u8], w: u32, h: u32) {
    let Some(canvas) = paint(id, rgba, w, h) else {
        return;
    };
    let Some(win) = window() else { return };
    let dpr = win.device_pixel_ratio().max(1.0);
    let (vw, vh) = screen(id);
    // Device pixels per scene pixel: enough to cover both ways.
    let k = ((vw * dpr / w as f64).max(vh * dpr / h as f64))
        .ceil()
        .max(1.0);
    let css = (w as f64 * k / dpr, h as f64 * k / dpr);
    if CANVAS_CSS.with(|c| c.replace(css)) != css {
        let style = canvas.style();
        let _ = style.set_property("width", &format!("{}px", css.0));
        let _ = style.set_property("height", &format!("{}px", css.1));
    }
}

/// Put an RGBA frame on the canvas with id `id`, resizing its backing
/// store to the frame; its size on screen is left to the page.
pub fn paint(id: &str, rgba: &[u8], w: u32, h: u32) -> Option<web_sys::HtmlCanvasElement> {
    let win = window()?;
    let el = win.document()?.get_element_by_id(id)?;
    let canvas = el.dyn_into::<web_sys::HtmlCanvasElement>().ok()?;
    let ctx = canvas
        .get_context("2d")
        .ok()??
        .dyn_into::<web_sys::CanvasRenderingContext2d>()
        .ok()?;
    let img =
        web_sys::ImageData::new_with_u8_clamped_array_and_sh(wasm_bindgen::Clamped(rgba), w, h)
            .ok()?;
    if canvas.width() != w || canvas.height() != h {
        canvas.set_width(w);
        canvas.set_height(h);
    }
    let _ = ctx.put_image_data(&img, 0.0, 0.0);
    Some(canvas)
}

thread_local! {
    /// The screen wake lock held in full screen (a `WakeLockSentinel`).
    static WAKE_LOCK: std::cell::RefCell<Option<JsValue>> = const { std::cell::RefCell::new(None) };
}

/// Enter full screen and ask to keep the screen awake, or leave both.
/// The wake lock goes through `Reflect` (web-sys has it only behind its
/// unstable APIs); browsers without it just go full screen.
pub fn toggle_full_screen() {
    let Some(w) = window() else { return };
    let Some(doc) = w.document() else { return };
    if doc.fullscreen_element().is_some() {
        doc.exit_fullscreen();
        if let Some(lock) = WAKE_LOCK.with(|l| l.borrow_mut().take()) {
            if let Ok(release) = Reflect::get(&lock, &"release".into()) {
                if let Ok(f) = release.dyn_into::<Function>() {
                    let _ = f.call0(&lock);
                }
            }
        }
        return;
    }
    if let Some(root) = doc.document_element() {
        let _ = root.request_fullscreen();
    }
    let lock = Reflect::get(&w.navigator(), &"wakeLock".into()).ok();
    let request = lock
        .as_ref()
        .filter(|l| !l.is_undefined())
        .and_then(|l| Reflect::get(l, &"request".into()).ok())
        .and_then(|f| f.dyn_into::<Function>().ok());
    if let (Some(lock), Some(request)) = (lock, request) {
        if let Ok(promise) = request.call1(&lock, &"screen".into()) {
            if let Ok(promise) = promise.dyn_into::<js_sys::Promise>() {
                wasm_bindgen_futures::spawn_local(async move {
                    if let Ok(sentinel) = JsFuture::from(promise).await {
                        WAKE_LOCK.with(|l| *l.borrow_mut() = Some(sentinel));
                    }
                });
            }
        }
    }
}

/// The local time in hours and the days since 1970 (UTC).
pub fn local_time() -> (f32, f64) {
    let d = js_sys::Date::new_0();
    let hour = d.get_hours() as f32 + d.get_minutes() as f32 / 60.0;
    (hour, d.get_time() / 86_400_000.0)
}

/// The CSS size the canvas was last shown at (`present`).
pub fn canvas_size(_id: &str) -> (f64, f64) {
    CANVAS_CSS.with(|c| c.get())
}

/// Open the `<details>` holding the element with id `id`, if any, and
/// focus the element.
pub fn reveal(id: &str) {
    let Some(el) = window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
    else {
        return;
    };
    if let Ok(Some(details)) = el.closest("details") {
        let _ = details.set_attribute("open", "");
    }
    if let Ok(el) = el.dyn_into::<web_sys::HtmlElement>() {
        let _ = el.focus();
    }
}
