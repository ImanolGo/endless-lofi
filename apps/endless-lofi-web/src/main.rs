//! endless-lofi in the browser. See `audio.rs` for how sound is made and
//! `app.rs` for the screen. Build with `cargo xtask web`.

// Off the web, only the tests use the modules.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod app;
mod audio;
mod link;
mod scene;
mod status;
mod web;

#[cfg(target_arch = "wasm32")]
fn main() {
    dioxus::launch(app::App);
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("endless-lofi-web runs in a browser: build it with `cargo xtask web`.");
}
