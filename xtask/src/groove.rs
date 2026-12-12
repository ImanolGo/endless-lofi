//! `cargo xtask groove`: groove templates from the Groove MIDI Dataset.
//!
//! The dataset (Gillick et al. 2019, Google Magenta, CC BY 4.0) holds
//! human drum performances recorded to a click. This reads the hip-hop,
//! soul and funk beats in 4/4 at 60–100 bpm and writes one template per
//! performance into `crates/endless-lofi-core/src/groove_table.rs`: for
//! the kick, the snare and the hats, each 16th step of the bar gets
//! - a velocity, relative to that instrument's loudest step, and
//! - a timing deviation in ms from that instrument's own average on
//!   steps of the same parity (on-beat 8ths and in-between 16ths apart).
//!
//! The average itself (swing, how late the snare sits) stays with each
//! mood's `FeelRange`: the dataset's hip-hop is played nearly straight,
//! and the moods want their own lateness. The templates add what the
//! hand-written rules lack: which steps a drummer leans on, and which
//! hits they push or drag.
//!
//! Times are measured from each performance's own kick (the median offset
//! of its kicks from the click), since the drummers all play ahead of the
//! click by 10–40 ms and the engine keeps the kick on the grid.
//!
//! The dataset is downloaded into `training/data/gmd` (gitignored) once,
//! and must match its pinned SHA-256.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use crate::kits::{unpack, Source};

const ARCHIVE: &str =
    "https://storage.googleapis.com/magentadata/datasets/groove/groove-v1.0.0-midionly.zip";
const SHA256: &str = "651cbc524ffb891be1a3e46d89dc82a1cecb09a57c748c7b45b844c4841dcc1e";

/// The styles kept, by the first part of the dataset's `style` column.
const STYLES: [(&str, &str); 3] = [("hiphop", "HipHop"), ("soul", "Soul"), ("funk", "Funk")];
const BPM: (u32, u32) = (60, 100);
/// Shorter performances say too little about each step.
const MIN_BARS: f64 = 8.0;
/// A step counts when the instrument plays it in at least this share of
/// the bars, and at least `MIN_HITS` times.
const MIN_SHARE: f64 = 0.25;
const MIN_HITS: usize = 4;
/// Deviations beyond this are flams or mistakes, not feel.
const MAX_DEV_MS: f64 = 15.0;

/// Kick, snare, hats: the template's lanes.
const LANES: usize = 3;

fn lane_of(note: u8) -> Option<Lane> {
    match note {
        36 => Some(Lane::Kick),
        38 | 40 => Some(Lane::Snare),
        42 | 22 | 46 | 26 => Some(Lane::Hat),
        51 | 59 | 53 => Some(Lane::Ride),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Lane {
    Kick,
    Snare,
    Hat,
    /// Stands in for the hats where a performance rides the cymbal.
    Ride,
}

/// One performance's template.
pub struct Template {
    pub id: String,
    pub style: &'static str,
    pub bpm: u32,
    /// Per lane and step: velocity in percent of the lane's loudest step,
    /// 0 where the lane has no data.
    pub vel: [[u8; 16]; LANES],
    /// Per lane and step: timing deviation in ms (+ = late).
    pub dev: [[i8; 16]; LANES],
}

pub fn build(root: &Path) -> Result<(), String> {
    let dir = root.join("training/data/gmd");
    let source = Source {
        id: "groove-midi".into(),
        title: "Groove MIDI Dataset".into(),
        author: "Gillick, Roberts, Engel, Eck, Bamman (Google Magenta)".into(),
        license: "CC BY 4.0".into(),
        url: "https://magenta.tensorflow.org/datasets/groove".into(),
        raw: String::new(),
        archive: Some(ARCHIVE.into()),
        sha256: Some(SHA256.into()),
        manual: false,
    };
    unpack(&dir, &source)?;
    let data = dir.join("groove");
    let info = std::fs::read_to_string(data.join("info.csv")).map_err(|e| e.to_string())?;
    let mut lines = info.lines();
    let header: Vec<&str> = lines
        .next()
        .ok_or("info.csv is empty")?
        .split(',')
        .collect();
    let col = |name: &str| {
        header
            .iter()
            .position(|h| *h == name)
            .ok_or(format!("info.csv has no {name} column"))
    };
    let (c_id, c_style, c_bpm, c_type, c_sig, c_file, c_dur) = (
        col("id")?,
        col("style")?,
        col("bpm")?,
        col("beat_type")?,
        col("time_signature")?,
        col("midi_filename")?,
        col("duration")?,
    );
    let mut templates = Vec::new();
    for line in lines {
        let f: Vec<&str> = line.split(',').collect();
        let bpm: u32 = f[c_bpm].parse().map_err(|_| format!("bad bpm: {line}"))?;
        let top = f[c_style].split('/').next().unwrap_or("");
        let Some(&(_, style)) = STYLES.iter().find(|(s, _)| *s == top) else {
            continue;
        };
        let duration: f64 = f[c_dur].parse().unwrap_or(0.0);
        if f[c_type] != "beat"
            || f[c_sig] != "4-4"
            || !(BPM.0..=BPM.1).contains(&bpm)
            || duration * bpm as f64 / 240.0 < MIN_BARS
        {
            continue;
        }
        let bytes = std::fs::read(data.join(f[c_file])).map_err(|e| e.to_string())?;
        if let Some(t) = template(f[c_id], style, &bytes)? {
            templates.push(t);
        }
    }
    let out = root.join("crates/endless-lofi-core/src/groove_table.rs");
    std::fs::write(&out, source_code(&templates)).map_err(|e| e.to_string())?;
    let ok = std::process::Command::new("rustfmt")
        .args(["--edition", "2021"])
        .arg(&out)
        .status()
        .map_err(|e| format!("running rustfmt: {e}"))?
        .success();
    if !ok {
        return Err("rustfmt failed".into());
    }
    let per_style = |s: &str| templates.iter().filter(|t| t.style == s).count();
    println!(
        "{} templates ({} hip-hop, {} soul, {} funk) → {}",
        templates.len(),
        per_style("HipHop"),
        per_style("Soul"),
        per_style("Funk"),
        out.display()
    );
    Ok(())
}

/// A note-on: (seconds, note, velocity).
type Note = (f64, u8, u8);

/// Note-ons of a MIDI file, and its tempo (bpm).
fn notes(bytes: &[u8]) -> Result<(Vec<Note>, f64), String> {
    let smf = midly::Smf::parse(bytes).map_err(|e| e.to_string())?;
    let midly::Timing::Metrical(tpb) = smf.header.timing else {
        return Err("timecode timing is not supported".into());
    };
    let tpb = tpb.as_int() as f64;
    // Every event of every track, in time order, so tempo changes apply.
    let mut events: Vec<(u64, midly::TrackEventKind)> = Vec::new();
    for track in &smf.tracks {
        let mut t = 0u64;
        for e in track {
            t += e.delta.as_int() as u64;
            events.push((t, e.kind));
        }
    }
    events.sort_by_key(|(t, _)| *t);
    let (mut tempo, mut first_tempo) = (500_000.0, None);
    let (mut last, mut secs) = (0u64, 0.0);
    let mut out = Vec::new();
    for (t, kind) in events {
        secs += (t - last) as f64 * tempo / 1e6 / tpb;
        last = t;
        match kind {
            midly::TrackEventKind::Meta(midly::MetaMessage::Tempo(us)) => {
                tempo = us.as_int() as f64;
                first_tempo.get_or_insert(tempo);
            }
            midly::TrackEventKind::Midi {
                message: midly::MidiMessage::NoteOn { key, vel },
                ..
            } if vel.as_int() > 0 => out.push((secs, key.as_int(), vel.as_int())),
            _ => {}
        }
    }
    Ok((out, 60e6 / first_tempo.unwrap_or(500_000.0)))
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

fn template(id: &str, style: &'static str, bytes: &[u8]) -> Result<Option<Template>, String> {
    let (notes, bpm) = notes(bytes)?;
    let step = 60.0 / bpm / 4.0;
    // The kick's median distance from the click, in steps: the zero.
    let mut kicks: Vec<f64> = notes
        .iter()
        .filter(|n| lane_of(n.1) == Some(Lane::Kick))
        .map(|&(t, _, _)| t / step - (t / step).round())
        .collect();
    if kicks.is_empty() {
        return Ok(None);
    }
    let zero = median(&mut kicks);
    let end = notes.iter().map(|n| n.0).fold(0.0, f64::max);
    let bars = (end / step / 16.0).max(1.0);
    // Per lane and step: deviations in ms and velocities.
    let mut cells: BTreeMap<(Lane, usize), (Vec<f64>, Vec<f64>)> = BTreeMap::new();
    for &(t, note, vel) in &notes {
        let Some(lane) = lane_of(note) else { continue };
        let x = t / step - zero;
        let s = x.round();
        let cell = cells
            .entry((lane, s.rem_euclid(16.0) as usize))
            .or_default();
        cell.0.push((x - s) * step * 1000.0);
        cell.1.push(vel as f64);
    }
    // The hats, or the ride where it plays more.
    let count = |lane: Lane| -> usize {
        cells
            .iter()
            .filter(|((l, _), _)| *l == lane)
            .map(|(_, c)| c.0.len())
            .sum()
    };
    let hat = if count(Lane::Ride) > count(Lane::Hat) {
        Lane::Ride
    } else {
        Lane::Hat
    };
    let mut t = Template {
        id: id.to_string(),
        style,
        bpm: bpm.round() as u32,
        vel: [[0; 16]; LANES],
        dev: [[0; 16]; LANES],
    };
    for (i, lane) in [Lane::Kick, Lane::Snare, hat].into_iter().enumerate() {
        let valid = |c: &(Vec<f64>, Vec<f64>)| {
            c.0.len() >= MIN_HITS && c.0.len() as f64 >= MIN_SHARE * bars
        };
        let mut steps: Vec<(usize, f64, f64)> = Vec::new(); // step, median dev, mean vel
        for s in 0..16 {
            if let Some(c) = cells.get_mut(&(lane, s)) {
                if valid(c) {
                    let vel = c.1.iter().sum::<f64>() / c.1.len() as f64;
                    steps.push((s, median(&mut c.0), vel));
                }
            }
        }
        let loudest = steps.iter().map(|s| s.2).fold(0.0, f64::max);
        for parity in 0..2 {
            let mut devs: Vec<f64> = steps
                .iter()
                .filter(|s| s.0 % 2 == parity)
                .map(|s| s.1)
                .collect();
            let mean = median(&mut devs);
            for &(s, dev, vel) in steps.iter().filter(|s| s.0 % 2 == parity) {
                t.vel[i][s] = (vel / loudest * 100.0).round().clamp(1.0, 100.0) as u8;
                t.dev[i][s] = (dev - mean).clamp(-MAX_DEV_MS, MAX_DEV_MS).round() as i8;
            }
        }
    }
    // Enough to be worth a template: hats on half the steps, and a kick
    // and a snare to lean on.
    let steps = |i: usize| t.vel[i].iter().filter(|&&v| v > 0).count();
    if steps(2) < 8 || steps(0) < 2 || steps(1) < 2 {
        return Ok(None);
    }
    Ok(Some(t))
}

fn source_code(templates: &[Template]) -> String {
    let mut s = String::from(
        "//! Groove templates from the Groove MIDI Dataset (Gillick, Roberts, Engel,\n\
         //! Eck and Bamman, Google Magenta, 2019; CC BY 4.0,\n\
         //! https://magenta.tensorflow.org/datasets/groove). Written by\n\
         //! `cargo xtask groove` (xtask/src/groove.rs); do not edit.\n\n\
         use crate::groove::{Style, Template};\n\n",
    );
    let _ = writeln!(
        s,
        "pub const TEMPLATES: [Template; {}] = [",
        templates.len()
    );
    for t in templates {
        let _ = writeln!(
            s,
            "Template {{ id: {:?}, style: Style::{}, bpm: {}, vel: {:?}, dev: {:?} }},",
            t.id, t.style, t.bpm, t.vel, t.dev
        );
    }
    s.push_str("];\n");
    s
}
