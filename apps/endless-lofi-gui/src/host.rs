//! The desktop as the screen's `Host`: sound from `sound.rs`, the link
//! kept in a small settings file, sharing by copying the web app's link,
//! and what plays in the window title, the tray (`tray.rs`) and the
//! desktop's media controls (`media.rs`).

use std::cell::RefCell;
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
