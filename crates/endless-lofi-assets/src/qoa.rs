//! The Quite OK Audio format (QOA, Dominic Szablewski, 2023; MIT), mono,
//! hand-written so the crate keeps no dependency (docs/PLAN2.md I3).
//!
//! QOA codes 16-bit audio at 3.2 bits per sample: every 20 samples a 4-bit
//! scale factor and twenty 3-bit residuals against a 4-tap sign-sign LMS
//! predictor. It decodes with integers only and is five times smaller than
//! PCM. The stream here is a standard QOA file (`qoaf`, the sample count,
//! then frames of up to 5120 samples), so other tools can check it.

const SLICE_LEN: usize = 20;
const SLICES_PER_FRAME: usize = 256;
const FRAME_LEN: usize = SLICE_LEN * SLICES_PER_FRAME;
const MAGIC: &[u8; 4] = b"qoaf";

/// `round((s + 1)^2.75)`; the tables below are built from it.
#[cfg(test)]
const SCALEFACTOR: [i32; 16] = [
    1, 7, 21, 45, 84, 138, 211, 304, 421, 562, 731, 928, 1157, 1419, 1715, 2048,
];
/// `((1 << 16) + s - 1) / s` for each scale factor: division by multiplication.
const RECIPROCAL: [i32; 16] = [
    65536, 9363, 3121, 1457, 781, 475, 311, 216, 156, 117, 90, 71, 57, 47, 39, 32,
];
/// Residual (clamped to −8..8) to its 3-bit code.
const QUANT: [u8; 17] = [7, 7, 7, 5, 5, 3, 3, 1, 0, 0, 2, 2, 4, 4, 6, 6, 6];
/// Each code's residual for each scale factor: `round(sf · d)` for d in
/// 0.75, −0.75, 2.5, −2.5, 4.5, −4.5, 7, −7, rounded half away from zero
/// (the reference table; `the_dequantization_table_is_the_reference`).
const DEQUANT: [[i32; 8]; 16] = [
    [1, -1, 3, -3, 5, -5, 7, -7],
    [5, -5, 18, -18, 32, -32, 49, -49],
    [16, -16, 53, -53, 95, -95, 147, -147],
    [34, -34, 113, -113, 203, -203, 315, -315],
    [63, -63, 210, -210, 378, -378, 588, -588],
    [104, -104, 345, -345, 621, -621, 966, -966],
    [158, -158, 528, -528, 950, -950, 1477, -1477],
    [228, -228, 760, -760, 1368, -1368, 2128, -2128],
    [316, -316, 1053, -1053, 1895, -1895, 2947, -2947],
    [422, -422, 1405, -1405, 2529, -2529, 3934, -3934],
    [548, -548, 1828, -1828, 3290, -3290, 5117, -5117],
    [696, -696, 2320, -2320, 4176, -4176, 6496, -6496],
    [868, -868, 2893, -2893, 5207, -5207, 8099, -8099],
    [1064, -1064, 3548, -3548, 6386, -6386, 9933, -9933],
    [1286, -1286, 4288, -4288, 7718, -7718, 12005, -12005],
    [1536, -1536, 5120, -5120, 9216, -9216, 14336, -14336],
];

fn dequant(sf: usize, q: usize) -> i32 {
    DEQUANT[sf][q]
}

#[derive(Clone, Copy)]
struct Lms {
    history: [i32; 4],
    weights: [i32; 4],
}

impl Lms {
    fn new() -> Self {
        Lms {
            history: [0; 4],
            weights: [0, 0, -(1 << 13), 1 << 14],
        }
    }

    fn predict(&self) -> i32 {
        let p: i64 = self
            .history
            .iter()
            .zip(&self.weights)
            .map(|(&h, &w)| h as i64 * w as i64)
            .sum();
        (p >> 13) as i32
    }

    fn update(&mut self, sample: i32, residual: i32) {
        let delta = residual >> 4;
        for (w, &h) in self.weights.iter_mut().zip(&self.history) {
            *w += if h < 0 { -delta } else { delta };
        }
        self.history = [self.history[1], self.history[2], self.history[3], sample];
    }
}

fn clamp16(v: i32) -> i32 {
    v.clamp(i16::MIN as i32, i16::MAX as i32)
}

/// Division by a scale factor, rounded away from zero, as the reference.
fn div(v: i32, sf: usize) -> i32 {
    let n = (v as i64 * RECIPROCAL[sf] as i64 + (1 << 15)) >> 16;
    let n = n as i32;
    n + (v.signum() - n.signum())
}

/// Encode mono 16-bit samples as a QOA file at `rate` Hz.
pub fn encode(samples: &[i16], rate: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + samples.len() * 2 / 5 + 64);
    out.extend(MAGIC);
    out.extend((samples.len() as u32).to_be_bytes());
    let mut lms = Lms::new();
    let mut prev_sf = 0usize;
    for frame in samples.chunks(FRAME_LEN) {
        let slices = frame.len().div_ceil(SLICE_LEN);
        let size = 8 + 16 + slices * 8;
        let header = (1u64 << 56)
            | ((rate as u64 & 0xFF_FFFF) << 32)
            | ((frame.len() as u64) << 16)
            | size as u64;
        out.extend(header.to_be_bytes());
        let pack = |v: [i32; 4]| {
            v.iter()
                .fold(0u64, |acc, &x| (acc << 16) | (x as i16 as u16 as u64))
        };
        out.extend(pack(lms.history).to_be_bytes());
        out.extend(pack(lms.weights).to_be_bytes());
        for slice in frame.chunks(SLICE_LEN) {
            // Try every scale factor, starting from the last one, and keep
            // the one with the least squared error.
            let mut best = (u64::MAX, 0u64, lms, 0usize);
            for t in 0..16 {
                let sf = (prev_sf + t) % 16;
                let mut l = lms;
                let mut bits = sf as u64;
                let mut err: u64 = 0;
                for &s in slice {
                    let s = s as i32;
                    let p = l.predict();
                    let r = s - p;
                    let q = QUANT[(div(r, sf).clamp(-8, 8) + 8) as usize] as usize;
                    let dq = dequant(sf, q);
                    let rec = clamp16(p + dq);
                    let e = (s - rec) as i64;
                    // As the reference encoder: penalise large LMS weights,
                    // which run away on loud transients near full scale.
                    let w2: i64 = l.weights.iter().map(|&w| w as i64 * w as i64).sum();
                    let penalty = ((w2 >> 18) - 0x8ff).max(0);
                    err += (e * e + penalty * penalty) as u64;
                    if err >= best.0 {
                        break;
                    }
                    l.update(rec, dq);
                    bits = (bits << 3) | q as u64;
                }
                if err < best.0 {
                    best = (err, bits, l, sf);
                }
            }
            let (_, mut bits, l, sf) = best;
            bits <<= (SLICE_LEN - slice.len()) * 3;
            out.extend(bits.to_be_bytes());
            lms = l;
            prev_sf = sf;
        }
    }
    out
}

/// What went wrong reading a QOA stream.
#[derive(Debug, PartialEq, Eq)]
pub enum QoaError {
    BadMagic,
    Truncated,
    /// More than one channel, or a frame larger than the format allows.
    Unsupported,
}

/// Decodes a mono QOA file a few frames at a time, so a caller with a
/// time budget (the web app's audio thread) can spread the work.
pub struct Decoder {
    at: usize,
    total: usize,
    rate: u32,
    out: Vec<i16>,
}

impl Decoder {
    /// Start decoding `bytes`, a QOA file.
    pub fn new(bytes: &[u8]) -> Result<Self, QoaError> {
        if bytes.get(..4) != Some(MAGIC) {
            return Err(QoaError::BadMagic);
        }
        let b = bytes.get(4..8).ok_or(QoaError::Truncated)?;
        let total = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize;
        Ok(Decoder {
            at: 8,
            total,
            rate: 0,
            out: Vec::with_capacity(total),
        })
    }

    pub fn is_done(&self) -> bool {
        self.out.len() >= self.total
    }

    /// Decode up to `frames` more frames (5120 samples each) of `bytes`,
    /// the same file `new` was given.
    pub fn step(&mut self, bytes: &[u8], frames: usize) -> Result<(), QoaError> {
        let u64_at = |at: usize| -> Result<u64, QoaError> {
            let b = bytes.get(at..at + 8).ok_or(QoaError::Truncated)?;
            Ok(u64::from_be_bytes([
                b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
            ]))
        };
        let unpack = |v: u64| {
            [
                (v >> 48) as i16 as i32,
                (v >> 32) as i16 as i32,
                (v >> 16) as i16 as i32,
                v as i16 as i32,
            ]
        };
        for _ in 0..frames {
            if self.is_done() {
                break;
            }
            let at = self.at;
            let header = u64_at(at)?;
            let channels = (header >> 56) as usize;
            self.rate = ((header >> 32) & 0xFF_FFFF) as u32;
            let frame = ((header >> 16) & 0xFFFF) as usize;
            if channels != 1 || frame > FRAME_LEN || frame == 0 {
                return Err(QoaError::Unsupported);
            }
            let mut lms = Lms {
                history: unpack(u64_at(at + 8)?),
                weights: unpack(u64_at(at + 16)?),
            };
            let mut at = at + 24;
            let mut left = frame;
            while left > 0 {
                let mut slice = u64_at(at)?;
                at += 8;
                let sf = (slice >> 60) as usize;
                let n = SLICE_LEN.min(left);
                for _ in 0..n {
                    let q = ((slice >> 57) & 7) as usize;
                    slice <<= 3;
                    let dq = DEQUANT[sf][q];
                    let rec = clamp16(lms.predict() + dq);
                    self.out.push(rec as i16);
                    lms.update(rec, dq);
                }
                left -= n;
            }
            self.at = at;
        }
        Ok(())
    }

    /// The 16-bit samples and the sample rate.
    pub fn finish(mut self) -> (Vec<i16>, u32) {
        self.out.truncate(self.total);
        (self.out, self.rate)
    }
}

/// Decode a mono QOA file to −1..1 samples, and its sample rate.
pub fn decode(bytes: &[u8]) -> Result<(Vec<f32>, u32), QoaError> {
    let mut d = Decoder::new(bytes)?;
    while !d.is_done() {
        d.step(bytes, usize::MAX)?;
    }
    let (x, rate) = d.finish();
    Ok((x.into_iter().map(to_f32).collect(), rate))
}

/// A 16-bit sample as −1..1, as the core reads it
/// (`endless_lofi_core::sampler::pcm`): `s / 32767`, −32768 as −1.
pub fn to_f32(s: i16) -> f32 {
    (s as f32 / i16::MAX as f32).max(-1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snr_db(a: &[i16], b: &[f32]) -> f64 {
        let (mut s, mut n) = (0.0f64, 0.0f64);
        for (&x, &y) in a.iter().zip(b) {
            let x = x as f64;
            let y = y as f64 * i16::MAX as f64;
            s += x * x;
            n += (x - y) * (x - y);
        }
        10.0 * (s / n.max(1e-9)).log10()
    }

    /// The error's RMS against full scale (dBFS).
    fn noise_dbfs(a: &[i16], b: &[f32]) -> f64 {
        let n: f64 = a
            .iter()
            .zip(b)
            .map(|(&x, &y)| (x as f64 / i16::MAX as f64 - y as f64).powi(2))
            .sum();
        10.0 * (n / a.len() as f64).log10()
    }

    /// The layout follows the specification: header, frame header with the
    /// sample count and size, the LMS state, 8 bytes per 20 samples.
    #[test]
    fn frames_have_the_specified_layout() {
        let x: Vec<i16> = (0..6000).map(|i| ((i * 37) % 2000 - 1000) as i16).collect();
        let q = encode(&x, 44_100);
        assert_eq!(&q[..4], b"qoaf");
        assert_eq!(u32::from_be_bytes(q[4..8].try_into().unwrap()), 6000);
        let h = u64::from_be_bytes(q[8..16].try_into().unwrap());
        assert_eq!(h >> 56, 1);
        assert_eq!((h >> 32) & 0xFF_FFFF, 44_100);
        assert_eq!((h >> 16) & 0xFFFF, 5120);
        assert_eq!(h & 0xFFFF, 8 + 16 + 256 * 8);
        // Two frames: 5120 and 880 samples (44 slices).
        assert_eq!(q.len(), 8 + (24 + 256 * 8) + (24 + 44 * 8));
        let (y, rate) = decode(&q).unwrap();
        assert_eq!((y.len(), rate), (6000, 44_100));
    }

    /// Music-like signals come back clean (over 40 dB of SNR when loud;
    /// on quiet tails an error under −90 dBFS), at a fifth of PCM's size.
    #[test]
    fn round_trips_loud_and_quiet_signals() {
        let sr = 44_100.0f32;
        for amp in [20_000.0f32, 2_000.0, 200.0, 30.0, 5.0] {
            let x: Vec<i16> = (0..44_100)
                .map(|i| {
                    let t = i as f32 / sr;
                    let s = (std::f32::consts::TAU * 220.0 * t).sin()
                        + 0.5 * (std::f32::consts::TAU * 663.0 * t).sin()
                        + 0.25 * (std::f32::consts::TAU * 1401.0 * t).sin();
                    (amp * s * (-t * 2.0).exp()) as i16
                })
                .collect();
            let q = encode(&x, 44_100);
            // 3.2 bits a sample, plus frame headers: 4.9 times under PCM.
            assert!(q.len() * 49 < x.len() * 2 * 10, "{}", q.len());
            let (y, _) = decode(&q).unwrap();
            let snr = snr_db(&x, &y);
            let noise = noise_dbfs(&x, &y);
            if amp >= 200.0 {
                assert!(snr > 40.0, "amplitude {amp}: {snr:.1} dB");
            } else {
                // Quiet tails: the error bottoms out near −93 dBFS, far
                // under the mix's tape hiss and crackle.
                assert!(noise < -90.0, "amplitude {amp}: {noise:.1} dBFS");
            }
        }
    }

    #[test]
    fn the_dequantization_table_is_the_reference() {
        let d = [0.75f32, -0.75, 2.5, -2.5, 4.5, -4.5, 7.0, -7.0];
        for (row, &sf) in DEQUANT.iter().zip(&SCALEFACTOR) {
            for (&v, &x) in row.iter().zip(&d) {
                assert_eq!(v, (sf as f32 * x).round() as i32);
            }
        }
    }

    /// Decoding a frame at a time gives the same samples as all at once.
    #[test]
    fn decodes_in_steps() {
        let x: Vec<i16> = (0..12_000)
            .map(|i| ((i * 91) % 4000 - 2000) as i16)
            .collect();
        let q = encode(&x, 22_050);
        let mut d = Decoder::new(&q).unwrap();
        let mut steps = 0;
        while !d.is_done() {
            d.step(&q, 1).unwrap();
            steps += 1;
        }
        assert_eq!(steps, 3);
        let (x, rate) = d.finish();
        let x: Vec<f32> = x.into_iter().map(to_f32).collect();
        assert_eq!((x, rate), decode(&q).unwrap());
    }

    #[test]
    fn silence_stays_within_one_lsb_and_bad_data_is_refused() {
        let q = encode(&[0; 1000], 22_050);
        let (y, _) = decode(&q).unwrap();
        // The smallest step QOA codes is ±1 (its table has no zero), so
        // silence comes back within one LSB, as with the reference.
        assert!(y.iter().all(|&s| s.abs() <= 1.0 / i16::MAX as f32));
        assert_eq!(decode(b"nope1234"), Err(QoaError::BadMagic));
        assert_eq!(decode(&q[..20]), Err(QoaError::Truncated));
    }
}
