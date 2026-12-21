//! # endless-lofi-assets
//!
//! The sample data endless-lofi plays, kept out of `endless-lofi-core` so
//! the core stays free of I/O and file formats (AGENTS.md rule 2). The
//! default drum kits are embedded in the binary, so the app works offline.
//!
//! The data is plain: a [`Kit`] is a list of [`Hit`]s, each a drum lane, a
//! velocity layer and one `f32` buffer per round robin. Hand it to the
//! engine with `Engine::load_samples` before playback.
//!
//! `cargo xtask assets` builds `data/drums.lofikit` from
//! `assets/manifest.toml`. Every sound in it is CC0; see CREDITS.md.

use std::fmt;

pub mod credits;
mod instruments;
pub mod qoa;
#[cfg(feature = "engine")]
pub use instruments::KeysLoader;
pub use instruments::{
    default_instruments, select, Header, Instrument, Stream, Zone, KEYS, TEXTURE,
};
/// Encode and decode melodic instruments (the `LOFIINS1` format).
pub mod ins_format {
    pub use crate::instruments::{decode, encode, qoa_snr_db};
}

/// Drum lanes, in the order of `endless_lofi_core::drums::Lane`.
pub const LANES: [&str; 9] = [
    "kick",
    "snare",
    "rim",
    "hat",
    "open_hat",
    "shaker",
    "tambourine",
    "conga",
    "tumba",
];

/// The default drum kits, as built by `cargo xtask assets`.
pub const DRUMS: &[u8] = include_bytes!("../data/drums.lofikit");

/// A drum kit, its samples as `f32` (−1..1) or, for the engine, `i16`.
#[derive(Clone, Debug, PartialEq)]
pub struct Kit<S = f32> {
    pub name: String,
    /// Sample rate of every buffer in the kit (Hz).
    pub rate: u32,
    pub hits: Vec<Hit<S>>,
}

/// One lane and velocity layer of a kit.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit<S = f32> {
    /// Index into [`LANES`].
    pub lane: u8,
    /// 0 = soft, 1 = hard.
    pub layer: u8,
    /// One mono buffer per round robin.
    pub round_robins: Vec<Vec<S>>,
}

/// The default kits as the engine's sample bank, ready for
/// `Engine::load_samples`.
#[cfg(feature = "engine")]
pub fn drum_bank() -> endless_lofi_core::SampleBank {
    use endless_lofi_core::drums::Lane;
    let mut bank = endless_lofi_core::SampleBank::new();
    // Straight to 16-bit, as the bank keeps them: no `f32` copy on the way.
    let kits = decode_as(DRUMS, |v| v).expect("the embedded drum kits are valid");
    for kit in kits {
        let k = bank.add_kit(&kit.name);
        for hit in kit.hits {
            for rr in hit.round_robins {
                bank.add(
                    k,
                    Lane::ALL[hit.lane as usize],
                    hit.layer,
                    kit.rate as f32,
                    rr,
                );
            }
        }
    }
    bank
}

/// The default drum kits and melodic instruments as the engine's sample
/// bank, ready for `Engine::load_samples`. Instruments whose `replaces`
/// names no synthesized instrument are left out.
#[cfg(feature = "engine")]
pub fn bank() -> endless_lofi_core::SampleBank {
    let mut bank = drum_bank();
    add_instruments(&mut bank, default_instruments());
    bank
}

/// Add melodic instruments to a sample bank.
#[cfg(feature = "engine")]
pub fn add_instruments(bank: &mut endless_lofi_core::SampleBank, instruments: Vec<Instrument>) {
    use endless_lofi_core::sampler::to_pcm;
    use endless_lofi_core::synth::Inst;
    for mut ins in instruments {
        // A recorded texture bed travels as an "instrument" with two
        // recordings, left and right, and its RMS as its level.
        if let Some(bed) = ins.replaces.strip_prefix(instruments::TEXTURE) {
            if bed.starts_with("shot:") {
                // One-shots: each sample a variant, mono.
                for x in ins.samples.drain(..) {
                    bank.add_bed(bed, ins.rate as f32, to_pcm(&x), Vec::new(), None);
                }
            } else if ins.samples.len() == 2 {
                let right = ins.samples.pop().unwrap_or_default();
                let left = ins.samples.pop().unwrap_or_default();
                let rms = ins.levels.first().copied();
                bank.add_bed(bed, ins.rate as f32, to_pcm(&left), to_pcm(&right), rms);
            }
            continue;
        }
        let Some(replaces) = Inst::from_name(&ins.replaces) else {
            continue;
        };
        let layers: Vec<f32> = ins.layers.iter().map(|&v| v as f32 / 127.0).collect();
        let i = bank.add_instrument(&ins.name, replaces, &layers, ins.release_ms as f32 / 1000.0);
        for (l, &level) in ins.levels.iter().enumerate() {
            if level.is_finite() {
                bank.set_level(i, l as u8, level);
            }
        }
        let buffers: Vec<usize> = ins
            .samples
            .into_iter()
            .map(|s| bank.add_note_sample(ins.rate as f32, to_pcm(&s)))
            .collect();
        for z in ins.zones {
            bank.add_zone(
                i,
                z.lo,
                z.hi,
                z.layer,
                buffers[z.sample as usize],
                z.root_cents as f32 / 100.0,
                z.gain_db,
            );
        }
    }
}

/// Decode the embedded default kits.
pub fn default_drums() -> Vec<Kit> {
    decode(DRUMS).expect("the embedded drum kits are valid")
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    BadMagic,
    Truncated,
    BadLane(u8),
    /// A zone names a sample or layer the instrument doesn't have.
    BadZone,
    /// A recording's QOA data is broken or the wrong length.
    BadAudio,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::BadMagic => write!(f, "not a .lofikit file"),
            Error::Truncated => write!(f, "the file ends early"),
            Error::BadLane(l) => write!(f, "unknown lane {l}"),
            Error::BadZone => write!(f, "a zone names a missing sample or layer"),
            Error::BadAudio => write!(f, "a recording's audio data is broken"),
        }
    }
}

impl std::error::Error for Error {}

const MAGIC: &[u8; 8] = b"LOFIKIT1";

/// Encode kits. Samples are clamped to −1..1 and stored as 16-bit PCM.
///
/// Layout, little-endian: `LOFIKIT1`, kit count (u16); per kit: name
/// length (u8) and UTF-8 name, sample rate (u32), hit count (u16); per
/// hit: lane (u8), layer (u8), round-robin count (u8); per round robin:
/// frame count (u32) and that many i16 samples.
pub fn encode(kits: &[Kit]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend((kits.len() as u16).to_le_bytes());
    for kit in kits {
        let name = &kit.name.as_bytes()[..kit.name.len().min(255)];
        out.push(name.len() as u8);
        out.extend(name);
        out.extend(kit.rate.to_le_bytes());
        out.extend((kit.hits.len() as u16).to_le_bytes());
        for hit in &kit.hits {
            out.extend([hit.lane, hit.layer, hit.round_robins.len() as u8]);
            for rr in &hit.round_robins {
                out.extend((rr.len() as u32).to_le_bytes());
                for &s in rr {
                    let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
                    out.extend(v.to_le_bytes());
                }
            }
        }
    }
    out
}

/// Decode kits written by [`encode`].
pub fn decode(bytes: &[u8]) -> Result<Vec<Kit>, Error> {
    decode_as(bytes, |v| v as f32 / i16::MAX as f32)
}

/// Decode kits written by [`encode`], each 16-bit sample through `sample`.
pub fn decode_as<S>(bytes: &[u8], sample: impl Fn(i16) -> S) -> Result<Vec<Kit<S>>, Error> {
    let mut r = Reader { bytes, at: 0 };
    if r.take(MAGIC.len())? != MAGIC {
        return Err(Error::BadMagic);
    }
    let kits = r.u16()?;
    (0..kits)
        .map(|_| {
            let len = r.u8()? as usize;
            let name = String::from_utf8_lossy(r.take(len)?).into_owned();
            let rate = r.u32()?;
            let hits = (0..r.u16()?)
                .map(|_| {
                    let lane = r.u8()?;
                    if lane as usize >= LANES.len() {
                        return Err(Error::BadLane(lane));
                    }
                    let layer = r.u8()?;
                    let round_robins = (0..r.u8()?)
                        .map(|_| {
                            let frames = r.u32()? as usize;
                            let data = r.take(frames * 2)?;
                            Ok(data
                                .chunks_exact(2)
                                .map(|b| sample(i16::from_le_bytes([b[0], b[1]])))
                                .collect())
                        })
                        .collect::<Result<_, _>>()?;
                    Ok(Hit {
                        lane,
                        layer,
                        round_robins,
                    })
                })
                .collect::<Result<_, _>>()?;
            Ok(Kit { name, rate, hits })
        })
        .collect()
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = self.at.checked_add(n).ok_or(Error::Truncated)?;
        let s = self.bytes.get(self.at..end).ok_or(Error::Truncated)?;
        self.at = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, Error> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, Error> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let kits = vec![Kit {
            name: "test".into(),
            rate: 26_040,
            hits: vec![Hit {
                lane: 3,
                layer: 1,
                round_robins: vec![vec![0.0, 0.5, -1.0], vec![0.25]],
            }],
        }];
        let back = decode(&encode(&kits)).unwrap();
        assert_eq!(back[0].name, "test");
        assert_eq!(back[0].hits[0].lane, 3);
        let rr = &back[0].hits[0].round_robins;
        assert!((rr[0][1] - 0.5).abs() < 1e-4 && (rr[0][2] + 1.0).abs() < 1e-4);
        assert_eq!(rr[1].len(), 1);
    }

    #[test]
    fn rejects_bad_data() {
        assert_eq!(decode(b"NOTAKIT!\0\0"), Err(Error::BadMagic));
        let mut bytes = encode(&[Kit {
            name: "x".into(),
            rate: 1,
            hits: vec![Hit {
                lane: 0,
                layer: 0,
                round_robins: vec![vec![0.1; 10]],
            }],
        }]);
        bytes.truncate(bytes.len() - 3);
        assert_eq!(decode(&bytes), Err(Error::Truncated));
    }

    #[test]
    fn the_default_kits_are_complete_and_small() {
        let kits = default_drums();
        assert_eq!(kits.len(), 5, "five default kits");
        for kit in &kits {
            // Every kit has a kick, a snare and closed hats, both layers.
            for (lane, layer) in [(0, 0), (0, 1), (1, 0), (1, 1), (3, 0), (3, 1)] {
                let hit = kit.hits.iter().find(|h| h.lane == lane && h.layer == layer);
                let hit = hit.unwrap_or_else(|| {
                    panic!("{}: {} layer {layer}", kit.name, LANES[lane as usize])
                });
                assert!(hit.round_robins.len() >= 2, "{}: round robins", kit.name);
                for rr in &hit.round_robins {
                    assert!(rr.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
                    assert!(rr.iter().any(|s| s.abs() > 0.1), "{}: silent", kit.name);
                }
            }
        }
        // Budget: docs/PLAN.md S3 asked for under 2 MB for three kits;
        // five fit in 3 MB (docs/ASSETS.md).
        assert!(DRUMS.len() < 3 << 20, "{} bytes", DRUMS.len());
    }
}
