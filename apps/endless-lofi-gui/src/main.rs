//! endless-lofi in a desktop window: the shared screen (`endless-lofi-ui`)
//! in a Dioxus desktop webview, on the desktop's `Host` (`host.rs`), with
//! the engine on a cpal audio thread (`endless-lofi-player`). The terminal player
//! (`apps/endless-lofi-desktop`) stays.

mod host;
mod media;
mod tray;

use std::rc::Rc;

use dioxus::desktop::tao::window::Icon;
use dioxus::desktop::{use_muda_event_handler, Config, LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use endless_lofi_ui::{App, HostRef, STYLE};

/// The page's background, also the window's before the page paints.
const BACKGROUND: (u8, u8, u8, u8) = (0x1b, 0x20, 0x30, 0xff);

/// The web app's icon, for the window.
pub const ICON: &[u8] = include_bytes!("../../endless-lofi-web/static/icon-192.png");

/// The small drawing of the icon, which stays sharp at tray sizes.
pub const TRAY_ICON: &[u8] = include_bytes!("../../endless-lofi-web/static/icon-32.png");

fn main() {
    let window = WindowBuilder::new()
        .with_title("endless-lofi")
        .with_inner_size(LogicalSize::new(960.0, 640.0))
        .with_min_inner_size(LogicalSize::new(360.0, 560.0))
        .with_window_icon(dioxus::desktop::icon_from_memory::<Icon>(ICON).ok());
    // The page is served as text/html with no charset: the meta tag makes
    // it UTF-8 (the drawer's ▴, the scene's names). Then the scene's side
    // of the pixel renderer (`host::SCENE_JS`).
    let config = Config::new()
        .with_window(window)
        .with_menu(None)
        .with_background_color(BACKGROUND)
        .with_custom_head(format!(
            "<meta charset=\"utf-8\"><style>{STYLE}</style><script>{}</script>",
            host::SCENE_JS
        ));
    LaunchBuilder::desktop().with_cfg(config).launch(root);
}

fn root() -> Element {
    // Made once, not on every render.
    let desktop = use_hook(|| Rc::new(host::DesktopHost::default()));
    let tray_host = desktop.clone();
    // Tray clicks arrive as menu-bar events: muda keeps the first event
    // handler set, and Dioxus sets the menu bar's before the tray's.
    use_muda_event_handler(move |e| tray_host.menu_event(e.id()));
    let host = use_hook(|| HostRef(desktop.clone()));
    rsx! { App { host } }
}
