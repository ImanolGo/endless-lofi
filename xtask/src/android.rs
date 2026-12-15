//! `cargo xtask android [install]`: build the Android app.
//!
//! 1. The native library for arm64 phones and x86_64 emulators, with
//!    cargo-ndk, into the app's `jniLibs` (Android 8, API 26, for AAudio).
//! 2. The web build of the shared screen (`cargo xtask web`), of which the
//!    app needs the page, its wasm and styles: the engine plays natively,
//!    so not `engine.wasm`, the worklet, the instruments or the service
//!    worker. Into the app's `assets/web`.
//! 3. Gradle: `assembleDebug`, or `installDebug` to install it on the
//!    connected device or emulator.
//!
//! Needs the Android SDK and NDK (`ANDROID_HOME`, or `~/Android/Sdk`),
//! cargo-ndk (`cargo install cargo-ndk`) and a JDK 17 or newer.

use std::path::Path;
use std::process::Command;

/// The web build's files the app doesn't use.
const SKIP: [&str; 5] = ["beds", "engine.wasm", "keys.lofikit", "sw.js", "worklet.js"];

fn run(cmd: &mut Command) -> Result<(), String> {
    let ok = cmd
        .status()
        .map_err(|e| format!("running {:?}: {e}", cmd.get_program()))?
        .success();
    if ok {
        Ok(())
    } else {
        Err(format!("{cmd:?} failed"))
    }
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(from).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        if SKIP.iter().any(|s| name == *s) {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            copy_dir(&path, &to.join(&name))?;
        } else {
            std::fs::copy(&path, to.join(&name)).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn build(root: &Path, install: bool) -> Result<(), String> {
    let app = root.join("apps/endless-lofi-android");
    let sdk = std::env::var_os("ANDROID_HOME")
        .or_else(|| std::env::var_os("ANDROID_SDK_ROOT"))
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join("Android/Sdk")))
        .ok_or("set ANDROID_HOME to the Android SDK")?;

    run(Command::new("cargo")
        .current_dir(root)
        .env("ANDROID_HOME", &sdk)
        .args(["ndk", "-P", "26", "-t", "arm64-v8a", "-t", "x86_64", "-o"])
        .arg(app.join("app/src/main/jniLibs"))
        .args(["build", "--release", "-p", "endless-lofi-android"]))?;
    // cargo-ndk copies every library built, the wasm crate's included.
    for abi in ["arm64-v8a", "x86_64"] {
        let dir = app.join("app/src/main/jniLibs").join(abi);
        for entry in std::fs::read_dir(&dir).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path
                .file_name()
                .is_some_and(|n| n != "libendless_lofi_android.so")
            {
                std::fs::remove_file(&path).map_err(|e| e.to_string())?;
            }
        }
    }

    let web = root.join("target/android-web");
    crate::web::build(root, &web)?;
    let assets = app.join("app/src/main/assets/web");
    if assets.exists() {
        std::fs::remove_dir_all(&assets).map_err(|e| e.to_string())?;
    }
    copy_dir(&web, &assets)?;

    let task = if install {
        "installDebug"
    } else {
        "assembleDebug"
    };
    run(Command::new(app.join("gradlew"))
        .current_dir(&app)
        .env("ANDROID_HOME", &sdk)
        .args(["--quiet", task]))?;
    let apk = app.join("app/build/outputs/apk/debug/app-debug.apk");
    let size = std::fs::metadata(&apk).map_or(0, |m| m.len());
    println!("{} ({:.1} MB)", apk.display(), size as f64 / 1e6);
    Ok(())
}
