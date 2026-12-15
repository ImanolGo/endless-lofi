//! Sampled melodic instruments (docs/PLAN.md S5): zones of recorded notes
//! by key range and velocity layer, stored in the `LOFIINS3` format next to
//! the drum kits, the recordings QOA-coded (docs/PLAN2.md I3, five times
//! smaller than the 16-bit PCM of `LOFIINS2`, which still loads).
//! `cargo xtask assets` builds `data/keys.lofikit`.
//!
//! Native apps embed it ([`KEYS`]). The web app fetches it after the engine
//! starts and loads it a recording at a time between audio blocks
//! ([`KeysLoader`]), so the first download stays small.

use crate::{Error, Reader};

/// The default melodic instruments, as built by `cargo xtask assets`.
pub const KEYS: &[u8] = include_bytes!("../data/keys.lofikit");

/// The `replaces` prefix of a recorded texture bed in the file, such as
/// `texture:rain` (docs/PLAN2.md I4); see `endless_lofi_core::fx::BEDS`.
pub const TEXTURE: &str = "texture:";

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
    /// Each layer's level-matching gain against the synthesized instrument
    /// (`endless_lofi_core::sampler::instrument_level`), worked out by
    /// `cargo xtask assets`; NaN if not known, and then the engine works it
    /// out when loading.
    pub levels: Vec<f32>,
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

/// How a `LOFIINS3` recording is stored.
const CODEC_PCM: u8 = 0;
const CODEC_QOA: u8 = 1;
/// A recording is QOA-coded only if it comes back at least this clean
/// (dB of SNR); otherwise it stays 16-bit PCM. Bright, noisy attacks (the
/// nylon guitar's) are QOA's worst case.
const QOA_MIN_SNR_DB: f64 = 35.0;

/// Whether the QOA file `q` keeps `pcm` clean enough.
fn qoa_keeps(pcm: &[i16], q: &[u8], min_snr_db: f64) -> bool {
    qoa_snr_db(pcm, q).is_some_and(|snr| snr >= min_snr_db)
}

/// QOA's signal-to-error ratio on a recording, or `None` if it fails.
pub fn qoa_snr_db(pcm: &[i16], q: &[u8]) -> Option<f64> {
    let (y, _) = crate::qoa::decode(q).ok()?;
    let (mut sig, mut err) = (0.0f64, 0.0f64);
    for (&x, &y) in pcm.iter().zip(&y) {
        let x = x as f64 / i16::MAX as f64;
        sig += x * x;
        err += (x - y as f64).powi(2);
    }
    Some(if err == 0.0 {
        f64::INFINITY
    } else {
        10.0 * (sig / err).log10()
    })
}

/// The SNR a texture bed needs for QOA: its error is noise shaped like the
/// recording itself (rain, crackle), heard 30 dB and more under the music.
const QOA_MIN_SNR_DB_TEXTURE: f64 = 12.0;

/// QOA frames (5120 samples each) a `KeysLoader` step decodes.
#[cfg(feature = "engine")]
const FRAMES_PER_STEP: usize = 2;

/// The 16-bit PCM version, still read.
const MAGIC_PCM: &[u8; 8] = b"LOFIINS2";
const MAGIC: &[u8; 8] = b"LOFIINS3";

/// Encode instruments. Samples are clamped to −1..1, rounded to 16 bits and
/// QOA-coded.
///
/// Layout, little-endian: `LOFIINS3`, instrument count (u16); per
/// instrument: name and `replaces` (each a u8 length and UTF-8), rate
/// (u32), release (u16 ms), layer count (u8), each layer's lowest velocity
/// (u8) and level (f32), sample count (u16) and per sample its frame count
/// (u32), its codec (u8: 1 for QOA, then the QOA file's length (u32) and
/// the file, mono at the instrument's rate; 0 for the i16 samples, kept for
/// recordings QOA can't code within 35 dB; `LOFIINS2` has no codec byte
/// and always the i16 samples), zone
/// count (u16) and per zone lo, hi, layer (u8), sample (u16), root (i32
/// cents), gain (i16, hundredths of a dB).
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
        for l in 0..ins.layers.len() {
            let level = ins.levels.get(l).copied().unwrap_or(f32::NAN);
            out.extend(level.to_le_bytes());
        }
        out.extend((ins.samples.len() as u16).to_le_bytes());
        for s in &ins.samples {
            out.extend((s.len() as u32).to_le_bytes());
            let pcm: Vec<i16> = s
                .iter()
                .map(|&x| (x.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16)
                .collect();
            let q = crate::qoa::encode(&pcm, ins.rate);
            let min = if ins.replaces.starts_with(TEXTURE) {
                QOA_MIN_SNR_DB_TEXTURE
            } else {
                QOA_MIN_SNR_DB
            };
            if qoa_keeps(&pcm, &q, min) {
                out.push(CODEC_QOA);
                out.extend((q.len() as u32).to_le_bytes());
                out.extend(q);
            } else {
                out.push(CODEC_PCM);
                for v in pcm {
                    out.extend(v.to_le_bytes());
                }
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

/// The entries of a `LOFIINS3` file whose `replaces` passes `keep`, as a
/// file of their own: each entry's bytes copied as they are, in the same
/// order. `cargo xtask web` cuts the place beds out this way, so the page
/// fetches only the bed of the place it plays.
pub fn select(bytes: &[u8], keep: impl Fn(&str) -> bool) -> Result<Vec<u8>, Error> {
    let mut s = Stream::new(bytes)?;
    if !s.qoa {
        return Err(Error::BadMagic);
    }
    let mut kept = Vec::new();
    let mut count = 0u16;
    loop {
        let start = s.at;
        let Some(h) = s.header()? else { break };
        for _ in 0..h.samples {
            s.skip_sample()?;
        }
        s.zones(&h)?;
        if keep(&h.replaces) {
            kept.extend_from_slice(&bytes[start..s.at]);
            count += 1;
        }
    }
    let mut out = MAGIC.to_vec();
    out.extend(count.to_le_bytes());
    out.extend(kept);
    Ok(out)
}

/// What precedes an instrument's recordings.
#[derive(Clone, Debug, PartialEq)]
pub struct Header {
    pub name: String,
    pub replaces: String,
    pub rate: u32,
    pub release_ms: u16,
    pub layers: Vec<u8>,
    pub levels: Vec<f32>,
    /// How many recordings follow.
    pub samples: u16,
}

/// Reads a `LOFIINS2` file a piece at a time: an instrument's header, then
/// its recordings one by one, then its zones.
pub struct Stream<B> {
    bytes: B,
    at: usize,
    left: u16,
    /// `LOFIINS3`: the recordings are QOA files.
    qoa: bool,
    /// A QOA recording being decoded in parts: its decoder, where its bytes
    /// start and end, and its frame count.
    pending: Option<(crate::qoa::Decoder, usize, usize, usize)>,
}

impl<B: AsRef<[u8]>> Stream<B> {
    pub fn new(bytes: B) -> Result<Self, Error> {
        let mut s = Stream {
            bytes,
            at: 0,
            left: 0,
            qoa: false,
            pending: None,
        };
        let magic = s.read(|r| r.take(MAGIC.len()).map(|m| m.to_vec()))?;
        s.qoa = magic == MAGIC;
        if s.qoa || magic == MAGIC_PCM {
            s.left = s.read(|r| r.u16())?;
            Ok(s)
        } else {
            Err(Error::BadMagic)
        }
    }

    fn read<T>(&mut self, f: impl FnOnce(&mut Reader) -> Result<T, Error>) -> Result<T, Error> {
        let mut r = Reader {
            bytes: self.bytes.as_ref(),
            at: self.at,
        };
        let v = f(&mut r)?;
        self.at = r.at;
        Ok(v)
    }

    /// The next instrument's header, or `None` after the last.
    pub fn header(&mut self) -> Result<Option<Header>, Error> {
        if self.left == 0 {
            return Ok(None);
        }
        self.left -= 1;
        self.read(|r| {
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
            let levels = (0..n)
                .map(|_| r.u32().map(f32::from_bits))
                .collect::<Result<_, _>>()?;
            Ok(Some(Header {
                name,
                replaces,
                rate,
                release_ms,
                layers,
                levels,
                samples: r.u16()?,
            }))
        })
    }

    /// Step over the next recording without decoding it.
    fn skip_sample(&mut self) -> Result<(), Error> {
        let qoa = self.qoa;
        self.read(|r| {
            let frames = r.u32()? as usize;
            if qoa && r.u8()? == CODEC_QOA {
                let len = r.u32()? as usize;
                r.take(len)?;
            } else {
                r.take(frames.checked_mul(2).ok_or(Error::Truncated)?)?;
            }
            Ok(())
        })
    }

    /// The next recording, 16-bit (−1..1 is `qoa::to_f32`).
    pub fn sample(&mut self) -> Result<Vec<i16>, Error> {
        loop {
            if let Some(x) = self.sample_in_parts(usize::MAX)? {
                return Ok(x);
            }
        }
    }

    /// The next recording, decoding at most `frames` QOA frames (5120
    /// samples each) per call: `None` until it is complete. A PCM
    /// recording comes back on the first call.
    pub fn sample_in_parts(&mut self, frames: usize) -> Result<Option<Vec<i16>>, Error> {
        if self.pending.is_none() {
            let qoa = self.qoa;
            let start = self.read(|r| {
                let frames = r.u32()? as usize;
                if qoa && r.u8()? == CODEC_QOA {
                    let len = r.u32()? as usize;
                    let at = r.at;
                    r.take(len)?;
                    return Ok(Err((at, at + len, frames)));
                }
                let pcm = r
                    .take(frames.checked_mul(2).ok_or(Error::Truncated)?)?
                    .chunks_exact(2)
                    .map(|b| i16::from_le_bytes([b[0], b[1]]))
                    .collect();
                Ok(Ok(pcm))
            })?;
            match start {
                Ok(pcm) => return Ok(Some(pcm)),
                Err((from, to, n)) => {
                    let d = crate::qoa::Decoder::new(&self.bytes.as_ref()[from..to])
                        .map_err(|_| Error::BadAudio)?;
                    self.pending = Some((d, from, to, n));
                }
            }
        }
        let (d, from, to, n) = self.pending.as_mut().expect("set above");
        d.step(&self.bytes.as_ref()[*from..*to], frames)
            .map_err(|_| Error::BadAudio)?;
        if !d.is_done() {
            return Ok(None);
        }
        let n = *n;
        let (d, ..) = self.pending.take().expect("set above");
        let (x, _) = d.finish();
        if x.len() == n {
            Ok(Some(x))
        } else {
            Err(Error::BadAudio)
        }
    }

    /// The zones of the instrument whose recordings were just read.
    pub fn zones(&mut self, h: &Header) -> Result<Vec<Zone>, Error> {
        self.read(|r| {
            (0..r.u16()?)
                .map(|_| {
                    let (lo, hi, layer) = (r.u8()?, r.u8()?, r.u8()?);
                    let sample = r.u16()?;
                    let root_cents = r.u32()? as i32;
                    let gain_db = r.u16()? as i16 as f32 / 100.0;
                    if sample >= h.samples || layer as usize >= h.layers.len() {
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
                .collect()
        })
    }
}

/// Decode instruments written by [`encode`].
pub fn decode(bytes: &[u8]) -> Result<Vec<Instrument>, Error> {
    let mut s = Stream::new(bytes)?;
    let mut out = Vec::new();
    while let Some(h) = s.header()? {
        let samples = (0..h.samples)
            .map(|_| {
                s.sample()
                    .map(|x| x.into_iter().map(crate::qoa::to_f32).collect())
            })
            .collect::<Result<_, _>>()?;
        let zones = s.zones(&h)?;
        out.push(Instrument {
            name: h.name,
            replaces: h.replaces,
            rate: h.rate,
            release_ms: h.release_ms,
            layers: h.layers,
            levels: h.levels,
            samples,
            zones,
        });
    }
    Ok(out)
}

/// Decode the embedded default instruments.
pub fn default_instruments() -> Vec<Instrument> {
    decode(KEYS).expect("the embedded instruments are valid")
}

/// Loads a `LOFIINS2` file into a playing engine a little at a time: each
/// [`step`](KeysLoader::step) decodes one recording (a few hundred
/// kilobytes at most, well under a millisecond), and each instrument is
/// handed to the engine once complete, with its stored levels, so no step
/// runs the synth. The web app calls it between audio blocks.
#[cfg(feature = "engine")]
pub struct KeysLoader<B> {
    stream: Stream<B>,
    current: Option<(Header, endless_lofi_core::SampleBank, Vec<usize>)>,
}

#[cfg(feature = "engine")]
impl<B: AsRef<[u8]>> KeysLoader<B> {
    pub fn new(bytes: B) -> Result<Self, Error> {
        Ok(KeysLoader {
            stream: Stream::new(bytes)?,
            current: None,
        })
    }

    /// Do one piece of the work. `Ok(true)` while there is more to do.
    pub fn step(&mut self, engine: &mut endless_lofi_core::Engine) -> Result<bool, Error> {
        use endless_lofi_core::{synth::Inst, SampleBank};
        let Some((h, bank, buffers)) = &mut self.current else {
            let Some(h) = self.stream.header()? else {
                return Ok(false);
            };
            let mut bank = SampleBank::new();
            // An instrument for a synth this build doesn't know is read and
            // dropped.
            if let Some(replaces) = Inst::from_name(&h.replaces) {
                let layers: Vec<f32> = h.layers.iter().map(|&v| v as f32 / 127.0).collect();
                bank.add_instrument(&h.name, replaces, &layers, h.release_ms as f32 / 1000.0);
                for (l, &level) in h.levels.iter().enumerate() {
                    if level.is_finite() {
                        bank.set_level(0, l as u8, level);
                    }
                }
            }
            self.current = Some((h, bank, Vec::new()));
            return Ok(true);
        };
        if buffers.len() < h.samples as usize {
            // A few QOA frames a step, so no step overruns the web app's
            // audio block.
            if let Some(data) = self.stream.sample_in_parts(FRAMES_PER_STEP)? {
                buffers.push(bank.add_note_sample(h.rate as f32, data));
            }
            return Ok(true);
        }
        let zones = self.stream.zones(h)?;
        let (h, mut bank, buffers) = self.current.take().unwrap();
        if let Some(kind) = h
            .replaces
            .strip_prefix(TEXTURE)
            .filter(|t| t.starts_with("shot:"))
        {
            // One-shots: each sample a variant, mono.
            let mut shots = SampleBank::new();
            for &b in &buffers {
                shots.add_bed(
                    kind,
                    h.rate as f32,
                    bank.take_note_sample(b),
                    Vec::new(),
                    None,
                );
            }
            engine.add_instruments(shots);
        } else if let (Some(bed), 2) = (h.replaces.strip_prefix(TEXTURE), buffers.len()) {
            let right = bank.take_note_sample(buffers[1]);
            let left = bank.take_note_sample(buffers[0]);
            let mut beds = SampleBank::new();
            beds.add_bed(bed, h.rate as f32, left, right, h.levels.first().copied());
            engine.add_instruments(beds);
        } else if bank.instrument_count() == 1 {
            for z in zones {
                let root = z.root_cents as f32 / 100.0;
                bank.add_zone(
                    0,
                    z.lo,
                    z.hi,
                    z.layer,
                    buffers[z.sample as usize],
                    root,
                    z.gain_db,
                );
            }
            engine.add_instruments(bank);
        }
        Ok(true)
    }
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
            levels: vec![0.8, f32::NAN],
            // A decaying tone (QOA codes music, not single steps) and a
            // one-sample recording.
            samples: vec![
                (0..2000)
                    .map(|i| 0.5 * (i as f32 * 0.07).sin() * (-(i as f32) / 900.0).exp())
                    .collect(),
                vec![0.0],
            ],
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
        assert_eq!(back[0].levels[0], 0.8);
        assert!(back[0].levels[1].is_nan());
        assert_eq!(back[0].replaces, "e-piano");
        let (x, y) = (&example().samples[0], &back[0].samples[0]);
        assert_eq!(x.len(), y.len());
        assert!(x.iter().zip(y).all(|(a, b)| (a - b).abs() < 0.01));
        assert_eq!(back[0].samples[1].len(), 1);
    }

    /// A `LOFIINS2` file (16-bit PCM recordings) still loads, exactly.
    #[test]
    fn the_pcm_version_still_loads() {
        let ins = example();
        let mut out = MAGIC_PCM.to_vec();
        out.extend(1u16.to_le_bytes());
        for text in [&ins.name, &ins.replaces] {
            out.push(text.len() as u8);
            out.extend(text.as_bytes());
        }
        out.extend(ins.rate.to_le_bytes());
        out.extend(ins.release_ms.to_le_bytes());
        out.push(2);
        out.extend(&ins.layers);
        for l in &ins.levels {
            out.extend(l.to_le_bytes());
        }
        out.extend(1u16.to_le_bytes());
        out.extend(3u32.to_le_bytes());
        for v in [0i16, 16_384, -32_767] {
            out.extend(v.to_le_bytes());
        }
        out.extend(1u16.to_le_bytes());
        out.extend([40, 50, 1]);
        out.extend(0u16.to_le_bytes());
        out.extend(4_495i32.to_le_bytes());
        out.extend((-470i16).to_le_bytes());
        let back = decode(&out).unwrap();
        assert_eq!(back[0].samples[0].len(), 3);
        assert!((back[0].samples[0][1] - 0.5).abs() < 1e-4);
        assert_eq!(back[0].zones[0].root_cents, 4_495);
    }

    #[test]
    fn the_texture_beds_are_stereo_loops_with_their_level() {
        let beds: Vec<Instrument> = default_instruments()
            .into_iter()
            .filter(|i| i.replaces.starts_with(TEXTURE) && !i.replaces.contains("shot:"))
            .collect();
        let names: Vec<&str> = beds.iter().map(|b| &b.replaces[TEXTURE.len()..]).collect();
        assert_eq!(
            names,
            ["rain", "crackle", "crickets", "train", "ocean", "city"]
        );
        for b in &beds {
            assert_eq!(b.samples.len(), 2, "{}", b.name);
            assert_eq!(b.samples[0].len(), b.samples[1].len());
            // At least half a minute, so the loop isn't heard as one.
            assert!(b.samples[0].len() as u32 >= 30 * b.rate, "{}", b.name);
            assert!(b.levels[0] > 0.001 && b.levels[0] < 0.3, "{}", b.name);
            assert!(b.zones.is_empty());
        }
    }

    #[test]
    fn the_one_shots_are_short_mono_variants() {
        let shots: Vec<Instrument> = default_instruments()
            .into_iter()
            .filter(|i| i.replaces.starts_with(&format!("{TEXTURE}shot:")))
            .collect();
        for kind in ["page", "cup"] {
            let n: usize = shots
                .iter()
                .filter(|s| s.replaces.ends_with(kind))
                .map(|s| s.samples.len())
                .sum();
            assert!(n >= 2, "{n} {kind} variants");
        }
        for s in &shots {
            for x in &s.samples {
                assert!(x.len() as u32 <= 2 * s.rate, "{}", s.name);
                let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                assert!((0.8..0.95).contains(&peak), "{} peak {peak}", s.name);
            }
        }
    }

    #[test]
    fn the_default_instruments_cover_the_keyboard() {
        let all: Vec<Instrument> = default_instruments()
            .into_iter()
            .filter(|i| !i.replaces.starts_with(TEXTURE))
            .collect();
        let names: Vec<&str> = all.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "wurlitzer",
                "rhodes",
                "upright piano",
                "upright bass",
                "electric bass",
                "vibraphone",
                "tenor sax",
                "nylon guitar",
                "jazz guitar"
            ]
        );
        for ins in &all {
            let bass = ["round bass", "finger bass"].contains(&ins.replaces.as_str());
            assert!(
                bass || [
                    "e-piano",
                    "vibraphone",
                    "flute",
                    "nylon pluck",
                    "muted guitar"
                ]
                .contains(&ins.replaces.as_str()),
                "{}",
                ins.replaces
            );
            // Two layers, but the guitars and the sax keep one.
            let one = ["nylon pluck", "muted guitar", "flute"].contains(&ins.replaces.as_str());
            let layers = if one { 1 } else { 2 };
            assert_eq!(ins.layers.len(), layers, "{}", ins.name);
            // Every key from A1 to C7 (the EP200's range; for the bass, C1 to
            // C4; for the jazz guitar its own, B1 to D6; for the sax the
            // hook's and the answers', D4 to F#6, which its zones map an
            // octave above the recordings) has a zone in every layer;
            // others use the nearest one.
            let keys = match ins.replaces.as_str() {
                _ if bass => 24..=60,
                "muted guitar" => 35..=86,
                "flute" => 62..=90,
                _ => 33..=96,
            };
            for layer in 0..layers as u8 {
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

    /// The stored levels are what the synth gives now. If this fails, the
    /// synth changed: run `cargo xtask assets` to store new levels.
    #[cfg(feature = "engine")]
    #[test]
    fn stored_levels_match_the_synth() {
        for ins in default_instruments() {
            if ins.replaces.starts_with(TEXTURE) {
                continue;
            }
            let mut fresh = ins.clone();
            fresh.levels = vec![f32::NAN; ins.layers.len()];
            let mut bank = endless_lofi_core::SampleBank::new();
            crate::add_instruments(&mut bank, vec![fresh]);
            for (l, &stored) in ins.levels.iter().enumerate() {
                let now = endless_lofi_core::sampler::instrument_level(&bank, 0, l as u8);
                let db = 20.0 * (now / stored).log10();
                assert!(db.abs() < 0.05, "{} layer {l}: {db:+.2} dB", ins.name);
            }
        }
    }

    /// Loading a step at a time ends where loading at once does.
    #[cfg(feature = "engine")]
    #[test]
    fn the_loader_plays_like_the_embedded_bank() {
        use endless_lofi_core::{Engine, Mood};
        let mut at_once = Engine::new(22_050.0, 3, Mood::Relax);
        at_once.load_samples(crate::bank());
        let mut stepped = Engine::new(22_050.0, 3, Mood::Relax);
        stepped.load_samples(crate::drum_bank());
        let mut loader = KeysLoader::new(KEYS).unwrap();
        let mut steps = 0;
        while loader.step(&mut stepped).unwrap() {
            steps += 1;
        }
        assert!(steps > 80, "{steps} steps");
        // Loaded mid-track: they play from the next track on.
        for e in [&mut at_once, &mut stepped] {
            e.force_sampled(Some(true));
            e.apply(endless_lofi_core::Command::Skip);
            while e.status().track < 2 {
                e.render(&mut vec![0.0; 2 * 512]);
            }
        }
        let mut a = vec![0.0; 2 * 22_050];
        let mut b = vec![0.0; 2 * 22_050];
        for _ in 0..20 {
            at_once.render(&mut a);
            stepped.render(&mut b);
        }
        let names = |e: &Engine| {
            (0..5)
                .map(|r| e.instrument_name(r).to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&stepped), names(&at_once));
    }

    #[test]
    fn select_cuts_entries_out_as_they_are() {
        assert_eq!(select(KEYS, |_| true).unwrap(), KEYS);
        let names =
            |b: &[u8]| -> Vec<String> { decode(b).unwrap().into_iter().map(|i| i.name).collect() };
        let bed = |r: &str| r == "texture:train";
        let (beds, rest) = (
            select(KEYS, bed).unwrap(),
            select(KEYS, |r| !bed(r)).unwrap(),
        );
        assert_eq!(names(&beds), ["train"]);
        let all = names(KEYS);
        let others: Vec<String> = all.iter().filter(|n| *n != "train").cloned().collect();
        assert_eq!(names(&rest), others);
        // Every byte is in one or the other, the two headers aside.
        assert_eq!(beds.len() + rest.len(), KEYS.len() + MAGIC.len() + 2);
        assert_eq!(select(KEYS, |_| false).unwrap().len(), MAGIC.len() + 2);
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
