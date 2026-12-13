//! Recorded texture beds (docs/PLAN2.md I4): `[[texture]]` entries of
//! `assets/manifest.toml`, cut from Freesound CC0 recordings, filtered,
//! looped with a baked-in crossfade and stored in `keys.lofikit` as an
//! "instrument" that replaces `texture:<name>` (left and right recordings,
//! its RMS as its level). See `endless_lofi_core::fx::BEDS`.
//!
//! One-shots (`[[oneshot]]`: a page turn, a cup set down)
//! are cut from their recordings the same way, mono, one sample a variant,
//! each peak-normalized, and stored as `texture:shot:<kind>`
//! (`endless_lofi_core::fx::SHOTS`).

use std::path::Path;
use std::process::Command;

use endless_lofi_assets::Instrument;
use serde::Deserialize;

use crate::kits::Source;

#[derive(Deserialize)]
pub struct TextureSpec {
    /// The bed's name in `fx::BEDS`, such as "rain".
    pub name: String,
    pub source: String,
    /// The file under the source's `raw` base (a Freesound preview).
    pub path: String,
    /// Where the loop starts in the recording, and its length (s).
    pub start: f64,
    pub length: f64,
    /// The crossfade from the loop's end into its start (s).
    pub crossfade: f64,
    pub rate: u32,
    /// An ffmpeg filter chain applied first, such as "highpass=f=180".
    #[serde(default)]
    pub filter: String,
}

#[derive(Deserialize)]
pub struct OneShotSpec {
    /// Its own name, for the credits ("cup-mug").
    pub name: String,
    /// The kind it plays as in `fx::SHOTS`, such as "cup".
    pub kind: String,
    pub source: String,
    pub path: String,
    /// Each variant's start and length in the recording (s).
    pub cuts: Vec<[f64; 2]>,
    /// The fade out at each variant's end (s).
    pub fade: f64,
    pub rate: u32,
    #[serde(default)]
    pub filter: String,
}

/// Mono, a 5 ms fade in and `fade` frames out, peak at −1 dBFS.
pub fn shape_shot(x: &[[f32; 2]], fade: usize) -> Vec<f32> {
    let n = x.len();
    let mut y: Vec<f32> = x.iter().map(|f| 0.5 * (f[0] + f[1])).collect();
    let fade_in = (n / 100).clamp(1, 80);
    for (i, v) in y.iter_mut().enumerate() {
        let g_in = (i as f32 / fade_in as f32).min(1.0);
        let left = n - i;
        let g_out = if fade > 0 && left <= fade {
            let t = left as f32 / fade as f32;
            t * t
        } else {
            1.0
        };
        *v *= g_in * g_out;
    }
    let peak = y.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    if peak > 0.0 {
        let k = 0.89 / peak;
        y.iter_mut().for_each(|v| *v *= k);
    }
    y
}

pub fn build_oneshot(
    spec: &OneShotSpec,
    source: &Source,
    cache: &Path,
) -> Result<Instrument, String> {
    let file = crate::kits::fetch(&cache.join(&source.id), &source.raw, &spec.path)?;
    let fade = (spec.fade * spec.rate as f64) as usize;
    let mut samples = Vec::new();
    for &[start, length] in &spec.cuts {
        let x = decode(&file, start, length, &spec.filter, spec.rate)?;
        if x.len() < (0.9 * length * spec.rate as f64) as usize {
            return Err(format!("{}: the cut at {start} s is short", spec.name));
        }
        samples.push(shape_shot(&x, fade.min(x.len())));
    }
    Ok(Instrument {
        name: format!("shot-{}", spec.name),
        replaces: format!("{}shot:{}", endless_lofi_assets::TEXTURE, spec.kind),
        rate: spec.rate,
        release_ms: 0,
        layers: vec![1],
        levels: vec![0.89],
        samples,
        zones: Vec::new(),
    })
}

/// Decode `file` from `start` for `secs` through `filter` to stereo `f32`
/// at `rate`, with ffmpeg.
fn decode(
    file: &Path,
    start: f64,
    secs: f64,
    filter: &str,
    rate: u32,
) -> Result<Vec<[f32; 2]>, String> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-v",
        "error",
        "-ss",
        &start.to_string(),
        "-t",
        &secs.to_string(),
        "-i",
    ])
    .arg(file);
    if !filter.is_empty() {
        cmd.args(["-af", filter]);
    }
    cmd.args(["-ac", "2", "-ar", &rate.to_string(), "-f", "f32le", "-"]);
    let out = cmd.output().map_err(|e| format!("running ffmpeg: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "ffmpeg on {}: {}",
            file.display(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(out
        .stdout
        .chunks_exact(8)
        .map(|c| {
            let s = |i: usize| f32::from_le_bytes([c[i], c[i + 1], c[i + 2], c[i + 3]]);
            [s(0), s(4)]
        })
        .collect())
}

/// A loop of `len` frames from `x` (at least `len + fade` frames): the
/// `fade` frames after the loop's end crossfade, at equal power, into its
/// start, so the end runs on into the start without a seam.
pub fn make_loop(x: &[[f32; 2]], len: usize, fade: usize) -> Vec<[f32; 2]> {
    assert!(x.len() >= len + fade && fade <= len);
    let mut out = x[..len].to_vec();
    for (i, o) in out.iter_mut().take(fade).enumerate() {
        let t = (i as f32 + 0.5) / fade as f32 * std::f32::consts::FRAC_PI_2;
        let (fin, fout) = (t.sin(), t.cos());
        for ch in 0..2 {
            o[ch] = x[i][ch] * fin + x[len + i][ch] * fout;
        }
    }
    out
}

pub fn build(spec: &TextureSpec, source: &Source, cache: &Path) -> Result<Instrument, String> {
    let file = crate::kits::fetch(&cache.join(&source.id), &source.raw, &spec.path)?;
    let x = decode(
        &file,
        spec.start,
        spec.length + spec.crossfade,
        &spec.filter,
        spec.rate,
    )?;
    let len = (spec.length * spec.rate as f64) as usize;
    let fade = (spec.crossfade * spec.rate as f64) as usize;
    if x.len() < len + fade {
        return Err(format!(
            "{}: {:.1} s decoded, {:.1} s needed",
            spec.name,
            x.len() as f64 / spec.rate as f64,
            spec.length + spec.crossfade
        ));
    }
    let mut looped = make_loop(&x, len, fade);
    // Peak at −1 dBFS: the level is set by the engine from the RMS.
    let peak = looped
        .iter()
        .flat_map(|f| f.iter())
        .fold(0.0f32, |m, s| m.max(s.abs()));
    let scale = if peak > 0.0 { 0.89 / peak } else { 1.0 };
    for f in &mut looped {
        f[0] *= scale;
        f[1] *= scale;
    }
    let rms = (looped
        .iter()
        .map(|f| f[0] * f[0] + f[1] * f[1])
        .sum::<f32>()
        / (2 * looped.len()) as f32)
        .sqrt();
    Ok(Instrument {
        name: spec.name.clone(),
        replaces: format!("{}{}", endless_lofi_assets::TEXTURE, spec.name),
        rate: spec.rate,
        release_ms: 0,
        layers: vec![1],
        levels: vec![rms],
        samples: vec![
            looped.iter().map(|f| f[0]).collect(),
            looped.iter().map(|f| f[1]).collect(),
        ],
        zones: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shot_is_mono_faded_and_peaks_at_minus_one_db() {
        let x: Vec<[f32; 2]> = (0..1000)
            .map(|i| [0.2 + (i % 7) as f32 * 0.01, 0.1])
            .collect();
        let y = shape_shot(&x, 200);
        assert_eq!(y.len(), 1000);
        let peak = y.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!((peak - 0.89).abs() < 1e-4);
        // It starts and ends at silence.
        assert_eq!(y[0], 0.0);
        assert!(y[999].abs() < 0.01);
    }

    #[test]
    fn a_loop_runs_on_into_its_start() {
        // A ramp: after the crossfade, the start of the loop is mostly what
        // followed its end, so the wrap continues the ramp.
        let x: Vec<[f32; 2]> = (0..140).map(|i| [i as f32, -(i as f32)]).collect();
        let y = make_loop(&x, 100, 40);
        assert_eq!(y.len(), 100);
        // Its first frame is almost all of frame 100, the one after the end.
        assert!((y[0][0] - 100.0).abs() < 2.0, "{}", y[0][0]);
        // After the fade it is the recording itself.
        assert_eq!(y[60], x[60]);
    }
}
