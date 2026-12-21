//! Control layer: every way a UI can steer the engine, as one `Command` for
//! `Engine::apply`. Commands are small `Copy` values, so shells can pass them
//! through a lock-free queue (native) or `postMessage` (web) to the audio
//! thread, and applying one never allocates, locks or blocks.
//!
//! Timers and fades (pause, sleep timer, volume) run inside the engine, one
//! sample at a time, so they are sample-accurate and keep working with the
//! screen off.

use crate::fx::{Place, Texture};
use crate::mood::Mood;

/// How long `Pause` and `Play` fade (s).
pub const PAUSE_FADE_S: f32 = 0.3;

/// Selects the arrangement rules for a seed. Historical links use version 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum ReplayVersion {
    V1 = 1,
    V2 = 2,
    V3 = 3,
    V4 = 4,
    V5 = 5,
    V6 = 6,
    V7 = 7,
    V8 = 8,
}

impl ReplayVersion {
    pub const CURRENT: Self = Self::V8;

    pub const fn from_number(value: u32) -> Option<Self> {
        match value {
            1 => Some(Self::V1),
            2 => Some(Self::V2),
            3 => Some(Self::V3),
            4 => Some(Self::V4),
            5 => Some(Self::V5),
            6 => Some(Self::V6),
            7 => Some(Self::V7),
            8 => Some(Self::V8),
            _ => None,
        }
    }
}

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
    /// Like `SetSeed`, then on to the seed's `track`th track (from 1), as
    /// if it had played that far: a saved track. The engine composes its
    /// way there in a fraction of a second, silent, and fades in.
    SetTrack { seed: u64, track: u64 },
    /// Open a saved seed or track with its original arrangement rules.
    SetReplay {
        seed: u64,
        track: u64,
        version: ReplayVersion,
    },
    /// Fade out over the last `fade_seconds` of `seconds`, then pause.
    /// `seconds <= 0` cancels a running timer.
    SleepTimer { seconds: f32, fade_seconds: f32 },
    /// Output volume, a linear gain from 0 to 1 (glides over ~50 ms). It
    /// comes after the limiter, so the mix itself doesn't change.
    SetVolume(f32),
    /// The place whose sound is the room tone (`Some`), as the picture
    /// shows it, or the mood's (`None`). See `Engine::set_place`.
    SetPlace(Option<Place>),
}

/// A `Command` as plain numbers, for shells that cross a language boundary:
/// the web app's `postMessage` into its AudioWorklet and the wasm C ABI,
/// later JNI on Android. `op` picks the command; `a` and `b` carry an index
/// or the two halves of a seed; `x` and `y` carry levels and times.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Words {
    pub op: u32,
    pub a: u32,
    pub b: u32,
    pub x: f32,
    pub y: f32,
}

impl Command {
    /// Encode as plain numbers. `Words::decode` gives the command back.
    pub fn encode(self) -> Words {
        let w = |op, a, b, x, y| Words { op, a, b, x, y };
        match self {
            Command::Play => w(0, 0, 0, 0.0, 0.0),
            Command::Pause => w(1, 0, 0, 0.0, 0.0),
            Command::SetMood(m) => w(2, m as u32, 0, 0.0, 0.0),
            // `b` = 1 when the level is pinned, 0 when the mood decides.
            Command::SetTexture(t, level) => w(
                3,
                t as u32,
                level.is_some() as u32,
                level.unwrap_or(0.0),
                0.0,
            ),
            Command::Skip => w(4, 0, 0, 0.0, 0.0),
            Command::SetSeed(s) => w(5, (s >> 32) as u32, s as u32, 0.0, 0.0),
            Command::SleepTimer {
                seconds,
                fade_seconds,
            } => w(6, 0, 0, seconds, fade_seconds),
            Command::SetVolume(v) => w(7, 0, 0, v, 0.0),
            // The track goes in `x` and `y` as two 16-bit halves (f32
            // holds them exactly), the seed in `a` and `b`.
            Command::SetTrack { seed, track } => {
                let t = track.min(u32::MAX as u64) as u32;
                w(
                    9,
                    (seed >> 32) as u32,
                    seed as u32,
                    (t >> 16) as f32,
                    (t & 0xFFFF) as f32,
                )
            }
            Command::SetReplay {
                seed,
                track,
                version,
            } => {
                let t = track.min(u32::MAX as u64) as u32;
                let tail = ((version as u32) << 16) | (t & 0xFFFF);
                w(
                    10,
                    (seed >> 32) as u32,
                    seed as u32,
                    (t >> 16) as f32,
                    tail as f32,
                )
            }
            // `b` = 1 when a place is chosen, 0 when the mood decides.
            Command::SetPlace(p) => w(8, p.map_or(0, |p| p as u32), p.is_some() as u32, 0.0, 0.0),
        }
    }
}

impl Words {
    /// The command these numbers encode, or `None` for an unknown `op` or
    /// index. Never panics, whatever arrives from the other side.
    pub fn decode(self) -> Option<Command> {
        let Words { op, a, b, x, y } = self;
        Some(match op {
            0 => Command::Play,
            1 => Command::Pause,
            2 => Command::SetMood(*Mood::ALL.get(a as usize)?),
            3 => Command::SetTexture(*Texture::ALL.get(a as usize)?, (b != 0).then_some(x)),
            4 => Command::Skip,
            5 => Command::SetSeed(((a as u64) << 32) | b as u64),
            6 => Command::SleepTimer {
                seconds: x,
                fade_seconds: y,
            },
            7 => Command::SetVolume(x),
            9 => {
                if !(x.is_finite() && y.is_finite() && x >= 0.0 && y >= 0.0) {
                    return None;
                }
                Command::SetTrack {
                    seed: ((a as u64) << 32) | b as u64,
                    track: ((x as u64 & 0xFFFF) << 16) | (y as u64 & 0xFFFF),
                }
            }
            8 => Command::SetPlace(match b {
                0 => None,
                _ => Some(*Place::ALL.get(a as usize)?),
            }),
            10 => {
                // Leave eight exact bits above the low half for the version.
                if !(0.0..=u16::MAX as f32).contains(&x)
                    || !(0.0..=((1 << 24) - 1) as f32).contains(&y)
                {
                    return None;
                }
                let tail = y as u32;
                Command::SetReplay {
                    seed: ((a as u64) << 32) | b as u64,
                    track: ((x as u64) << 16) | u64::from(tail & 0xFFFF),
                    version: ReplayVersion::from_number(tail >> 16)?,
                }
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_survive_their_words() {
        let mut all = vec![
            Command::Play,
            Command::Pause,
            Command::Skip,
            Command::SetSeed(u64::MAX - 12345),
            Command::SetSeed(7),
            Command::SleepTimer {
                seconds: 1800.0,
                fade_seconds: 45.0,
            },
            Command::SetVolume(0.7),
            Command::SetTrack {
                seed: u64::MAX - 3,
                track: 1,
            },
            Command::SetTrack {
                seed: 42,
                track: 123_456,
            },
            Command::SetPlace(None),
            Command::SetReplay {
                seed: u64::MAX,
                track: u32::MAX as u64,
                version: ReplayVersion::V4,
            },
        ];
        all.extend(Place::ALL.map(|p| Command::SetPlace(Some(p))));
        all.extend(Mood::ALL.map(Command::SetMood));
        for t in Texture::ALL {
            all.push(Command::SetTexture(t, None));
            all.push(Command::SetTexture(t, Some(0.0)));
            all.push(Command::SetTexture(t, Some(0.8)));
        }
        for c in all {
            assert_eq!(c.encode().decode(), Some(c), "{c:?}");
        }
    }

    #[test]
    fn unknown_words_decode_to_nothing() {
        let w = |op, a| Words {
            op,
            a,
            ..Words::default()
        };
        assert_eq!(w(10, 0).decode(), None);
        assert_eq!(w(2, 5).decode(), None);
        assert_eq!(w(3, 3).decode(), None);
    }
}
