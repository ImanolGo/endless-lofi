//! Render endless-lofi to a WAV file without any audio device.
//!
//! cargo run --release --example render_wav -- focus 120 out.wav [seed]

use endless_lofi_core::drums::Lane;
use endless_lofi_core::fx::Texture;
use endless_lofi_core::{Engine, Mood, SampleBank};
use std::fs::File;
use std::io::{BufWriter, Write};

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mood = args
        .get(1)
        .and_then(|s| Mood::from_name(s))
        .unwrap_or(Mood::Focus);
    let seconds: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(60);
    let path = args
        .get(3)
        .cloned()
        .unwrap_or_else(|| format!("endless-lofi-{}.wav", mood.name()));
    let seed: u64 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1);

    let sr = 44_100u32;
    let mut engine = Engine::new(sr as f32, seed, mood);
    // The embedded drum kits. Set ENDLESS_LOFI_808=1 to hear the 808 voices
    // instead, for A/B.
    if std::env::var_os("ENDLESS_LOFI_808").is_none() {
        engine.load_samples(drum_bank());
    }
    let frames = sr * seconds;
    let mut w = BufWriter::new(File::create(&path)?);
    write_header(&mut w, sr, frames)?;

    let mut buf = vec![0.0f32; 1024 * 2];
    let mut written = 0;
    // Timeline for listening notes: when each track starts, and its solos.
    let mut seen_track = 0;
    let mut seen_prog = "";
    let mut seen_drums = "";
    let mut in_solo = false;
    while written < frames {
        let st = engine.status();
        let t = written / sr;
        let at = format!("{:2}:{:02}", t / 60, t % 60);
        if st.track != seen_track {
            seen_track = st.track;
            seen_prog = st.progression;
            seen_drums = st.drums;
            let rate = if st.harmonic_rhythm > 1 {
                " (slow)"
            } else {
                ""
            };
            eprintln!(
                "  {at} track {}: {}{rate}, {} bpm, key {}, {}, drums: {}, voicing: {}, bass: {}",
                st.track,
                st.progression,
                st.bpm,
                st.key,
                st.arrangement,
                st.drums,
                st.voicing,
                st.bass
            );
            if st.drums != "none" {
                eprintln!("         drums: {} kit", engine.drum_kit());
            }
            eprintln!(
                "         kit: kick {:.0} Hz, crunch {:.2} · sidechain {:.1} dB, {:.0} ms · reverb {:.2} s",
                st.kick_hz,
                st.crunch,
                st.duck_db,
                st.duck_release * 1000.0,
                st.reverb_s
            );
            if st.drums != "none" {
                eprintln!(
                    "         feel: hats {:.0}% swing, snare {:+.0} ms, bass {:+.0} ms",
                    st.hat_swing * 100.0,
                    st.snare_ms,
                    st.bass_ms
                );
            }
            let [keys, lead, counter, pad, bass] = st.instruments;
            eprintln!(
                "         keys {keys} · lead {lead} · counter {counter} · pad {pad} · bass {bass}"
            );
        } else if st.progression != seen_prog {
            seen_prog = st.progression;
            eprintln!("  {at}   progression: {}", st.progression);
        }
        if st.drums != seen_drums {
            seen_drums = st.drums;
            eprintln!("  {at}   drums: {}", st.drums);
        }
        if (st.melody == "solo") != in_solo {
            in_solo = !in_solo;
            eprintln!("  {at}   solo {}", if in_solo { "starts" } else { "ends" });
        }
        let n = (frames - written).min(1024) as usize;
        engine.render(&mut buf[..n * 2]);
        for &s in &buf[..n * 2] {
            let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
            w.write_all(&v.to_le_bytes())?;
        }
        written += n as u32;
    }
    let st = engine.status();
    eprintln!(
        "wrote {path}: {seconds}s of {} (last track: {} bpm, key {}, {}, {}, {})",
        mood.name(),
        st.bpm,
        st.key,
        st.progression,
        st.arrangement,
        st.comping
    );
    let [keys, lead, counter, pad, bass] = st.instruments;
    eprintln!("  keys {keys} · lead {lead} · counter {counter} · pad {pad} · bass {bass}");
    let textures: Vec<String> = Texture::ALL
        .iter()
        .zip(st.textures)
        .filter(|(_, level)| *level > 0.0)
        .map(|(t, level)| format!("{} {level:.2}", t.name()))
        .collect();
    eprintln!(
        "  textures: {}",
        if textures.is_empty() {
            "none".into()
        } else {
            textures.join(", ")
        }
    );
    Ok(())
}

/// The embedded kits as a sample bank (as `endless_lofi_assets::drum_bank`
/// does with its `engine` feature).
fn drum_bank() -> SampleBank {
    let mut bank = SampleBank::new();
    for kit in endless_lofi_assets::default_drums() {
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

fn write_header(w: &mut impl Write, sr: u32, frames: u32) -> std::io::Result<()> {
    let data_len = frames * 4;
    w.write_all(b"RIFF")?;
    w.write_all(&(36 + data_len).to_le_bytes())?;
    w.write_all(b"WAVEfmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?; // PCM
    w.write_all(&2u16.to_le_bytes())?; // stereo
    w.write_all(&sr.to_le_bytes())?;
    w.write_all(&(sr * 4).to_le_bytes())?;
    w.write_all(&4u16.to_le_bytes())?;
    w.write_all(&16u16.to_le_bytes())?;
    w.write_all(b"data")?;
    w.write_all(&data_len.to_le_bytes())?;
    Ok(())
}
