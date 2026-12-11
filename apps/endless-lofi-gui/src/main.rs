//! endless-lofi in a desktop window: the shared screen (`endless-lofi-ui`)
//! in a Dioxus desktop webview, on the desktop's `Host` (`host.rs`), with
//! the engine on a cpal audio thread (`sound.rs`). The terminal player
//! (`apps/endless-lofi-desktop`) stays.

mod host;
mod sound;

use std::rc::Rc;

use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use endless_lofi_ui::{App, HostRef, STYLE};

/// The page's background, also the window's before the page paints.
const BACKGROUND: (u8, u8, u8, u8) = (0x1b, 0x20, 0x30, 0xff);

fn main() {
    let window = WindowBuilder::new()
        .with_title("endless-lofi")
        .with_inner_size(LogicalSize::new(960.0, 640.0))
        .with_min_inner_size(LogicalSize::new(360.0, 560.0));
    let config = Config::new()
        .with_window(window)
        .with_menu(None)
        .with_background_color(BACKGROUND)
        .with_custom_head(format!("<style>{STYLE}</style>"));
    LaunchBuilder::desktop().with_cfg(config).launch(root);
}

fn root() -> Element {
    // Made once, not on every render.
    let host = use_hook(|| HostRef(Rc::new(host::DesktopHost::default())));
    rsx! { App { host } }
}
