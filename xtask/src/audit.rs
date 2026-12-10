//! `cargo xtask audit`: the mix measurements of docs/RESEARCH.md, computed
//! from a render in memory so they can be tracked between listening passes
//! (docs/PLAN.md, step S0).
//!
//! The metrics follow `tools/analysis/measure.py` and `repeat.py`, which
//! produced the tables in RESEARCH.md. The drum-to-music ratio replaces the
//! harmonic-percussive split there: we have the buses, so no separation is
//! needed.

use ebur128::{EbuR128, Mode};
use endless_lofi_core::{Engine, Mood};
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
}

/// Render `seconds` of `mood` from `seed` at `sr` and measure it.
pub fn audit(mood: Mood, seed: u64, seconds: f32, sr: u32) -> Audit {
    const BLOCK: usize = 4096;
    let mut engine = Engine::new(sr as f32, seed, mood);
    let mut meter = EbuR128::new(2, sr, Mode::I | Mode::TRUE_PEAK).expect("ebur128 meter");
    let frames = (seconds * sr as f32) as usize;
    let mut mid = Vec::with_capacity(frames);
    let mut side = Vec::with_capacity(frames);
    let (mut music_energy, mut drum_energy) = (0.0f64, 0.0f64);
    let mut out = vec![0.0f32; BLOCK * 2];
    let mut music = vec![0.0f32; BLOCK * 2];
    let mut drums = vec![0.0f32; BLOCK * 2];
    let mut left = frames;
    while left > 0 {
        let n = left.min(BLOCK) * 2;
        engine.render_stems(&mut out[..n], &mut music[..n], &mut drums[..n]);
        meter.add_frames_f32(&out[..n]).expect("ebur128 frames");
        music_energy += energy(&music[..n]);
        drum_energy += energy(&drums[..n]);
        for f in out[..n].chunks_exact(2) {
            mid.push((f[0] + f[1]) * 0.5);
            side.push((f[0] - f[1]) * 0.5);
        }
        left -= n / 2;
    }
    let peak = (0..2)
        .map(|ch| meter.true_peak(ch).unwrap_or(0.0))
        .fold(0.0, f64::max);
    let sr = sr as f64;
    let (spec_mid, spec_side) = (welch(&mid), welch(&side));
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
    const N: usize = 8192;
    let window = hann(N);
    let fft = FftPlanner::<f32>::new().plan_fft_forward(N);
    let mut power = vec![0.0f64; N / 2 + 1];
    let mut buf = vec![Complex::default(); N];
    for seg in x.windows(N).step_by(N / 2) {
        let mean = seg.iter().sum::<f32>() / N as f32;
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
    const REF_SR: f64 = 11_025.0;
    const REF_FFT: usize = 2048;
    const MELS: usize = 48;
    let scale = sr / REF_SR;
    let n_fft = (REF_FFT as f64 * scale).round() as usize;
    let hop = n_fft / 2;
    let start = (20.0 * sr) as usize;
    let len = ((150.0 * sr) as usize).min(x.len().saturating_sub(start));
    let fps = sr / hop as f64;
    let (min_lag, max_lag) = ((4.0 * fps) as usize, (40.0 * fps) as usize);
    let frames = 1 + len / hop;
    if frames <= max_lag + 1 {
        return None;
    }
    let x = &x[start..start + len];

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

        let fresh: Vec<f32> = (0..(180.0 * sr) as usize).map(|_| noise()).collect();
        assert!(loop_corr(&fresh, sr).unwrap().0 < 0.2);
        assert!(loop_corr(&fresh[..(50.0 * sr) as usize], sr).is_none());
    }
}
