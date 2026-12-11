//! Melodic instruments for `cargo xtask assets` (docs/PLAN.md S5): read a
//! source's SFZ mapping, fetch its recordings, treat them and write
//! `crates/endless-lofi-assets/data/keys.lofikit`.
//!
//! Only the SFZ opcodes a plain multisample needs are read: `<group>` with
//! `lovel`; `<region>` with `lokey`, `hikey`, `pitch_keycenter`, `tune`,
//! `volume` and `sample`; `default_path`; and `#define` substitution.

use crate::kits::{fetch, resample, Source};
use endless_lofi_assets::{Instrument, Zone};
use serde::Deserialize;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::path::Path;

#[derive(Deserialize)]
pub struct InstrumentSpec {
    pub name: String,
    pub source: String,
    /// The synthesized instrument it stands in for (`Inst::name`).
    pub replaces: String,
    /// Path of the SFZ file in the source repository.
    pub sfz: String,
    /// Stored sample rate (Hz).
    pub rate: u32,
    /// Longest note kept (s); longer recordings are cut with a fade.
    pub length: f64,
    /// Fade at the end of each note (s).
    pub fade: f64,
    /// Tape saturation drive, applied after scaling the whole instrument
    /// (not each note) to a peak of 1, so loud layers bend more.
    pub drive: f64,
    /// Release after the key is let go (ms).
    pub release_ms: u16,
    /// The SFZ groups to keep, by their `lovel`; empty keeps them all. The
    /// softest kept layer also plays every velocity below it.
    #[serde(default)]
    pub layers: Vec<u8>,
}

/// One `<region>` of an SFZ file.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub lovel: u8,
    pub lokey: u8,
    pub hikey: u8,
    pub keycenter: u8,
    /// Cents.
    pub tune: i32,
    /// dB.
    pub volume: f64,
    /// Path relative to the SFZ file.
    pub sample: String,
}

/// Read the regions of an SFZ file (the subset described above).
pub fn parse_sfz(text: &str) -> Result<Vec<Region>, String> {
    let mut defines: Vec<(String, String)> = Vec::new();
    let mut default_path = String::new();
    let mut group: HashMap<String, String> = HashMap::new();
    let mut regions = Vec::new();
    // Headers and opcodes, in order: ("<region>", "") or ("lokey", "33").
    let mut tokens: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        if let Some(rest) = line.strip_prefix("#define") {
            let mut w = rest.split_whitespace();
            if let (Some(k), Some(v)) = (w.next(), w.next()) {
                defines.push((k.to_string(), v.to_string()));
            }
            continue;
        }
        let mut line = line.to_string();
        // Longest names first, so $EXT2 isn't replaced as $EXT.
        defines.sort_by_key(|(k, _)| std::cmp::Reverse(k.len()));
        for (k, v) in &defines {
            line = line.replace(k.as_str(), v);
        }
        // Split at headers, then at opcodes: `key=value` where a value runs
        // until the next ` key=` (sample names may contain spaces).
        let mut rest = line.as_str();
        while !rest.is_empty() {
            if let Some(start) = rest.find('<') {
                let before = &rest[..start];
                opcodes(before, &mut tokens);
                let end = rest[start..].find('>').ok_or("unclosed header")? + start;
                tokens.push((rest[start..=end].to_string(), String::new()));
                rest = &rest[end + 1..];
            } else {
                opcodes(rest, &mut tokens);
                rest = "";
            }
        }
    }
    let mut header = String::new();
    let mut region: HashMap<String, String> = HashMap::new();
    let flush = |header: &str,
                 region: &HashMap<String, String>,
                 group: &HashMap<String, String>,
                 default_path: &str,
                 regions: &mut Vec<Region>|
     -> Result<(), String> {
        if header != "<region>" {
            return Ok(());
        }
        let get = |k: &str| region.get(k).or_else(|| group.get(k)).cloned();
        let num = |k: &str, default: f64| -> Result<f64, String> {
            get(k).map_or(Ok(default), |v| v.parse().map_err(|_| format!("{k}={v}")))
        };
        let sample = get("sample").ok_or("a region without a sample")?;
        let key = num("key", -1.0)?;
        let lokey = num("lokey", if key >= 0.0 { key } else { 0.0 })?;
        let hikey = num("hikey", if key >= 0.0 { key } else { 127.0 })?;
        regions.push(Region {
            lovel: num("lovel", 1.0)? as u8,
            lokey: lokey as u8,
            hikey: hikey as u8,
            keycenter: num("pitch_keycenter", if key >= 0.0 { key } else { 60.0 })? as u8,
            tune: num("tune", 0.0)? as i32,
            volume: num("volume", 0.0)?,
            sample: format!("{default_path}{}", sample.replace('\\', "/")),
        });
        Ok(())
    };
    for (k, v) in tokens {
        if k.starts_with('<') {
            flush(&header, &region, &group, &default_path, &mut regions)?;
            region.clear();
            if k == "<group>" || k == "<global>" || k == "<master>" {
                group.clear();
            }
            header = k;
        } else if header == "<region>" {
            region.insert(k, v);
        } else if header == "<control>" {
            if k == "default_path" {
                default_path = v;
            }
        } else if header == "<group>" {
            group.insert(k, v);
        }
    }
    flush(&header, &region, &group, &default_path, &mut regions)?;
    Ok(regions)
}

/// `key=value` pairs; a value runs until the next ` key=`.
fn opcodes(text: &str, out: &mut Vec<(String, String)>) {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut i = 0;
    while i < words.len() {
        if let Some((k, v)) = words[i].split_once('=') {
            let mut value = v.to_string();
            while i + 1 < words.len() && !words[i + 1].contains('=') {
                i += 1;
                value.push(' ');
                value.push_str(words[i]);
            }
            out.push((k.to_string(), value));
        }
        i += 1;
    }
}

/// Build one instrument: its regions become zones, its recordings samples.
pub fn build(spec: &InstrumentSpec, source: &Source, cache: &Path) -> Result<Instrument, String> {
    let dir = cache.join(&source.id);
    let sfz_file = fetch(&dir, &source.raw, &spec.sfz)?;
    let text = std::fs::read_to_string(&sfz_file).map_err(|e| e.to_string())?;
    let mut regions = parse_sfz(&text)?;
    if !spec.layers.is_empty() {
        regions.retain(|r| spec.layers.contains(&r.lovel));
    }
    if regions.is_empty() {
        return Err(format!("{}: no regions", spec.sfz));
    }
    let base = spec
        .sfz
        .rsplit_once('/')
        .map_or(String::new(), |(d, _)| format!("{d}/"));

    // Velocity layers: the distinct lowest velocities, softest first.
    let mut layers: Vec<u8> = regions.iter().map(|r| r.lovel).collect();
    layers.sort_unstable();
    layers.dedup();

    // One stored sample per recording.
    let mut files: Vec<String> = regions.iter().map(|r| r.sample.clone()).collect();
    files.sort();
    files.dedup();
    let mut raw = Vec::new();
    for f in &files {
        let path = fetch(&dir, &source.raw, &format!("{base}{f}"))?;
        let (data, rate) = crate::kits::decode(&path)?;
        raw.push(trim(&resample(&data, rate as f64, spec.rate as f64), spec));
    }
    // Scale the whole instrument to a peak of 1, so the layers keep their
    // levels, then saturate: louder notes bend more, as on tape.
    let peak = raw.iter().flatten().fold(0.0f64, |m, s| m.max(s.abs()));
    let d = spec.drive;
    let samples: Vec<Vec<f32>> = raw
        .into_iter()
        .map(|mut y| {
            normalize_by(&mut y, peak);
            y.iter()
                .map(|s| ((s * d).tanh() / d.tanh()) as f32)
                .collect()
        })
        .collect();

    let zones = regions
        .iter()
        .map(|r| Zone {
            lo: r.lokey,
            hi: r.hikey,
            layer: layers.iter().position(|&l| l == r.lovel).unwrap() as u8,
            sample: files.iter().position(|f| *f == r.sample).unwrap() as u16,
            // `tune` raises the played pitch, so the recording itself sits
            // that much lower than the key centre.
            root_cents: r.keycenter as i32 * 100 - r.tune,
            gain_db: r.volume as f32,
        })
        .collect();
    let mut ins = Instrument {
        name: spec.name.clone(),
        replaces: spec.replaces.clone(),
        rate: spec.rate,
        release_ms: spec.release_ms,
        layers,
        samples,
        zones,
    };
    split_shared(&mut ins);
    Ok(ins)
}

/// A zone's level is stored with its sample, so a recording that zones use
/// at different levels gets one copy per level.
fn split_shared(ins: &mut Instrument) {
    let mut seen: Vec<(u16, i32, u16)> = Vec::new();
    for z in &mut ins.zones {
        let level = (z.gain_db * 100.0).round() as i32;
        match seen.iter().find(|(s, l, _)| *s == z.sample && *l == level) {
            Some(&(_, _, copy)) => z.sample = copy,
            None => {
                let first = !seen.iter().any(|(s, _, _)| *s == z.sample);
                let copy = if first {
                    z.sample
                } else {
                    ins.samples.push(ins.samples[z.sample as usize].clone());
                    (ins.samples.len() - 1) as u16
                };
                seen.push((z.sample, level, copy));
                z.sample = copy;
            }
        }
    }
}

/// Start at the onset, cut to the longest length with a fade.
fn trim(y: &[f64], spec: &InstrumentSpec) -> Vec<f64> {
    let sr = spec.rate as f64;
    let peak = y.iter().fold(0.0f64, |m, s| m.max(s.abs()));
    let onset = y.iter().position(|s| s.abs() > peak * 0.01).unwrap_or(0);
    let start = onset.saturating_sub((0.001 * sr) as usize);
    let len = ((spec.length * sr) as usize).min(y.len() - start);
    let mut out = y[start..start + len].to_vec();
    let f = ((spec.fade * sr) as usize).clamp(1, len.max(1));
    for (i, s) in out.iter_mut().rev().take(f).enumerate() {
        *s *= 0.5 - 0.5 * (PI * i as f64 / f as f64).cos();
    }
    out
}

fn normalize_by(y: &mut [f64], peak: f64) {
    if peak > 0.0 {
        y.iter_mut().for_each(|s| *s /= peak);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_sfz_subset() {
        let text =
            "#define $EXT flac\n<control>\ndefault_path=Samples/\n<global> ampeg_attack=0.001\n\
            <group>\nlovel=1\nhivel=37\n\
            <region> lokey=33 hikey=35 pitch_keycenter=33 volume=-3.2 sample=a1pp.$EXT tune=-5\n\
            <region> lokey=36 hikey=38 pitch_keycenter=36 sample=c2 pp.$EXT // comment\n\
            <group> lovel=38\n<region> key=60 sample=c4.$EXT";
        let r = parse_sfz(text).unwrap();
        assert_eq!(r.len(), 3);
        assert_eq!(
            r[0],
            Region {
                lovel: 1,
                lokey: 33,
                hikey: 35,
                keycenter: 33,
                tune: -5,
                volume: -3.2,
                sample: "Samples/a1pp.flac".into()
            }
        );
        assert_eq!(r[1].sample, "Samples/c2 pp.flac");
        assert_eq!(
            (r[2].lovel, r[2].lokey, r[2].hikey, r[2].keycenter),
            (38, 60, 60, 60)
        );
    }

    #[test]
    fn shared_recordings_split_by_level() {
        let z = |sample, gain_db| Zone {
            lo: 0,
            hi: 1,
            layer: 0,
            sample,
            root_cents: 0,
            gain_db,
        };
        let mut ins = Instrument {
            name: "t".into(),
            replaces: "e-piano".into(),
            rate: 1,
            release_ms: 1,
            layers: vec![1],
            samples: vec![vec![0.1], vec![0.2]],
            zones: vec![z(0, -3.0), z(0, -3.0), z(0, -5.0), z(1, 0.0)],
        };
        split_shared(&mut ins);
        let samples: Vec<u16> = ins.zones.iter().map(|z| z.sample).collect();
        assert_eq!(samples, [0, 0, 2, 1]);
        assert_eq!(ins.samples.len(), 3);
    }
}
