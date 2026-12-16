//! Melodic instruments for `cargo xtask assets` (docs/PLAN.md S5): read a
//! source's SFZ mapping, fetch its recordings, treat them and write
//! `crates/endless-lofi-assets/data/keys.lofikit`.
//!
//! The mapping comes from the source's SFZ file or, for sources without
//! one, from a file-name pattern (`Pattern`). Only the SFZ opcodes a plain multisample needs are read: `<group>` with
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
    /// Path of the SFZ file in the source repository; or else `pattern`,
    /// or an instrument of an SF2 file (`sf2::Sf2Spec`).
    pub sfz: Option<String>,
    pub pattern: Option<Pattern>,
    pub sf2: Option<crate::sf2::Sf2Spec>,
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
    /// Regions whose sample path contains any of these are left out (such
    /// as a library's fret noises, mapped above the notes).
    #[serde(default)]
    pub skip: Vec<String>,
    /// Evens out recordings that are louder or softer than their
    /// neighbours: each zone moves this fraction (0–1) of the way to a
    /// straight line of level (first 300 ms) against key, fitted per
    /// layer, so the register's slope stays. 0, the default, keeps the
    /// source's levels.
    #[serde(default)]
    pub even: f64,
    /// Even out toward a flat level instead of a sloped line: for
    /// instruments whose recordings, not the instrument, fall off.
    #[serde(default)]
    pub even_flat: bool,
}

/// Recordings named by note and velocity layer, for sources without an SFZ
/// file. Each recorded key plays up to halfway to its neighbours.
#[derive(Deserialize)]
pub struct Pattern {
    /// Path in the source repository, with `{vl}` for the layer's tag and
    /// `{note}` for the note's name (such as `C#3`).
    pub path: String,
    /// The layers' tags in file names, softest first.
    pub vl: Vec<String>,
    /// The lowest velocity (1–127) of each layer.
    pub lovel: Vec<u8>,
    /// The recorded MIDI keys to use.
    pub keys: Vec<u8>,
    /// Added to the octave of the standard name (C4 = 60) in file names:
    /// −1 when middle C is called C3.
    pub octave_offset: i32,
    /// Files that don't follow `path`, by `"{vl} {note}"` (such as a note
    /// whose first round robin is missing).
    #[serde(default)]
    pub files: HashMap<String, String>,
}

impl Pattern {
    fn regions(&self) -> Result<Vec<Region>, String> {
        if self.vl.len() != self.lovel.len() || self.keys.is_empty() {
            return Err("a pattern needs one lovel per vl, and keys".into());
        }
        let mut keys = self.keys.clone();
        keys.sort_unstable();
        let mut out = Vec::new();
        for (tag, &lovel) in self.vl.iter().zip(&self.lovel) {
            for (i, &k) in keys.iter().enumerate() {
                // Halfway to each neighbour; the ends reach the edges.
                let lokey = if i == 0 { 0 } else { (keys[i - 1] + k) / 2 + 1 };
                let hikey = keys.get(i + 1).map_or(127, |&n| (k + n) / 2);
                out.push(Region {
                    lovel,
                    lokey,
                    hikey,
                    keycenter: k,
                    tune: 0,
                    volume: 0.0,
                    sample: {
                        let note = note_name(k, self.octave_offset);
                        match self.files.get(&format!("{tag} {note}")) {
                            Some(f) => f.clone(),
                            None => self.path.replace("{vl}", tag).replace("{note}", &note),
                        }
                    },
                });
            }
        }
        Ok(out)
    }
}

/// Resolve `.` and `..` in a relative path (`Programs/../Samples/a.wav`
/// is `Samples/a.wav`).
pub fn normalize_path(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

/// `C#3`-style name of a MIDI key, sharps only, its octave shifted by
/// `offset` from the standard one (C4 = 60).
pub fn note_name(key: u8, offset: i32) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = key as i32 / 12 - 1 + offset;
    format!("{}{octave}", NAMES[key as usize % 12])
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

impl Region {
    /// A positive SFZ tune raises playback and lowers the implied source root.
    pub(crate) fn root_cents(&self) -> i32 {
        i32::from(self.keycenter) * 100 - self.tune
    }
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
    let converted = match &spec.sf2 {
        Some(sf2) => Some(crate::sf2::convert(&dir, sf2)?),
        None => None,
    };
    let sfz = spec.sfz.as_ref().or(converted.as_ref());
    let given = [
        spec.sfz.is_some(),
        spec.pattern.is_some(),
        spec.sf2.is_some(),
    ];
    if given.iter().filter(|&&g| g).count() != 1 {
        return Err(format!("{}: give one of sfz, pattern or sf2", spec.name));
    }
    let (mut regions, base) = match (sfz, &spec.pattern) {
        (Some(sfz), None) => {
            let file = fetch(&dir, &source.raw, sfz)?;
            let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
            let base = sfz
                .rsplit_once('/')
                .map_or(String::new(), |(d, _)| format!("{d}/"));
            (parse_sfz(&text)?, base)
        }
        (None, Some(p)) => (p.regions()?, String::new()),
        _ => unreachable!(),
    };
    if !spec.layers.is_empty() {
        regions.retain(|r| spec.layers.contains(&r.lovel));
    }
    regions.retain(|r| !spec.skip.iter().any(|s| r.sample.contains(s.as_str())));
    // Round robins (regions told apart by `lorand`/`hirand`) map the same
    // keys and layer: keep the first of each.
    let mut seen = Vec::new();
    regions.retain(|r| {
        let k = (r.lovel, r.lokey, r.hikey);
        let new = !seen.contains(&k);
        seen.push(k);
        new
    });
    if regions.is_empty() {
        return Err(format!("{}: no regions", spec.name));
    }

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
        let path = fetch(&dir, &source.raw, &normalize_path(&format!("{base}{f}")))?;
        let (data, rate) = crate::kits::decode(&path)?;
        raw.push(trim(&resample(&data, rate as f64, spec.rate as f64), spec));
    }
    // Scale the whole instrument to a peak of 1, so the layers keep their
    // levels, then saturate: louder notes bend more, as on tape.
    let peak = raw.iter().flatten().fold(0.0f64, |m, s| m.max(s.abs()));
    let d = spec.drive;
    let mut samples: Vec<Vec<f32>> = raw
        .into_iter()
        .map(|mut y| {
            normalize_by(&mut y, peak);
            y.iter()
                .map(|s| ((s * d).tanh() / d.tanh()) as f32)
                .collect()
        })
        .collect();
    // Then store each recording at full scale, its zones turned down to
    // match: the same sound, with all 16 bits for the quiet ones.
    let boost_db: Vec<f32> = samples
        .iter_mut()
        .map(|y| {
            let p = y.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            if p <= 0.0 {
                return 0.0;
            }
            y.iter_mut().for_each(|s| *s /= p);
            -20.0 * p.log10()
        })
        .collect();

    let mut zones: Vec<Zone> = regions
        .iter()
        .map(|r| Zone {
            lo: r.lokey,
            hi: r.hikey,
            layer: layers.iter().position(|&l| l == r.lovel).unwrap() as u8,
            sample: files.iter().position(|f| *f == r.sample).unwrap() as u16,
            root_cents: r.root_cents(),
            gain_db: r.volume as f32 - boost_db[files.iter().position(|f| *f == r.sample).unwrap()],
        })
        .collect();
    if spec.even > 0.0 {
        let rms_db = |z: &Zone| {
            let x = &samples[z.sample as usize];
            let n = ((0.3 * spec.rate as f64) as usize).min(x.len()).max(1);
            let e: f64 = x[..n].iter().map(|&s| (s as f64).powi(2)).sum::<f64>() / n as f64;
            10.0 * e.max(1e-12).log10() + z.gain_db as f64
        };
        let levels: Vec<f64> = zones.iter().map(rms_db).collect();
        even_out(&mut zones, &levels, spec.even, spec.even_flat);
    }
    let mut ins = Instrument {
        name: spec.name.clone(),
        replaces: spec.replaces.clone(),
        rate: spec.rate,
        release_ms: spec.release_ms,
        levels: vec![f32::NAN; layers.len()],
        layers,
        samples,
        zones,
    };
    split_shared(&mut ins);
    Ok(ins)
}

/// Work out each layer's level-matching gain against the synth, as the
/// engine would from these very bytes (16-bit), and store it.
pub fn set_levels(instruments: &mut [Instrument]) {
    let stored = endless_lofi_assets::ins_format::decode(&endless_lofi_assets::ins_format::encode(
        instruments,
    ))
    .expect("our own encoding decodes");
    for (ins, as_stored) in instruments.iter_mut().zip(stored) {
        let mut one = as_stored.clone();
        one.levels = vec![f32::NAN; one.layers.len()];
        let mut bank = endless_lofi_core::SampleBank::new();
        endless_lofi_assets::add_instruments(&mut bank, vec![one]);
        if bank.instrument_count() == 0 {
            continue;
        }
        ins.levels = (0..ins.layers.len() as u8)
            .map(|l| endless_lofi_core::sampler::instrument_level(&bank, 0, l))
            .collect();
    }
}

/// Move each zone's gain `amount` of the way from its level to a least-
/// squares line of level against root, fitted per layer (flat if `flat`).
fn even_out(zones: &mut [Zone], levels: &[f64], amount: f64, flat: bool) {
    let layers = zones.iter().map(|z| z.layer).max().map_or(0, |m| m + 1);
    for layer in 0..layers {
        let pts: Vec<(usize, f64, f64)> = zones
            .iter()
            .enumerate()
            .filter(|(_, z)| z.layer == layer)
            .map(|(i, z)| (i, z.root_cents as f64 / 100.0, levels[i]))
            .collect();
        if pts.len() < 3 {
            continue;
        }
        let n = pts.len() as f64;
        let mx = pts.iter().map(|p| p.1).sum::<f64>() / n;
        let my = pts.iter().map(|p| p.2).sum::<f64>() / n;
        let sxx: f64 = pts.iter().map(|p| (p.1 - mx).powi(2)).sum();
        let sxy: f64 = pts.iter().map(|p| (p.1 - mx) * (p.2 - my)).sum();
        let slope = if sxx > 0.0 && !flat { sxy / sxx } else { 0.0 };
        for &(i, x, y) in &pts {
            let fit = my + slope * (x - mx);
            zones[i].gain_db += (amount * (fit - y)) as f32;
        }
    }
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
    fn paths_resolve_dot_dot() {
        assert_eq!(
            normalize_path("Programs/../Samples/pizz/a0.wav"),
            "Samples/pizz/a0.wav"
        );
        assert_eq!(normalize_path("a/./b//c"), "a/b/c");
    }

    #[test]
    fn group_opcodes_reach_their_regions() {
        let text = "<group> lokey=12 hikey=22 lovel=33 pitch_keycenter=21\n\
            <region> sample=..\\Samples\\pizz\\a0_rr1.wav hirand=0.5\n\
            <region> sample=..\\Samples\\pizz\\a0_rr2.wav lorand=0.5";
        let r = parse_sfz(text).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(
            (r[0].lokey, r[0].hikey, r[0].lovel, r[0].keycenter),
            (12, 22, 33, 21)
        );
        assert_eq!(r[0].sample, "../Samples/pizz/a0_rr1.wav");
    }

    #[test]
    fn patterns_name_notes_and_split_the_keys() {
        assert_eq!(note_name(21, 0), "A0");
        assert_eq!(note_name(21, -1), "A-1");
        assert_eq!(note_name(61, 0), "C#4");
        let p = Pattern {
            path: "S/P_vl{vl}_{note}.wav".into(),
            vl: vec!["1".into(), "2".into()],
            lovel: vec![1, 70],
            keys: vec![45, 41, 49],
            octave_offset: -1,
            files: [("2 C#2".to_string(), "S/odd.wav".to_string())].into(),
        };
        let r = p.regions().unwrap();
        assert_eq!(r.len(), 6);
        let k: Vec<(u8, u8, u8)> = r[..3]
            .iter()
            .map(|r| (r.lokey, r.keycenter, r.hikey))
            .collect();
        assert_eq!(k, [(0, 41, 43), (44, 45, 47), (48, 49, 127)]);
        assert_eq!(r[0].sample, "S/P_vl1_F1.wav");
        assert_eq!((r[3].lovel, r[3].sample.as_str()), (70, "S/P_vl2_F1.wav"));
        assert_eq!(r[5].sample, "S/odd.wav");
    }

    #[test]
    fn evening_out_keeps_the_slope_and_flattens_the_bumps() {
        let z = |root: i32| Zone {
            lo: 0,
            hi: 0,
            layer: 0,
            sample: 0,
            root_cents: root * 100,
            gain_db: 0.0,
        };
        let mut zones = vec![z(40), z(50), z(60), z(70)];
        // A slope of −1 dB per 10 keys, with the third zone 4 dB low.
        let levels = [-10.0, -11.0, -16.0, -13.0];
        even_out(&mut zones.clone(), &levels, 1.0, true);
        even_out(&mut zones, &levels, 1.0, false);
        let after: Vec<f64> = levels
            .iter()
            .zip(&zones)
            .map(|(l, z)| l + z.gain_db as f64)
            .collect();
        // On a line now: equal steps.
        let steps: Vec<f64> = after.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(
            steps.iter().all(|s| (s - steps[0]).abs() < 1e-4),
            "{steps:?}"
        );
        assert!(steps[0] < 0.0, "the slope stays");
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
            levels: vec![f32::NAN],
            samples: vec![vec![0.1], vec![0.2]],
            zones: vec![z(0, -3.0), z(0, -3.0), z(0, -5.0), z(1, 0.0)],
        };
        split_shared(&mut ins);
        let samples: Vec<u16> = ins.zones.iter().map(|z| z.sample).collect();
        assert_eq!(samples, [0, 0, 2, 1]);
        assert_eq!(ins.samples.len(), 3);
    }
}
