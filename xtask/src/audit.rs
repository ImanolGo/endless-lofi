//! `cargo xtask audit`: the mix measurements of docs/RESEARCH.md, computed
//! from a render in memory so they can be tracked between listening passes
//! (docs/PLAN.md, step S0).
//!
//! The metrics follow `tools/analysis/measure.py` and `repeat.py`, which
//! produced the tables in RESEARCH.md. The drum-to-music ratio replaces the
//! harmonic-percussive split there: we have the buses, so no separation is
//! needed.
//!
//! Round 2 (docs/PLAN2.md, step T0) adds the measurements of
//! `tools/analysis/deep.py` behind docs/RESEARCH2.md: width overall and per
//! band, L/R correlation, pump, spectral flux, the noise floor, octave bands
//! and the spectrum's slope; and the target band of every metric per mood
//! (`checks`, PLAN2.md section 4), so `cargo xtask audit` shows what is
//! still outside.

use ebur128::{EbuR128, Mode};
use endless_lofi_core::Mood;
use rustfft::{num_complex::Complex, FftPlanner};

/// The measurements of one render.
#[derive(Clone, Copy, Debug)]
pub struct Audit {
    /// Integrated loudness (LUFS).
    pub lufs: f64,
    /// True peak over both channels (dBTP).
    pub true_peak: f64,
    /// Drum bus over music bus, RMS (dB). `None` when there are no drums.
    pub drums_to_music: Option<f64>,
    /// Peak over RMS of the mid channel (dB).
    pub crest: f64,
    /// 95th over 50th percentile of the 23 ms RMS envelope (dB): punch.
    pub env_p95_p50: f64,
    /// Standard deviation of the level over 3 s windows (dB).
    pub level_std: f64,
    /// Side over mid energy between 20 and 200 Hz (dB).
    pub side_mid_low: f64,
    /// Frequency below which 99% of the mid energy lies (Hz).
    pub rolloff99: f64,
    /// Spectral centroid of the mid channel (Hz).
    pub centroid: f64,
    /// Best mel-spectrogram self-correlation at lags of 4 to 40 s, and that
    /// lag in seconds. `None` when the render is too short.
    pub loop_corr: Option<(f64, f64)>,
    /// The same correlation within each track, on the engine's track
    /// clock, averaged over the tracks weighted by length
    /// (`loop_corr_tracks`): track changes don't count against it. `None`
    /// when no track is long enough.
    pub loop_track: Option<f64>,
    /// Side over mid energy over the whole band (dB).
    pub side_mid: f64,
    /// Side over mid energy between 200 Hz and 2 kHz, and from 2 to
    /// 16 kHz (dB).
    pub side_mid_200_2k: f64,
    pub side_mid_2k: f64,
    /// Pearson correlation of the left and right channels.
    pub lr_corr: f64,
    /// How far the harmonic part's level moves across the beat (dB), on
    /// the engine's own beat clock (`pump`).
    pub pump: f64,
    /// Mean change of the normalized spectrum between frames (`flux`).
    pub flux: f64,
    /// How far the quietest frames sit under the median (dB, positive):
    /// the noise floor (`noise_floor`).
    pub floor: f64,
    /// Energy per octave band, centred on `OCTAVES`, over the energy above
    /// 20 Hz (dB).
    pub octaves: [f64; 10],
    /// Slope of the third-octave levels from 100 Hz to 5 kHz (dB/octave).
    pub slope: f64,
}

/// Centres of the octave bands (Hz), as deep.py.
pub const OCTAVES: [f64; 10] = [
    31.5, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16_000.0,
];

/// Render `seconds` of `mood` from `seed` at `sr` and measure it.
pub fn audit(mood: Mood, seed: u64, seconds: f32, sr: u32) -> Audit {
    audit_versioned(
        mood,
        seed,
        seconds,
        sr,
        endless_lofi_core::ReplayVersion::CURRENT,
    )
}

pub fn audit_versioned(
    mood: Mood,
    seed: u64,
    seconds: f32,
    sr: u32,
    version: endless_lofi_core::ReplayVersion,
) -> Audit {
    let mut engine = crate::engine_versioned(sr as f32, seed, mood, version);
    let mut meter = EbuR128::new(2, sr, Mode::I | Mode::TRUE_PEAK).expect("ebur128 meter");
    let frames = (seconds * sr as f32) as usize;
    // Rendered a pump hop at a time, so the beat clock can be read after
    // each hop.
    let hop = pump_hop(sr as f64);
    let mut mid = Vec::with_capacity(frames);
    let mut side = Vec::with_capacity(frames);
    let mut phases = Vec::with_capacity(frames / hop + 1);
    let mut tracks = Vec::with_capacity(frames / hop + 1);
    let (mut music_energy, mut drum_energy) = (0.0f64, 0.0f64);
    // Sums for the L/R correlation.
    let mut lr = [0.0f64; 5];
    let mut out = vec![0.0f32; hop * 2];
    let mut music = vec![0.0f32; hop * 2];
    let mut drums = vec![0.0f32; hop * 2];
    let mut left = frames;
    while left > 0 {
        let n = left.min(hop) * 2;
        engine.render_stems(&mut out[..n], &mut music[..n], &mut drums[..n]);
        phases.push(engine.beat_phase());
        tracks.push(engine.status().track);
        meter.add_frames_f32(&out[..n]).expect("ebur128 frames");
        music_energy += energy(&music[..n]);
        drum_energy += energy(&drums[..n]);
        for f in out[..n].chunks_exact(2) {
            mid.push((f[0] + f[1]) * 0.5);
            side.push((f[0] - f[1]) * 0.5);
            let (l, r) = (f[0] as f64, f[1] as f64);
            lr[0] += l;
            lr[1] += r;
            lr[2] += l * l;
            lr[3] += r * r;
            lr[4] += l * r;
        }
        left -= n / 2;
    }
    let peak = (0..2)
        .map(|ch| meter.true_peak(ch).unwrap_or(0.0))
        .fold(0.0, f64::max);
    let sr = sr as f64;
    let (spec_mid, spec_side) = (welch(&mid), welch(&side));
    let (fine_mid, fine_side) = (welch_n(&mid, 16_384), welch_n(&side, 16_384));
    let width = |lo, hi| power_db(band(&fine_side, sr, lo, hi) / band(&fine_mid, sr, lo, hi));
    let total = band(&fine_mid, sr, 20.0, sr);
    let n = mid.len().max(1) as f64;
    let cov = lr[4] / n - lr[0] * lr[1] / (n * n);
    let var_l = lr[2] / n - (lr[0] / n).powi(2);
    let var_r = lr[3] / n - (lr[1] / n).powi(2);
    Audit {
        lufs: meter.loudness_global().unwrap_or(f64::NEG_INFINITY),
        true_peak: db(peak),
        drums_to_music: (drum_energy > 0.0).then(|| power_db(drum_energy / music_energy)),
        crest: crest(&mid),
        env_p95_p50: envelope_punch(&mid, sr),
        level_std: level_std(&mid, sr),
        side_mid_low: power_db(
            band(&spec_side, sr, 20.0, 200.0) / band(&spec_mid, sr, 20.0, 200.0),
        ),
        rolloff99: rolloff(&spec_mid, sr, 0.99),
        centroid: centroid(&spec_mid, sr),
        loop_corr: loop_corr(&mid, sr),
        loop_track: loop_corr_tracks(&mid, &tracks, pump_hop(sr), sr),
        side_mid: power_db(energy(&side) / energy(&mid).max(1e-30)),
        side_mid_200_2k: width(200.0, 2000.0),
        side_mid_2k: width(2000.0, 16_000.0),
        lr_corr: cov / (var_l * var_r).sqrt().max(1e-30),
        pump: pump(&mid, &phases, &tracks, sr),
        flux: flux(&mid, sr),
        floor: noise_floor(&mid, sr),
        octaves: OCTAVES
            .map(|c| power_db(band(&fine_mid, sr, c / 2f64.sqrt(), c * 2f64.sqrt()) / total)),
        slope: slope(&fine_mid, sr),
    }
}

fn energy(x: &[f32]) -> f64 {
    x.iter().map(|&s| s as f64 * s as f64).sum()
}

fn db(amplitude: f64) -> f64 {
    20.0 * amplitude.max(1e-12).log10()
}

fn power_db(ratio: f64) -> f64 {
    10.0 * ratio.max(1e-12).log10()
}

fn rms(x: &[f32]) -> f64 {
    (energy(x) / x.len().max(1) as f64).sqrt()
}

/// Peak over RMS (dB).
pub fn crest(x: &[f32]) -> f64 {
    let peak = x.iter().fold(0.0f32, |m, s| m.max(s.abs())) as f64;
    db(peak / rms(x).max(1e-12))
}

/// The `p`-th percentile (0 to 100) with linear interpolation, as numpy.
fn percentile(sorted: &[f64], p: f64) -> f64 {
    let pos = p / 100.0 * (sorted.len() - 1) as f64;
    let (i, frac) = (pos.floor() as usize, pos.fract());
    let next = sorted[(i + 1).min(sorted.len() - 1)];
    sorted[i] + frac * (next - sorted[i])
}

/// Ratio of the 95th to the 50th percentile of the RMS envelope (dB), with
/// 23 ms frames and a 50% hop (librosa's 512 / 256 at 22.05 kHz).
pub fn envelope_punch(x: &[f32], sr: f64) -> f64 {
    let frame = (sr * 512.0 / 22_050.0).round() as usize;
    let hop = frame / 2;
    let mut env: Vec<f64> = (0..x.len().saturating_sub(frame) / hop + 1)
        .map(|i| rms(&x[i * hop..(i * hop + frame).min(x.len())]))
        .collect();
    env.sort_by(f64::total_cmp);
    db(percentile(&env, 95.0) / percentile(&env, 50.0).max(1e-12))
}

/// Standard deviation of the level in consecutive 3 s windows (dB).
pub fn level_std(x: &[f32], sr: f64) -> f64 {
    let w = (3.0 * sr) as usize;
    let levels: Vec<f64> = x
        .chunks_exact(w)
        .map(|c| power_db(energy(c) / w as f64))
        .collect();
    let n = levels.len().max(1) as f64;
    let mean = levels.iter().sum::<f64>() / n;
    (levels.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / n).sqrt()
}

/// Periodic Hann window, as scipy and librosa use for spectra.
fn hann(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())
        .collect()
}

/// Welch power spectrum: 8192-point Hann segments with 50% overlap, the mean
/// of each segment removed (scipy's defaults with `nperseg=8192`). The
/// scale is arbitrary; only ratios of it are used. Bin `k` is at
/// `k * sr / 8192` Hz.
pub fn welch(x: &[f32]) -> Vec<f64> {
    welch_n(x, 8192)
}

/// Welch power spectrum with `n`-point segments (see [`welch`]); bin `k`
/// is at `k * sr / n` Hz. deep.py uses 16384.
pub fn welch_n(x: &[f32], n: usize) -> Vec<f64> {
    let window = hann(n);
    let fft = FftPlanner::<f32>::new().plan_fft_forward(n);
    let mut power = vec![0.0f64; n / 2 + 1];
    let mut buf = vec![Complex::default(); n];
    for seg in x.windows(n).step_by(n / 2) {
        let mean = seg.iter().sum::<f32>() / n as f32;
        for ((b, &s), &w) in buf.iter_mut().zip(seg).zip(&window) {
            *b = Complex::new((s - mean) * w, 0.0);
        }
        fft.process(&mut buf);
        for (p, b) in power.iter_mut().zip(&buf) {
            *p += b.norm_sqr() as f64;
        }
    }
    power
}

fn bin_hz(spec: &[f64], sr: f64) -> f64 {
    sr / (2 * (spec.len() - 1)) as f64
}

/// Spectral energy in `[lo, hi)` Hz.
pub fn band(spec: &[f64], sr: f64, lo: f64, hi: f64) -> f64 {
    let hz = bin_hz(spec, sr);
    spec.iter()
        .enumerate()
        .filter(|(k, _)| (lo..hi).contains(&(*k as f64 * hz)))
        .map(|(_, p)| p)
        .sum()
}

/// The lowest frequency below which `fraction` of the energy lies (Hz).
pub fn rolloff(spec: &[f64], sr: f64, fraction: f64) -> f64 {
    let total: f64 = spec.iter().sum();
    let mut acc = 0.0;
    for (k, p) in spec.iter().enumerate() {
        acc += p;
        if acc >= fraction * total {
            return k as f64 * bin_hz(spec, sr);
        }
    }
    sr / 2.0
}

/// Energy-weighted mean frequency (Hz).
pub fn centroid(spec: &[f64], sr: f64) -> f64 {
    let hz = bin_hz(spec, sr);
    let total: f64 = spec.iter().sum();
    spec.iter()
        .enumerate()
        .map(|(k, p)| k as f64 * hz * p)
        .sum::<f64>()
        / total.max(1e-30)
}

// ------------------------------------------------------------ round 2

/// How often the beat clock is read for the pump (samples): 5.8 ms.
fn pump_hop(sr: f64) -> usize {
    ((128.0 * sr / 22_050.0).round() as usize).max(1)
}

/// How far the level of the mix's harmonic part moves across the beat
/// (dB), as deep.py measures it, but on the engine's own beat clock
/// instead of a tracked one. `x` is the mix's mid channel and `phases[k]`
/// the beat phase after `k + 1` hops of `pump_hop` samples
/// (`Engine::beat_phase`).
///
/// The harmonic part comes from librosa's median-filter separation
/// (Fitzgerald 2010), at 22.05 kHz resolution: spectra of 93 ms Hann
/// frames with a 23 ms hop up to 11.025 kHz, a 31-frame median along time
/// (harmonic) and a 31-bin median along frequency (percussive), the soft
/// mask H² / (H² + P²), and back to a signal. Its 23 ms RMS envelope is
/// sorted by beat phase into 16 slices; the result is the loudest slice's
/// mean energy over the quietest's. Each track (`tracks[k]`, read with
/// the phase) has its own profile, since its groove puts the kicks in its
/// own places in the beat; the result is the mean over tracks of at least
/// 30 s, weighted by length. Measured this way, so it can be
/// held against the reference tracks: a separated stem would read higher
/// (the textures, which do not breathe, are part of the mix).
pub fn pump(x: &[f32], phases: &[f32], tracks: &[u64], sr: f64) -> f64 {
    const SLICES: usize = 16;
    const KERNEL: usize = 31;
    let n = (2048.0 * sr / 22_050.0).round() as usize;
    let hop = n / 4;
    let bins = ((11_025.0f64.min(sr / 2.0) * n as f64 / sr) as usize + 1).min(n / 2 + 1);
    let frames = x.len() / hop + 1;
    let window = hann(n);
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);
    let ifft = planner.plan_fft_inverse(n);
    let mut buf = vec![Complex::default(); n];
    // Spectra up to `bins`, frame-major. Frames are centred (librosa's
    // `center`), zero-padded at the ends.
    let mut spec = vec![Complex::<f32>::default(); frames * bins];
    for t in 0..frames {
        for (i, (b, &w)) in buf.iter_mut().zip(&window).enumerate() {
            let at = (t * hop + i).checked_sub(n / 2);
            let s = at.and_then(|j| x.get(j)).copied().unwrap_or(0.0);
            *b = Complex::new(s * w, 0.0);
        }
        fft.process(&mut buf);
        spec[t * bins..(t + 1) * bins].copy_from_slice(&buf[..bins]);
    }
    // A median over `KERNEL` neighbours with reflected edges (scipy's
    // `median_filter` default).
    let median = |get: &dyn Fn(usize) -> f32, len: usize, out: &mut dyn FnMut(usize, f32)| {
        let half = KERNEL as isize / 2;
        let mut w = [0.0f32; KERNEL];
        for i in 0..len as isize {
            for (k, slot) in w.iter_mut().enumerate() {
                let mut j = i + k as isize - half;
                if j < 0 {
                    j = -j - 1;
                }
                if j >= len as isize {
                    j = 2 * len as isize - j - 1;
                }
                *slot = get(j.clamp(0, len as isize - 1) as usize);
            }
            let (_, m, _) = w.select_nth_unstable_by(KERNEL / 2, f32::total_cmp);
            out(i as usize, *m);
        }
    };
    let mut harm = vec![0.0f32; frames * bins];
    for k in 0..bins {
        median(&|t| spec[t * bins + k].norm(), frames, &mut |t, m| {
            harm[t * bins + k] = m
        });
    }
    // Mask each frame and add it back into the harmonic signal (inverse
    // STFT, overlap-added and normalized by the summed squared window).
    let mut perc = vec![0.0f32; bins];
    let mut h_sig = vec![0.0f32; x.len()];
    let mut wsum = vec![0.0f32; x.len()];
    for t in 0..frames {
        let row = &spec[t * bins..(t + 1) * bins];
        median(&|k| row[k].norm(), bins, &mut |k, m| perc[k] = m);
        buf.iter_mut().for_each(|b| *b = Complex::default());
        for k in 0..bins {
            let (h, p) = (harm[t * bins + k].powi(2), perc[k].powi(2));
            let mask = if h + p > 0.0 { h / (h + p) } else { 0.5 };
            buf[k] = row[k] * mask;
            if k > 0 && k < n - k {
                buf[n - k] = buf[k].conj();
            }
        }
        ifft.process(&mut buf);
        for (i, (b, &w)) in buf.iter().zip(&window).enumerate() {
            let Some(j) = (t * hop + i).checked_sub(n / 2) else {
                continue;
            };
            if j < x.len() {
                h_sig[j] += b.re / n as f32 * w;
                wsum[j] += w * w;
            }
        }
    }
    for (h, w) in h_sig.iter_mut().zip(&wsum) {
        if *w > 1e-6 {
            *h /= w;
        }
    }
    // Its RMS envelope: 23 ms frames centred every 5.8 ms (librosa's 512
    // and 128 at 22.05 kHz), each placed at its centre's beat phase.
    let phop = pump_hop(sr);
    let frame = 4 * phop;
    // Per track: energy and frame count per slice.
    let mut profiles: Vec<(u64, [f64; SLICES], [usize; SLICES])> = Vec::new();
    for i in 1..h_sig.len() / phop {
        let (Some(&phase), Some(&track)) = (phases.get(i - 1), tracks.get(i - 1)) else {
            break;
        };
        let lo = (i * phop).saturating_sub(frame / 2);
        let hi = (lo + frame).min(h_sig.len());
        let e = energy(&h_sig[lo..hi]) / frame as f64;
        let s = ((phase * SLICES as f32) as usize).min(SLICES - 1);
        if profiles.last().map_or(true, |p| p.0 != track) {
            profiles.push((track, [0.0; SLICES], [0; SLICES]));
        }
        let p = profiles.last_mut().unwrap();
        p.1[s] += e;
        p.2[s] += 1;
    }
    let min_frames = (30.0 * sr / phop as f64) as usize;
    let (mut sum, mut weight) = (0.0, 0.0);
    for (_, power, count) in &profiles {
        let frames: usize = count.iter().sum();
        if frames < min_frames || count.contains(&0) {
            continue;
        }
        let means = power.iter().zip(count).map(|(p, &c)| p / c as f64);
        let lo = means.clone().fold(f64::INFINITY, f64::min);
        let hi = means.fold(0.0, f64::max);
        sum += power_db(hi / lo.max(1e-30)) * frames as f64;
        weight += frames as f64;
    }
    if weight == 0.0 {
        0.0
    } else {
        sum / weight
    }
}

/// Spectral flux as deep.py measures it at 22.05 kHz: magnitude spectra of
/// 93 ms Hann frames with a 23 ms hop, up to 11.025 kHz, each normalized to
/// sum to one; the mean Euclidean distance between consecutive frames. The
/// frame and hop scale with the sample rate, so no resampling is needed.
pub fn flux(x: &[f32], sr: f64) -> f64 {
    let n = (2048.0 * sr / 22_050.0).round() as usize;
    let hop = n / 4;
    let bins = ((11_025.0f64.min(sr / 2.0) * n as f64 / sr) as usize + 1).min(n / 2 + 1);
    let window = hann(n);
    let fft = FftPlanner::<f32>::new().plan_fft_forward(n);
    let mut buf = vec![Complex::default(); n];
    let (mut prev, mut cur) = (vec![0.0f64; bins], vec![0.0f64; bins]);
    let (mut sum, mut frames) = (0.0f64, 0usize);
    for (t, seg) in x.windows(n).step_by(hop).enumerate() {
        for ((b, &s), &w) in buf.iter_mut().zip(seg).zip(&window) {
            *b = Complex::new(s * w, 0.0);
        }
        fft.process(&mut buf);
        for (c, b) in cur.iter_mut().zip(&buf) {
            *c = b.norm() as f64;
        }
        let total = cur.iter().sum::<f64>() + 1e-9;
        cur.iter_mut().for_each(|c| *c /= total);
        if t > 0 {
            let d: f64 = cur.iter().zip(&prev).map(|(a, b)| (a - b).powi(2)).sum();
            sum += d.sqrt();
            frames += 1;
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    sum / frames.max(1) as f64
}

/// The noise floor as deep.py measures it: the level of 46 ms frames
/// (2048 samples at 44.1 kHz, no overlap), ignoring frames more than
/// 70 dB under the loudest; returns the median minus the 2nd percentile
/// (dB, positive: how far under the music the floor sits).
pub fn noise_floor(x: &[f32], sr: f64) -> f64 {
    let n = ((2048.0 * sr / 44_100.0).round() as usize).max(1);
    let levels: Vec<f64> = x
        .chunks_exact(n)
        .map(|c| power_db(energy(c) / n as f64))
        .collect();
    let top = levels.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut kept: Vec<f64> = levels.into_iter().filter(|&l| l > top - 70.0).collect();
    if kept.is_empty() {
        return 0.0;
    }
    kept.sort_by(f64::total_cmp);
    percentile(&kept, 50.0) - percentile(&kept, 2.0)
}

/// Slope of the spectrum (dB per octave): the level of 18 third-octave
/// bands from 100 Hz (to about 5 kHz), fitted with a line against their
/// octave number, as deep.py.
pub fn slope(spec: &[f64], sr: f64) -> f64 {
    let points: Vec<(f64, f64)> = (0..18)
        .map(|k| {
            let c = 100.0 * 2f64.powf(k as f64 / 3.0);
            let w = 2f64.powf(1.0 / 6.0);
            (c.log2(), power_db(band(spec, sr, c / w, c * w)))
        })
        .collect();
    let n = points.len() as f64;
    let (mx, my) = (
        points.iter().map(|p| p.0).sum::<f64>() / n,
        points.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let sxy: f64 = points.iter().map(|(x, y)| (x - mx) * (y - my)).sum();
    let sxx: f64 = points.iter().map(|(x, _)| (x - mx).powi(2)).sum();
    sxy / sxx
}

// ------------------------------------------------------------ targets

/// A target band: the value should lie in `lo..=hi` (either side may be
/// open).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub lo: f64,
    pub hi: f64,
}

impl Band {
    const fn new(lo: f64, hi: f64) -> Band {
        Band { lo, hi }
    }
    const fn at_least(lo: f64) -> Band {
        Band::new(lo, f64::INFINITY)
    }
    const fn at_most(hi: f64) -> Band {
        Band::new(f64::NEG_INFINITY, hi)
    }

    /// −1 under the band, 0 in it, 1 over it.
    pub fn place(&self, v: f64) -> i32 {
        if v < self.lo {
            -1
        } else if v > self.hi {
            1
        } else {
            0
        }
    }

    /// The band as text, with `digits` decimals.
    pub fn text(&self, digits: usize) -> String {
        match (self.lo.is_finite(), self.hi.is_finite()) {
            (true, true) => format!("{:.digits$}..{:.digits$}", self.lo, self.hi),
            (true, false) => format!(">= {:.digits$}", self.lo),
            (false, true) => format!("<= {:.digits$}", self.hi),
            (false, false) => "—".into(),
        }
    }
}

/// One line of the scorecard: a metric, its value, its target band.
#[derive(Clone, Debug)]
pub struct Check {
    pub name: &'static str,
    pub value: Option<f64>,
    pub band: Option<Band>,
    /// Decimals to print.
    pub digits: usize,
}

/// Every metric with its target band for `mood`: PLAN2.md section 4, and
/// the round-1 targets it keeps (loudness, true peak, crest, punch, loop).
/// Metrics without a band are printed for reference.
pub fn checks(mood: Mood, a: &Audit) -> Vec<Check> {
    use Mood::*;
    // Columns: focus, work, energize, relax, sleep.
    let col = match mood {
        Focus => 0,
        Work => 1,
        Energize => 2,
        Relax => 3,
        Sleep => 4,
    };
    let pick = |bands: [Option<Band>; 5]| bands[col];
    let all = |b: Band| Some(b);
    let lufs = crate::target(mood);
    let b = Band::new;
    let ge = |v| Some(Band::at_least(v));
    let le = |v| Some(Band::at_most(v));
    let drums = mood != Sleep;
    let row = |name, value: f64, band, digits| Check {
        name,
        value: Some(value),
        band,
        digits,
    };
    let oct = |i: usize| a.octaves[i];
    vec![
        row("LUFS", a.lufs, all(b(lufs - 1.0, lufs + 1.0)), 1),
        row("true peak, dBTP", a.true_peak, le(crate::CEILING_DBTP), 1),
        row("crest, dB", a.crest, all(b(13.0, 17.0)), 1),
        row(
            "env p95/p50, dB",
            a.env_p95_p50,
            if drums { ge(6.0) } else { None },
            1,
        ),
        Check {
            name: "loop corr, per track",
            value: a.loop_track,
            band: ge(loop_track_min(mood)),
            digits: 2,
        },
        Check {
            name: "loop corr, whole render",
            value: a.loop_corr.map(|(c, _)| c),
            band: None,
            digits: 2,
        },
        row(
            "side/mid, dB",
            a.side_mid,
            pick([
                all(b(-15.0, -9.0)),
                all(b(-15.0, -9.0)),
                all(b(-16.0, -10.0)),
                all(b(-14.0, -8.0)),
                all(b(-12.0, -4.0)),
            ]),
            1,
        ),
        row("side/mid <200 Hz, dB", a.side_mid_low, le(-20.0), 1),
        row("side/mid 0.2-2 kHz, dB", a.side_mid_200_2k, None, 1),
        row("side/mid >2 kHz, dB", a.side_mid_2k, None, 1),
        row(
            "L/R corr",
            a.lr_corr,
            pick([
                all(b(0.80, 0.94)),
                all(b(0.80, 0.94)),
                all(b(0.82, 0.95)),
                all(b(0.75, 0.92)),
                all(b(0.3, 0.85)),
            ]),
            2,
        ),
        row(
            "pump, dB",
            a.pump,
            pick([
                all(b(3.0, 5.0)),
                all(b(3.0, 5.0)),
                all(b(2.5, 4.5)),
                all(b(2.5, 4.5)),
                None,
            ]),
            1,
        ),
        row(
            "flux",
            a.flux,
            pick([ge(0.047), ge(0.047), ge(0.050), ge(0.044), ge(0.036)]),
            3,
        ),
        row(
            "noise floor, dB under",
            a.floor,
            pick([
                all(b(22.0, 30.0)),
                all(b(22.0, 30.0)),
                all(b(24.0, 34.0)),
                all(b(22.0, 30.0)),
                all(b(28.0, 36.0)),
            ]),
            1,
        ),
        row(
            "31.5 Hz octave, dB",
            oct(0),
            pick([
                all(b(-18.0, -10.0)),
                all(b(-18.0, -10.0)),
                all(b(-18.0, -10.0)),
                all(b(-16.0, -10.0)),
                all(b(-14.0, -8.0)),
            ]),
            1,
        ),
        row("63 Hz octave, dB", oct(1), None, 1),
        row("125 Hz octave, dB", oct(2), None, 1),
        row("250 Hz octave, dB", oct(3), None, 1),
        row("500 Hz octave, dB", oct(4), None, 1),
        row("1 kHz octave, dB", oct(5), None, 1),
        row("2 kHz octave, dB", oct(6), None, 1),
        row(
            "4 kHz octave, dB",
            oct(7),
            pick([
                all(b(-28.0, -24.0)),
                all(b(-26.0, -22.0)),
                all(b(-25.0, -21.0)),
                all(b(-30.0, -25.0)),
                all(b(-40.0, -30.0)),
            ]),
            1,
        ),
        row(
            "8 kHz octave, dB",
            oct(8),
            pick([le(-33.0), le(-31.0), le(-29.0), le(-35.0), le(-42.0)]),
            1,
        ),
        row(
            "16 kHz octave, dB",
            oct(9),
            pick([le(-45.0), le(-44.0), le(-42.0), le(-47.0), le(-55.0)]),
            1,
        ),
        row(
            "roll-off 99%, Hz",
            a.rolloff99,
            pick([le(2000.0), le(2400.0), le(3000.0), le(1500.0), le(1200.0)]),
            0,
        ),
        row(
            "centroid, Hz",
            a.centroid,
            pick([
                all(b(200.0, 280.0)),
                all(b(200.0, 280.0)),
                all(b(220.0, 300.0)),
                all(b(170.0, 250.0)),
                all(b(140.0, 220.0)),
            ]),
            0,
        ),
        row("slope 0.1-5 kHz, dB/oct", a.slope, None, 2),
    ]
}

// ------------------------------------------------------------ loop corr

/// How loop-like the music is, as `repeat.py` measures it: a 48-band mel
/// spectrogram of 150 s starting at 20 s, each band's mean removed and each
/// frame normalized, then the mean correlation of the spectrogram with
/// itself at every lag from 4 to 40 s. Returns the best correlation and its
/// lag in seconds; high means a recognisable loop comes back.
///
/// `repeat.py` resamples to 11.025 kHz and uses a 2048-point FFT with a
/// 1024 hop. The same frequency and time resolution is kept here by scaling
/// the FFT and hop with the sample rate and placing the mel filters only up
/// to 5512.5 Hz, so no resampling is needed. At 44.1 kHz that is 8192 / 4096.
pub fn loop_corr(x: &[f32], sr: f64) -> Option<(f64, f64)> {
    let start = (20.0 * sr) as usize;
    let len = ((150.0 * sr) as usize).min(x.len().saturating_sub(start));
    best_loop(&x[start.min(x.len())..start.min(x.len()) + len], sr)
}

/// The per-track loop corr target per mood (PLAN3 section 4, K1, and the
/// owner's decision of 15 December 2026): focus and work at the CC
/// references' 20th percentile (0.56; the references are beat music);
/// energize between, loop-like with more going on (0.50); relax and sleep,
/// nearer ambient, only held where they are (0.40, 0.27).
pub fn loop_track_min(mood: Mood) -> f64 {
    match mood {
        Mood::Focus | Mood::Work => 0.56,
        Mood::Energize => 0.50,
        Mood::Relax => 0.40,
        Mood::Sleep => 0.27,
    }
}

/// Tracks shorter than this (s) are left out of `loop_corr_tracks`: the
/// lags reach 40 s, and a track needs a few loops past that.
pub const LOOP_TRACK_MIN_S: f64 = 60.0;

/// Per-track loop corr (`loop_corr_tracks`) of `seconds` of `mood` from
/// `seed`, with the round-2 variations `off` switched off
/// (`Engine::new_without`), for `cargo xtask loopcost` (PLAN3 K2). Only
/// the mix's mid channel is kept, so it is much quicker than `audit`.
pub fn loop_track(mood: Mood, seed: u64, seconds: f32, sr: u32, off: &[&str]) -> Option<f64> {
    let mut engine =
        endless_lofi_core::Engine::new_without(sr as f32, seed, mood, off).expect("variation");
    engine.load_samples(endless_lofi_assets::bank());
    let hop = pump_hop(sr as f64);
    let frames = (seconds * sr as f32) as usize;
    let mut mid = Vec::with_capacity(frames);
    let mut tracks = Vec::with_capacity(frames / hop + 1);
    let mut out = vec![0.0f32; hop * 2];
    let mut left = frames;
    while left > 0 {
        let n = left.min(hop) * 2;
        engine.render(&mut out[..n]);
        tracks.push(engine.status().track);
        mid.extend(out[..n].chunks_exact(2).map(|f| (f[0] + f[1]) * 0.5));
        left -= n / 2;
    }
    loop_corr_tracks(&mid, &tracks, hop, sr as f64)
}

/// `loop_corr` within each track: `tracks[k]` is the track playing after
/// `k + 1` hops of `hop` samples (`Status::track`). Each track of at
/// least `LOOP_TRACK_MIN_S` is measured on its own, its first and last
/// 2 s left out (the crossfade), and the results are averaged weighted by
/// length, so the change from one track to the next, which no loop
/// survives, isn't counted against the music.
pub fn loop_corr_tracks(x: &[f32], tracks: &[u64], hop: usize, sr: f64) -> Option<f64> {
    let edge = (2.0 * sr) as usize;
    let (mut sum, mut weight) = (0.0, 0.0);
    let mut k = 0;
    while k < tracks.len() {
        let mut end = k;
        while end + 1 < tracks.len() && tracks[end + 1] == tracks[k] {
            end += 1;
        }
        let (a, b) = ((k * hop).min(x.len()), ((end + 1) * hop).min(x.len()));
        if (b - a) as f64 >= LOOP_TRACK_MIN_S * sr {
            if let Some((c, _)) = best_loop(&x[a + edge..b - edge], sr) {
                sum += c * (b - a) as f64;
                weight += (b - a) as f64;
            }
        }
        k = end + 1;
    }
    (weight > 0.0).then(|| sum / weight)
}

/// `loop_corr`'s measure over all of `x`: the best correlation and its
/// lag in seconds, or `None` if `x` is too short for the longest lag.
fn best_loop(x: &[f32], sr: f64) -> Option<(f64, f64)> {
    const REF_SR: f64 = 11_025.0;
    const REF_FFT: usize = 2048;
    const MELS: usize = 48;
    let scale = sr / REF_SR;
    let n_fft = (REF_FFT as f64 * scale).round() as usize;
    let hop = n_fft / 2;
    let len = x.len();
    let fps = sr / hop as f64;
    let (min_lag, max_lag) = ((4.0 * fps) as usize, (40.0 * fps) as usize);
    let frames = 1 + len / hop;
    if frames <= max_lag + 1 {
        return None;
    }

    // Centered frames, zero-padded at the ends (librosa's `center=True`).
    let bins = n_fft / 2 + 1;
    let filters = mel_filters(sr, n_fft, MELS, (REF_SR / 2.0).min(sr / 2.0));
    let window = hann(n_fft);
    let fft = FftPlanner::<f32>::new().plan_fft_forward(n_fft);
    let mut buf = vec![Complex::default(); n_fft];
    let mut power = vec![0.0f64; bins];
    let mut spec = vec![[0.0f64; MELS]; frames];
    for (t, column) in spec.iter_mut().enumerate() {
        for (i, (b, &w)) in buf.iter_mut().zip(&window).enumerate() {
            let at = (t * hop + i).checked_sub(n_fft / 2);
            let s = at.and_then(|j| x.get(j)).copied().unwrap_or(0.0);
            *b = Complex::new(s * w, 0.0);
        }
        fft.process(&mut buf);
        for (p, b) in power.iter_mut().zip(&buf) {
            *p = b.norm_sqr() as f64;
        }
        for (m, f) in column.iter_mut().zip(&filters) {
            *m = f.iter().zip(&power).map(|(w, p)| w * p).sum();
        }
    }

    // power_to_db with librosa's floor (1e-10) and 80 dB range.
    let mut top = f64::NEG_INFINITY;
    for v in spec.iter_mut().flatten() {
        *v = 10.0 * v.max(1e-10).log10();
        top = top.max(*v);
    }
    for v in spec.iter_mut().flatten() {
        *v = v.max(top - 80.0);
    }
    for m in 0..MELS {
        let mean = spec.iter().map(|c| c[m]).sum::<f64>() / frames as f64;
        spec.iter_mut().for_each(|c| c[m] -= mean);
    }
    for c in &mut spec {
        let norm = c.iter().map(|v| v * v).sum::<f64>().sqrt() + 1e-9;
        c.iter_mut().for_each(|v| *v /= norm);
    }

    let mut best = (0.0, 0.0);
    for lag in min_lag..max_lag {
        let pairs = spec.iter().zip(&spec[lag..]);
        let corr = pairs
            .map(|(a, b)| a.iter().zip(b).map(|(p, q)| p * q).sum::<f64>())
            .sum::<f64>()
            / (frames - lag) as f64;
        if corr > best.0 {
            best = (corr, lag as f64 / fps);
        }
    }
    Some(best)
}

/// Slaney-style mel scale, librosa's default: linear below 1 kHz,
/// logarithmic above.
fn hz_to_mel(hz: f64) -> f64 {
    let step = 200.0 / 3.0;
    let log_step = 6.4f64.ln() / 27.0;
    if hz < 1000.0 {
        hz / step
    } else {
        1000.0 / step + (hz / 1000.0).ln() / log_step
    }
}

fn mel_to_hz(mel: f64) -> f64 {
    let step = 200.0 / 3.0;
    let log_step = 6.4f64.ln() / 27.0;
    if mel < 1000.0 / step {
        mel * step
    } else {
        1000.0 * (log_step * (mel - 1000.0 / step)).exp()
    }
}

/// Triangular mel filters from 0 Hz to `fmax` with Slaney area
/// normalization (librosa's `filters.mel` defaults).
fn mel_filters(sr: f64, n_fft: usize, n_mels: usize, fmax: f64) -> Vec<Vec<f64>> {
    let bins = n_fft / 2 + 1;
    let fft_hz: Vec<f64> = (0..bins).map(|k| k as f64 * sr / n_fft as f64).collect();
    let top = hz_to_mel(fmax);
    let edges: Vec<f64> = (0..n_mels + 2)
        .map(|i| mel_to_hz(top * i as f64 / (n_mels + 1) as f64))
        .collect();
    (0..n_mels)
        .map(|m| {
            let (lo, mid, hi) = (edges[m], edges[m + 1], edges[m + 2]);
            let norm = 2.0 / (hi - lo);
            fft_hz
                .iter()
                .map(|&f| {
                    let up = (f - lo) / (mid - lo);
                    let down = (hi - f) / (hi - mid);
                    up.min(down).max(0.0) * norm
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f64, sr: f64, seconds: f64, amp: f32) -> Vec<f32> {
        (0..(sr * seconds) as usize)
            .map(|i| amp * (std::f64::consts::TAU * hz * i as f64 / sr).sin() as f32)
            .collect()
    }

    #[test]
    fn audits_a_short_render() {
        let a = audit(Mood::Focus, 1, 20.0, 22_050);
        let values = [a.lufs, a.crest, a.env_p95_p50, a.level_std, a.rolloff99];
        assert!(values.iter().all(|v| v.is_finite()), "{a:?}");
        let round2 = [a.side_mid, a.lr_corr, a.pump, a.flux, a.floor, a.slope];
        assert!(
            round2.iter().chain(&a.octaves).all(|v| v.is_finite()),
            "{a:?}"
        );
        assert!(checks(Mood::Focus, &a)
            .iter()
            .all(|c| c.band.is_some() || c.value.is_some() || c.name.ends_with("whole render")));
        assert!(a.drums_to_music.is_some_and(f64::is_finite));
        assert!(
            a.loop_corr.is_none(),
            "20 s is too short for the loop measure"
        );
        assert!(audit(Mood::Sleep, 1, 5.0, 22_050).drums_to_music.is_none());
    }

    #[test]
    fn a_sine_has_3_db_of_crest_and_no_punch() {
        let x = sine(440.0, 44_100.0, 4.0, 0.5);
        assert!((crest(&x) - 3.01).abs() < 0.05, "{}", crest(&x));
        assert!(envelope_punch(&x, 44_100.0).abs() < 0.1);
        assert!(level_std(&x, 44_100.0) < 0.01);
    }

    #[test]
    fn spectrum_finds_a_sine() {
        let sr = 44_100.0;
        let spec = welch(&sine(1000.0, sr, 4.0, 0.5));
        assert!((centroid(&spec, sr) - 1000.0).abs() < 10.0);
        assert!((rolloff(&spec, sr, 0.99) - 1000.0).abs() < 15.0);
        assert!(band(&spec, sr, 900.0, 1100.0) / spec.iter().sum::<f64>() > 0.99);
    }

    #[test]
    fn level_steps_show_up_as_spread() {
        let sr = 8_000.0;
        let mut x = sine(200.0, sr, 6.0, 0.5);
        x.extend(sine(200.0, sr, 6.0, 0.05));
        // Two windows at each level, 20 dB apart: std is 10 dB.
        assert!((level_std(&x, sr) - 10.0).abs() < 0.1);
    }

    fn white(len: usize, seed: u64) -> Vec<f32> {
        let mut rng = seed;
        (0..len)
            .map(|_| {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                (rng >> 40) as f32 / (1u64 << 24) as f32 - 0.5
            })
            .collect()
    }

    #[test]
    fn white_noise_rises_3_db_an_octave_and_moves() {
        let sr = 22_050.0;
        let x = white((60.0 * sr) as usize, 7);
        let s = slope(&welch_n(&x, 16_384), sr);
        assert!((s - 3.0).abs() < 0.3, "{s}");
        // A steady sine does not change; one that jumps between two
        // pitches every 0.1 s does.
        let tone = sine(440.0, sr, 10.0, 0.5);
        let mut jumping = Vec::new();
        for i in 0..100 {
            let hz = if i % 2 == 0 { 440.0 } else { 660.0 };
            jumping.extend(sine(hz, sr, 0.1, 0.5));
        }
        let (steady, moving) = (flux(&tone, sr), flux(&jumping, sr));
        assert!(steady < 1e-3 && moving > 0.1, "{steady} {moving}");
    }

    #[test]
    fn the_floor_is_the_quiet_part_under_the_median() {
        let sr = 8_000.0;
        // 90% loud, 10% 30 dB quieter.
        let mut x = sine(300.0, sr, 9.0, 0.5);
        x.extend(sine(300.0, sr, 1.0, 0.5 * 10f32.powf(-1.5)));
        assert!((noise_floor(&x, sr) - 30.0).abs() < 0.5);
    }

    #[test]
    fn pump_follows_the_beat() {
        // A tone at full level for the first half of each beat and half
        // level (6 dB down) for the second, at 90 bpm.
        let sr = 22_050.0;
        let beat = 60.0 / 90.0;
        let tone = sine(330.0, sr, 40.0, 0.5);
        let phase = |i: usize| ((i as f64 / sr) / beat).fract() as f32;
        let x: Vec<f32> = tone
            .iter()
            .enumerate()
            .map(|(i, s)| if phase(i) < 0.5 { *s } else { s * 0.5 })
            .collect();
        let hop = pump_hop(sr);
        let phases: Vec<f32> = (1..=x.len() / hop + 1).map(|k| phase(k * hop)).collect();
        let tracks = vec![1; phases.len()];
        let p = pump(&x, &phases, &tracks, sr);
        assert!((4.0..7.0).contains(&p), "{p}");
        assert!(pump(&tone, &phases, &tracks, sr) < 0.5);
    }

    #[test]
    fn bands_place_values() {
        let b = Band::new(-15.0, -9.0);
        assert_eq!((b.place(-20.0), b.place(-12.0), b.place(-3.0)), (-1, 0, 1));
        assert_eq!(Band::at_most(-20.0).text(1), "<= -20.0");
        assert_eq!(Band::at_least(0.047).place(0.03), -1);
    }

    #[test]
    fn a_repeating_pattern_is_loop_like_and_noise_is_not() {
        let sr = 8_000.0;
        let mut rng = 1u64;
        let mut noise = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng >> 40) as f32 / (1u64 << 24) as f32 - 0.5
        };
        let bar: Vec<f32> = (0..(8.0 * sr) as usize).map(|_| noise()).collect();
        let looped: Vec<f32> = bar
            .iter()
            .copied()
            .cycle()
            .take((180.0 * sr) as usize)
            .collect();
        let (corr, lag) = loop_corr(&looped, sr).unwrap();
        assert!(corr > 0.9, "{corr}");
        assert!((lag % 8.0).min(8.0 - lag % 8.0) < 0.2, "{lag}");

        // Per track: two tracks, each one loop of its own; the change
        // between them doesn't count.
        let other: Vec<f32> = (0..(8.0 * sr) as usize).map(|_| noise()).collect();
        let hop = 100;
        let half = (90.0 * sr) as usize / hop * hop;
        let two: Vec<f32> = looped[..half]
            .iter()
            .chain(other.iter().cycle().take(half))
            .copied()
            .collect();
        let tracks: Vec<u64> = (0..two.len() / hop)
            .map(|k| (k * hop >= half) as u64)
            .collect();
        let per_track = loop_corr_tracks(&two, &tracks, hop, sr).unwrap();
        assert!(per_track >= 0.9, "{per_track}");
        let short: Vec<u64> = (0..two.len() / hop)
            .map(|k| (k * hop / (30 * 8000)) as u64)
            .collect();
        assert!(loop_corr_tracks(&two, &short, hop, sr).is_none());

        let fresh: Vec<f32> = (0..(180.0 * sr) as usize).map(|_| noise()).collect();
        assert!(loop_corr(&fresh, sr).unwrap().0 < 0.2);
        assert!(loop_corr(&fresh[..(50.0 * sr) as usize], sr).is_none());
    }
}
