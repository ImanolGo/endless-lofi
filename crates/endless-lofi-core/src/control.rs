//! Control layer: every way a UI can steer the engine, as one `Command` for
//! `Engine::apply`. Commands are small `Copy` values, so shells can pass them
//! through a lock-free queue (native) or `postMessage` (web) to the audio
//! thread, and applying one never allocates, locks or blocks.
//!
//! Timers and fades (pause, sleep timer, volume) run inside the engine, one
//! sample at a time, so they are sample-accurate and keep working with the
//! screen off.

use crate::fx::Texture;
use crate::mood::Mood;

/// How long `Pause` and `Play` fade (s).
pub const PAUSE_FADE_S: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    /// Resume (fading in) after a pause or the end of a sleep timer.
    Play,
    /// Fade out over `PAUSE_FADE_S`, then hold still: nothing is composed
    /// while paused, so `Play` continues where the music stopped.
    Pause,
    /// Change mood after a one-bar transition.
    SetMood(Mood),
    /// Pin a background texture's level (`Some`), or hand it back to the
    /// mood (`None`). See `Engine::set_texture`.
    SetTexture(Texture, Option<f32>),
    /// Leave the current track: go to its transition bar.
    Skip,
    /// Start over from `seed` after the transition bar: the tracks that
    /// follow are those of a fresh engine with that seed, from track 1.
    SetSeed(u64),
    /// Fade out over the last `fade_seconds` of `seconds`, then pause.
    /// `seconds <= 0` cancels a running timer.
    SleepTimer { seconds: f32, fade_seconds: f32 },
    /// Output volume, a linear gain from 0 to 1 (glides over ~50 ms). It
    /// comes after the limiter, so the mix itself doesn't change.
    SetVolume(f32),
}
