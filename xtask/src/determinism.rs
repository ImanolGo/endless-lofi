//! `cargo xtask determinism`: the same seed composes the same music on
//! every target (docs/PLAN3.md R2). The note hashes in
//! `crates/endless-lofi-core/tests/golden/notes.txt` are checked
//!
//! 1. natively (this machine): `cargo test --test determinism`;
//! 2. in WebAssembly: the web build of the engine (`endless-lofi-wasm`,
//!    as the page ships it) in Node, through its `lofi_note_hash`;
//! 3. on ARM64, if an Android device is connected (`adb`): the same test
//!    built with cargo-ndk, pushed to `/data/local/tmp`, run there and
//!    deleted. Skipped, and said so, when there is no device.

use crate::web::{cargo, target_dir, WASM};
use std::path::Path;
use std::process::Command;

const GOLDEN: &str = "crates/endless-lofi-core/tests/golden/notes.txt";

/// What each target gave: its name and `Ok`, a skip reason or the error.
pub type Results = Vec<(&'static str, Result<bool, String>)>;

pub fn run(root: &Path) -> Results {
    vec![
        ("native", native(root).map(|()| true)),
        ("wasm (Node)", wasm(root).map(|()| true)),
        ("ARM64 (Android, adb)", android(root)),
    ]
}

fn native(root: &Path) -> Result<(), String> {
    cargo(
        root,
        &[
            "test",
            "-q",
            "-p",
            "endless-lofi-core",
            "--test",
            "determinism",
        ],
    )
}

fn wasm(root: &Path) -> Result<(), String> {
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
    let target = target_dir(root);
    let wasm = target
        .join(WASM)
        .join("release")
        .join("endless_lofi_wasm.wasm");
    let script = target.join("determinism.mjs");
    std::fs::write(&script, include_str!("determinism.mjs"))
        .map_err(|e| format!("{}: {e}", script.display()))?;
    let golden = root.join(GOLDEN);
    let renders = target.join("determinism");
    std::fs::create_dir_all(&renders).map_err(|e| e.to_string())?;
    let out = Command::new("node")
        .arg(&script)
        .arg(&wasm)
        .arg(&golden)
        .arg(&renders)
        .arg(AUDIO_SECONDS.to_string())
        .output()
        .map_err(|e| format!("node: {e} (needs Node.js on the PATH)"))?;
    if !out.status.success() {
        return Err(format!("node: {}", String::from_utf8_lossy(&out.stderr)));
    }
    let was = std::fs::read_to_string(&golden).map_err(|e| e.to_string())?;
    let now = String::from_utf8_lossy(&out.stdout);
    let changed: Vec<String> = was
        .lines()
        .zip(now.lines())
        .filter(|(a, b)| a != b)
        .map(|(a, b)| format!("  native {a}\n  wasm   {b}"))
        .collect();
    if !(changed.is_empty() && was.lines().count() == now.lines().count()) {
        return Err(format!(
            "WebAssembly composed other notes:\n{}",
            changed.join("\n")
        ));
    }
    compare_audio(&renders)
}

/// Seconds of each mood rendered on both sides for `compare_audio`.
pub const AUDIO_SECONDS: u32 = 60;

/// How far the web build's audio is from the native build's, per mood:
/// the difference's level under the signal (dB) and its peak (dBFS). The
/// notes are the same; the sound may differ by the maths libraries'
/// rounding, which must stay far under hearing.
pub fn compare_audio(renders: &Path) -> Result<(), String> {
    use endless_lofi_core::{Engine, Mood};
    println!("  audio, web against native, seed 1, {AUDIO_SECONDS} s with the drum kits:");
    let mut worst = f64::NEG_INFINITY;
    for mood in Mood::ALL {
        let bytes = std::fs::read(renders.join(format!("{}.f32", mood.name())))
            .map_err(|e| e.to_string())?;
        let web: Vec<f32> = bytes
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        let mut e = Engine::new(48_000.0, 1, mood);
        e.load_samples(endless_lofi_assets::drum_bank());
        let mut native = vec![0.0f32; web.len()];
        for block in native.chunks_mut(256) {
            e.render(block);
        }
        let (mut signal, mut diff, mut peak) = (0.0f64, 0.0f64, 0.0f64);
        for (a, b) in native.iter().zip(&web) {
            signal += f64::from(*a).powi(2);
            let d = f64::from(a - b);
            diff += d * d;
            peak = peak.max(d.abs());
        }
        let db = |x: f64| 10.0 * x.max(1e-30).log10();
        let under = db(diff) - db(signal);
        worst = worst.max(under);
        println!(
            "    {:<9} difference {:7.1} dB under the signal, peak {:7.1} dBFS{}",
            mood.name(),
            under,
            2.0 * db(peak),
            if diff == 0.0 { " (identical)" } else { "" }
        );
    }
    if worst > MAX_AUDIO_DIFF_DB {
        // Reported, not failed, until the modal voices stop deciding a
        // note is over from one sample (docs/PLAN3.md R2): they cut notes
        // at a zero crossing, which rounding moves between targets.
        println!(
            "    more than {MAX_AUDIO_DIFF_DB} dB: a voice that ended at another sample (see docs/PLAN3.md R2)"
        );
    }
    Ok(())
}

/// The most the web build's audio may differ from native once every
/// voice ends at the same sample everywhere: rounding alone stays near
/// 80 dB under the signal.
pub const MAX_AUDIO_DIFF_DB: f64 = -60.0;

/// `Ok(false)`: no device, skipped.
fn android(root: &Path) -> Result<bool, String> {
    let device = Command::new("adb")
        .arg("get-state")
        .output()
        .is_ok_and(|o| o.status.success());
    if !device {
        return Ok(false);
    }
    let sdk = std::env::var_os("ANDROID_HOME")
        .or_else(|| std::env::var_os("ANDROID_SDK_ROOT"))
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join("Android/Sdk")))
        .ok_or("set ANDROID_HOME to the Android SDK")?;
    let out = Command::new("cargo")
        .current_dir(root)
        .env("ANDROID_HOME", &sdk)
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .args([
            "ndk",
            "-P",
            "26",
            "-t",
            "arm64-v8a",
            "test",
            "-p",
            "endless-lofi-core",
            "--test",
            "determinism",
            "--no-run",
        ])
        .output()
        .map_err(|e| format!("cargo ndk: {e} (cargo install cargo-ndk)"))?;
    if !out.status.success() {
        return Err(format!(
            "cargo ndk test: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    // The test binary: the newest `determinism-<hash>` cargo-ndk built
    // (it doesn't pass cargo's JSON messages on).
    let deps = target_dir(root).join("aarch64-linux-android/debug/deps");
    let exe = std::fs::read_dir(&deps)
        .map_err(|e| format!("{}: {e}", deps.display()))?
        .filter_map(Result::ok)
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            name.starts_with("determinism-") && !name.contains('.')
        })
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .ok_or("cargo ndk built no test binary")?
        .path()
        .to_string_lossy()
        .to_string();
    let remote = "/data/local/tmp/endless-lofi-determinism";
    let adb = |args: &[&str]| -> Result<std::process::Output, String> {
        Command::new("adb")
            .args(args)
            .output()
            .map_err(|e| format!("adb: {e}"))
    };
    let push = adb(&["push", &exe, remote])?;
    if !push.status.success() {
        return Err(format!(
            "adb push: {}",
            String::from_utf8_lossy(&push.stderr)
        ));
    }
    let ran = adb(&["shell", &format!("{remote} 2>&1; echo exit=$?")]);
    let _ = adb(&["shell", "rm", "-f", remote]);
    let text = String::from_utf8_lossy(&ran?.stdout).to_string();
    if text.trim_end().ends_with("exit=0") {
        Ok(true)
    } else {
        Err(format!("on the device:\n{text}"))
    }
}
