//! endless-lofi in the browser: the shared screen (`endless-lofi-ui`) on
//! the browser's `Host` (`host.rs`), with the engine in an AudioWorklet
//! (`audio.rs`). Build with `cargo xtask web`.

// Off the web, only the tests use the modules.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod android;
mod audio;
mod host;
mod web;

#[cfg(target_arch = "wasm32")]
fn main() {
    dioxus::launch(root);
}

#[cfg(target_arch = "wasm32")]
fn root() -> dioxus::prelude::Element {
    use dioxus::prelude::*;
    use endless_lofi_ui::{App, HostRef};
    use std::rc::Rc;
    // Made once, not on every render. Inside the Android app, the app's
    // bridge plays the sound.
    let host = use_hook(|| {
        if android::present() {
            HostRef(Rc::new(android::AndroidHost))
        } else {
            HostRef(Rc::new(host::WebHost::default()))
        }
    });
    rsx! { App { host } }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("endless-lofi-web runs in a browser: build it with `cargo xtask web`.");
}
