//! The engine for the web: a C ABI over `endless-lofi-core`, built for
//! `wasm32-unknown-unknown` and called from the app's AudioWorklet
//! (`apps/endless-lofi-web/static/worklet.js`).
//!
//! The worklet calls `lofi_new` once, then `lofi_render` for every 128-frame
//! block, `lofi_apply` for every command the UI posts, and `lofi_status` a
//! few times a second. Only `lofi_new` allocates: the output and status
//! buffers live in the `Player` it returns, so the audio path keeps the
//! core's real-time rules (AGENTS.md rule 3).
//!
//! # Safety
//!
//! Every function but `lofi_new` takes the pointer `lofi_new` returned. It
//! must be that pointer (or null, which is ignored), not yet given to
//! `lofi_free`, and used from one thread at a time, as a worklet does.

use core::fmt::Write;
use endless_lofi_core::control::Words;
use endless_lofi_core::fx::Texture;
use endless_lofi_core::{Engine, Mood, Status};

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
}

/// Create a player at `sample_rate` with the seed `seed_hi << 32 | seed_lo`
/// and the mood at index `mood` of `Mood::ALL` (focus if out of range), with
/// the embedded drum kits loaded. It allocates; call it before playback.
#[no_mangle]
pub extern "C" fn lofi_new(sample_rate: f32, seed_hi: u32, seed_lo: u32, mood: u32) -> *mut Player {
    let mood = Mood::ALL.get(mood as usize).copied().unwrap_or(Mood::Focus);
    let seed = (u64::from(seed_hi) << 32) | u64::from(seed_lo);
    let mut engine = Engine::new(sample_rate, seed, mood);
    engine.load_samples(endless_lofi_assets::bank());
    Box::into_raw(Box::new(Player {
        engine,
        out: [0.0; 2 * BLOCK_FRAMES],
        status: Text::new(),
    }))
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
    fn a_null_player_is_ignored() {
        let p = core::ptr::null_mut();
        unsafe { lofi_render(p, 128) };
        assert_eq!(unsafe { lofi_apply(p, 0, 0, 0, 0.0, 0.0) }, 0);
        assert!(unsafe { lofi_status(p) }.is_null());
        unsafe { lofi_free(p) };
    }
}
