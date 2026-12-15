//! `cargo xtask budgets [--check] [--android]`: the size and licence
//! budgets of docs/PLAN3.md section 4 (R3).
//!
//! - **Web:** the site as `cargo xtask web` builds it, each file gzipped
//!   (level 9, as a server would send it). Before the first sound the
//!   page needs everything but the instruments (`keys.lofikit`) and the
//!   places' beds (`beds/`), which it fetches once the music plays: at
//!   most `WEB_FIRST_SOUND` gzipped. A listener downloads that, the
//!   instruments and the bed of the place playing (another only if the
//!   place changes): at most `WEB_LISTENER`, counted with the largest bed.
//!   The whole site's size is shown, for the record.
//! - **Native:** the release binaries of the terminal player and the
//!   desktop window, stripped as a package ships them (the instruments
//!   are compiled in), and with
//!   `--android` the Android app's arm64 package, each at most `NATIVE`.
//! - **Licences:** every source in `assets/manifest.toml` under a licence
//!   the default build allows, or a recorded exception
//!   (`kits::allowed`); every crate that ships in an app under a
//!   free licence that sits with the code's own (`CRATE_LICENCES`), from
//!   `cargo metadata`.
//!
//! `--check` fails when one is over.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::Path;
use std::process::Command;

/// Gzipped bytes before the first sound (PLAN3 section 4).
pub const WEB_FIRST_SOUND: u64 = 2_500_000;
/// Gzipped bytes a listener downloads (PLAN3 section 4: 11 MB, raised
/// from 10 by the owner on 15 December 2026).
pub const WEB_LISTENER: u64 = 11_000_000;
/// Bytes per native package.
pub const NATIVE: u64 = 25_000_000;
/// The files the page fetches only once the music plays (a path, or a
/// folder ending in `/`).
pub const AFTER_FIRST_SOUND: [&str; 2] = ["keys.lofikit", "beds/"];

/// Whether the page fetches `name` only once the music plays.
pub fn after_first_sound(name: &str) -> bool {
    AFTER_FIRST_SOUND
        .iter()
        .any(|a| name == *a || (a.ends_with('/') && name.starts_with(a)))
}

/// Licences a crate in an app may have: free ones (any free-software store
/// takes them) that leave the app under its own (MIT or Apache-2.0). The
/// permissive ones, plus MPL-2.0, whose copyleft stops at the crate's own
/// files (the web view's CSS parser, `cssparser` and `selectors`, and
/// `option-ext`, from `dirs`), and CDLA-Permissive-2.0, the licence of
/// the Mozilla root certificates (`webpki-roots`). No GPL or LGPL.
pub const CRATE_LICENCES: [&str; 15] = [
    "MIT",
    "Apache-2.0",
    "Apache-2.0 WITH LLVM-exception",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Zlib",
    "0BSD",
    "Unicode-3.0",
    "Unicode-DFS-2016",
    "CC0-1.0",
    "BSL-1.0",
    "Unlicense",
    "MPL-2.0",
    "CDLA-Permissive-2.0",
];

/// The crates whose dependencies ship to listeners.
const SHIPPED: [&str; 5] = [
    "endless-lofi-web",
    "endless-lofi-wasm",
    "endless-lofi-desktop",
    "endless-lofi-gui",
    "endless-lofi-android",
];

pub struct WebFile {
    pub name: String,
    pub bytes: u64,
    pub gzipped: u64,
}

pub struct Report {
    pub web: Vec<WebFile>,
    /// (package, bytes).
    pub native: Vec<(String, u64)>,
    /// Asset sources outside the licence rules: (source, licence).
    pub asset_licences: Vec<(String, String)>,
    /// Sources shipped under a recorded exception: (source, licence).
    pub asset_exceptions: Vec<(String, String)>,
    /// Asset sources by licence, for the summary.
    pub asset_counts: BTreeMap<String, usize>,
    /// Shipped crates outside `CRATE_LICENCES`: (crate, licence).
    pub crate_licences: Vec<(String, String)>,
    pub crates: usize,
}

impl Report {
    pub fn first_sound(&self) -> u64 {
        self.web
            .iter()
            .filter(|f| !after_first_sound(&f.name))
            .map(|f| f.gzipped)
            .sum()
    }

    /// What a listener downloads: what comes before the first sound, the
    /// instruments and the largest of the places' beds.
    pub fn listener(&self) -> u64 {
        let size = |name: &str| {
            self.web
                .iter()
                .find(|f| f.name == name)
                .map_or(0, |f| f.gzipped)
        };
        let bed = self
            .web
            .iter()
            .filter(|f| f.name.starts_with("beds/"))
            .map(|f| f.gzipped)
            .max()
            .unwrap_or(0);
        self.first_sound() + size("keys.lofikit") + bed
    }

    pub fn all(&self) -> u64 {
        self.web.iter().map(|f| f.gzipped).sum()
    }

    /// One line per budget broken; empty if none.
    pub fn problems(&self) -> Vec<String> {
        let mb = |b: u64| b as f64 / 1e6;
        let mut out = Vec::new();
        if self.first_sound() > WEB_FIRST_SOUND {
            out.push(format!(
                "web, before the first sound: {:.2} MB gzipped, over {:.1} MB",
                mb(self.first_sound()),
                mb(WEB_FIRST_SOUND)
            ));
        }
        if self.listener() > WEB_LISTENER {
            out.push(format!(
                "web, a listener's download: {:.2} MB gzipped, over {:.1} MB",
                mb(self.listener()),
                mb(WEB_LISTENER)
            ));
        }
        for (name, bytes) in &self.native {
            if *bytes > NATIVE {
                out.push(format!(
                    "{name}: {:.1} MB, over {:.0} MB",
                    mb(*bytes),
                    mb(NATIVE)
                ));
            }
        }
        for (s, l) in &self.asset_licences {
            out.push(format!(
                "asset source {s}: {l}, not allowed in the default build"
            ));
        }
        for (c, l) in &self.crate_licences {
            out.push(format!(
                "crate {c}: {l}, not on the list of free licences for the apps"
            ));
        }
        out
    }
}

pub fn gzipped(bytes: &[u8]) -> u64 {
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    gz.write_all(bytes).expect("gzip");
    gz.finish().expect("gzip").len() as u64
}

pub fn measure(root: &Path, android: bool) -> Result<Report, String> {
    let site = crate::web::target_dir(root).join("budget-site");
    let files = crate::web::build(root, &site)?;
    let mut web = Vec::new();
    for name in files {
        let bytes = std::fs::read(site.join(&name)).map_err(|e| e.to_string())?;
        web.push(WebFile {
            gzipped: gzipped(&bytes),
            bytes: bytes.len() as u64,
            name,
        });
    }
    let mut native = desktop(root)?;
    if android {
        native.push(android_package(root)?);
    }
    let (asset_licences, asset_exceptions, asset_counts) = assets(root)?;
    let (crate_licences, crates) = crate_licences(root)?;
    Ok(Report {
        web,
        native,
        asset_licences,
        asset_exceptions,
        asset_counts,
        crate_licences,
        crates,
    })
}

fn desktop(root: &Path) -> Result<Vec<(String, u64)>, String> {
    crate::web::cargo(
        root,
        &[
            "build",
            "--release",
            "-p",
            "endless-lofi-desktop",
            "-p",
            "endless-lofi-gui",
        ],
    )?;
    let release = crate::web::target_dir(root).join("release");
    ["endless-lofi", "endless-lofi-gui"]
        .into_iter()
        .map(|bin| {
            // Stripped of its symbols, as a package ships it.
            let copy = release.join(format!("{bin}.budget"));
            std::fs::copy(release.join(bin), &copy).map_err(|e| format!("{bin}: {e}"))?;
            let stripped = Command::new("strip").arg(&copy).status();
            let bytes = std::fs::metadata(&copy)
                .map_err(|e| format!("{bin}: {e}"))?
                .len();
            let _ = std::fs::remove_file(&copy);
            if !stripped.is_ok_and(|s| s.success()) {
                return Err(format!("{bin}: `strip` failed (binutils)"));
            }
            Ok((format!("{bin} (Linux x86-64, stripped)"), bytes))
        })
        .collect()
}

/// The Android app as a store would deliver it to an arm64 phone: the
/// debug APK `cargo xtask android` builds, less the x86_64 library (for
/// emulators), as compressed in the APK.
fn android_package(root: &Path) -> Result<(String, u64), String> {
    crate::android::build(root, false)?;
    let apk = root.join("apps/endless-lofi-android/app/build/outputs/apk/debug/app-debug.apk");
    let out = Command::new("unzip")
        .arg("-lv")
        .arg(&apk)
        .output()
        .map_err(|e| format!("unzip: {e}"))?;
    if !out.status.success() {
        return Err(format!("unzip -lv {}: failed", apk.display()));
    }
    Ok((
        "Android APK (arm64, debug)".to_string(),
        arm64_bytes(&String::from_utf8_lossy(&out.stdout)),
    ))
}

/// What an arm64 phone downloads of the APK that `unzip -lv` lists: each
/// entry's compressed size and its local header, the x86-64 library left
/// out. Not the file's size: Gradle rewrites a debug APK in place and
/// leaves the space old entries held, megabytes of it after a few builds.
fn arm64_bytes(listing: &str) -> u64 {
    // `unzip -lv` columns: length, method, size (compressed), ratio, date,
    // time, CRC, name. An entry's line has a method; the total's has not.
    listing
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let method = *f.get(1)?;
            if f.len() < 8 || !(method == "Stored" || method.starts_with("Defl")) {
                return None;
            }
            let name = f[7..].join(" ");
            let size = f[2].parse::<u64>().ok()?;
            (!name.starts_with("lib/x86_64/")).then_some(size + 30 + name.len() as u64)
        })
        .sum()
}

/// The sources outside the rules and those under a recorded exception,
/// (source, licence), and the count of sources per licence.
type Licences = (
    Vec<(String, String)>,
    Vec<(String, String)>,
    BTreeMap<String, usize>,
);

fn assets(root: &Path) -> Result<Licences, String> {
    let text = std::fs::read_to_string(root.join("assets/manifest.toml"))
        .map_err(|e| format!("reading the manifest: {e}"))?;
    let manifest: crate::kits::Manifest = toml::from_str(&text).map_err(|e| e.to_string())?;
    let (mut bad, mut exceptions) = (Vec::new(), Vec::new());
    let mut counts = BTreeMap::new();
    for s in &manifest.source {
        *counts.entry(s.license.clone()).or_insert(0) += 1;
        let pair = (s.id.clone(), s.license.clone());
        if !crate::kits::allowed(s) {
            bad.push(pair);
        } else if !crate::kits::ALLOWED.contains(&s.license.as_str()) {
            exceptions.push(pair);
        }
    }
    Ok((bad, exceptions, counts))
}

/// True if an SPDX expression is satisfied by `CRATE_LICENCES`: any side
/// of an `OR`, every side of an `AND`.
pub fn free(expr: &str) -> bool {
    let expr = expr.replace(['(', ')'], " ");
    // The old `/` separator means OR.
    expr.replace('/', " OR ").split(" OR ").any(|alt| {
        alt.split(" AND ")
            .map(str::trim)
            .all(|l| CRATE_LICENCES.contains(&l))
    })
}

fn crate_licences(root: &Path) -> Result<(Vec<(String, String)>, usize), String> {
    let out = Command::new("cargo")
        .current_dir(root)
        .args(["metadata", "--format-version", "1", "--locked"])
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).to_string());
    }
    let meta: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata: {e}"))?;
    let packages = meta
        .get("packages")
        .and_then(|p| p.as_array())
        .ok_or("cargo metadata: no packages")?;
    let mut licence = BTreeMap::new();
    let mut name = BTreeMap::new();
    for p in packages {
        let id = p.get("id").and_then(|v| v.as_str()).unwrap_or_default();
        name.insert(
            id.to_string(),
            p.get("name")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
        );
        licence.insert(
            id.to_string(),
            p.get("license")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        );
    }
    let nodes = meta
        .get("resolve")
        .and_then(|r| r.get("nodes"))
        .and_then(|n| n.as_array())
        .ok_or("cargo metadata: no resolve graph")?;
    // Normal (not dev, not build) dependencies of each package.
    let mut deps: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for n in nodes {
        let id = n
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let list = n
            .get("deps")
            .and_then(|d| d.as_array())
            .into_iter()
            .flatten()
            .filter(|d| {
                d.get("dep_kinds")
                    .and_then(|k| k.as_array())
                    .is_some_and(|kinds| {
                        kinds
                            .iter()
                            .any(|k| k.get("kind").and_then(|v| v.as_str()).is_none())
                    })
            })
            .filter_map(|d| d.get("pkg").and_then(|v| v.as_str()).map(String::from))
            .collect();
        deps.insert(id, list);
    }
    let mut seen = BTreeSet::new();
    let mut stack: Vec<String> = name
        .iter()
        .filter(|(_, n)| SHIPPED.contains(&n.as_str()))
        .map(|(id, _)| id.clone())
        .collect();
    while let Some(id) = stack.pop() {
        if seen.insert(id.clone()) {
            stack.extend(deps.get(&id).into_iter().flatten().cloned());
        }
    }
    let bad = seen
        .iter()
        .filter(|id| !name[*id].starts_with("endless-lofi"))
        .filter(|id| !free(&licence[*id]))
        .map(|id| (name[id].clone(), licence[id].clone()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    Ok((bad, seen.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn licence_expressions() {
        assert!(free("MIT OR Apache-2.0"));
        assert!(free("MIT/Apache-2.0"));
        assert!(free("(MIT OR Apache-2.0) AND Unicode-3.0"));
        assert!(free("Apache-2.0 WITH LLVM-exception OR MIT"));
        assert!(!free("GPL-3.0-only"));
        assert!(!free("MIT AND GPL-2.0-or-later"));
        assert!(free("GPL-3.0-only OR MIT"));
        assert!(!free(""));
        assert!(free("MPL-2.0"));
        assert!(!free("LGPL-2.1-or-later"));
    }

    #[test]
    fn the_apk_counts_its_entries_not_its_file() {
        let listing = " Length   Method    Size  Cmpr    Date    Time   CRC-32   Name
--------  ------  ------- ---- ---------- ----- --------  ----
   1000  Stored     1000   0% 1981-01-01 01:01 a45765c4  lib/x86_64/libx.so
   2000  Stored     2000   0% 1981-01-01 01:01 660cb92d  lib/arm64-v8a/libx.so
    500  Defl:N      100  80% 1981-01-01 01:01 11e9deb2  classes.dex
--------          -------  ---                            -------
   3500             3100  11%                            3 files
";
        let names = "lib/arm64-v8a/libx.so".len() + "classes.dex".len();
        assert_eq!(arm64_bytes(listing), 2100 + 60 + names as u64);
    }

    #[test]
    fn a_listener_downloads_one_bed() {
        let f = |name: &str, gzipped| WebFile {
            name: name.into(),
            bytes: gzipped,
            gzipped,
        };
        let r = Report {
            web: vec![
                f("engine.wasm", 2),
                f("keys.lofikit", 7),
                f("beds/train.lofikit", 1),
                f("beds/ocean.lofikit", 3),
            ],
            native: Vec::new(),
            asset_licences: Vec::new(),
            asset_exceptions: Vec::new(),
            asset_counts: BTreeMap::new(),
            crate_licences: Vec::new(),
            crates: 0,
        };
        assert_eq!((r.first_sound(), r.listener(), r.all()), (2, 12, 13));
    }

    #[test]
    fn gzip_shrinks_text() {
        let text = "lo-fi ".repeat(1000);
        assert!(gzipped(text.as_bytes()) < 100);
    }
}
