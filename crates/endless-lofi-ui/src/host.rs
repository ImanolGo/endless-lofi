//! What the screen needs from its platform.

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

use endless_lofi_core::{Command, Mood, ReplayVersion};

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
        version: ReplayVersion,
        events: UnboundedSender<Event>,
    ) -> Result<Started, String>;
    /// A short random seed, easy to read out and type.
    fn random_seed(&self) -> u64;
    /// The link to start from (`link::Link::parse`), and keeping it.
    fn saved_link(&self) -> String;
    fn save_link(&self, fragment: &str);
    /// Share the link, titled `title` where the platform shows one; the
    /// answer is a short notice, or empty for none.
    fn share(&self, fragment: &str, title: &str) -> Later<&'static str>;
    /// The tapes on the shelf (`tapes::write`), or `None` where there is
    /// nowhere to keep them (and no shelf).
    fn tapes(&self) -> Option<String> {
        None
    }
    fn save_tapes(&self, _tapes: &str) {}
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
    /// True to draw the scene on the pixel renderer (`pixels`, PLAN2 U1),
    /// shown with `present`; otherwise the SVG room is drawn.
    fn pixel_scene(&self) -> bool {
        false
    }
    /// Show the scene's debug panel, which pins its knobs (`?debug` on
    /// the web).
    fn debug(&self) -> bool {
        false
    }
    /// Show a `w` × `h` RGBA frame of the pixel scene on the canvas with
    /// id `canvas`, sized to fit the backdrop.
    fn present(&self, _canvas: &str, _rgba: &[u8], _w: u32, _h: u32) {}
    /// Put a `w` × `h` RGBA frame on the canvas with id `canvas` as it is,
    /// its size on screen left to the page (the scene picker's thumbnails).
    fn paint(&self, _canvas: &str, _rgba: &[u8], _w: u32, _h: u32) {}
    /// The size in CSS pixels of the area the canvas with id `canvas`
    /// covers (its parent), for the frame's shape.
    fn screen(&self, _canvas: &str) -> (f64, f64) {
        (16.0, 9.0)
    }
    /// Resolves at the next animation frame, with its time in ms (paused
    /// while the page is hidden).
    fn next_frame(&self) -> Later<f64> {
        let tick = self.sleep_ms(1000 / 60);
        Box::pin(async move {
            tick.await;
            f64::NAN
        })
    }
    /// True if the platform asks for less motion: the scene shows one
    /// still frame, changing only its palette.
    fn reduced_motion(&self) -> bool {
        false
    }
    /// Enter full screen, keeping the screen awake while in it, or leave
    /// it. Where there is none, nothing.
    fn full_screen(&self) {}
    /// The local time in hours (0..24) and the days since 1970 (UTC), for
    /// the scene's sky and moon; `None` where there is no clock to ask.
    fn local_time(&self) -> Option<(f32, f64)> {
        None
    }
    /// The size in CSS pixels the canvas with id `canvas` is shown at, to
    /// map a tap on it to scene pixels; (0, 0) if unknown.
    fn canvas_size(&self, _canvas: &str) -> (f64, f64) {
        (0.0, 0.0)
    }
    /// Show the control with id `id` (opening the drawer it is in) and
    /// focus it.
    fn reveal(&self, _id: &str) {}
}
