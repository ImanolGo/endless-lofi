//! The desktop as the screen's `Host`: sound from `sound.rs`, the link
//! kept in a small settings file, sharing by copying the web app's link,
//! and what plays in the window title.

use std::cell::RefCell;
use std::hash::{BuildHasher, Hasher};
use std::path::PathBuf;
use std::rc::Rc;

use endless_lofi_core::Mood;
use endless_lofi_ui::{Event, Host, Later, Sound, Started};
use futures_channel::mpsc::UnboundedSender;

use crate::sound;

/// Where the web app lives: shared links open there.
const WEB_APP: &str = "https://imanolgo.github.io/endless-lofi/";

#[derive(Default)]
pub struct DesktopHost {
    /// Kept open: on X11 the copied text lasts as long as its owner.
    clipboard: RefCell<Option<arboard::Clipboard>>,
}

impl Host for DesktopHost {
    fn start(
        &self,
        seed: u64,
        mood: Mood,
        events: UnboundedSender<Event>,
    ) -> Result<Started, String> {
        let sound = sound::start(seed, mood, events)
            .map_err(|e| format!("Could not start the sound: {e}"))?;
        Ok(Box::pin(async move { Ok(Rc::new(sound) as Rc<dyn Sound>) }))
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
        if let Some(f) = settings_file() {
            if let Some(dir) = f.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(f, fragment);
        }
    }

    fn share(&self, fragment: &str) -> Later<&'static str> {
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

    fn now_playing(&self, title: &str, _detail: &str, playing: bool) {
        let title = if playing {
            format!("{title} · endless-lofi")
        } else {
            "endless-lofi".to_string()
        };
        dioxus::desktop::window().set_title(&title);
    }

    fn listen(&self, _events: UnboundedSender<Event>) {}

    fn keys_from_page(&self) -> bool {
        false
    }
}

/// `endless-lofi/link` in the platform's settings folder.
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
