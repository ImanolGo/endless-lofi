// No console window behind the app on Windows (release builds).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! endless-lofi in a desktop window: the shared screen (`endless-lofi-ui`)
//! in a Dioxus desktop webview, on the desktop's `Host` (`host.rs`), with
//! the engine on a cpal audio thread (`sound.rs`). The terminal player
//! (`apps/endless-lofi-desktop`) stays.

mod host;
mod media;
mod sound;
mod tray;

use std::rc::Rc;

use dioxus::desktop::tao::window::Icon;
use dioxus::desktop::{use_muda_event_handler, Config, LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use endless_lofi_ui::{App, HostRef, STYLE};

/// The page's background, also the window's before the page paints.
const BACKGROUND: (u8, u8, u8, u8) = (0x1b, 0x20, 0x30, 0xff);

/// The app's id: the name of its desktop entry, metainfo and icon
/// (`packaging/linux`), and on Wayland the window's app id.
pub const APP_ID: &str = "io.github.ImanolGo.endless_lofi";

/// The web app's icon, for the window and the tray.
pub const ICON: &[u8] = include_bytes!("../../endless-lofi-web/static/icon-192.png");

fn main() {
    // GTK 3 names the Wayland window after the program, so the desktop
    // finds its entry and icon. (Dioxus builds the GTK application itself,
    // without an id.)
    #[cfg(target_os = "linux")]
    glib::set_prgname(Some(APP_ID));
    let window = WindowBuilder::new()
        .with_title("endless-lofi")
        .with_inner_size(LogicalSize::new(960.0, 640.0))
        .with_min_inner_size(LogicalSize::new(360.0, 560.0))
        .with_window_icon(dioxus::desktop::icon_from_memory::<Icon>(ICON).ok());
    let config = Config::new()
        .with_window(window)
        .with_menu(None)
        .with_background_color(BACKGROUND)
        .with_custom_head(format!("<style>{STYLE}</style>"));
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
