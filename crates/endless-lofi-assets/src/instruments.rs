//! Sampled melodic instruments (docs/PLAN.md S5): zones of recorded notes
//! by key range and velocity layer, stored in the `LOFIINS1` format next to
//! the drum kits. `cargo xtask assets` builds `data/keys.lofikit`.

use crate::{Error, Reader};

/// The default melodic instruments, as built by `cargo xtask assets`.
pub const KEYS: &[u8] = include_bytes!("../data/keys.lofikit");

/// A sampled instrument.
#[derive(Clone, Debug, PartialEq)]
pub struct Instrument {
    pub name: String,
    /// The synthesized instrument it can stand in for (`Inst::name`, such
    /// as "e-piano").
    pub replaces: String,
    /// Sample rate of every buffer (Hz).
    pub rate: u32,
    /// Release time constant after the note ends (ms): the damper.
    pub release_ms: u16,
    /// Lowest velocity (1–127) of each layer, softest first.
    pub layers: Vec<u8>,
    /// The recordings, mono in −1..1. Zones may share one.
    pub samples: Vec<Vec<f32>>,
    pub zones: Vec<Zone>,
}

/// The keys one recording plays at one velocity layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    /// MIDI key range, inclusive.
    pub lo: u8,
    pub hi: u8,
    /// Index into `Instrument::layers`.
    pub layer: u8,
    /// Index into `Instrument::samples`.
    pub sample: u16,
    /// The pitch the recording plays at, in MIDI cents (60.00 = middle C
    /// is 6000), tuning included.
    pub root_cents: i32,
    /// Level of this zone relative to the others (dB), from the source's
    /// mapping.
    pub gain_db: f32,
}

const MAGIC: &[u8; 8] = b"LOFIINS1";

/// Encode instruments. Samples are clamped to −1..1 and stored as 16-bit PCM.
///
/// Layout, little-endian: `LOFIINS1`, instrument count (u16); per
/// instrument: name and `replaces` (each a u8 length and UTF-8), rate
/// (u32), release (u16 ms), layer count (u8) and each layer's lowest
/// velocity (u8), sample count (u16) and per sample its frame count (u32)
/// and i16 samples, zone count (u16) and per zone lo, hi, layer (u8),
/// sample (u16), root (i32 cents), gain (i16, hundredths of a dB).
pub fn encode(instruments: &[Instrument]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend((instruments.len() as u16).to_le_bytes());
    for ins in instruments {
        for text in [&ins.name, &ins.replaces] {
            let b = &text.as_bytes()[..text.len().min(255)];
            out.push(b.len() as u8);
            out.extend(b);
        }
        out.extend(ins.rate.to_le_bytes());
        out.extend(ins.release_ms.to_le_bytes());
        out.push(ins.layers.len() as u8);
        out.extend(&ins.layers);
        out.extend((ins.samples.len() as u16).to_le_bytes());
        for s in &ins.samples {
            out.extend((s.len() as u32).to_le_bytes());
            for &x in s {
                let v = (x.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
                out.extend(v.to_le_bytes());
            }
        }
        out.extend((ins.zones.len() as u16).to_le_bytes());
        for z in &ins.zones {
            out.extend([z.lo, z.hi, z.layer]);
            out.extend(z.sample.to_le_bytes());
            out.extend(z.root_cents.to_le_bytes());
            out.extend(((z.gain_db * 100.0).round() as i16).to_le_bytes());
        }
    }
    out
}

/// Decode instruments written by [`encode`].
pub fn decode(bytes: &[u8]) -> Result<Vec<Instrument>, Error> {
    let mut r = Reader { bytes, at: 0 };
    if r.take(MAGIC.len())? != MAGIC {
        return Err(Error::BadMagic);
    }
    (0..r.u16()?)
        .map(|_| {
            let mut text = || -> Result<String, Error> {
                let n = r.u8()? as usize;
                Ok(String::from_utf8_lossy(r.take(n)?).into_owned())
            };
            let name = text()?;
            let replaces = text()?;
            let rate = r.u32()?;
            let release_ms = r.u16()?;
            let n = r.u8()? as usize;
            let layers = r.take(n)?.to_vec();
            let samples = (0..r.u16()?)
                .map(|_| {
                    let frames = r.u32()? as usize;
                    Ok(r.take(frames.checked_mul(2).ok_or(Error::Truncated)?)?
                        .chunks_exact(2)
                        .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / i16::MAX as f32)
                        .collect())
                })
                .collect::<Result<Vec<_>, Error>>()?;
            let zones = (0..r.u16()?)
                .map(|_| {
                    let (lo, hi, layer) = (r.u8()?, r.u8()?, r.u8()?);
                    let sample = r.u16()?;
                    let root_cents = r.u32()? as i32;
                    let gain_db = r.u16()? as i16 as f32 / 100.0;
                    if sample as usize >= samples.len() || layer as usize >= layers.len() {
                        return Err(Error::BadZone);
                    }
                    Ok(Zone {
                        lo,
                        hi,
                        layer,
                        sample,
                        root_cents,
                        gain_db,
                    })
                })
                .collect::<Result<_, _>>()?;
            Ok(Instrument {
                name,
                replaces,
                rate,
                release_ms,
                layers,
                samples,
                zones,
            })
        })
        .collect()
}

/// Decode the embedded default instruments.
pub fn default_instruments() -> Vec<Instrument> {
    decode(KEYS).expect("the embedded instruments are valid")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Instrument {
        Instrument {
            name: "test".into(),
            replaces: "e-piano".into(),
            rate: 26_040,
            release_ms: 120,
            layers: vec![1, 64],
            samples: vec![vec![0.0, 0.5, -1.0], vec![0.25]],
            zones: vec![Zone {
                lo: 40,
                hi: 50,
                layer: 1,
                sample: 1,
                root_cents: 4_495,
                gain_db: -4.7,
            }],
        }
    }

    #[test]
    fn round_trip() {
        let back = decode(&encode(&[example()])).unwrap();
        assert_eq!(back[0].zones, example().zones);
        assert_eq!(back[0].layers, [1, 64]);
        assert_eq!(back[0].replaces, "e-piano");
        assert!((back[0].samples[0][1] - 0.5).abs() < 1e-4);
    }

    #[test]
    fn the_default_instruments_cover_the_keyboard() {
        let all = default_instruments();
        let names: Vec<&str> = all.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["wurlitzer", "upright piano", "upright bass"]);
        for ins in &all {
            let bass = ins.replaces == "round bass";
            assert!(bass || ins.replaces == "e-piano", "{}", ins.replaces);
            assert_eq!(ins.layers.len(), 2, "{}: two layers", ins.name);
            // Every key from A1 to C7 (the EP200's range; for the bass, C1 to
            // C4) has a zone in every layer; others use the nearest one.
            let keys = if bass { 24..=60 } else { 33..=96 };
            for layer in 0..2 {
                for key in keys.clone() {
                    assert!(
                        ins.zones
                            .iter()
                            .any(|z| z.layer == layer && z.lo <= key && key <= z.hi),
                        "{}: key {key}, layer {layer}",
                        ins.name
                    );
                }
            }
            for s in &ins.samples {
                assert!(s.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
                assert!(s.iter().any(|x| x.abs() > 0.05), "{}: silent", ins.name);
            }
        }
        // Budget: docs/PLAN.md S5 asks for 8 to 20 MB for every instrument.
        assert!(KEYS.len() < 20 << 20, "{} bytes", KEYS.len());
    }

    #[test]
    fn rejects_bad_data() {
        let mut bad = example();
        bad.zones[0].sample = 7;
        assert_eq!(decode(&encode(&[bad])), Err(Error::BadZone));
        let mut bytes = encode(&[example()]);
        bytes.truncate(bytes.len() - 1);
        assert_eq!(decode(&bytes), Err(Error::Truncated));
    }
}
