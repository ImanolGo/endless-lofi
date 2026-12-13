//! The endless-lofi screen (docs/PLAN.md section 5), in Dioxus, shared by
//! the web app (`apps/endless-lofi-web`) and the desktop window
//! (`apps/endless-lofi-gui`). Everything platform-specific (making sound,
//! timers, where the link is kept, sharing, media controls) goes through
//! the [`Host`] each app supplies; the screen only sees status JSON
//! (`endless_lofi_wasm::write_status`) and sends `Command`s.

mod app;
pub mod beach;
pub mod clock;
pub mod companion;
mod host;
pub mod link;
pub mod pixels;
pub mod rooftop;
pub mod room;
mod scene;
pub mod status;
pub mod tapes;
pub mod train;
pub mod view;

pub use app::{App, HostRef};
pub use host::{Event, Host, Later, Sound, Started};

/// The stylesheet, for the desktop window to inline (the web site serves
/// it as `style.css`).
pub const STYLE: &str = include_str!("../style.css");
