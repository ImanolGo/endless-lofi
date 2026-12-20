//! # endless-lofi-core
//!
//! Platform-independent engine that composes and renders endless lo-fi music.
//! Pure Rust, no dependencies, no I/O. Platform shells (desktop, Android, web)
//! only need to call [`Engine::render`] from their audio callback.
//!
//! ```
//! use endless_lofi_core::{Engine, Mood};
//! let mut engine = Engine::new(48_000.0, 1234, Mood::Focus);
//! let mut buffer = vec![0.0f32; 512 * 2]; // interleaved stereo
//! engine.render(&mut buffer);
//! engine.set_mood(Mood::Relax);
//! ```

pub mod arrange;
pub mod bassline;
pub mod control;
pub mod drums;
pub mod engine;
pub mod fft;
pub mod focus;
pub mod fx;
pub mod groove;
mod groove_table;
pub mod harmony;
pub mod melody;
mod memo;
pub mod mood;
#[cfg(feature = "listening")]
pub mod movement;
#[cfg(feature = "profile")]
pub mod profile;
#[cfg(feature = "listening")]
pub mod relax;
pub mod rng;
pub mod sampler;
#[cfg(feature = "listening")]
pub mod score_trace;
pub mod sine;
#[cfg(feature = "listening")]
pub mod sleep;
#[cfg(not(feature = "listening"))]
mod sleep;
pub mod song;
pub mod synth;
pub mod theory;
pub mod voicing;

pub use control::{Command, ReplayVersion};
pub use engine::{Engine, Status, Stolen, VARIATIONS};
#[cfg(feature = "listening")]
pub use engine::{ListeningBar, ListeningFrame};
pub use mood::Mood;
pub use sampler::SampleBank;
