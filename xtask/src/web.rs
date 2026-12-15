//! `cargo xtask web [out]`: build the web app into `out` (default
//! `target/site`), a static site for any host. `cargo xtask web serve [port]`
//! builds it and serves it on localhost.
//!
//! The site holds two wasm modules:
//! - `engine.wasm`: `endless-lofi-wasm` with its C ABI, loaded by the
//!   AudioWorklet (`static/worklet.js`). No wasm-bindgen.
//! - `app.js` + `app_bg.wasm`: the Dioxus UI, through wasm-bindgen.
//!
//! with `keys.lofikit`, the sampled instruments, and `beds/<name>.lofikit`,
//! each place's recorded bed, which the page fetches once the music plays
//! (the instruments and the bed of the place playing), `style.css` from `endless-lofi-ui`, and the files in `apps/endless-lofi-web/static`. The service worker gets
//! a version from a hash of everything else, so each build replaces the
//! cache of the one before.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;

use endless_lofi_core::fx::Place;

pub(crate) const WASM: &str = "wasm32-unknown-unknown";
/// Where the places' beds go in the site.
pub(crate) const BEDS: &str = "beds";
/// What the service worker doesn't keep at install: the instruments and
/// beds, fetched when the music plays (it keeps them once fetched).
const NOT_PRECACHED: [&str; 2] = ["keys.lofikit", "beds/"];

/// Build the site into `out`. Returns the files written, sorted.
pub fn build(root: &Path, out: &Path) -> Result<Vec<String>, String> {
    cargo(
        root,
        &[
            "build",
            "--release",
            "--lib",
            "-p",
            "endless-lofi-wasm",
            "--target",
            WASM,
        ],
    )?;
    cargo(
        root,
        &[
            "build",
            "--profile",
            "web",
            "-p",
            "endless-lofi-web",
            "--target",
            WASM,
        ],
    )?;
    let target = target_dir(root);

    if out.exists() {
        // Only ever empty a folder that holds a previous build (or nothing).
        let empty = fs::read_dir(out)
            .map_err(|e| e.to_string())?
            .next()
            .is_none();
        if !empty && !(out.join("engine.wasm").is_file() && out.join("sw.js").is_file()) {
            return Err(format!(
                "{} exists and is not a previous build of the site: choose another folder",
                out.display()
            ));
        }
        fs::remove_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    fs::create_dir_all(out).map_err(|e| e.to_string())?;

    wasm_bindgen_cli_support::Bindgen::new()
        .input_path(target.join(WASM).join("web").join("endless-lofi-web.wasm"))
        .web(true)
        .map_err(|e| e.to_string())?
        .out_name("app")
        .typescript(false)
        // As the CLI does: `init()` finds app_bg.wasm next to app.js.
        .omit_default_module_path(false)
        .generate(out)
        .map_err(|e| format!("wasm-bindgen: {e}"))?;
    copy(
        &target
            .join(WASM)
            .join("release")
            .join("endless_lofi_wasm.wasm"),
        &out.join("engine.wasm"),
    )?;
    // The sampled instruments: fetched by the page once the music plays,
    // not embedded in engine.wasm, so the first download stays small. The
    // places' beds apart, one file each (`beds/<name>.lofikit`), as only
    // the place playing needs its own.
    let keys = fs::read(root.join("crates/endless-lofi-assets/data/keys.lofikit"))
        .map_err(|e| format!("keys.lofikit: {e}"))?;
    let bed = |r: &str| {
        r.strip_prefix(endless_lofi_assets::TEXTURE)
            .is_some_and(|b| Place::ALL.iter().any(|p| p.sound() == b))
    };
    let rest = endless_lofi_assets::select(&keys, |r| !bed(r)).map_err(|e| e.to_string())?;
    fs::write(out.join("keys.lofikit"), rest).map_err(|e| e.to_string())?;
    fs::create_dir_all(out.join(BEDS)).map_err(|e| e.to_string())?;
    for place in Place::ALL {
        let name = place.sound();
        let want = format!("{}{name}", endless_lofi_assets::TEXTURE);
        let one = endless_lofi_assets::select(&keys, |r| r == want).map_err(|e| e.to_string())?;
        fs::write(out.join(BEDS).join(format!("{name}.lofikit")), one)
            .map_err(|e| e.to_string())?;
    }
    // The screen's stylesheet, shared with the desktop window.
    copy(
        &root.join("crates/endless-lofi-ui/style.css"),
        &out.join("style.css"),
    )?;
    let statics = root.join("apps/endless-lofi-web/static");
    let mut entries: Vec<_> = fs::read_dir(&statics)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    entries.sort();
    for path in entries
        .iter()
        .filter(|p| p.file_name().is_some_and(|n| n != "sw.js"))
    {
        copy(path, &out.join(path.file_name().unwrap()))?;
    }

    // The service worker: the version and the files to keep offline.
    // wasm-bindgen puts JavaScript snippets in subfolders.
    let mut files = Vec::new();
    walk(out, "", &mut files)?;
    files.sort();
    let mut hash = Fnv::new();
    for f in &files {
        hash.write(f.as_bytes());
        hash.write(&fs::read(out.join(f)).map_err(|e| e.to_string())?);
    }
    let list = std::iter::once("\"./\"".to_string())
        .chain(
            files
                .iter()
                .filter(|f| !NOT_PRECACHED.iter().any(|n| f.starts_with(n)))
                .map(|f| format!("\"{f}\"")),
        )
        .collect::<Vec<_>>()
        .join(", ");
    let sw = fs::read_to_string(statics.join("sw.js")).map_err(|e| e.to_string())?;
    let sw = sw
        .replace("__VERSION__", &format!("{:016x}", hash.0))
        .replace("__FILES__", &format!("[{list}]"));
    fs::write(out.join("sw.js"), sw).map_err(|e| e.to_string())?;
    // GitHub Pages: serve the files as they are.
    fs::write(out.join(".nojekyll"), "").map_err(|e| e.to_string())?;
    files.push("sw.js".into());
    files.sort();
    Ok(files)
}

/// Every file under `dir`, as paths relative to the site's root.
fn walk(dir: &Path, prefix: &str, files: &mut Vec<String>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{prefix}{name}");
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            walk(&entry.path(), &format!("{path}/"), files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}

pub(crate) fn cargo(root: &Path, args: &[&str]) -> Result<(), String> {
    // `cargo` from PATH (the rustup proxy), as a shell would run it, not
    // `$CARGO`: the two find `rustc` by different paths, and each would
    // then rebuild everything the other built.
    let status = Command::new("cargo")
        .args(args)
        .current_dir(root)
        // The outer `cargo run` sets these for the xtask; the inner builds
        // must not inherit flags meant for the host.
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .status()
        .map_err(|e| format!("cargo: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("cargo {} failed", args.join(" ")))
    }
}

pub(crate) fn target_dir(root: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"))
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    fs::copy(from, to)
        .map(|_| ())
        .map_err(|e| format!("{} → {}: {e}", from.display(), to.display()))
}

/// FNV-1a, 64 bits: a version string, not security.
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Fnv(0xcbf29ce484222325)
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x100000001b3);
        }
    }
}

/// The MIME type browsers need for each file of the site.
pub fn mime(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "webmanifest" => "application/manifest+json",
        _ => "application/octet-stream",
    }
}

/// Serve `dir` on `127.0.0.1:port`, one request at a time. For trying the
/// app locally; localhost counts as a secure context, so the AudioWorklet
/// and the service worker work.
pub fn serve(dir: &Path, port: u16) -> Result<(), String> {
    let listener =
        TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("port {port}: {e}"))?;
    println!(
        "serving {} at http://localhost:{port}/ (Ctrl-C to stop)",
        dir.display()
    );
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let mut line = String::new();
        if BufReader::new(&stream).read_line(&mut line).is_err() {
            continue;
        }
        let path = line.split_whitespace().nth(1).unwrap_or("/");
        let path = path
            .split(['?', '#'])
            .next()
            .unwrap_or("/")
            .trim_start_matches('/');
        let path = if path.is_empty() { "index.html" } else { path };
        let file = (!path.contains("..")).then(|| dir.join(path));
        let response = match file.and_then(|f| fs::read(f).ok()) {
            Some(body) => {
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
                    mime(path),
                    body.len()
                );
                [head.into_bytes(), body].concat()
            }
            None => {
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
            }
        };
        let _ = stream.write_all(&response);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_files_get_their_mime_types() {
        assert_eq!(mime("engine.wasm"), "application/wasm");
        assert_eq!(mime("worklet.js"), "text/javascript; charset=utf-8");
        assert_eq!(mime("manifest.webmanifest"), "application/manifest+json");
    }
}
