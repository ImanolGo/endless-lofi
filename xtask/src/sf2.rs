//! SoundFont 2 sources for `cargo xtask assets`: one instrument of an SF2
//! file, written out as mono WAV files and an SFZ mapping in the cache, so
//! the instrument importer reads it like any SFZ source.
//!
//! Only what a plain multisample needs is read: the instrument's zones with
//! their key range, velocity range, sample and overriding root key. A
//! stereo pair (two zones over the same keys and velocities, their samples
//! linked) becomes one recording, its channels averaged.

use serde::Deserialize;
use std::path::Path;

/// Which instrument of an SF2 file to import (`InstrumentSpec::sf2`).
#[derive(Deserialize)]
pub struct Sf2Spec {
    /// Path of the SF2 file in the source's folder.
    pub path: String,
    /// The instrument's name in the file.
    pub instrument: String,
    /// The recorded root keys to keep; empty keeps them all. The kept ones
    /// stretch halfway to their neighbours.
    #[serde(default)]
    pub keys: Vec<u8>,
}

/// One zone of the instrument: keys, velocities, sample index, root key.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Zone {
    lokey: u8,
    hikey: u8,
    lovel: u8,
    sample: usize,
    root: u8,
}

/// A sample header: its frames in the sample data, rate and name.
struct Header {
    name: String,
    start: usize,
    end: usize,
    rate: u32,
    pitch: u8,
}

/// RIFF chunks in `buf[off..end]`: (id, data start, size).
fn chunks(buf: &[u8], mut off: usize, end: usize) -> Vec<([u8; 4], usize, usize)> {
    let mut out = Vec::new();
    while off + 8 <= end {
        let id: [u8; 4] = buf[off..off + 4].try_into().unwrap();
        let size = u32::from_le_bytes(buf[off + 4..off + 8].try_into().unwrap()) as usize;
        let size = size.min(end - off - 8);
        out.push((id, off + 8, size));
        off += 8 + size + (size & 1);
    }
    out
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}

fn name_at(b: &[u8], i: usize) -> String {
    let raw = &b[i..i + 20];
    let n = raw.iter().position(|&c| c == 0).unwrap_or(20);
    String::from_utf8_lossy(&raw[..n]).trim().to_string()
}

/// The parsed parts of an SF2 file that the import needs.
struct Font {
    /// 16-bit sample data, as frames.
    smpl: Vec<i16>,
    headers: Vec<Header>,
    /// Instruments by name, each with its zones.
    instruments: Vec<(String, Vec<Zone>)>,
}

fn parse(data: &[u8]) -> Result<Font, String> {
    if data.len() < 12 || &data[..4] != b"RIFF" || &data[8..12] != b"sfbk" {
        return Err("not a SoundFont 2 file".into());
    }
    let mut smpl = Vec::new();
    let mut pdta = std::collections::HashMap::new();
    for (id, o, sz) in chunks(data, 12, data.len()) {
        if &id != b"LIST" || sz < 4 {
            continue;
        }
        let kind = &data[o..o + 4];
        for (c, o2, s2) in chunks(data, o + 4, o + sz) {
            match (kind, &c) {
                (b"sdta", b"smpl") => {
                    smpl = data[o2..o2 + s2]
                        .chunks_exact(2)
                        .map(|b| i16::from_le_bytes([b[0], b[1]]))
                        .collect();
                }
                (b"pdta", _) => {
                    pdta.insert(c, &data[o2..o2 + s2]);
                }
                _ => {}
            }
        }
    }
    let get = |id: &[u8; 4]| {
        pdta.get(id)
            .copied()
            .ok_or(format!("no {} chunk", String::from_utf8_lossy(id)))
    };
    let (inst, ibag, igen, shdr) = (get(b"inst")?, get(b"ibag")?, get(b"igen")?, get(b"shdr")?);

    let headers: Vec<Header> = (0..shdr.len() / 46)
        .map(|k| {
            let i = k * 46;
            Header {
                name: name_at(shdr, i),
                start: u32_at(shdr, i + 20) as usize,
                end: u32_at(shdr, i + 24) as usize,
                rate: u32_at(shdr, i + 36),
                pitch: shdr[i + 40],
            }
        })
        .collect();
    let bags: Vec<usize> = (0..ibag.len() / 4)
        .map(|k| u16_at(ibag, k * 4) as usize)
        .collect();
    let gens: Vec<(u16, u16)> = (0..igen.len() / 4)
        .map(|k| (u16_at(igen, k * 4), u16_at(igen, k * 4 + 2)))
        .collect();
    let insts: Vec<(String, usize)> = (0..inst.len() / 22)
        .map(|k| (name_at(inst, k * 22), u16_at(inst, k * 22 + 20) as usize))
        .collect();

    let mut instruments = Vec::new();
    // The last record is the terminal one ("EOI").
    for w in insts.windows(2) {
        let (name, first) = (&w[0].0, w[0].1);
        let mut zones = Vec::new();
        for b in first..w[1].1 {
            let (from, to) = (bags[b], *bags.get(b + 1).ok_or("ibag too short")?);
            let (mut keys, mut vels, mut sample, mut root) =
                ((0u8, 127u8), (0u8, 127u8), None, None);
            for &(op, amt) in &gens[from..to] {
                let (lo, hi) = ((amt & 0xff) as u8, (amt >> 8) as u8);
                match op {
                    43 => keys = (lo, hi),
                    44 => vels = (lo, hi),
                    53 => sample = Some(amt as usize),
                    58 => root = Some(amt as u8),
                    _ => {}
                }
            }
            // A zone without a sample is the instrument's global zone.
            if let Some(s) = sample {
                let h = headers.get(s).ok_or("sample index out of range")?;
                zones.push(Zone {
                    lokey: keys.0,
                    hikey: keys.1,
                    lovel: vels.0,
                    sample: s,
                    root: root.unwrap_or(h.pitch),
                });
            }
        }
        instruments.push((name.clone(), zones));
    }
    Ok(Font {
        smpl,
        headers,
        instruments,
    })
}

/// Write `spec`'s instrument from the SF2 file in `dir` as WAV files and
/// an SFZ mapping under `dir/sf2/`, once; returns the SFZ's path relative
/// to `dir`.
pub fn convert(dir: &Path, spec: &Sf2Spec) -> Result<String, String> {
    let slug: String = spec
        .instrument
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let rel = format!("sf2/{slug}.sfz");
    let out = dir.join(&rel);
    if out.exists() {
        return Ok(rel);
    }
    let data = std::fs::read(dir.join(&spec.path)).map_err(|e| format!("{}: {e}", spec.path))?;
    let font = parse(&data).map_err(|e| format!("{}: {e}", spec.path))?;
    let zones = &font
        .instruments
        .iter()
        .find(|(n, _)| *n == spec.instrument)
        .ok_or(format!(
            "{}: no instrument \"{}\"",
            spec.path, spec.instrument
        ))?
        .1;

    // Stereo pairs: zones over the same keys and velocities.
    let mut groups: Vec<(Zone, Vec<usize>)> = Vec::new();
    for z in zones {
        match groups.iter_mut().find(|(g, _)| {
            (g.lokey, g.hikey, g.lovel, g.root) == (z.lokey, z.hikey, z.lovel, z.root)
        }) {
            Some((_, samples)) => samples.push(z.sample),
            None => groups.push((*z, vec![z.sample])),
        }
    }
    if !spec.keys.is_empty() {
        groups.retain(|(z, _)| spec.keys.contains(&z.root));
        stretch(&mut groups);
    }
    if groups.is_empty() {
        return Err(format!("{}: no zones to import", spec.instrument));
    }

    std::fs::create_dir_all(dir.join("sf2")).map_err(|e| e.to_string())?;
    let mut sfz = String::new();
    let mut lovel = None;
    for (z, samples) in &groups {
        let hs: Vec<&Header> = samples.iter().map(|&s| &font.headers[s]).collect();
        let len = hs
            .iter()
            .map(|h| h.end.saturating_sub(h.start))
            .min()
            .unwrap_or(0);
        let rate = hs[0].rate;
        if hs.iter().any(|h| h.rate != rate || h.end > font.smpl.len()) {
            return Err(format!("{}: a stereo pair that doesn't match", hs[0].name));
        }
        let file = format!("{slug}_{:03}_{:03}.wav", z.root, z.lovel);
        let wav = hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(dir.join("sf2").join(&file), wav)
            .map_err(|e| e.to_string())?;
        for i in 0..len {
            let sum: i32 = hs.iter().map(|h| font.smpl[h.start + i] as i32).sum();
            w.write_sample((sum / hs.len() as i32) as i16)
                .map_err(|e| e.to_string())?;
        }
        w.finalize().map_err(|e| e.to_string())?;
        if lovel != Some(z.lovel) {
            sfz.push_str(&format!("<group> lovel={}\n", z.lovel));
            lovel = Some(z.lovel);
        }
        sfz.push_str(&format!(
            "<region> lokey={} hikey={} pitch_keycenter={} sample={file}\n",
            z.lokey, z.hikey, z.root
        ));
    }
    std::fs::write(&out, sfz).map_err(|e| e.to_string())?;
    Ok(rel)
}

/// Stretch the kept zones of each velocity layer halfway to their
/// neighbours, the ends to the layer's outer keys; sorted by layer, then
/// key.
fn stretch(groups: &mut [(Zone, Vec<usize>)]) {
    groups.sort_by_key(|(z, _)| (z.lovel, z.root));
    let mut i = 0;
    while i < groups.len() {
        let vel = groups[i].0.lovel;
        let j = groups[i..]
            .iter()
            .position(|(z, _)| z.lovel != vel)
            .map_or(groups.len(), |p| i + p);
        let (lo, hi) = (groups[i].0.lokey, groups[j - 1].0.hikey);
        for k in i..j {
            let root = groups[k].0.root;
            groups[k].0.lokey = if k == i {
                lo
            } else {
                (groups[k - 1].0.root + root) / 2 + 1
            };
            groups[k].0.hikey = if k + 1 == j {
                hi
            } else {
                (root + groups[k + 1].0.root) / 2
            };
        }
        i = j;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(lokey: u8, hikey: u8, lovel: u8, root: u8) -> (Zone, Vec<usize>) {
        (
            Zone {
                lokey,
                hikey,
                lovel,
                sample: 0,
                root,
            },
            vec![0],
        )
    }

    #[test]
    fn kept_keys_stretch_halfway_per_layer() {
        let mut g = vec![
            zone(24, 26, 0, 24),
            zone(27, 30, 0, 28),
            zone(31, 34, 0, 32),
            zone(24, 26, 64, 24),
            zone(31, 34, 64, 32),
        ];
        g.retain(|(z, _)| z.root != 28);
        stretch(&mut g);
        let keys: Vec<_> = g.iter().map(|(z, _)| (z.lovel, z.lokey, z.hikey)).collect();
        assert_eq!(keys, [(0, 24, 28), (0, 29, 34), (64, 24, 28), (64, 29, 34)]);
    }

    #[test]
    fn a_minimal_font_parses() {
        // RIFF sfbk with sdta/smpl (4 frames) and a pdta holding one
        // instrument of one zone over keys 60-64, root 62.
        fn chunk(id: &[u8], body: &[u8]) -> Vec<u8> {
            let mut v = id.to_vec();
            v.extend((body.len() as u32).to_le_bytes());
            v.extend(body);
            if body.len() % 2 == 1 {
                v.push(0);
            }
            v
        }
        fn name(n: &str) -> Vec<u8> {
            let mut v = n.as_bytes().to_vec();
            v.resize(20, 0);
            v
        }
        let smpl: Vec<u8> = [1i16, 2, 3, 4]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        let sdta = [b"sdta".to_vec(), chunk(b"smpl", &smpl)].concat();
        let mut inst = name("keys");
        inst.extend(0u16.to_le_bytes());
        inst.extend(name("EOI"));
        inst.extend(1u16.to_le_bytes());
        let ibag: Vec<u8> = [0u16, 0, 3, 0]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        let igen: Vec<u8> = [43u16, 60 | 64 << 8, 58, 62, 53, 0, 0, 0]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        let mut shdr = name("s");
        for v in [0u32, 4, 0, 4, 44100] {
            shdr.extend(v.to_le_bytes());
        }
        shdr.extend([60, 0, 0, 0, 1, 0]);
        shdr.extend(name("EOS"));
        shdr.extend([0u8; 26]);
        let pdta = [
            b"pdta".to_vec(),
            chunk(b"inst", &inst),
            chunk(b"ibag", &ibag),
            chunk(b"igen", &igen),
            chunk(b"shdr", &shdr),
        ]
        .concat();
        let body = [
            b"sfbk".to_vec(),
            chunk(b"LIST", &sdta),
            chunk(b"LIST", &pdta),
        ]
        .concat();
        let font = parse(&chunk(b"RIFF", &body)).unwrap();
        assert_eq!(font.smpl, [1, 2, 3, 4]);
        let (n, zones) = &font.instruments[0];
        assert_eq!(n, "keys");
        assert_eq!(
            zones[..],
            [Zone {
                lokey: 60,
                hikey: 64,
                lovel: 0,
                sample: 0,
                root: 62
            }]
        );
    }
}
