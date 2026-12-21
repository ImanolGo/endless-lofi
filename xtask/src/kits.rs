//! `cargo xtask assets`: build the embedded drum kits from
//! `assets/manifest.toml` (docs/PLAN.md S3).
//!
//! Each hit is downloaded once into `training/data/samples/` (gitignored),
//! its microphones are mixed, and it gets the lo-fi treatment that a
//! sampler-era producer would have given it, offline so the app doesn't
//! spend CPU on it: pitched down by resampling, trimmed to its onset,
//! band-limited, saturated, with a softened attack, 12-bit at 26.04 kHz.

use endless_lofi_assets::{Hit, Kit, LANES};
use serde::Deserialize;
use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Deserialize)]
pub struct Manifest {
    pub treatment: Treatment,
    pub source: Vec<Source>,
    pub kit: Vec<KitSpec>,
    #[serde(default)]
    pub instrument: Vec<crate::instruments::InstrumentSpec>,
    #[serde(default)]
    pub texture: Vec<crate::textures::TextureSpec>,
    #[serde(default)]
    pub oneshot: Vec<crate::textures::OneShotSpec>,
}

#[derive(Deserialize, Clone, Copy)]
pub struct Treatment {
    pub rate: u32,
    pub bits: u32,
    pub drive: f64,
    pub soft_attack_ms: f64,
    pub fade: f64,
}

#[derive(Deserialize)]
pub struct Source {
    pub id: String,
    pub title: String,
    pub author: String,
    pub license: String,
    pub url: String,
    /// Base URL of the source's files, for sources downloaded file by file.
    #[serde(default)]
    pub raw: String,
    /// Or an archive (7z, zip or tar) holding them, unpacked with `bsdtar`
    /// into the source's folder; its SHA-256 must be `sha256`.
    #[serde(default)]
    pub archive: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    /// The archive's site refuses scripted downloads: download it in a
    /// browser and put it at `training/data/samples/<id>/.archive`.
    #[serde(default)]
    pub manual: bool,
}

#[derive(Deserialize)]
pub struct KitSpec {
    pub name: String,
    pub source: String,
    pub pitch: f64,
    pub hit: Vec<HitSpec>,
}

#[derive(Deserialize)]
pub struct HitSpec {
    pub lane: String,
    pub layer: u8,
    pub paths: Vec<String>,
    pub gains: Vec<f64>,
    pub rr: Vec<u32>,
    pub length: f64,
    pub lowpass: Option<f64>,
}

/// Licences allowed in the default build (docs/ASSETS.md, PLAN decision 4):
/// CC0 and public domain, and CC BY, whose attribution goes into
/// CREDITS.md and the app's credits.
pub(crate) const ALLOWED: [&str; 4] = ["CC0-1.0", "public-domain", "CC-BY-3.0", "CC-BY-4.0"];
/// Sources accepted under another licence, each by the owner's decision
/// and recorded in docs/ASSETS.md: (source id, licence). None since the
/// Studio Rhodes LA (CC Sampling+) left, 15 December 2026.
const EXCEPTIONS: [(&str, &str); 0] = [];

/// True if `source` may ship: an allowed licence, or a recorded exception.
pub(crate) fn allowed(source: &Source) -> bool {
    ALLOWED.contains(&source.license.as_str())
        || EXCEPTIONS.contains(&(source.id.as_str(), source.license.as_str()))
}

pub fn build(root: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(root.join("assets/manifest.toml"))
        .map_err(|e| format!("reading the manifest: {e}"))?;
    let manifest: Manifest = toml::from_str(&text).map_err(|e| e.to_string())?;
    let cache = root.join("training/data/samples");
    let mut kits = Vec::new();
    for spec in &manifest.kit {
        let source = manifest
            .source
            .iter()
            .find(|s| s.id == spec.source)
            .ok_or(format!("{}: unknown source {}", spec.name, spec.source))?;
        if !allowed(source) {
            return Err(format!(
                "{}: licence {} is not allowed",
                source.id, source.license
            ));
        }
        unpack(&cache.join(&source.id), source)?;
        let mut hits = Vec::new();
        for h in &spec.hit {
            let lane = LANES
                .iter()
                .position(|&l| l == h.lane)
                .ok_or(format!("unknown lane {}", h.lane))? as u8;
            let mut round_robins = Vec::new();
            for &rr in &h.rr {
                let mut mix: Vec<f64> = Vec::new();
                let mut rate = 0;
                for (path, &gain) in h.paths.iter().zip(&h.gains) {
                    let path = path.replace("{rr}", &rr.to_string());
                    let file = fetch(&cache.join(&source.id), &source.raw, &path)?;
                    let (data, sr) = decode(&file)?;
                    if rate != 0 && sr != rate {
                        return Err(format!("{path}: {sr} Hz, the other mics are {rate} Hz"));
                    }
                    rate = sr;
                    if mix.len() < data.len() {
                        mix.resize(data.len(), 0.0);
                    }
                    for (m, x) in mix.iter_mut().zip(data) {
                        *m += x * gain;
                    }
                }
                round_robins.push(treat(&mix, rate, spec.pitch, h, &manifest.treatment));
            }
            hits.push(Hit {
                lane,
                layer: h.layer,
                round_robins,
            });
        }
        kits.push(Kit {
            name: spec.name.clone(),
            rate: manifest.treatment.rate,
            hits,
        });
    }
    let bytes = endless_lofi_assets::encode(&kits);
    let out = root.join("crates/endless-lofi-assets/data/drums.lofikit");
    std::fs::write(&out, &bytes).map_err(|e| e.to_string())?;
    println!("wrote {} ({} kB)", out.display(), bytes.len() / 1024);
    for kit in &kits {
        let secs: f64 = kit
            .hits
            .iter()
            .flat_map(|h| &h.round_robins)
            .map(|r| r.len() as f64 / kit.rate as f64)
            .sum();
        println!(
            "  {}: {} hits, {secs:.1} s of audio",
            kit.name,
            kit.hits.len()
        );
    }
    let mut instruments = Vec::new();
    for spec in &manifest.instrument {
        let source = manifest
            .source
            .iter()
            .find(|s| s.id == spec.source)
            .ok_or(format!("{}: unknown source {}", spec.name, spec.source))?;
        if !allowed(source) {
            return Err(format!(
                "{}: licence {} is not allowed",
                source.id, source.license
            ));
        }
        unpack(&cache.join(&source.id), source)?;
        let ins = crate::instruments::build(spec, source, &cache)?;
        let secs: f64 = ins
            .samples
            .iter()
            .map(|s| s.len() as f64 / ins.rate as f64)
            .sum();
        println!(
            "  {}: {} zones in {} layers, {} samples, {secs:.1} s of audio",
            ins.name,
            ins.zones.len(),
            ins.layers.len(),
            ins.samples.len()
        );
        instruments.push(ins);
    }
    crate::instruments::set_levels(&mut instruments);
    for spec in &manifest.texture {
        let source = manifest
            .source
            .iter()
            .find(|s| s.id == spec.source)
            .ok_or(format!("{}: unknown source {}", spec.name, spec.source))?;
        if !allowed(source) {
            return Err(format!(
                "{}: licence {} is not allowed",
                source.id, source.license
            ));
        }
        let bed = crate::textures::build(spec, source, &cache)?;
        let snr: Vec<String> = bed
            .samples
            .iter()
            .map(|s| {
                let pcm: Vec<i16> = s
                    .iter()
                    .map(|&x| (x * i16::MAX as f32).round() as i16)
                    .collect();
                let q = endless_lofi_assets::qoa::encode(&pcm, bed.rate);
                endless_lofi_assets::ins_format::qoa_snr_db(&pcm, &q)
                    .map_or("?".into(), |d| format!("{d:.1}"))
            })
            .collect();
        println!(
            "  texture {}: {:.1} s loop at {} Hz, RMS {:.1} dBFS, QOA SNR {} dB",
            spec.name,
            bed.samples[0].len() as f64 / bed.rate as f64,
            bed.rate,
            20.0 * bed.levels[0].log10(),
            snr.join(" / ")
        );
        instruments.push(bed);
    }
    for spec in &manifest.oneshot {
        let source = manifest
            .source
            .iter()
            .find(|s| s.id == spec.source)
            .ok_or(format!("{}: unknown source {}", spec.name, spec.source))?;
        if !allowed(source) {
            return Err(format!(
                "{}: licence {} is not allowed",
                source.id, source.license
            ));
        }
        let shot = crate::textures::build_oneshot(spec, source, &cache)?;
        let lengths: Vec<String> = shot
            .samples
            .iter()
            .map(|x| format!("{:.2}", x.len() as f64 / shot.rate as f64))
            .collect();
        println!(
            "  one-shot {} ({}): {} variants at {} Hz, {} s",
            spec.name,
            spec.kind,
            shot.samples.len(),
            shot.rate,
            lengths.join(", ")
        );
        instruments.push(shot);
    }
    let bytes = endless_lofi_assets::ins_format::encode(&instruments);
    let out = root.join("crates/endless-lofi-assets/data/keys.lofikit");
    std::fs::write(&out, &bytes).map_err(|e| e.to_string())?;
    println!("wrote {} ({} kB)", out.display(), bytes.len() / 1024);

    println!("\nCredits (CREDITS.md):\n");
    println!("| File(s) | Title | Author | Source | License | Changes |");
    println!("|---|---|---|---|---|---|");
    for spec in &manifest.kit {
        let s = manifest
            .source
            .iter()
            .find(|s| s.id == spec.source)
            .unwrap();
        let files: usize = spec.hit.iter().map(|h| h.paths.len() * h.rr.len()).sum();
        println!(
            "| `crates/endless-lofi-assets/data/drums.lofikit`, kit \"{}\" ({files} source files) | {} | {} | {} | {} | mics mixed, pitched {:+} semitones, trimmed, low-passed (hats), tape-saturated, softened attack, 12-bit at {} Hz |",
            spec.name, s.title, s.author, s.url, s.license, spec.pitch, manifest.treatment.rate
        );
    }
    for spec in &manifest.instrument {
        let s = manifest
            .source
            .iter()
            .find(|s| s.id == spec.source)
            .unwrap();
        println!(
            "| `crates/endless-lofi-assets/data/keys.lofikit`, instrument \"{}\" (`{}`) | {} | {} | {} | {} | resampled to {} Hz, trimmed to its onset and to {} s with a {} s fade, scaled as a whole and tape-saturated (drive {}) |",
            spec.name, spec.sfz.as_deref().or(spec.pattern.as_ref().map(|p| p.path.as_str())).or(spec.sf2.as_ref().map(|s| s.path.as_str())).unwrap_or(""), s.title, s.author, s.url, s.license, spec.rate, spec.length, spec.fade, spec.drive
        );
    }
    for spec in &manifest.texture {
        let s = manifest
            .source
            .iter()
            .find(|s| s.id == spec.source)
            .unwrap();
        let filter = if spec.filter.is_empty() {
            String::new()
        } else {
            format!(" filtered ({}),", spec.filter)
        };
        println!(
            "| `crates/endless-lofi-assets/data/keys.lofikit`, texture \"{}\" | {} | {} | {} | {} | {} s from {} s of the high-quality preview,{filter} resampled to {} Hz, looped with a {} s crossfade, peak-normalized |",
            spec.name, s.title, s.author, s.url, s.license, spec.length, spec.start, spec.rate, spec.crossfade
        );
    }
    for spec in &manifest.oneshot {
        let s = manifest
            .source
            .iter()
            .find(|s| s.id == spec.source)
            .unwrap();
        let cuts: Vec<String> = spec.cuts.iter().map(|c| format!("{}", c[0])).collect();
        println!(
            "| `crates/endless-lofi-assets/data/keys.lofikit`, one-shot \"{}\" | {} | {} | {} | {} | cut at {} s of the high-quality preview, mono, resampled to {} Hz, faded, peak-normalized |",
            spec.name, s.title, s.author, s.url, s.license, cuts.join(", "), spec.rate
        );
    }
    Ok(())
}

/// Download `path` from `raw` into `dir` unless it is already there.
pub(crate) fn fetch(dir: &Path, raw: &str, path: &str) -> Result<PathBuf, String> {
    let local = dir.join(path);
    if local.exists() {
        return Ok(local);
    }
    std::fs::create_dir_all(local.parent().unwrap()).map_err(|e| e.to_string())?;
    let url = format!("{raw}{}", path.replace(' ', "%20").replace('#', "%23"));
    let tmp = local.with_extension("part");
    let ok = Command::new("curl")
        .args(["-sfL", "--retry", "5", "--retry-all-errors", "-o"])
        .arg(&tmp)
        .arg(&url)
        .status()
        .map_err(|e| format!("running curl: {e}"))?
        .success();
    if !ok {
        return Err(format!("downloading {url} failed"));
    }
    std::fs::rename(&tmp, &local).map_err(|e| e.to_string())?;
    Ok(local)
}

/// Download and unpack `source`'s archive into `dir`, once; nothing to do
/// for sources without one. The archive must match its pinned SHA-256.
pub(crate) fn unpack(dir: &Path, source: &Source) -> Result<(), String> {
    let Some(url) = &source.archive else {
        return Ok(());
    };
    let done = dir.join(".unpacked");
    if done.exists() {
        return Ok(());
    }
    let want = source
        .sha256
        .as_deref()
        .ok_or(format!("{}: an archive needs its sha256", source.id))?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let file = dir.join(".archive");
    if source.manual && !file.exists() {
        return Err(format!(
            "{}: download {url} in a browser and save it as {}",
            source.id,
            file.display()
        ));
    }
    if !file.exists() {
        let ok = Command::new("curl")
            .args(["-sfL", "--retry", "5", "--retry-all-errors", "-o"])
            .arg(&file)
            .arg(url)
            .status()
            .map_err(|e| format!("running curl: {e}"))?
            .success();
        if !ok {
            return Err(format!("downloading {url} failed"));
        }
    }
    let out = Command::new("sha256sum")
        .arg(&file)
        .output()
        .map_err(|e| format!("running sha256sum: {e}"))?;
    let got = String::from_utf8_lossy(&out.stdout);
    let got = got.split_whitespace().next().unwrap_or("");
    if got != want {
        return Err(format!("{url}: sha256 {got}, expected {want}"));
    }
    // bsdtar reads 7z and zip as well as tar, and keeps entries inside
    // `dir` (it refuses absolute paths and `..`).
    let ok = Command::new("bsdtar")
        .arg("-xf")
        .arg(&file)
        .arg("-C")
        .arg(dir)
        .status()
        .map_err(|e| format!("running bsdtar (libarchive): {e}"))?
        .success();
    if !ok {
        return Err(format!("unpacking {url} failed"));
    }
    std::fs::remove_file(&file).map_err(|e| e.to_string())?;
    std::fs::write(&done, url).map_err(|e| e.to_string())
}

/// Decode a FLAC or WAV file to mono (channels averaged) and its rate.
pub(crate) fn decode(path: &Path) -> Result<(Vec<f64>, u32), String> {
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let (interleaved, channels, rate, bits) = match path.extension().and_then(|e| e.to_str()) {
        Some("flac") => {
            let mut r = claxon::FlacReader::open(path).map_err(|e| err(&e))?;
            let info = r.streaminfo();
            let samples: Vec<i32> = r.samples().collect::<Result<_, _>>().map_err(|e| err(&e))?;
            (
                samples,
                info.channels as usize,
                info.sample_rate,
                info.bits_per_sample,
            )
        }
        Some("wav") => {
            let mut r = match hound::WavReader::open(path) {
                Ok(r) => r,
                // Some libraries write PCM with an extended fmt chunk,
                // which hound refuses: read those directly.
                Err(e) => match pcm_wav(&std::fs::read(path).map_err(|e| err(&e))?) {
                    Some(v) => return Ok(v),
                    None => return Err(err(&e)),
                },
            };
            let spec = r.spec();
            if spec.sample_format == hound::SampleFormat::Float {
                let samples: Vec<f32> =
                    r.samples().collect::<Result<_, _>>().map_err(|e| err(&e))?;
                let ch = spec.channels as usize;
                let mono = samples
                    .chunks_exact(ch)
                    .map(|f| f.iter().map(|&s| s as f64).sum::<f64>() / ch as f64)
                    .collect();
                return Ok((mono, spec.sample_rate));
            }
            let samples: Vec<i32> = r.samples().collect::<Result<_, _>>().map_err(|e| err(&e))?;
            (
                samples,
                spec.channels as usize,
                spec.sample_rate,
                spec.bits_per_sample as u32,
            )
        }
        _ => return Err(err(&"neither .flac nor .wav")),
    };
    let scale = 1.0 / (1u64 << (bits - 1)) as f64;
    let mono = interleaved
        .chunks_exact(channels)
        .map(|f| f.iter().map(|&s| s as f64).sum::<f64>() * scale / channels as f64)
        .collect();
    Ok((mono, rate))
}

/// A 16- or 24-bit integer PCM WAV, read without hound (whose reader
/// refuses a PCM fmt chunk longer than 16 bytes): mono samples in −1..1
/// and the rate. `None` for anything else.
fn pcm_wav(b: &[u8]) -> Option<(Vec<f64>, u32)> {
    let u16_at = |i: usize| Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?));
    let u32_at = |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
    if b.get(0..4)? != b"RIFF" || b.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut fmt, mut data) = (12, None, None);
    while at + 8 <= b.len() {
        let len = u32_at(at + 4)? as usize;
        let body = at + 8;
        match b.get(at..at + 4)? {
            b"fmt " => fmt = Some(body),
            b"data" => data = Some((body, len.min(b.len() - body))),
            _ => {}
        }
        at = body + len + (len & 1);
    }
    let f = fmt?;
    let (format, channels, rate, bits) =
        (u16_at(f)?, u16_at(f + 2)?, u32_at(f + 4)?, u16_at(f + 14)?);
    if format != 1 || channels == 0 || !matches!(bits, 16 | 24) {
        return None;
    }
    let (start, len) = data?;
    let width = bits as usize / 8;
    let ch = channels as usize;
    let scale = 1.0 / (1u64 << (bits - 1)) as f64;
    let mono = b[start..start + len]
        .chunks_exact(width * ch)
        .map(|frame| {
            let sum: f64 = frame
                .chunks_exact(width)
                .map(|s| {
                    let v = if width == 2 {
                        i16::from_le_bytes([s[0], s[1]]) as i32
                    } else {
                        i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8
                    };
                    v as f64 * scale
                })
                .sum();
            sum / ch as f64
        })
        .collect();
    Some((mono, rate))
}

/// The lo-fi treatment of one hit.
fn treat(x: &[f64], rate: u32, pitch: f64, h: &HitSpec, t: &Treatment) -> Vec<f32> {
    // Pitch down by playing the recording slower: treat it as if it had
    // been recorded at `rate · 2^(pitch/12)`, then resample to the stored
    // rate. The sinc filter band-limits to the lower of the two Nyquists.
    let as_if = rate as f64 * 2f64.powf(pitch / 12.0);
    let mut y = resample(x, as_if, t.rate as f64);
    let sr = t.rate as f64;

    // Trim: start 1 ms before the first sample within 40 dB of the peak.
    let peak = y.iter().fold(0.0f64, |m, s| m.max(s.abs()));
    let onset = y.iter().position(|s| s.abs() > peak * 0.01).unwrap_or(0);
    let start = onset.saturating_sub((0.001 * sr) as usize);
    let len = ((h.length * sr) as usize).min(y.len() - start);
    y = y[start..start + len].to_vec();

    // Hats: a 12 dB/octave low-pass, run twice (24 dB/octave).
    if let Some(hz) = h.lowpass {
        for _ in 0..2 {
            lowpass(&mut y, sr, hz);
        }
    }

    // Tape: normalize, then a tanh curve, normalized again.
    normalize(&mut y, 1.0);
    let d = t.drive;
    for s in &mut y {
        *s = (*s * d).tanh() / d.tanh();
    }

    // A softer attack: a raised-cosine fade-in over a millisecond or two.
    let a = ((t.soft_attack_ms * 0.001 * sr) as usize).max(1);
    for (i, s) in y.iter_mut().take(a).enumerate() {
        *s *= 0.5 - 0.5 * (PI * i as f64 / a as f64).cos();
    }
    // Fade out the last part so a trimmed tail doesn't click.
    let f = ((t.fade * len as f64) as usize).max(1);
    for (i, s) in y.iter_mut().rev().take(f).enumerate() {
        *s *= 0.5 - 0.5 * (PI * i as f64 / f as f64).cos();
    }

    // 12-bit, like the SP-1200: quantize, no dither.
    normalize(&mut y, 0.95);
    let q = (1u32 << (t.bits - 1)) as f64;
    y.iter().map(|s| ((s * q).round() / q) as f32).collect()
}

fn normalize(y: &mut [f64], to: f64) {
    let peak = y.iter().fold(0.0f64, |m, s| m.max(s.abs()));
    if peak > 0.0 {
        y.iter_mut().for_each(|s| *s *= to / peak);
    }
}

/// Windowed-sinc resampling from `from` Hz to `to` Hz (Blackman window,
/// 32 zero crossings each side, cut off at 95% of the lower Nyquist).
pub fn resample(x: &[f64], from: f64, to: f64) -> Vec<f64> {
    const ZEROS: f64 = 32.0;
    let ratio = to / from;
    let cutoff = 0.95 * ratio.min(1.0);
    let half = ZEROS / cutoff;
    let n = (x.len() as f64 * ratio).ceil() as usize;
    (0..n)
        .map(|i| {
            let t = i as f64 / ratio;
            let lo = (t - half).ceil().max(0.0) as usize;
            let hi = ((t + half).floor() as usize).min(x.len().saturating_sub(1));
            (lo..=hi)
                .map(|j| {
                    let d = j as f64 - t;
                    let w = 0.42 + 0.5 * (PI * d / half).cos() + 0.08 * (2.0 * PI * d / half).cos();
                    let a = PI * d * cutoff;
                    let sinc = if a.abs() < 1e-9 { 1.0 } else { a.sin() / a };
                    x[j] * cutoff * sinc * w
                })
                .sum()
        })
        .collect()
}

/// RBJ low-pass, Q 0.707, in place.
fn lowpass(y: &mut [f64], sr: f64, hz: f64) {
    let w = 2.0 * PI * hz.min(sr * 0.45) / sr;
    let (s, c) = w.sin_cos();
    let alpha = s / (2.0 * std::f64::consts::FRAC_1_SQRT_2);
    let a0 = 1.0 + alpha;
    let b0 = (1.0 - c) / 2.0 / a0;
    let (b1, b2, a1, a2) = (2.0 * b0, b0, -2.0 * c / a0, (1.0 - alpha) / a0);
    let (mut z1, mut z2) = (0.0, 0.0);
    for v in y.iter_mut() {
        let out = b0 * *v + z1;
        z1 = b1 * *v - a1 * out + z2;
        z2 = b2 * *v - a2 * out;
        *v = out;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_assets_have_app_and_terminal_credits() {
        let manifest: Manifest =
            toml::from_str(include_str!("../../assets/manifest.toml")).unwrap();
        let credits: Vec<_> = endless_lofi_assets::credits::rows().collect();
        let find_credit = |kind: &str, name: &str, source: &str| {
            let source = manifest.source.iter().find(|s| s.id == source).unwrap();
            let asset = format!("{kind} \"{name}\"");
            assert!(
                credits.iter().any(|row| row.asset.contains(&asset)
                    && row.author == source.author
                    && row.source == source.url
                    && row.license == source.license
                    && !row.title.is_empty()
                    && !row.changes.is_empty()),
                "missing or incomplete credit for {asset}"
            );
        };

        for kit in endless_lofi_assets::default_drums() {
            let spec = manifest
                .kit
                .iter()
                .find(|spec| spec.name == kit.name)
                .unwrap();
            find_credit("kit", &spec.name, &spec.source);
        }
        for instrument in endless_lofi_assets::default_instruments() {
            let name = instrument.name.as_str();
            if let Some(spec) = manifest.instrument.iter().find(|spec| spec.name == name) {
                find_credit("instrument", &spec.name, &spec.source);
            } else if let Some(spec) = manifest.texture.iter().find(|spec| spec.name == name) {
                find_credit("texture", &spec.name, &spec.source);
            } else if let Some(spec) = manifest
                .oneshot
                .iter()
                .find(|spec| name.strip_prefix("shot-") == Some(spec.name.as_str()))
            {
                find_credit("one-shot", &spec.name, &spec.source);
            } else {
                panic!("uncredited embedded asset: {name}");
            }
        }
        assert!(credits.iter().any(|row| row.title == "Groove MIDI Dataset"
            && row.license == "CC-BY-4.0"
            && !row.changes.is_empty()));
    }

    #[test]
    fn resampling_keeps_a_tone_and_its_level() {
        let from = 48_000.0;
        let x: Vec<f64> = (0..48_000)
            .map(|i| (2.0 * PI * 440.0 * i as f64 / from).sin())
            .collect();
        let y = resample(&x, from, 26_040.0);
        assert_eq!(y.len(), 26_040);
        // Away from the edges, the level is the same.
        let rms = |v: &[f64]| (v.iter().map(|s| s * s).sum::<f64>() / v.len() as f64).sqrt();
        assert!((rms(&y[2000..24_000]) - rms(&x[4000..44_000])).abs() < 0.01);
        // Zero crossings say it is still 440 Hz.
        let crossings = y[2000..24_000]
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count();
        let hz = crossings as f64 / (22_000.0 / 26_040.0);
        assert!((hz - 440.0).abs() < 2.0, "{hz}");
    }

    #[test]
    fn treatment_pitches_down_and_stays_in_range() {
        let rate = 48_000;
        let x: Vec<f64> = (0..24_000)
            .map(|i| {
                (2.0 * PI * 200.0 * i as f64 / rate as f64).sin() * (-(i as f64) / 4000.0).exp()
            })
            .collect();
        let h = HitSpec {
            lane: "kick".into(),
            layer: 0,
            paths: vec![],
            gains: vec![],
            rr: vec![],
            length: 0.3,
            lowpass: None,
        };
        let t = Treatment {
            rate: 26_040,
            bits: 12,
            drive: 1.6,
            soft_attack_ms: 1.5,
            fade: 0.35,
        };
        let y = treat(&x, rate, -12.0, &h, &t);
        assert_eq!(y.len(), (0.3 * 26_040.0) as usize);
        // Peak 0.95, give or take half a 12-bit step.
        assert!(y.iter().all(|s| s.abs() <= 0.95 + 0.5 / 2048.0 + 1e-6));
        // An octave down: 100 Hz.
        let n = 4000;
        let crossings = y[100..100 + n]
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count();
        let hz = crossings as f64 * 26_040.0 / n as f64;
        assert!((hz - 100.0).abs() < 8.0, "{hz}");
        // On a 12-bit grid.
        assert!(y
            .iter()
            .all(|s| ((s * 2048.0) - (s * 2048.0).round()).abs() < 1e-3));
    }
}
