//! Render endless-lofi to a WAV file without any audio device.
//!
//! cargo run --release --example render_wav -- focus 120 out.wav [seed]

use endless_lofi_core::drums::Lane;
use endless_lofi_core::fx::Texture;
use endless_lofi_core::sampler::to_pcm;
use endless_lofi_core::synth::Inst;
use endless_lofi_core::{Command, Engine, Mood, ReplayVersion, SampleBank};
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
    let version = match std::env::var("ENDLESS_LOFI_REPLAY_VERSION") {
        Ok(raw) => raw
            .parse()
            .ok()
            .and_then(ReplayVersion::from_number)
            .expect("ENDLESS_LOFI_REPLAY_VERSION: known version"),
        Err(_) => ReplayVersion::CURRENT,
    };
    let mut engine = Engine::new_versioned(sr as f32, seed, mood, version);
    #[cfg(feature = "listening")]
    if std::env::var_os("ENDLESS_LOFI_WORK_ARRIVAL_STUDY").is_some() {
        engine.enable_work_arrival_study();
    }
    #[cfg(feature = "listening")]
    if std::env::var_os("ENDLESS_LOFI_FOCUS_JOIN_STUDY").is_some() {
        engine.enable_focus_join_study();
    }
    // The embedded drum kits and instruments. Set ENDLESS_LOFI_808=1 to
    // hear the synthesized voices instead (no samples at all), and
    // ENDLESS_LOFI_KEYS to force the e-piano one way on every track: synth,
    // sampled (each track's pick), or an instrument's name (only that one
    // loaded, such as "upright piano"). The music is the same every way,
    // for A/B. ENDLESS_LOFI_DROP=<name> leaves that instrument out (such
    // as "tenor sax": its tracks play the synth it stands in for).
    let keys = std::env::var("ENDLESS_LOFI_KEYS").ok();
    if std::env::var_os("ENDLESS_LOFI_808").is_none() {
        let only = keys
            .as_deref()
            .filter(|k| !matches!(*k, "synth" | "sampled"));
        engine.load_samples(bank(only));
    }
    match keys.as_deref() {
        None => {}
        Some("synth") => engine.force_sampled(Some(false)),
        Some(_) => engine.force_sampled(Some(true)),
    }
    // ENDLESS_LOFI_RESAMPLE=<semitones> "resamples" the sampled keys part by
    // that much on every track (0: never), for A/B.
    if let Ok(up) = std::env::var("ENDLESS_LOFI_RESAMPLE") {
        engine.force_resample(Some(up.parse().expect("ENDLESS_LOFI_RESAMPLE: semitones")));
    }
    // ENDLESS_LOFI_KIT=<name> plays that sampled kit on every track (such
    // as "virtuosity"), for A/B; the music is the same.
    if let Ok(kit) = std::env::var("ENDLESS_LOFI_KIT") {
        assert!(
            engine.force_kit(Some(&kit)),
            "ENDLESS_LOFI_KIT: no kit {kit}"
        );
    }
    // ENDLESS_LOFI_PERC=<part> plays that hand-percussion part on every
    // track (such as "tumbao"), or none with "off", for A/B; the rest of
    // the music is the same.
    if let Ok(part) = std::env::var("ENDLESS_LOFI_PERC") {
        assert!(
            engine.force_percussion(Some(&part)),
            "ENDLESS_LOFI_PERC: no part {part}"
        );
    }
    // ENDLESS_LOFI_GROOVE=off plays the drums with the hand-written feel
    // alone, without the drummers' templates, for A/B.
    if std::env::var("ENDLESS_LOFI_GROOVE").as_deref() == Ok("off") {
        engine.force_groove(Some(false));
    }
    // ENDLESS_LOFI_TEXTURES=rain=1,hiss=0.8 pins texture levels, as the
    // sliders do, to hear them on every track.
    if let Ok(spec) = std::env::var("ENDLESS_LOFI_TEXTURES") {
        for kv in spec.split(',').filter(|kv| !kv.is_empty()) {
            let (k, v) = kv
                .split_once('=')
                .expect("ENDLESS_LOFI_TEXTURES: name=level");
            let t = Texture::from_name(k).expect("ENDLESS_LOFI_TEXTURES: rain, hiss or room");
            engine.set_texture(t, Some(v.parse().expect("ENDLESS_LOFI_TEXTURES: a level")));
        }
    }
    // ENDLESS_LOFI_PLACE=room|train|beach|rooftop: whose sound the room
    // tone is, as a scene the user picked; otherwise the mood's place.
    if let Ok(name) = std::env::var("ENDLESS_LOFI_PLACE") {
        let place = endless_lofi_core::fx::Place::ALL
            .into_iter()
            .find(|p| format!("{p:?}").eq_ignore_ascii_case(&name))
            .expect("ENDLESS_LOFI_PLACE: room, train, beach or rooftop");
        engine.set_place(Some(place));
    }
    eprintln!("  place: {:?} ({})", engine.place(), engine.place().sound());
    let frames = sr * seconds;
    let mut w = BufWriter::new(File::create(&path)?);
    write_header(&mut w, sr, frames)?;

    // ENDLESS_LOFI_AT="40:relax,80:skip,120:seed=7" changes the mood,
    // skips or takes a new seed at those seconds, as a listener would, to
    // hear the switches.
    let mut events: Vec<(u32, Command)> = std::env::var("ENDLESS_LOFI_AT")
        .unwrap_or_default()
        .split(',')
        .filter(|e| !e.is_empty())
        .map(|e| {
            let (at, what) = e.split_once(':').expect("ENDLESS_LOFI_AT: <s>:<what>");
            let at: u32 = at.parse().expect("ENDLESS_LOFI_AT: seconds");
            let command = match what {
                "skip" => Command::Skip,
                _ if what.starts_with("seed=") => {
                    Command::SetSeed(what[5..].parse().expect("ENDLESS_LOFI_AT: seed"))
                }
                _ => Command::SetMood(Mood::from_name(what).expect("ENDLESS_LOFI_AT: a mood")),
            };
            (at * sr, command)
        })
        .rev()
        .collect();

    let mut buf = vec![0.0f32; 1024 * 2];
    let mut written = 0;
    // Timeline for listening notes: when each track and section starts.
    let mut seen_track = 0;
    let mut seen_section = u32::MAX;
    let mut seen_drums = "";
    while written < frames {
        let st = engine.status();
        let t = written / sr;
        let at = format!("{:2}:{:02}", t / 60, t % 60);
        if st.track != seen_track {
            seen_track = st.track;
            seen_section = u32::MAX;
            seen_drums = st.drums;
            let rate = if st.harmonic_rhythm > 1 {
                " (slow)"
            } else {
                ""
            };
            eprintln!(
                "  {at} track {}: {}{rate}, {}-bar loop, {} bars, {} bpm, key {}, hook: {}, drums: {}, voicing: {}, bass: {}",
                st.track,
                st.progression,
                st.loop_bars,
                st.bars,
                st.bpm,
                st.key,
                st.melody,
                st.drums,
                st.voicing,
                st.bass
            );
            if st.drums != "none" {
                let perc = match engine.percussion() {
                    "" => String::new(),
                    p => format!(" · percussion: {p}"),
                };
                eprintln!("         drums: {} kit{perc}", engine.drum_kit());
            }
            let (figure, inst, cell, chop) = engine.texture_layers();
            if !figure.is_empty() || cell > 0 || chop != "none" {
                let figure = if figure.is_empty() {
                    "none".to_string()
                } else {
                    format!("{figure} ({inst})")
                };
                let cell = if cell > 0 {
                    format!("{cell} eighths")
                } else {
                    "none".into()
                };
                eprintln!("         layers: figure {figure}, ostinato {cell}, chop {chop}");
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
                    "         feel: hats {:.0}% swing, snare {:+.0} ms, bass {:+.0} ms · drummer {}",
                    st.hat_swing * 100.0,
                    st.snare_ms,
                    st.bass_ms,
                    engine.drummer().unwrap_or("none (hand-written)")
                );
            }
            let [keys, lead, counter, pad, bass] =
                std::array::from_fn(|i| engine.instrument_name(i));
            let resampled = match engine.keys_resample() {
                0 => String::new(),
                up => format!(" (resampled -{up})"),
            };
            eprintln!(
                "         keys {keys}{resampled} · lead {lead} · counter {counter} · pad {pad} · bass {bass}"
            );
        }
        if st.section != seen_section {
            seen_section = st.section;
            eprintln!("  {at}   {} (bar {})", st.arrangement, st.bar + 1);
        }
        if st.drums != seen_drums {
            seen_drums = st.drums;
            eprintln!("  {at}   drums: {}", st.drums);
        }
        while events.last().is_some_and(|(at, _)| *at <= written) {
            let (_, command) = events.pop().unwrap();
            eprintln!("  {at}   >> {command:?}");
            engine.apply(command);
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
    let [keys, lead, counter, pad, bass] = std::array::from_fn(|i| engine.instrument_name(i));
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

/// The embedded kits and instruments as a sample bank (as
/// `endless_lofi_assets::bank` does with its `engine` feature), with only
/// the instrument named `only` if given.
fn bank(only: Option<&str>) -> SampleBank {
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
                    to_pcm(&rr),
                );
            }
        }
    }
    for ins in endless_lofi_assets::default_instruments() {
        // Recorded texture beds (rain, vinyl crackle); ENDLESS_LOFI_BEDS=off
        // keeps the synthesized textures alone, for A/B.
        if let Some(name) = ins.replaces.strip_prefix(endless_lofi_assets::TEXTURE) {
            // One-shots (a page turn, a cup set down), each sample a
            // variant; ENDLESS_LOFI_SHOTS=off leaves them out, for A/B.
            if name.starts_with("shot:") {
                if std::env::var("ENDLESS_LOFI_SHOTS").as_deref() != Ok("off") {
                    for x in ins.samples {
                        bank.add_bed(name, ins.rate as f32, to_pcm(&x), Vec::new(), None);
                    }
                }
                continue;
            }
            if std::env::var("ENDLESS_LOFI_BEDS").as_deref() != Ok("off") {
                let mut lr = ins.samples.into_iter();
                let (l, r) = (lr.next().unwrap_or_default(), lr.next().unwrap_or_default());
                bank.add_bed(
                    name,
                    ins.rate as f32,
                    to_pcm(&l),
                    to_pcm(&r),
                    ins.levels.first().copied(),
                );
            }
            continue;
        }
        let drop = std::env::var("ENDLESS_LOFI_DROP").ok();
        if only.is_some_and(|n| n != ins.name) || drop.is_some_and(|n| n == ins.name) {
            continue;
        }
        let Some(replaces) = Inst::from_name(&ins.replaces) else {
            continue;
        };
        let layers: Vec<f32> = ins.layers.iter().map(|&v| v as f32 / 127.0).collect();
        let i = bank.add_instrument(&ins.name, replaces, &layers, ins.release_ms as f32 / 1000.0);
        let buffers: Vec<usize> = ins
            .samples
            .into_iter()
            .map(|s| bank.add_note_sample(ins.rate as f32, to_pcm(&s)))
            .collect();
        for z in ins.zones {
            let root = z.root_cents as f32 / 100.0;
            bank.add_zone(
                i,
                z.lo,
                z.hi,
                z.layer,
                buffers[z.sample as usize],
                root,
                z.gain_db,
            );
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
