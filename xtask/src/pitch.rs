//! PLAN4 A1. Compare decoded roots with dry, unmodulated sampler playback.

use crate::instruments::parse_sfz;
use endless_lofi_assets::{add_instruments, Instrument, Zone, KEYS};
use endless_lofi_core::sampler::to_pcm;
use endless_lofi_core::synth::{Bus, Kind, Voice};
use endless_lofi_core::SampleBank;
use hound::{SampleFormat, WavSpec, WavWriter};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::Serialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::TAU;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::Path;

pub const USAGE: &str = "cargo xtask pitch-bench OUT [--instrument NAME] [--source-up SEMITONES]";

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const RATES: [u32; 2] = [44_100, 48_000];
const WINDOWS_MS: [(u32, u32); 3] = [(100, 400), (400, 700), (700, 1000)];
const SEARCH_CENTS: f64 = 100.0;
const STABLE_SPREAD: f64 = 5.0;
const SUSTAIN_FLAG: f64 = 5.0;
const JUMP_FLAG: f64 = 10.0;

#[derive(Clone, Copy, Debug, Default, Serialize)]
struct Window {
    rms_dbfs: Option<f64>,
    cents: Option<f64>,
    peak_share: Option<f64>,
    periodicity: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
struct Estimate {
    windows: [Window; 3],
    median_cents: Option<f64>,
    spread_cents: Option<f64>,
    accepted_windows: usize,
    stable: bool,
}

impl Estimate {
    fn stable_cents(&self) -> Option<f64> {
        self.median_cents.filter(|_| self.stable)
    }
}

fn hz(midi: f64) -> f64 {
    440.0 * 2f64.powf((midi - 69.0) / 12.0)
}

fn cents(ratio: f64) -> f64 {
    1200.0 * ratio.log2()
}

struct Meter {
    fft: FftPlanner<f64>,
}

impl Meter {
    fn new() -> Self {
        Self {
            fft: FftPlanner::new(),
        }
    }

    fn estimate(&mut self, data: &[f32], rate: u32, expected: f64) -> Estimate {
        let windows = WINDOWS_MS.map(|(start, end)| {
            let frame = |ms| (u64::from(rate) * u64::from(ms) / 1000) as usize;
            data.get(frame(start)..frame(end))
                .map_or_else(Window::default, |x| {
                    self.window(x, f64::from(rate), expected)
                })
        });
        let mut valid: Vec<_> = windows.iter().filter_map(|w| w.cents).collect();
        valid.sort_by(f64::total_cmp);
        let n = valid.len();
        let median = (n > 0).then(|| (valid[(n - 1) / 2] + valid[n / 2]) * 0.5);
        let spread = (n > 1).then(|| valid[n - 1] - valid[0]);
        Estimate {
            windows,
            median_cents: median,
            spread_cents: spread,
            accepted_windows: n,
            stable: spread.is_some_and(|x| x <= STABLE_SPREAD),
        }
    }

    fn window(&mut self, data: &[f32], rate: f64, expected: f64) -> Window {
        let n = data.len();
        let mean = data.iter().map(|&x| f64::from(x)).sum::<f64>() / n as f64;
        let energy = data
            .iter()
            .map(|&x| (f64::from(x) - mean).powi(2))
            .sum::<f64>()
            / n as f64;
        let rms = 10.0 * energy.log10();
        let mut out = Window {
            rms_dbfs: rms.is_finite().then_some(rms),
            ..Window::default()
        };
        // Require an audible floor and enough cycles to separate a peak from an attack.
        if rms < -65.0 || expected * (n as f64) / rate < 6.0 || expected > rate * 0.45 {
            return out;
        }
        let count = n.next_power_of_two() * 4;
        let mut bins = vec![Complex::default(); count];
        for (i, (&x, bin)) in data.iter().zip(&mut bins).enumerate() {
            let hann = 0.5 - 0.5 * (TAU * i as f64 / (n - 1) as f64).cos();
            bin.re = (f64::from(x) - mean) * hann;
        }
        self.fft.plan_fft_forward(count).process(&mut bins);
        let max_bin = count / 2;
        let scale = count as f64 / rate;
        let span = 2f64.powf(SEARCH_CENTS / 1200.0);
        let lo = ((expected / span * scale).floor() as usize).max(1);
        let hi = ((expected * span * scale).ceil() as usize).min(max_bin - 1);
        let mag = |i: usize| bins[i].norm_sqr();
        let Some(peak) = (lo..=hi).max_by(|&a, &b| mag(a).total_cmp(&mag(b))) else {
            return out;
        };
        let largest = (1..max_bin).map(mag).fold(0.0, f64::max);
        let share = (mag(peak) / largest).sqrt();
        out.peak_share = share.is_finite().then_some(share);
        if peak == lo || peak == hi || share < 0.1 || largest == 0.0 {
            return out;
        }
        let [left, middle, right] = [peak - 1, peak, peak + 1].map(|i| mag(i).max(1e-30).ln());
        let delta = 0.5 * (left - right) / (left - 2.0 * middle + right);
        let measured = (peak as f64 + delta.clamp(-0.5, 0.5)) / scale;
        let error = cents(measured / expected);
        if !error.is_finite() || error.abs() > SEARCH_CENTS {
            return out;
        }

        // A peak alone can come from an attack or a partial. Check that the
        // signal repeats at the returned period in the same window.
        let period = rate / measured;
        let lag = period.floor() as usize;
        let frac = period - lag as f64;
        let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
        for i in 0..n - lag - 1 {
            let a = f64::from(data[i]) - mean;
            let y = f64::from(data[i + lag]);
            let z = f64::from(data[i + lag + 1]);
            let b = y + (z - y) * frac - mean;
            ab += a * b;
            aa += a * a;
            bb += b * b;
        }
        let periodicity = ab / (aa * bb).sqrt();
        out.periodicity = periodicity.is_finite().then_some(periodicity);
        if periodicity >= 0.75 {
            out.cents = Some(error);
        }
        out
    }
}

#[derive(Clone, Copy, Serialize)]
struct Pick {
    note: u8,
    velocity: u8,
    zone: usize,
}

#[derive(Serialize)]
struct Jump {
    boundary: &'static str,
    rate: u32,
    between: [Pick; 2],
    cents: f64,
}

fn targets(zones: &[Zone], layers: &[u8], up: u8) -> (BTreeSet<u8>, BTreeSet<u8>) {
    let keys = zones
        .iter()
        .flat_map(|z| {
            let middle = z.lo + (z.hi - z.lo) / 2;
            [
                z.lo.saturating_sub(1),
                z.lo,
                middle,
                z.hi,
                z.hi.saturating_add(1).min(127),
            ]
        })
        .filter_map(|from| from.checked_sub(up))
        .collect();
    let velocities = [1, 127]
        .into_iter()
        .chain(layers.iter().flat_map(|&v| [v.saturating_sub(1), v]))
        .filter(|&velocity| velocity > 0)
        .collect();
    (keys, velocities)
}

fn bank(instrument: &Instrument) -> SampleBank {
    let mut bank = SampleBank::new();
    add_instruments(&mut bank, vec![instrument.clone()]);
    bank
}

fn playback(bank: &SampleBank, rate: u32, pick: Pick, up: u8, target: u8) -> Vec<f32> {
    let (zone, buffer) = bank
        .probe_note(
            0,
            f32::from(pick.note) + f32::from(up),
            f32::from(pick.velocity) / 127.0,
        )
        .expect("the bench only plays probed zones");
    assert_eq!(zone, pick.zone);
    let kind = Kind::recorded_note(
        bank.zones(0)[zone].buffer,
        buffer.rate,
        rate as f32,
        f32::from(target) - bank.zones(0)[zone].root,
        bank.instrument(0).release_s,
    );
    // Velocity selected the zone above. Unity velocity and gain keep quiet
    // layers measurable without changing the samples' pitch.
    let mut voice = Voice::new(
        kind,
        Bus::Keys,
        hz(f64::from(target)) as f32,
        1.0,
        0,
        rate as i64,
        0.0,
        1.0,
        1,
    );
    let mut frames = Vec::with_capacity(rate as usize);
    for _ in 0..rate {
        let sample = voice.tick_sample(rate as f32, &buffer.data);
        if voice.is_done() {
            break;
        }
        frames.push(sample);
    }
    frames
}

fn sine(rate: u32, hz: f64) -> Vec<f32> {
    (0..rate)
        .map(|i| (0.6 * (TAU * hz * f64::from(i) / f64::from(rate)).sin()) as f32)
        .collect()
}

fn controls(meter: &mut Meter) -> Result<serde_json::Value> {
    let note = 57;
    let rate = 24_000;
    let expected = hz(f64::from(note));
    let samples = sine(rate, expected);
    let qoa = endless_lofi_assets::qoa::encode(&to_pcm(&samples), rate);
    let (decoded, decoded_rate) = endless_lofi_assets::qoa::decode(&qoa)
        .map_err(|e| format!("QOA control could not decode: {e:?}"))?;
    if decoded_rate != rate {
        return Err("QOA changed the control sample rate".into());
    }
    let raw_pcm = meter.estimate(&samples, rate, expected);
    let decoded_qoa = meter.estimate(&decoded, rate, expected);
    let mut report = Vec::new();
    for tune in [0, -25, 18] {
        let spec = format!("<region> key={note} tune={tune} sample=tone.wav");
        let regions = parse_sfz(&spec)?;
        let root_cents = regions[0].root_cents();
        let bank = bank(&Instrument {
            name: "sine control".into(),
            replaces: "e-piano".into(),
            rate,
            release_ms: 100,
            layers: vec![1],
            levels: vec![],
            samples: vec![decoded.clone()],
            zones: vec![Zone {
                lo: note,
                hi: note,
                layer: 0,
                sample: 0,
                root_cents,
                gain_db: 0.0,
            }],
        });
        let by_tag = meter.estimate(&decoded, rate, hz(f64::from(root_cents) / 100.0));
        check_control(&by_tag, f64::from(tune))?;
        let pick = Pick {
            note,
            velocity: 127,
            zone: 0,
        };
        for rate in RATES {
            let played = meter.estimate(&playback(&bank, rate, pick, 0, note), rate, expected);
            check_control(&played, f64::from(tune))?;
            report.push(json!({"sfz_tune": tune, "root_cents": root_cents, "rate": rate, "decoded_against_tag": by_tag, "playback": played}));
        }
    }
    check_control(&raw_pcm, 0.0)?;
    check_control(&decoded_qoa, 0.0)?;
    Ok(
        json!({"sine_midi": note, "source_rate": rate, "raw": raw_pcm, "qoa": decoded_qoa, "cases": report}),
    )
}

fn check_control(estimate: &Estimate, expected: f64) -> Result<()> {
    match estimate.stable_cents() {
        Some(got) if (got - expected).abs() <= 0.5 => Ok(()),
        got => Err(format!("sine control expected {expected:.1} cents, measured {got:?}").into()),
    }
}

fn write_excerpt(path: &Path, mut audio: Vec<f32>, rate: u32) -> Result<()> {
    let spec = WavSpec {
        channels: 1,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: SampleFormat::Float,
    };
    let mut wav = WavWriter::create(path, spec)?;
    let len = audio.len();
    let rms = (audio.iter().map(|x| x * x).sum::<f32>() / len as f32).sqrt();
    let peak = audio.iter().map(|x| x.abs()).fold(0.0f32, f32::max);
    let gain = (0.125 / rms).min(0.85 / peak);
    let fade = (rate / 100) as usize;
    for (i, x) in audio.iter_mut().enumerate() {
        let edge = (i.min(len - 1 - i).min(fade) as f32) / fade as f32;
        wav.write_sample(*x * gain * edge)?;
    }
    for _ in len..rate as usize {
        wav.write_sample(0.0f32)?;
    }
    wav.finalize()?;
    Ok(())
}

fn inspect(
    meter: &mut Meter,
    instrument: &Instrument,
    up: u8,
    out: &Path,
) -> Result<serde_json::Value> {
    let bank = bank(instrument);
    let decoded: Vec<_> = instrument.zones.iter().enumerate().map(|(zone, z)| {
        let estimate = meter.estimate(&instrument.samples[z.sample as usize], instrument.rate, hz(f64::from(z.root_cents) / 100.0));
        json!({"zone": zone, "lo": z.lo, "hi": z.hi, "layer": z.layer, "sample": z.sample, "root_cents": z.root_cents, "estimate": estimate})
    }).collect();
    let (keys, velocities) = targets(&instrument.zones, &instrument.layers, up);
    let mut picks = BTreeMap::new();
    let mut played = BTreeMap::new();
    for note in keys {
        for &velocity in &velocities {
            let Some((zone, _)) = bank.probe_note(
                0,
                f32::from(note) + f32::from(up),
                f32::from(velocity) / 127.0,
            ) else {
                continue;
            };
            let pick = Pick {
                note,
                velocity,
                zone,
            };
            picks.insert((note, velocity), pick);
            // Once the key/velocity lookup has picked a zone, another
            // velocity in the same zone has the same unmodulated pitch.
            played.entry((note, zone)).or_insert_with(|| {
                RATES.map(|rate| {
                    meter.estimate(
                        &playback(&bank, rate, pick, up, note),
                        rate,
                        hz(f64::from(note)),
                    )
                })
            });
        }
    }
    let mut jumps = Vec::new();
    let mut max_error: Option<(Pick, f64)> = None;
    for (&(note, vel), &pick) in &picks {
        for (index, rate) in RATES.into_iter().enumerate() {
            let Some(first) = played[&(note, pick.zone)][index].stable_cents() else {
                continue;
            };
            if index == 0
                && first.abs() > SUSTAIN_FLAG
                && max_error.map_or(true, |(_, x)| first.abs() > x.abs())
            {
                max_error = Some((pick, first));
            }
            for (boundary, next) in [("key", (note + 1, vel)), ("velocity", (note, vel + 1))] {
                let Some(&next) = picks.get(&next).filter(|p| p.zone != pick.zone) else {
                    continue;
                };
                if let Some(second) = played[&(next.note, next.zone)][index].stable_cents() {
                    let change = second - first;
                    if change.abs() > JUMP_FLAG {
                        jumps.push(Jump {
                            boundary,
                            rate,
                            between: [pick, next],
                            cents: change,
                        });
                    }
                }
            }
        }
    }
    let slug = instrument.name.replace(' ', "-");
    let path = out.join(&slug);
    let worst_jump = jumps
        .iter()
        .filter(|j| j.rate == RATES[0])
        .max_by(|a, b| a.cents.abs().total_cmp(&b.cents.abs()));
    if max_error.is_some() || worst_jump.is_some() {
        fs::create_dir(&path)?;
    }
    if let Some((pick, _)) = max_error {
        let rate = RATES[0];
        write_excerpt(
            &path.join("sustain.wav"),
            playback(&bank, rate, pick, up, pick.note),
            rate,
        )?;
        write_excerpt(
            &path.join("reference.wav"),
            sine(rate, hz(f64::from(pick.note))),
            rate,
        )?;
    }
    if let Some(j) = worst_jump {
        let [a, b] = j.between;
        for (name, pick) in [("zone-a.wav", a), ("zone-b.wav", b)] {
            write_excerpt(
                &path.join(name),
                playback(&bank, j.rate, pick, up, a.note),
                j.rate,
            )?;
        }
    }
    let playback: Vec<_> = played
        .iter()
        .map(|(&(note, zone), estimates)| {
            json!({
                "note": note, "zone": zone,
                "semitones": f32::from(note) - bank.zones(0)[zone].root,
                "estimates": estimates,
                "sustain_flags": estimates.each_ref().map(|estimate| {
                    estimate.stable_cents().is_some_and(|x| x.abs() > SUSTAIN_FLAG)
                }),
            })
        })
        .collect();
    let pick_list: Vec<_> = picks.values().collect();
    println!(
        "{}: {} source zones, {} played notes/zone pairs, {} flagged boundary comparisons",
        instrument.name,
        decoded.len(),
        playback.len(),
        jumps.len()
    );
    Ok(json!({
        "name": instrument.name, "source_rate": instrument.rate,
        "decoded": decoded, "picks": pick_list, "playback": playback,
        "jumps": jumps, "review_sustain": max_error, "review_jump": worst_jump,
    }))
}

pub fn run(args: &[String]) -> Result<()> {
    if args == ["--help"] {
        println!("{USAGE}");
        return Ok(());
    }
    let [out, flags @ ..] = args else {
        return Err("choose an output directory".into());
    };
    let mut only = None;
    let mut up = 0u8;
    let mut flags = flags.chunks_exact(2);
    for pair in &mut flags {
        match pair[0].as_str() {
            "--instrument" => only = Some(pair[1].as_str()),
            "--source-up" => up = pair[1].parse()?,
            _ => return Err(format!("unknown option {}", pair[0]).into()),
        }
    }
    if !flags.remainder().is_empty() || up > 12 {
        return Err("options need values and source-up must be 0–12 semitones".into());
    }
    let instruments: Vec<_> = endless_lofi_assets::default_instruments()
        .into_iter()
        .filter(|i| !i.zones.is_empty() && only.map_or(true, |name| i.name == name))
        .collect();
    if instruments.is_empty() {
        return Err("no mapped instruments matched".into());
    }
    let mut meter = Meter::new();
    let controls = controls(&mut meter)?;
    let bank_sha = crate::listening::sha256(KEYS)?;
    let out = Path::new(out);
    fs::create_dir(out)?;
    let results = instruments
        .iter()
        .map(|i| inspect(&mut meter, i, up, out))
        .collect::<Result<Vec<_>>>()?;
    let report = json!({
        "schema": 1, "keys_sha256": bank_sha, "source_up": up, "playback_rates": RATES,
        "windows_ms": WINDOWS_MS, "controls": controls, "instruments": results,
    });
    let mut file = BufWriter::new(fs::File::create(out.join("pitch.json"))?);
    serde_json::to_writer(&mut file, &report)?;
    writeln!(file)?;
    file.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_controls_survive_codec_and_sampler() {
        controls(&mut Meter::new()).unwrap();
    }

    #[test]
    fn adjacent_picks_cover_key_and_velocity_switches() {
        let zone = |lo, hi, layer, sample| Zone {
            lo,
            hi,
            layer,
            sample,
            root_cents: 5_700,
            gain_db: 0.0,
        };
        let zones = vec![zone(55, 59, 0, 0), zone(55, 59, 1, 1), zone(60, 64, 0, 2)];
        let layers = vec![1, 64];
        let (notes, velocities) = targets(&zones, &layers, 4);
        assert!(notes.contains(&55) && notes.contains(&56));
        assert!(velocities.contains(&63) && velocities.contains(&64));
        let bank = bank(&Instrument {
            name: "test".into(),
            replaces: "e-piano".into(),
            rate: 24_000,
            release_ms: 100,
            layers,
            levels: vec![],
            samples: vec![vec![0.1; 16]; 3],
            zones,
        });
        let picked = |note: u8, velocity: u8| {
            bank.probe_note(0, f32::from(note + 4), f32::from(velocity) / 127.0)
                .unwrap()
                .0
        };
        assert_eq!([picked(55, 63), picked(55, 64), picked(56, 64)], [0, 1, 2]);
    }

    #[test]
    fn silence_and_an_octave_miss_stay_unmeasured() {
        let rate = 24_000;
        let mut meter = Meter::new();
        for signal in [vec![0.0; rate as usize], sine(rate, 440.0)] {
            let estimate = meter.estimate(&signal, rate, 220.0);
            assert!(estimate.median_cents.is_none());
            assert!(!estimate.stable);
        }
    }
}
