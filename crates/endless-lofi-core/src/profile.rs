//! Where the time of [`Engine::render`](crate::Engine::render) goes, for
//! `cargo xtask bench` (docs/PLAN3.md R0). Only with the `profile` feature.
//!
//! The core has no clock (no `std::time`), so the host lends it one with
//! [`Engine::set_clock`](crate::Engine::set_clock): a function returning
//! nanoseconds. Without a clock every lap is a single branch and nothing is
//! counted. Timing changes no sample of the output.

use crate::synth::{Bus, Kind, Voice};

/// The stages of a frame, in the order they run.
pub const STAGES: [&str; 8] = [
    "compose",
    "voices",
    "control",
    "parts",
    "keys bus",
    "bass, drums",
    "textures",
    "master",
];

/// Voices by kind: [`Kind`]'s variants, with recordings split into drums
/// and the rest.
pub const KINDS: [&str; 23] = [
    "fm",
    "rhodes",
    "bass",
    "pad",
    "pluck",
    "organ",
    "flute",
    "modal",
    "string",
    "ladder",
    "juno",
    "tron",
    "vowel",
    "pickup",
    "kick",
    "snare",
    "hat",
    "rim",
    "shaker",
    "tambourine",
    "conga",
    "sample drums",
    "sample keys",
];

/// Time spent per stage and per kind of voice since the last
/// [`reset`](Profile::reset), in the clock's nanoseconds. Each count is the
/// number of laps behind the time, so a reader can take out the cost of
/// reading the clock.
#[derive(Clone, Debug, Default)]
pub struct Profile {
    clock: Option<fn() -> u64>,
    pub stage_ns: [u64; STAGES.len()],
    pub stage_laps: [u64; STAGES.len()],
    pub kind_ns: [u64; KINDS.len()],
    pub kind_ticks: [u64; KINDS.len()],
    /// The most voices sounding at once.
    pub peak_voices: usize,
}

impl Profile {
    pub(crate) fn set_clock(&mut self, clock: Option<fn() -> u64>) {
        self.clock = clock;
    }

    /// Zero the counts; the clock stays.
    pub fn reset(&mut self) {
        *self = Profile {
            clock: self.clock,
            ..Profile::default()
        };
    }

    #[inline]
    pub(crate) fn on(&self) -> bool {
        self.clock.is_some()
    }

    #[inline]
    pub(crate) fn now(&self) -> u64 {
        self.clock.map_or(0, |c| c())
    }

    /// Charge the time since `since` to `stage`; returns now.
    #[inline]
    pub(crate) fn lap(&mut self, stage: usize, since: u64) -> u64 {
        let Some(c) = self.clock else { return 0 };
        let now = c();
        self.stage_ns[stage] += now.saturating_sub(since);
        self.stage_laps[stage] += 1;
        now
    }

    /// Charge one voice's tick, started at `since`; returns now.
    #[inline]
    pub(crate) fn voice(&mut self, v: &Voice, since: u64) -> u64 {
        let Some(c) = self.clock else { return 0 };
        let now = c();
        let k = kind_index(v);
        self.kind_ns[k] += now.saturating_sub(since);
        self.kind_ticks[k] += 1;
        now
    }
}

fn kind_index(v: &Voice) -> usize {
    match v.kind {
        Kind::Fm { .. } => 0,
        Kind::Rhodes { .. } => 1,
        Kind::Bass { .. } => 2,
        Kind::Pad { .. } => 3,
        Kind::Pluck { .. } => 4,
        Kind::Organ { .. } => 5,
        Kind::Flute { .. } => 6,
        #[cfg(feature = "listening")]
        Kind::ArticulatedFlute(_) => 6,
        Kind::Modal { .. } => 7,
        Kind::String { .. } => 8,
        Kind::Ladder { .. } => 9,
        Kind::Juno { .. } => 10,
        Kind::Tron { .. } => 11,
        Kind::Vowel { .. } => 12,
        Kind::Pickup { .. } => 13,
        Kind::Kick { .. } => 14,
        Kind::Snare { .. } => 15,
        Kind::Hat { .. } => 16,
        Kind::Rim { .. } => 17,
        Kind::Shaker { .. } => 18,
        Kind::Tambourine { .. } => 19,
        Kind::Conga { .. } => 20,
        Kind::Sample { .. } if matches!(v.bus, Bus::Drums | Bus::Snare) => 21,
        Kind::Sample { .. } => 22,
    }
}
