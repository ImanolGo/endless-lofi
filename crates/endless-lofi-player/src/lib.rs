//! The engine on a native audio thread (cpal: ALSA or PipeWire, WASAPI,
//! CoreAudio, AAudio on Android), for the desktop window and the Android
//! app. Commands reach it through a lock-free queue (`rtrb`) and its
//! `Status` comes back the same way, about fifteen times a second; a small
//! thread turns that into the status JSON the screen reads
//! (`endless_lofi_wasm::write_status`), naming the sampled instruments and
//! kits from lists taken before playback, so the audio thread never builds
//! a string.

use std::cell::RefCell;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use endless_lofi_core::{Command, Engine, Mood, ReplayVersion, Status};

/// Frames rendered at a time: host buffers can be any size.
const CHUNK_FRAMES: usize = 512;
/// Status updates per second.
const STATUS_RATE: f32 = 15.0;

/// The engine playing on the default output. Dropping it stops the sound.
pub struct Player {
    commands: RefCell<rtrb::Producer<Command>>,
    stream: cpal::Stream,
}

impl Player {
    pub fn send(&self, command: Command) {
        // Dropped only if 64 commands are waiting, which a person can't do.
        let _ = self.commands.borrow_mut().push(command);
    }

    /// Restart the output stream after `suspend`.
    pub fn resume(&self) {
        let _ = self.stream.play();
    }

    /// Stop the output stream (the engine keeps its place).
    pub fn suspend(&self) {
        let _ = self.stream.pause();
    }
}

/// Open the default output and start the engine at `seed` and `mood`,
/// with the embedded drum kits and instruments. `on_status` gets the
/// status JSON on another thread, about fifteen times a second, until it
/// returns false or the player is dropped.
pub fn start(
    seed: u64,
    mood: Mood,
    on_status: impl FnMut(String) -> bool + Send + 'static,
) -> Result<Player, String> {
    start_versioned(seed, mood, ReplayVersion::CURRENT, on_status)
}

pub fn start_versioned(
    seed: u64,
    mood: Mood,
    version: ReplayVersion,
    on_status: impl FnMut(String) -> bool + Send + 'static,
) -> Result<Player, String> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("no audio output device")?;
    let config = device
        .default_output_config()
        .map_err(|e| format!("no output configuration: {e}"))?;
    let sample_rate = config.sample_rate() as f32;
    let channels = config.channels() as usize;

    let bank = endless_lofi_assets::bank();
    let kits: Vec<String> = (0..bank.kit_count())
        .map(|k| bank.kit_name(k).to_string())
        .collect();
    let instruments: Vec<String> = (0..bank.instrument_count())
        .map(|i| bank.instrument(i).name.clone())
        .collect();
    let mut engine = Engine::new_versioned(sample_rate, seed, mood, version);
    engine.load_samples(bank);

    let (commands, mut rx) = rtrb::RingBuffer::<Command>::new(64);
    let (mut status_tx, status_rx) = rtrb::RingBuffer::<Status>::new(8);
    let status_every = (sample_rate / STATUS_RATE) as usize;
    let mut since_status = status_every;
    // Fixed scratch buffer, allocated here and never resized.
    let mut scratch = vec![0.0f32; CHUNK_FRAMES * 2];

    let stream = device
        .build_output_stream(
            config.into(),
            move |out: &mut [f32], _| {
                while let Ok(cmd) = rx.pop() {
                    engine.apply(cmd);
                }
                for out_chunk in out.chunks_mut(CHUNK_FRAMES * channels) {
                    let frames = out_chunk.len() / channels;
                    let stereo = &mut scratch[..frames * 2];
                    engine.render(stereo);
                    for (frame, src) in out_chunk
                        .chunks_exact_mut(channels)
                        .zip(stereo.chunks_exact(2))
                    {
                        for (ch, sample) in frame.iter_mut().enumerate() {
                            *sample = if ch < 2 { src[ch] } else { 0.0 };
                        }
                    }
                }
                since_status += out.len() / channels;
                if since_status >= status_every {
                    since_status = 0;
                    // Dropped if the status thread hasn't read the last ones.
                    let _ = status_tx.push(engine.status());
                }
            },
            |err| eprintln!("audio stream error: {err}"),
            None,
        )
        .map_err(|e| format!("could not open the audio output (is it f32?): {e}"))?;
    stream
        .play()
        .map_err(|e| format!("could not start the audio output: {e}"))?;

    std::thread::Builder::new()
        .name("status".into())
        .spawn(move || forward_status(status_rx, on_status, kits, instruments))
        .map_err(|e| e.to_string())?;

    Ok(Player {
        commands: RefCell::new(commands),
        stream,
    })
}

/// Turn the audio thread's statuses into JSON for the screen, until either
/// side goes away.
fn forward_status(
    mut rx: rtrb::Consumer<Status>,
    mut on_status: impl FnMut(String) -> bool,
    kits: Vec<String>,
    instruments: Vec<String>,
) {
    loop {
        let mut latest = None;
        while let Ok(st) = rx.pop() {
            latest = Some(st);
        }
        match latest {
            Some(st) => {
                let json = status_json(&st, &kits, &instruments);
                if !on_status(json) {
                    return;
                }
            }
            None if rx.is_abandoned() => return,
            None => {}
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The status JSON, with the names `Engine::instrument_name` and
/// `Engine::drum_kit` would give.
fn status_json(st: &Status, kits: &[String], instruments: &[String]) -> String {
    let names = std::array::from_fn(|r| match st.sampled[r] {
        Some(i) => instruments.get(i).map_or("", |s| s.as_str()),
        None => st.instruments[r],
    });
    let kit = st
        .sample_kit
        .and_then(|k| kits.get(k))
        .map_or("808", |s| s.as_str());
    let mut json = String::new();
    let _ = endless_lofi_wasm::write_status(&mut json, st, kit, names, st.user_textures);
    json
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The JSON from a status taken off the engine's thread matches what
    /// the web writes from the engine itself.
    #[test]
    fn status_json_names_like_the_engine() {
        let mut engine = Engine::new(8000.0, 3, Mood::Relax);
        let bank = endless_lofi_assets::bank();
        let kits: Vec<String> = (0..bank.kit_count())
            .map(|k| bank.kit_name(k).to_string())
            .collect();
        let instruments: Vec<String> = (0..bank.instrument_count())
            .map(|i| bank.instrument(i).name.clone())
            .collect();
        engine.load_samples(bank);
        engine.force_sampled(Some(true));
        engine.apply(Command::SetTexture(
            endless_lofi_core::fx::Texture::Rain,
            Some(0.4),
        ));
        engine.render(&mut vec![0.0; 2 * 8000]);
        let st = engine.status();
        let mut want = String::new();
        let names = std::array::from_fn(|i| engine.instrument_name(i));
        let user = endless_lofi_core::fx::Texture::ALL.map(|t| engine.texture(t));
        endless_lofi_wasm::write_status(&mut want, &st, engine.drum_kit(), names, user).unwrap();
        assert_eq!(status_json(&st, &kits, &instruments), want);
        assert!(st.sampled.iter().any(|s| s.is_some()));
    }
}
