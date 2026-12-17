//! Developer-only PLAN4 B3 phrase capture and native-tempo playback.

use super::{
    bass_score, drum_score, frames, levels, mix_pitched, render_drums, render_parts, step_time,
    write_matched, write_wav, written_score, Feel, Result, BARS, BPM, RATE,
};
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use serde_json::json;
use std::fs;
use std::path::Path;

type Stereo = [f32; 2];

struct Slice {
    samples: Vec<Stereo>,
    pickup: usize,
    duration: usize,
    half_fade: usize,
}

impl Slice {
    fn playback(&self, frame: usize) -> Stereo {
        let phase = frame % self.duration;
        let head = self.pickup + phase;
        if phase >= self.half_fade && phase < self.duration - self.half_fade {
            return self.samples[head];
        }
        let (incoming, outgoing) = if phase < self.half_fade {
            (head, head + self.duration)
        } else {
            (head - self.duration, head)
        };
        // Linear complementary weights preserve the level of correlated
        // samples. The overlap spans the rest at the two-bar boundary.
        let t = (incoming + self.half_fade - self.pickup) as f32 / (2 * self.half_fade) as f32;
        let a = self.samples[outgoing];
        let b = self.samples[incoming];
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }
}

fn pcm16(sample: f32) -> i16 {
    (sample * 32768.0).round() as i16
}

fn capture_keys(
    keys: &[f32],
    pickup: usize,
    duration: usize,
    release: usize,
) -> Result<Vec<Stereo>> {
    // Capture the second cycle with the surrounding releases in the live part.
    let samples = keys[duration - pickup..2 * duration + release]
        .iter()
        .map(|&x| {
            let frame = [x, x * 0.82];
            if frame.iter().any(|&s| !s.is_finite() || s.abs() >= 1.0) {
                return Err("printed keys exceed the PCM16 range");
            }
            Ok(frame)
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(samples)
}

fn write_print(path: &Path, captured: &[Stereo]) -> Result<()> {
    let mut wav = WavWriter::create(
        path,
        WavSpec {
            channels: 2,
            sample_rate: RATE,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        },
    )?;
    for &sample in captured.iter().flatten() {
        wav.write_sample(pcm16(sample))?;
    }
    wav.finalize()?;
    Ok(())
}

fn read_slice(
    path: &Path,
    downbeat: usize,
    pickup: usize,
    duration: usize,
    release: usize,
    half_fade: usize,
) -> Result<Slice> {
    let mut reader = WavReader::open(path)?;
    let spec = reader.spec();
    if spec.sample_rate != RATE || !matches!(spec.channels, 1 | 2) {
        return Err("use a mono or stereo WAV at 44.1 kHz".into());
    }
    let start = downbeat
        .checked_sub(pickup)
        .ok_or("the marked downbeat needs at least 120 ms of pickup audio")?;
    let count = pickup + duration + release;
    if start > reader.duration() as usize || count > reader.duration() as usize - start {
        return Err("the take needs two full bars at 84 BPM and 750 ms of release audio".into());
    }
    reader.seek(start as u32)?;
    let channels = usize::from(spec.channels);
    let count = count * channels;
    let samples = match spec.sample_format {
        SampleFormat::Float => reader
            .samples::<f32>()
            .take(count)
            .collect::<std::result::Result<Vec<_>, _>>()?,
        SampleFormat::Int => {
            let scale = 2.0_f32.powi(i32::from(spec.bits_per_sample) - 1);
            reader
                .samples::<i32>()
                .take(count)
                .map(|x| x.map(|sample| sample as f32 / scale))
                .collect::<std::result::Result<Vec<_>, _>>()?
        }
    };
    if samples.len() != count || samples.iter().any(|s| !s.is_finite() || s.abs() > 1.0) {
        return Err("invalid samples in the recorded take".into());
    }
    let samples = samples
        .chunks_exact(channels)
        .map(|f| [f[0], f[channels - 1]])
        .collect();
    Ok(Slice {
        samples,
        pickup,
        duration,
        half_fade,
    })
}

fn mono_loss(slice: &Slice) -> f64 {
    let (mut stereo, mut mono) = (0.0, 0.0);
    for i in 0..slice.duration {
        let [l, r] = slice.playback(i).map(f64::from);
        stereo += (l * l + r * r) * 0.5;
        mono += ((l + r) * 0.5).powi(2);
    }
    10.0 * (mono.max(f64::MIN_POSITIVE) / stereo.max(f64::MIN_POSITIVE)).log10()
}

fn click_guide(out: &Path) -> Result<()> {
    // A one-bar count-in, two bars of playing and an unplayed release.
    let samples: Vec<_> = (0..frames(step_time(48) + 1.0))
        .flat_map(|i| {
            let beat = frames(step_time(4));
            let phase = i % beat;
            let x = if i < 12 * beat && phase < frames(0.045) {
                let t = phase as f32 / RATE as f32;
                let hz = if (i / beat) % 4 == 0 { 1400.0 } else { 980.0 };
                0.22 * (std::f32::consts::TAU * hz * t).sin() * (-90.0 * t).exp()
            } else {
                0.0
            };
            [x, x]
        })
        .collect();
    write_wav(out, &samples)
}

pub fn run(args: &[String]) -> Result<()> {
    let (out, recording) = match args {
        [out] => (out, None),
        [out, take, downbeat] => (out, Some((Path::new(take), downbeat.parse::<usize>()?))),
        _ => return Err("cargo xtask work-slice OUT [RECORDED_WAV DOWNBEAT_FRAME]".into()),
    };
    let out = Path::new(out);
    let duration = frames(step_time(32));
    let pickup = frames(0.120);
    let release = frames(0.750);
    let half_fade = frames(0.012);
    let period = duration * (BARS / 2);
    let drums = drum_score(Feel::Template)?;
    let (kick, snare) = render_drums(&drums, duration)?;
    let (notes, bass_notes) = written_score(bass_score(&drums, duration), duration);
    let [bass, keys, lead] = render_parts(&notes, &bass_notes, period);
    let captured = capture_keys(&keys, pickup, duration, release)?;
    let recorded = recording
        .map(|(path, beat)| read_slice(path, beat, pickup, duration, release, half_fade))
        .transpose()?;
    fs::create_dir(out)?;
    let print_path = out.join("keys-print.wav");
    write_print(&print_path, &captured)?;
    let print = read_slice(&print_path, pickup, pickup, duration, release, half_fade)?;
    let render = |keys_at: &dyn Fn(usize) -> Stereo| {
        mix_pitched(period, &kick, &snare, &bass, |i| {
            let [l, r] = keys_at(i);
            [l + lead[i] * 0.82, r + lead[i]]
        })
    };
    let live_keys = |i| [keys[i], keys[i] * 0.82];
    let [live_dry, live] = render(&live_keys);
    let [_, printed] = render(&|i| print.playback(i));
    let mut clips = vec![("live", live), ("printed", printed)];

    // Match the recorded keys at the stem before adding the shared backing.
    // The global playback gain cannot compensate for a different keys/drums ratio.
    let recorded_info = if let (Some(take), Some((path, downbeat))) = (&recorded, recording) {
        let take_audio: Vec<_> = (0..duration).flat_map(|i| take.playback(i)).collect();
        let live_audio: Vec<_> = (0..duration).flat_map(live_keys).collect();
        let gain_db = levels(&live_audio)?.0 - levels(&take_audio)?.0;
        let gain = 10.0_f64.powf(gain_db / 20.0) as f32;
        let [_, mix] = render(&|i| take.playback(i).map(|x| x * gain));
        clips.push(("recorded", mix));
        Some(json!({
            "source": path.file_name().and_then(|n| n.to_str()),
            "source_downbeat_frame": downbeat,
            "slice_sha256": crate::listening::sha256(&take.samples.iter().flatten()
                .flat_map(|s| s.to_le_bytes()).collect::<Vec<_>>())?,
            "keys_gain_db": gain_db,
            "mono_fold_change_db": mono_loss(take),
        }))
    } else {
        None
    };
    let max_print_error = keys
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            let [l, r] = print.playback(i);
            (l - x).abs().max((r - x * 0.82).abs())
        })
        .fold(0.0, f32::max);
    if max_print_error > 1.0 / 32768.0 {
        return Err("printed phrase differs from live keys by more than one PCM16 step".into());
    }

    click_guide(&out.join("recording-guide.wav"))?;
    let (target, report) = write_matched(out, &mut clips)?;
    let live_report = &report[0];
    let gain =
        10.0_f64.powf(live_report["gain_db"].as_f64().ok_or("missing live gain")? / 20.0) as f32;
    // This diagnostic keeps the live mix's gain for a direct dry/produced comparison.
    let live_dry: Vec<_> = live_dry.into_iter().map(|x| x * gain).collect();
    write_wav(&out.join("live-dry.wav"), &live_dry)?;

    let manifest = json!({
        "schema": 1,
        "bpm": BPM,
        "root": "D",
        "chords": ["Dm9", "G13/D"],
        "allowed_transposition_semitones": [0, 0],
        "sample_rate_hz": RATE,
        "loop_frames": duration,
        "slice_frames": print.samples.len(),
        "pickup_frames": pickup,
        "release_frames": release,
        "seam_fade_frames": 2 * half_fade,
        "audition_frames": period,
        "printed_pcm_bits": 16,
        "printed_pcm_bytes": print.samples.len() * 4,
        "printed_max_sample_error": max_print_error,
        "printed_mono_fold_change_db": mono_loss(&print),
        "recorded": recorded_info,
        "target_lufs": target,
        "clips": report,
    });
    fs::write(
        out.join("work-slice.json"),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    println!(
        "{}: {} eight-bar Work auditions at {BPM} BPM, {target:.2} LUFS",
        out.display(),
        clips.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slice_retrigger_crossfades_across_the_downbeat() {
        let mut samples = vec![[0.0; 2]; 20];
        samples[12..].fill([1.0; 2]);
        let slice = Slice {
            samples,
            pickup: 4,
            duration: 12,
            half_fade: 2,
        };
        // An outgoing release and a following pickup share a complementary
        // fade. The boundary neither doubles nor hard-cuts the source.
        let frames: Vec<_> = (9..15).map(|i| slice.playback(i)[0]).collect();
        assert_eq!(frames, [1.0, 1.0, 0.75, 0.50, 0.25, 0.0]);
        assert_eq!(slice.playback(12), slice.playback(24));
    }

    #[test]
    fn recorded_take_rejects_missing_handles_and_imports_mono_at_native_clock() {
        let path = std::env::temp_dir().join(format!("lofi-slice-{}.wav", std::process::id()));
        let mut writer = WavWriter::create(
            &path,
            WavSpec {
                channels: 1,
                sample_rate: RATE,
                bits_per_sample: 16,
                sample_format: SampleFormat::Int,
            },
        )
        .unwrap();
        for n in 0i16..20 {
            writer.write_sample(n).unwrap();
        }
        writer.finalize().unwrap();
        assert!(read_slice(&path, 3, 4, 12, 4, 2).is_err());
        assert!(read_slice(&path, 5, 4, 12, 4, 2).is_err());
        let take = read_slice(&path, 4, 4, 12, 4, 2).unwrap();
        assert_eq!(take.samples[4], [4.0 / 32768.0; 2]);
        assert_eq!(take.samples.len(), 20);
        fs::remove_file(path).unwrap();
    }
}
