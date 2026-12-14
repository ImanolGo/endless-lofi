//! The desktop as the screen's `Host`: sound from `sound.rs`, the link
//! kept in a small settings file, sharing by copying the web app's link,
//! and what plays in the window title, the tray (`tray.rs`) and the
//! desktop's media controls (`media.rs`).

use std::cell::{Cell, RefCell};
use std::hash::{BuildHasher, Hasher};
use std::path::PathBuf;
use std::rc::Rc;

use dioxus::desktop::trayicon::menu::MenuId;
use dioxus::desktop::WindowCloseBehaviour;
use endless_lofi_core::Mood;
use endless_lofi_ui::status::Status;
use endless_lofi_ui::{Event, Host, Later, Sound, Started};
use futures_channel::mpsc::UnboundedSender;

use crate::media::Media;
use crate::tray::{Pick, Tray};
use crate::TRAY_ICON;

/// The native player as the screen's `Sound`.
struct DesktopSound(endless_lofi_player::Player);

impl Sound for DesktopSound {
    fn send(&self, command: endless_lofi_core::Command) {
        self.0.send(command)
    }

    fn resume(&self) {
        self.0.resume()
    }

    fn suspend(&self) {
        self.0.suspend()
    }
}

/// When the app started, for `next_frame`'s times.
static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Where the web app lives: shared links open there.
const WEB_APP: &str = "https://imanolgo.github.io/endless-lofi/";

#[derive(Default)]
pub struct DesktopHost {
    /// Kept open: on X11 the copied text lasts as long as its owner.
    clipboard: RefCell<Option<arboard::Clipboard>>,
    tray: RefCell<Option<Tray>>,
    media: RefCell<Option<Media>>,
    /// To the screen: menu picks become its events.
    events: RefCell<Option<UnboundedSender<Event>>>,
    /// The CSS size the scene was last shown at, for taps.
    canvas_css: Cell<(f64, f64)>,
    /// The local time's offset from UTC (hours), as the page's clock
    /// knows it; asked at start and every hour (`listen`).
    utc_offset_h: Rc<Cell<Option<f64>>>,
}

/// The page's side of the pixel scene: put a frame (base64 RGBA) on a
/// canvas, sized to `cw` × `ch` CSS pixels when given. Goes in the head.
pub const SCENE_JS: &str = "window.__lofi={put(id,b,w,h,cw,ch){\
const c=document.getElementById(id);if(!c)return;\
const s=atob(b),a=new Uint8ClampedArray(s.length);\
for(let i=0;i<s.length;i++)a[i]=s.charCodeAt(i);\
if(c.width!==w||c.height!==h){c.width=w;c.height=h;}\
c.getContext('2d').putImageData(new ImageData(a,w,h),0,0);\
if(cw){const W=cw+'px',H=ch+'px';\
if(c.style.width!==W)c.style.width=W;if(c.style.height!==H)c.style.height=H;}}};";

/// Put a frame on a canvas, through `SCENE_JS`; `css` sizes it on screen.
fn put(canvas: &str, rgba: &[u8], w: u32, h: u32, css: Option<(f64, f64)>) {
    let (cw, ch) = css.unwrap_or((0.0, 0.0));
    let js = format!(
        "window.__lofi&&__lofi.put({canvas:?},\"{}\",{w},{h},{cw},{ch})",
        base64(rgba)
    );
    let _ = dioxus::document::eval(&js);
}

/// Standard base64, for frames sent to the page.
fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The window's inner size in CSS pixels, and its device pixel ratio.
fn window_css() -> (f64, f64, f64) {
    let w = dioxus::desktop::window();
    let dpr = w.scale_factor().max(1.0);
    let size = w.inner_size().to_logical::<f64>(dpr);
    (size.width, size.height, dpr)
}

impl DesktopHost {
    /// A tray menu entry was picked.
    pub fn menu_event(&self, id: &MenuId) {
        let pick = self.tray.borrow().as_ref().and_then(|t| t.pick(id));
        match pick {
            Some(Pick::Quit) => self.quit(),
            Some(Pick::Event(e)) => {
                if let Some(tx) = self.events.borrow().as_ref() {
                    let _ = tx.unbounded_send(e);
                }
            }
            None => {}
        }
    }
}

impl Host for DesktopHost {
    fn start(
        &self,
        seed: u64,
        mood: Mood,
        events: UnboundedSender<Event>,
    ) -> Result<Started, String> {
        let player = endless_lofi_player::start(seed, mood, move |json| {
            events.unbounded_send(Event::Status(json)).is_ok()
        })
        .map_err(|e| format!("Could not start the sound: {e}"))?;
        Ok(Box::pin(async move {
            Ok(Rc::new(DesktopSound(player)) as Rc<dyn Sound>)
        }))
    }

    fn random_seed(&self) -> u64 {
        // Different every run (std's hasher keys are random), and short.
        let x = std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish();
        1 + x % 999_999
    }

    fn saved_link(&self) -> String {
        settings_file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .unwrap_or_default()
    }

    fn save_link(&self, fragment: &str) {
        let mood = fragment
            .trim_start_matches('#')
            .split('&')
            .find_map(|kv| kv.strip_prefix("mood="))
            .and_then(Mood::from_name);
        if let (Some(t), Some(m)) = (self.tray.borrow().as_ref(), mood) {
            t.choose(m);
        }
        if let Some(f) = settings_file() {
            if let Some(dir) = f.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(f, fragment);
        }
    }

    fn tapes(&self) -> Option<String> {
        let f = tapes_file()?;
        Some(std::fs::read_to_string(f).unwrap_or_default())
    }

    fn save_tapes(&self, tapes: &str) {
        if let Some(f) = tapes_file() {
            if let Some(dir) = f.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(f, tapes);
        }
    }

    fn share(&self, fragment: &str, _title: &str) -> Later<&'static str> {
        let url = format!("{WEB_APP}{fragment}");
        let mut clipboard = self.clipboard.borrow_mut();
        if clipboard.is_none() {
            *clipboard = arboard::Clipboard::new().ok();
        }
        let done = match clipboard.as_mut().map(|c| c.set_text(url)) {
            Some(Ok(())) => "link copied",
            _ => "could not copy the link",
        };
        Box::pin(async move { done })
    }

    /// The next frame, about 60 a second, timed from the app's start: the
    /// scene's fades and the meter's beat need a clock (the default has
    /// none).
    fn next_frame(&self) -> Later<f64> {
        let tick = self.sleep_ms(1000 / 60);
        let start = *START.get_or_init(std::time::Instant::now);
        Box::pin(async move {
            tick.await;
            start.elapsed().as_secs_f64() * 1000.0
        })
    }

    fn sleep_ms(&self, ms: u32) -> Later<()> {
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(ms as u64));
            let _ = tx.send(());
        });
        Box::pin(async move {
            let _ = rx.await;
        })
    }

    fn now_playing(&self, st: &Status) {
        let title = if st.playing {
            format!("{} · endless-lofi", st.title())
        } else {
            "endless-lofi".to_string()
        };
        dioxus::desktop::window().set_title(&title);
        if let Some(t) = self.tray.borrow().as_ref() {
            t.show(st);
        }
        if let Some(m) = self.media.borrow_mut().as_mut() {
            m.show(st);
        }
    }

    fn listen(&self, events: UnboundedSender<Event>) {
        watch_utc_offset(self.utc_offset_h.clone());
        *self.media.borrow_mut() = Media::new(events.clone());
        *self.events.borrow_mut() = Some(events);
        let tray = dioxus::desktop::icon_from_memory(TRAY_ICON)
            .map_err(|e| e.to_string())
            .and_then(Tray::new);
        match tray {
            Ok(t) => {
                // With a tray, closing the window keeps the music; quit
                // from the tray. Without one, closing quits.
                dioxus::desktop::window().set_close_behavior(WindowCloseBehaviour::WindowHides);
                *self.tray.borrow_mut() = Some(t);
            }
            Err(e) => eprintln!("endless-lofi: no tray icon ({e})"),
        }
    }

    fn raise(&self) {
        let w = dioxus::desktop::window();
        w.set_visible(true);
        w.set_minimized(false);
        w.set_focus();
    }

    fn quit(&self) {
        // The link is saved on every change, and the audio stream needs
        // no goodbye.
        std::process::exit(0);
    }

    fn keys_from_page(&self) -> bool {
        false
    }

    /// The pixel scene, unless `ENDLESS_LOFI_SVG` asks for the SVG room.
    fn pixel_scene(&self) -> bool {
        std::env::var_os("ENDLESS_LOFI_SVG").is_none()
    }

    /// `ENDLESS_LOFI_DEBUG` shows the scene's debug panel.
    fn debug(&self) -> bool {
        std::env::var_os("ENDLESS_LOFI_DEBUG").is_some()
    }

    fn present(&self, canvas: &str, rgba: &[u8], w: u32, h: u32) {
        // As the web build does: a whole number of device pixels per
        // scene pixel, enough to cover the backdrop both ways.
        let (vw, vh) = self.screen(canvas);
        let dpr = window_css().2;
        let k = (vw * dpr / w as f64)
            .max(vh * dpr / h as f64)
            .ceil()
            .max(1.0);
        let css = (w as f64 * k / dpr, h as f64 * k / dpr);
        self.canvas_css.set(css);
        put(canvas, rgba, w, h, Some(css));
    }

    fn paint(&self, canvas: &str, rgba: &[u8], w: u32, h: u32) {
        put(canvas, rgba, w, h, None);
    }

    /// The backdrop the scene covers (style.css): the window, or its top
    /// 58% when the window stands upright.
    fn screen(&self, _canvas: &str) -> (f64, f64) {
        let (w, h, _) = window_css();
        if w <= 0.0 || h <= 0.0 {
            (16.0, 9.0)
        } else if h >= w {
            (w, h * 0.58)
        } else {
            (w, h)
        }
    }

    fn canvas_size(&self, _canvas: &str) -> (f64, f64) {
        self.canvas_css.get()
    }

    fn local_time(&self) -> Option<(f32, f64)> {
        let offset = self.utc_offset_h.get()?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs_f64();
        let hour = (now / 3600.0 + offset).rem_euclid(24.0);
        Some((hour as f32, now / 86_400.0))
    }

    fn reveal(&self, id: &str) {
        let js = format!(
            "{{const e=document.getElementById({id:?});\
if(e){{const d=e.closest('details');if(d)d.open=true;e.focus();}}}}"
        );
        let _ = dioxus::document::eval(&js);
    }
}

/// Ask the page for the local time's offset from UTC now and every hour
/// (daylight saving moves it), for `local_time`.
fn watch_utc_offset(offset: Rc<Cell<Option<f64>>>) {
    dioxus::prelude::spawn(async move {
        loop {
            let e = dioxus::document::eval("return -new Date().getTimezoneOffset() / 60;");
            if let Ok(v) = e.join::<f64>().await {
                offset.set(Some(v));
            }
            let (tx, rx) = futures_channel::oneshot::channel::<()>();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3600));
                let _ = tx.send(());
            });
            let _ = rx.await;
        }
    });
}

/// `endless-lofi/link` in the platform's settings folder.
/// The tapes on the shelf, next to the settings.
fn tapes_file() -> Option<PathBuf> {
    Some(settings_file()?.with_file_name("tapes"))
}

fn settings_file() -> Option<PathBuf> {
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let dir = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home().map(|h| h.join(".config")))
    }?;
    Some(dir.join("endless-lofi").join("link"))
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_pads_as_the_standard_says() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0, 255, 128, 7]), "AP+ABw==");
    }
}
