//! What the screen needs from its platform.

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

use endless_lofi_core::{Command, Mood};

use crate::status::Status;
use futures_channel::mpsc::UnboundedSender;

/// A future that runs on the UI thread.
pub type Later<T> = Pin<Box<dyn Future<Output = T>>>;

/// The rest of starting the sound, after the synchronous part.
pub type Started = Later<Result<Rc<dyn Sound>, String>>;

/// Something from outside the screen's own buttons.
#[derive(Clone, Debug)]
pub enum Event {
    /// The engine's status, as `endless_lofi_wasm::write_status` writes it.
    Status(String),
    /// Media keys, headset buttons, lock-screen controls and tray menus.
    MediaPlay,
    MediaPause,
    MediaToggle,
    MediaNext,
    /// A mood picked outside the screen (a tray menu).
    Mood(Mood),
    /// Bring the window forward (`Host::raise`).
    Raise,
    /// Leave the app (`Host::quit`), from a tray or the desktop.
    Quit,
    /// A key pressed outside form fields (`Host::keys_from_page`).
    Key(String),
    /// The page or window was hidden (`true`) or shown again.
    Hidden(bool),
}

/// The running sound.
pub trait Sound {
    fn send(&self, command: Command);
    /// Restart the audio clock after `suspend`.
    fn resume(&self);
    /// Stop the audio clock once a pause has faded out.
    fn suspend(&self);
    fn set_hidden(&self, _hidden: bool) {}
}

/// The platform: the browser or the desktop.
pub trait Host {
    /// Start the sound at `seed` and `mood`, its status going to `events`.
    /// Called inside the tap on play: the synchronous part runs now
    /// (browsers only start audio from a user gesture), the rest in the
    /// returned future. An `Err` is a message for the screen.
    fn start(
        &self,
        seed: u64,
        mood: Mood,
        events: UnboundedSender<Event>,
    ) -> Result<Started, String>;
    /// A short random seed, easy to read out and type.
    fn random_seed(&self) -> u64;
    /// The link to start from (`link::Link::parse`), and keeping it.
    fn saved_link(&self) -> String;
    fn save_link(&self, fragment: &str);
    /// Share the link; the answer is a short notice, or empty for none.
    fn share(&self, fragment: &str) -> Later<&'static str>;
    fn sleep_ms(&self, ms: u32) -> Later<()>;
    /// What plays, for media controls, a tray or the window title. Called
    /// when the track, the mood or playing changes.
    fn now_playing(&self, status: &Status);
    /// Show and focus the window, where there is one.
    fn raise(&self) {}
    /// Leave the app, where an app can.
    fn quit(&self) {}
    /// Start sending events from outside the screen (media keys, page
    /// visibility, keys). Called once.
    fn listen(&self, events: UnboundedSender<Event>);
    /// True if `listen` sends the keyboard shortcuts itself; otherwise the
    /// screen listens for them on its root element.
    fn keys_from_page(&self) -> bool;
}
