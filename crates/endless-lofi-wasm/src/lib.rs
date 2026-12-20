//! The engine for the web: a C ABI over `endless-lofi-core`, built for
//! `wasm32-unknown-unknown` and called from the app's AudioWorklet
//! (`apps/endless-lofi-web/static/worklet.js`).
//!
//! The worklet calls `lofi_new` once, then `lofi_render` for every 128-frame
//! block, `lofi_apply` for every command the UI posts, and `lofi_status` a
//! few times a second. `lofi_render` doesn't allocate: the output and status
//! buffers live in the `Player`, so the audio path keeps the core's
//! real-time rules (AGENTS.md rule 3).
//!
//! The module embeds only the drum kits. The melodic instruments
//! (`keys.lofikit`, about 7.6 MB) are fetched by the page once the music
//! has started: the worklet copies them in with `lofi_keys_buffer` and loads
//! them with `lofi_keys_step`, two QOA frames per call between blocks. Tracks
//! play their synth voices until then, with the same notes.
//!
//! # Safety
//!
//! Every function but `lofi_new` takes the pointer `lofi_new` returned. It
//! must be that pointer (or null, which is ignored), not yet given to
//! `lofi_free`, and used from one thread at a time, as a worklet does.

use core::fmt::Write;
use endless_lofi_core::control::Words;
use endless_lofi_core::fx::Texture;
use endless_lofi_core::{Engine, Mood, ReplayVersion, Status};

/// Frames per render call. The Web Audio render quantum is 128 frames.
pub const BLOCK_FRAMES: usize = 128;
/// Room for the status JSON, about 700 bytes in practice.
const STATUS_BYTES: usize = 2048;

/// What the worklet holds a pointer to.
pub struct Player {
    engine: Engine,
    /// Interleaved stereo output of the last `lofi_render`.
    out: [f32; 2 * BLOCK_FRAMES],
    status: Text,
    /// `keys.lofikit`, as the worklet copies it in, then its loader.
    keys: Keys,
}

enum Keys {
    None,
    Bytes(Vec<u8>),
    Loading(Box<endless_lofi_assets::KeysLoader<Vec<u8>>>),
}

/// Create a player at `sample_rate` with the seed `seed_hi << 32 | seed_lo`
/// and the mood at index `mood` of `Mood::ALL` (focus if out of range), with
/// the embedded drum kits loaded (the instruments come later: see the crate
/// docs). It allocates; call it before playback.
#[no_mangle]
pub extern "C" fn lofi_new(sample_rate: f32, seed_hi: u32, seed_lo: u32, mood: u32) -> *mut Player {
    lofi_new_versioned(
        sample_rate,
        seed_hi,
        seed_lo,
        mood,
        ReplayVersion::V1 as u32,
    )
}

/// Open the engine with the version stored in the seed link.
#[no_mangle]
pub extern "C" fn lofi_new_versioned(
    sample_rate: f32,
    seed_hi: u32,
    seed_lo: u32,
    mood: u32,
    version: u32,
) -> *mut Player {
    let mood = Mood::ALL.get(mood as usize).copied().unwrap_or(Mood::Focus);
    let seed = (u64::from(seed_hi) << 32) | u64::from(seed_lo);
    let version = ReplayVersion::from_number(version).unwrap_or(ReplayVersion::V1);
    let mut engine = Engine::new_versioned(sample_rate, seed, mood, version);
    engine.load_samples(endless_lofi_assets::drum_bank());
    Box::into_raw(Box::new(Player {
        engine,
        out: [0.0; 2 * BLOCK_FRAMES],
        status: Text::new(),
        keys: Keys::None,
    }))
}

/// Room for `len` bytes of `keys.lofikit`: the worklet copies the file to
/// the returned address (it may do so over several blocks), then calls
/// `lofi_keys_step` until it returns 0. Allocates, once.
///
/// # Safety
/// `player` is null or a live pointer from `lofi_new` (see the crate docs).
#[no_mangle]
pub unsafe extern "C" fn lofi_keys_buffer(player: *mut Player, len: u32) -> *mut u8 {
    with(player, |p| {
        p.keys = Keys::Bytes(vec![0; len as usize]);
        match &mut p.keys {
            Keys::Bytes(b) => b.as_mut_ptr(),
            _ => core::ptr::null_mut(),
        }
    })
    .unwrap_or(core::ptr::null_mut())
}

/// Load a piece of the instruments copied in with `lofi_keys_buffer`: one
/// recording (well under a millisecond), or hand a finished instrument to
/// the engine. Returns 1 while there is more to do, 0 when done (or when
/// there was nothing to load) and -1 if the file is not valid, which leaves
/// the synth voices playing.
///
/// # Safety
/// `player` is null or a live pointer from `lofi_new` (see the crate docs).
#[no_mangle]
pub unsafe extern "C" fn lofi_keys_step(player: *mut Player) -> i32 {
    with(player, |p| {
        if let Keys::Bytes(_) = p.keys {
            let Keys::Bytes(b) = core::mem::replace(&mut p.keys, Keys::None) else {
                unreachable!()
            };
            match endless_lofi_assets::KeysLoader::new(b) {
                Ok(l) => p.keys = Keys::Loading(Box::new(l)),
                Err(_) => return -1,
            }
        }
        let Keys::Loading(loader) = &mut p.keys else {
            return 0;
        };
        match loader.step(&mut p.engine) {
            Ok(true) => 1,
            Ok(false) => {
                p.keys = Keys::None;
                0
            }
            Err(_) => {
                p.keys = Keys::None;
                -1
            }
        }
    })
    .unwrap_or(0)
}

/// Where `lofi_render` writes: `2 * BLOCK_FRAMES` interleaved stereo
/// samples. The address is stable for the player's life.
///
/// # Safety
/// `player` is null or a live pointer from `lofi_new` (see the crate docs).
#[no_mangle]
pub unsafe extern "C" fn lofi_output(player: *mut Player) -> *const f32 {
    with(player, |p| p.out.as_ptr()).unwrap_or(core::ptr::null())
}

/// Render the next `frames` frames (at most `BLOCK_FRAMES`) into the output
/// buffer. Real-time safe.
///
/// # Safety
/// `player` is null or a live pointer from `lofi_new` (see the crate docs).
#[no_mangle]
pub unsafe extern "C" fn lofi_render(player: *mut Player, frames: u32) {
    with(player, |p| {
        let n = 2 * (frames as usize).min(BLOCK_FRAMES);
        p.engine.render(&mut p.out[..n]);
    });
}

/// Apply a command, given as the numbers of `control::Words`. Unknown
/// commands are ignored. Returns 1 if the command was applied, 0 if not.
///
/// # Safety
/// `player` is null or a live pointer from `lofi_new` (see the crate docs).
#[no_mangle]
pub unsafe extern "C" fn lofi_apply(
    player: *mut Player,
    op: u32,
    a: u32,
    b: u32,
    x: f32,
    y: f32,
) -> u32 {
    let Some(command) = (Words { op, a, b, x, y }).decode() else {
        return 0;
    };
    with(player, |p| p.engine.apply(command)).is_some() as u32
}

/// Write the status as JSON into the player's status buffer and return its
/// address; `lofi_status_len` gives its length in bytes. No allocation.
///
/// # Safety
/// `player` is null or a live pointer from `lofi_new` (see the crate docs).
#[no_mangle]
pub unsafe extern "C" fn lofi_status(player: *mut Player) -> *const u8 {
    with(player, |p| {
        p.status.clear();
        let user = Texture::ALL.map(|t| p.engine.texture(t));
        // A full buffer truncates the JSON; the worklet then drops it.
        let names = core::array::from_fn(|i| p.engine.instrument_name(i));
        let _ = write_status(
            &mut p.status,
            &p.engine.status(),
            p.engine.drum_kit(),
            names,
            user,
        );
        p.status.bytes.as_ptr()
    })
    .unwrap_or(core::ptr::null())
}

/// Length in bytes of the JSON the last `lofi_status` wrote.
///
/// # Safety
/// `player` is null or a live pointer from `lofi_new` (see the crate docs).
#[no_mangle]
pub unsafe extern "C" fn lofi_status_len(player: *mut Player) -> u32 {
    with(player, |p| p.status.len as u32).unwrap_or(0)
}

/// The hash of every note composed in `seconds` of the mood at index
/// `mood` from the seed `seed_hi << 32 | seed_lo` (`Engine::composed_hash`),
/// for `cargo xtask determinism` (docs/PLAN3.md R2). Allocates and takes
/// a while: not for the audio thread.
#[no_mangle]
pub extern "C" fn lofi_note_hash(seed_hi: u32, seed_lo: u32, mood: u32, seconds: u32) -> u64 {
    let mood = Mood::ALL.get(mood as usize).copied().unwrap_or(Mood::Focus);
    let seed = (u64::from(seed_hi) << 32) | u64::from(seed_lo);
    Engine::composed_hash(seed, mood, seconds)
}

/// Generator version used by new sessions and by `lofi_note_hash`.
#[no_mangle]
pub extern "C" fn lofi_current_replay_version() -> u32 {
    ReplayVersion::CURRENT as u32
}

/// Free a player. The pointer must not be used again.
///
/// # Safety
/// `player` is null or a live pointer from `lofi_new` (see the crate docs).
#[no_mangle]
pub unsafe extern "C" fn lofi_free(player: *mut Player) {
    if !player.is_null() {
        // SAFETY: `player` came from `Box::into_raw` in `lofi_new`, and the
        // caller gives it up here.
        drop(unsafe { Box::from_raw(player) });
    }
}

/// # Safety
/// See the crate docs: `player` is null or a live pointer from `lofi_new`.
unsafe fn with<T>(player: *mut Player, f: impl FnOnce(&mut Player) -> T) -> Option<T> {
    // SAFETY: the caller's guarantee, and one thread at a time makes the
    // reference unique while `f` runs.
    unsafe { player.as_mut() }.map(f)
}

/// The status as JSON, for the UI. The seed is a string, since a `u64`
/// does not fit a JavaScript number. `names` is what plays each role
/// (`Engine::instrument_name`). `user` is the user's texture settings
/// (`null` while the mood decides); `textures` is where each one is heading.
pub fn write_status(
    w: &mut impl Write,
    st: &Status,
    kit: &str,
    names: [&str; 5],
    user: [Option<f32>; 3],
) -> core::fmt::Result {
    let [keys, lead, counter, pad, bass] = names;
    write!(
        w,
        "{{\"mood\":\"{}\",\"seed\":\"{}\",\"track\":{},\"playing\":{},\"bpm\":{:.0},\"key\":\"{}\",\
         \"section\":\"{}\",\"progression\":\"{}\",\"drums\":\"{}\",\"kit\":\"{}\",\
         \"instruments\":{{\"keys\":\"{keys}\",\"lead\":\"{lead}\",\"counter\":\"{counter}\",\"pad\":\"{pad}\",\"bass\":\"{bass}\"}},\
         \"volume\":{:.3},\"elapsed\":{:.1},\"track_elapsed\":{:.1},\"rms\":{:.4},\"sleep\":",
        st.mood.name(),
        st.seed,
        st.track,
        st.playing,
        st.bpm,
        st.key,
        st.arrangement,
        st.progression,
        st.drums,
        kit,
        st.volume,
        st.elapsed_s,
        st.track_elapsed_s,
        st.rms,
    )?;
    match st.sleep_remaining_s {
        Some(s) => write!(w, "{s:.1}")?,
        None => w.write_str("null")?,
    }
    let t = st.textures;
    write!(
        w,
        ",\"textures\":[{:.3},{:.3},{:.3}],\"user\":[",
        t[0], t[1], t[2]
    )?;
    for (i, u) in user.iter().enumerate() {
        if i > 0 {
            w.write_char(',')?;
        }
        match u {
            Some(l) => write!(w, "{l:.3}")?,
            None => w.write_str("null")?,
        }
    }
    w.write_str("]}")
}

/// A fixed-size text buffer: `fmt::Write` without allocating.
struct Text {
    bytes: [u8; STATUS_BYTES],
    len: usize,
}

impl Text {
    fn new() -> Self {
        Text {
            bytes: [0; STATUS_BYTES],
            len: 0,
        }
    }

    fn clear(&mut self) {
        self.len = 0;
    }
}

impl Write for Text {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let end = self.len + s.len();
        if end > self.bytes.len() {
            return Err(core::fmt::Error);
        }
        self.bytes[self.len..end].copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use endless_lofi_core::Command;

    fn status_json(p: *mut Player) -> String {
        let ptr = unsafe { lofi_status(p) };
        let len = unsafe { lofi_status_len(p) } as usize;
        // SAFETY: the buffer is the player's and holds `len` bytes of UTF-8.
        String::from_utf8(unsafe { core::slice::from_raw_parts(ptr, len) }.to_vec()).unwrap()
    }

    #[test]
    fn plays_through_the_c_abi() {
        let p = lofi_new(16000.0, 1, 2, 3);
        let out = unsafe { lofi_output(p) };
        let mut peak = 0.0f32;
        for _ in 0..16000 * 4 / BLOCK_FRAMES {
            unsafe { lofi_render(p, BLOCK_FRAMES as u32) };
            // SAFETY: the output buffer holds 2 * BLOCK_FRAMES samples.
            let block = unsafe { core::slice::from_raw_parts(out, 2 * BLOCK_FRAMES) };
            assert!(block.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
            peak = block.iter().fold(peak, |m, s| m.max(s.abs()));
        }
        assert!(peak > 0.01, "silent: {peak}");
        let json = status_json(p);
        assert!(json.contains("\"mood\":\"relax\""), "{json}");
        assert!(
            json.contains(&format!("\"seed\":\"{}\"", (1u64 << 32) | 2)),
            "{json}"
        );
        unsafe { lofi_free(p) };
    }

    #[test]
    fn versioned_start_and_replay_reach_the_engine() {
        let p = lofi_new_versioned(8000.0, 0, 5, Mood::Work as u32, 2);
        assert_eq!(unsafe { (*p).engine.replay_version() }, ReplayVersion::V2);
        let words = Command::SetReplay {
            seed: 5,
            track: 3,
            version: ReplayVersion::V1,
        }
        .encode();
        assert_eq!(
            unsafe { lofi_apply(p, words.op, words.a, words.b, words.x, words.y) },
            1
        );
        assert_eq!(unsafe { (*p).engine.replay_version() }, ReplayVersion::V1);
        unsafe { lofi_free(p) };
    }

    #[test]
    fn version_four_selects_the_free_time_sleep_form() {
        let p = lofi_new_versioned(8000.0, 0, 5, Mood::Sleep as u32, 4);
        let engine = unsafe { &(*p).engine };
        assert_eq!(engine.replay_version(), ReplayVersion::V4);
        assert_eq!(engine.status().arrangement, "swells");
        assert_eq!(engine.status().bpm, 0.0);
        unsafe { lofi_free(p) };
    }

    #[test]
    fn commands_arrive_and_show_in_the_status() {
        let p = lofi_new(8000.0, 0, 5, 0);
        let w = Command::SetTexture(Texture::Rain, Some(0.5)).encode();
        assert_eq!(unsafe { lofi_apply(p, w.op, w.a, w.b, w.x, w.y) }, 1);
        let w = Command::SleepTimer {
            seconds: 600.0,
            fade_seconds: 30.0,
        }
        .encode();
        assert_eq!(unsafe { lofi_apply(p, w.op, w.a, w.b, w.x, w.y) }, 1);
        assert_eq!(unsafe { lofi_apply(p, 99, 0, 0, 0.0, 0.0) }, 0);
        unsafe { lofi_render(p, 64) };
        let json = status_json(p);
        assert!(json.contains("\"user\":[0.500,null,null]"), "{json}");
        assert!(json.contains("\"sleep\":600.0"), "{json}");
        assert!(json.ends_with("]}"), "{json}");
        unsafe { lofi_free(p) };
    }

    #[test]
    fn instruments_load_a_step_at_a_time() {
        let p = lofi_new(16000.0, 0, 1, 0);
        let keys = endless_lofi_assets::KEYS;
        unsafe {
            let dst = lofi_keys_buffer(p, keys.len() as u32);
            core::ptr::copy_nonoverlapping(keys.as_ptr(), dst, keys.len());
            let mut steps = 0;
            loop {
                lofi_render(p, 128);
                match lofi_keys_step(p) {
                    1 => steps += 1,
                    0 => break,
                    e => panic!("{e}"),
                }
            }
            assert!(steps > 80);
            assert_eq!(lofi_keys_step(p), 0, "nothing left");
            // Garbage leaves the synth voices playing.
            let dst = lofi_keys_buffer(p, 4);
            core::ptr::copy_nonoverlapping(b"nope".as_ptr(), dst, 4);
            assert_eq!(lofi_keys_step(p), -1);
            lofi_free(p);
        }
    }

    /// The web build's files load one after another: the instruments,
    /// then a place's bed (`cargo xtask web` cuts it out).
    #[test]
    fn a_bed_loads_after_the_instruments() {
        use endless_lofi_assets::{select, KEYS, TEXTURE};
        use endless_lofi_core::fx::Texture;
        let train = format!("{TEXTURE}train");
        let beds = ["crickets", "train", "ocean", "city"].map(|b| format!("{TEXTURE}{b}"));
        let rest = select(KEYS, |r| !beds.iter().any(|b| b == r)).unwrap();
        let bed = select(KEYS, |r| r == train).unwrap();
        // Focus plays on the train.
        let p = lofi_new(16000.0, 0, 1, 0);
        let load = |bytes: &[u8]| unsafe {
            let dst = lofi_keys_buffer(p, bytes.len() as u32);
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
            while lofi_keys_step(p) == 1 {
                lofi_render(p, 128);
            }
        };
        let has_bed = || unsafe { (*p).engine.has_bed(Texture::Room) };
        load(&rest);
        assert!(!has_bed());
        load(&bed);
        assert!(has_bed());
        unsafe { lofi_free(p) };
    }

    #[test]
    fn a_null_player_is_ignored() {
        let p = core::ptr::null_mut();
        unsafe { lofi_render(p, 128) };
        assert_eq!(unsafe { lofi_keys_step(p) }, 0);
        assert!(unsafe { lofi_keys_buffer(p, 8) }.is_null());
        assert_eq!(unsafe { lofi_apply(p, 0, 0, 0, 0.0, 0.0) }, 0);
        assert!(unsafe { lofi_status(p) }.is_null());
        unsafe { lofi_free(p) };
    }
}
