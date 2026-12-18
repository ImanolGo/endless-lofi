//! Synthesized instrument voices. Every voice is a small state machine that
//! renders one mono sample at a time. No allocation happens per sample.
//!
//! Melodic sounds are described by a [`Patch`]: a small `Copy` struct of
//! numbers. An [`Inst`] names a preset; each track rolls its own slightly
//! varied copy of the preset ([`Inst::patch`]), so the same instrument never
//! sounds exactly the same twice.

use crate::fx::{flush, fract, wrap_index};
use crate::memo::Memo;
use crate::rng::Rng;
use crate::sampler::pcm;
use crate::sine::{self, Phase};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    /// Keys and pads: ducked by the kick, sent to reverb, warbled by wow.
    /// Each has its own low-pass, set per track (`Engine`'s tone filters).
    Keys,
    Pad,
    /// Lead and counter-melody: sent to reverb and wow, not ducked; each
    /// with its own low-pass.
    Lead,
    Counter,
    /// Bass: ducked by the kick, dry, no wow, mono below the crossover.
    Bass,
    Drums,
    /// Snare and rim: on the drum bus, and sent to a short room (M5).
    Snare,
}

const KS_LEN: usize = 1024;

/// Two-operator FM with an extra decaying sine partial (the "tine").
/// E-piano, vibraphone and bells are all presets of this.
/// Ref: Chowning 1973; Dexed (DX7 emulator) for patch ideas.
#[derive(Clone, Copy, Debug)]
pub struct FmPatch {
    /// Modulator frequency / carrier frequency.
    pub mod_ratio: f32,
    /// Modulation index at note-on: `index + index_vel · vel`, decaying at
    /// `index_decay` per second down to `index_floor`.
    pub index: f32,
    pub index_vel: f32,
    pub index_decay: f32,
    pub index_floor: f32,
    /// Extra sine partial at `tine_ratio` × f, decaying at `tine_decay` per second.
    pub tine_ratio: f32,
    pub tine_level: f32,
    pub tine_decay: f32,
    /// Amplitude decay time constant and release time (seconds).
    pub decay_s: f32,
    pub release_s: f32,
    /// Amplitude tremolo (vibraphone motor, suitcase tremolo).
    pub trem_hz: f32,
    pub trem_depth: f32,
}

/// Karplus-Strong string. Refs: Karplus & Strong 1983; Jaffe & Smith 1983.
#[derive(Clone, Copy, Debug)]
pub struct PluckPatch {
    /// Loop gain per period: lower = shorter, more muted note.
    pub damp: f32,
    /// Smoothing passes over the noise burst: more = darker pick.
    pub smooth: u8,
    /// Output one-pole coefficient (0..1): lower = darker.
    pub tone: f32,
    /// Hard length limit (seconds) and release time.
    pub max_s: f32,
    pub release_s: f32,
    /// Where the string is plucked, as a fraction of its length from the
    /// bridge (0 = no pick-position filter). Harmonics with a node there
    /// are cancelled: near the bridge is bright and thin, the middle hollow.
    pub pick: f32,
    /// Body resonance: two resonant band-passes (Hz) mixed in at `body`.
    pub body: f32,
    pub body_hz: [f32; 2],
}

/// Electric piano (tine piano) as three FM operator pairs: a body pair at
/// 1:1, a tine pair whose high modulator gives the metallic attack, and a
/// slightly detuned pair for warmth. Harder notes are brighter and bark a
/// little; higher notes are darker and shorter (key scaling).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RhodesPatch {
    /// Body pair index at full velocity (scaled by velocity squared),
    /// its decay per second and the index it settles to.
    pub body_index: f32,
    pub body_decay: f32,
    pub body_floor: f32,
    /// Tine pair: modulator ratio, index at full velocity, decay per second
    /// and level.
    pub tine_ratio: f32,
    pub tine_index: f32,
    pub tine_decay: f32,
    pub tine_level: f32,
    /// Third pair: detune (cents) and level.
    pub detune_cents: f32,
    pub detune_level: f32,
    /// Amplitude decay time at middle C (seconds) and release time.
    pub decay_s: f32,
    pub release_s: f32,
    /// Amplitude tremolo (the suitcase piano's).
    pub trem_hz: f32,
    pub trem_depth: f32,
    /// Asymmetric drive at full velocity: the "bark" of a hard-hit tine.
    pub bark: f32,
}

/// Detuned polyBLEP saws through a slowly moving one-pole low-pass.
#[derive(Clone, Copy, Debug)]
pub struct PadPatch {
    /// Detune spread of the outer saws (fraction of the frequency).
    pub detune: f32,
    pub cutoff: f32,
    pub lfo_hz: f32,
    pub lfo_depth: f32,
    pub attack_s: f32,
    pub release_s: f32,
}

/// Sine (plus 2nd harmonic) blended with a filtered polyBLEP saw.
#[derive(Clone, Copy, Debug)]
pub struct BassPatch {
    pub h2: f32,
    /// 0 = pure sine body, 1 = pure filtered saw.
    pub saw: f32,
    /// Saw filter: `cutoff + cutoff_env · e^(-t / cutoff_decay)` Hz.
    pub cutoff: f32,
    pub cutoff_env: f32,
    pub cutoff_decay: f32,
    /// Amplitude: `sustain + (1 - sustain) · e^(-t / decay_s)`.
    pub sustain: f32,
    pub decay_s: f32,
    pub release_s: f32,
}

/// Three drawbar-style sine partials with a percussive 3rd-harmonic click
/// and a slow rotary-speaker tremolo.
#[derive(Clone, Copy, Debug)]
pub struct OrganPatch {
    pub ratios: [f32; 3],
    pub levels: [f32; 3],
    pub perc: f32,
    pub trem_hz: f32,
    pub trem_depth: f32,
    pub release_s: f32,
}

/// Breathy flute-like lead: a few sine harmonics, band-limited breath noise
/// and delayed vibrato.
#[derive(Clone, Copy, Debug)]
pub struct FlutePatch {
    pub h2: f32,
    pub h3: f32,
    pub breath: f32,
    pub vib_hz: f32,
    /// Vibrato depth as a fraction of the frequency.
    pub vib_depth: f32,
    pub attack_s: f32,
    pub release_s: f32,
}

/// A struck bar, tine or plate (docs/PLAN2.md I1, after STK's ModalBar):
/// four two-pole resonators at `ratios` of the note, each with its level
/// and decay (s at middle C, shorter higher up), struck by a raised-cosine
/// pulse `hardness` ms wide at full velocity and wider when soft, so a
/// soft stroke rings with fewer high modes.
#[derive(Clone, Copy, Debug)]
pub struct ModalPatch {
    pub ratios: [f32; 4],
    pub gains: [f32; 4],
    pub decays: [f32; 4],
    pub hardness: f32,
    pub trem_hz: f32,
    pub trem_depth: f32,
    pub release_s: f32,
}

/// An electric piano from its pickup (I1): a tine's fundamental, an
/// inharmonic tine partial and a 20 ms hammer tink, scaled by velocity,
/// through a static pickup curve with an offset, differentiated (the
/// voltage follows the change of flux) and low-passed. Hard notes push
/// further along the curve and bark. `reed`: a Wurlitzer's curve instead
/// of a Rhodes's.
#[derive(Clone, Copy, Debug)]
pub struct PickupPatch {
    pub tine_ratio: f32,
    pub tine_level: f32,
    pub tine_decay_s: f32,
    pub tink_level: f32,
    pub decay_s: f32,
    pub drive: f32,
    pub offset: f32,
    pub lp_hz: f32,
    pub release_s: f32,
    pub trem_hz: f32,
    pub trem_depth: f32,
    pub reed: bool,
}

/// A Juno-style pad (I2): a saw and a pulse whose width swings slowly,
/// a square sub an octave down, through one two-pole low-pass that opens
/// with the attack. The pad bus adds the chorus.
#[derive(Clone, Copy, Debug)]
pub struct JunoPatch {
    pub pulse: f32,
    pub pwm_hz: f32,
    pub pwm_depth: f32,
    pub sub: f32,
    pub cutoff: f32,
    pub env: f32,
    pub attack_s: f32,
    pub release_s: f32,
}

/// A tape-replay pad after the Mellotron (I2): a flute (sines) or strings
/// (three detuned saws), each note with its own wow, band-limited to 150
/// Hz–6 kHz, a little hiss while the note sounds, and a tape that runs
/// out at 8 s.
#[derive(Clone, Copy, Debug)]
pub struct TronPatch {
    pub strings: bool,
    pub wow_cents: f32,
    pub hiss: f32,
    pub attack_s: f32,
    pub release_s: f32,
}

/// A vowel pad (I2): a saw and some noise through three formant
/// band-passes morphing slowly between "oo" and "ah".
#[derive(Clone, Copy, Debug)]
pub struct VowelPatch {
    pub noise: f32,
    pub morph_hz: f32,
    pub q: f32,
    pub attack_s: f32,
    pub release_s: f32,
}

/// A plucked electric bass string read by a magnetic pickup (B1), as a
/// bank of decaying partials (modal synthesis, as IK's MODO Bass does,
/// rather than a waveguide: no long delay line per voice, and the stiff
/// string's stretched partials come out exact). Each partial's level is
/// the plucked shape (`sin(πk·pluck)/k²`), through the finger or pick (a
/// low-pass that opens with velocity), times the pickup's comb
/// (`|sin(πk·pickup)|`) and its sensing of the string's velocity (×k).
/// Higher partials decay faster; hard notes start a little sharp (the
/// string's tension) and settle; a short thump or click marks the attack.
#[derive(Clone, Copy, Debug)]
pub struct StringPatch {
    /// Where the string is plucked and where the pickup sits, as fractions
    /// of its length from the bridge.
    pub pluck: f32,
    pub pickup: f32,
    /// The finger's (or pick's) low-pass corner (Hz), at full velocity
    /// 1.23 times this, at 0.3 a third of it.
    pub finger_hz: f32,
    /// The fundamental's T60 at E1 (s), and how much faster highs decay:
    /// `t60 / (1 + damp · (f / 1 kHz)²)`.
    pub t60: f32,
    pub damp: f32,
    /// Stiffness: partial k sits at `k f √(1 + B k²)`.
    pub inharm: f32,
    /// The tension glide at full velocity (cents, settling over 40 ms).
    pub glide_cents: f32,
    /// The attack's thump: level and low-pass (Hz).
    pub thump: f32,
    pub thump_hz: f32,
    /// The tone control: a two-pole low-pass (Hz).
    pub tone_hz: f32,
    pub release_s: f32,
}

/// A synth bass through a four-pole ladder (B1): a saw, some square and a
/// sine sub, each stage saturated, with resonance and a filter envelope
/// that opens with velocity.
#[derive(Clone, Copy, Debug)]
pub struct LadderPatch {
    pub square: f32,
    pub sub: f32,
    pub cutoff: f32,
    pub env: f32,
    pub env_decay: f32,
    /// 0..1: feedback up to just under self-oscillation.
    pub res: f32,
    pub drive: f32,
    pub sustain: f32,
    pub decay_s: f32,
    pub release_s: f32,
}

/// Partials of a string bass voice.
const STRING_PARTIALS: usize = 32;

#[derive(Clone, Copy, Debug)]
pub enum Sound {
    String(StringPatch),
    Ladder(LadderPatch),
    Juno(JunoPatch),
    Tron(TronPatch),
    Vowel(VowelPatch),
    Modal(ModalPatch),
    Pickup(PickupPatch),
    Fm(FmPatch),
    Rhodes(RhodesPatch),
    Pluck(PluckPatch),
    Pad(PadPatch),
    Bass(BassPatch),
    Organ(OrganPatch),
    Flute(FlutePatch),
}

/// A sound plus its output gain, which balances presets against each other.
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub sound: Sound,
    pub gain: f32,
}

/// Instrument presets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inst {
    EPiano,
    Vibes,
    Bells,
    Organ,
    /// Nylon-string pluck (the original lead).
    Nylon,
    /// Palm-muted guitar: short and dark, for comping.
    MutedGuitar,
    /// Bright, long-ringing pluck.
    Harp,
    Flute,
    WarmPad,
    StringPad,
    RoundBass,
    SubBass,
    PluckBass,
    /// Modal mallets and tines (I1).
    Marimba,
    ModalVibes,
    Kalimba,
    Glockenspiel,
    Celesta,
    MusicBox,
    /// Pickup-model electric pianos (I1).
    PickupEPiano,
    Wurli,
    /// Pads (I2).
    JunoPad,
    TapeFlute,
    TapeStrings,
    VowelPad,
    /// Basses (B1).
    FingerBass,
    PickBass,
    MutedBass,
    LadderBass,
}

/// A modal preset without tremolo (`Inst::preset`).
const fn modal_patch(
    ratios: [f32; 4],
    gains: [f32; 4],
    decays: [f32; 4],
    hardness: f32,
) -> ModalPatch {
    ModalPatch {
        ratios,
        gains,
        decays,
        hardness,
        trem_hz: 0.0,
        trem_depth: 0.0,
        release_s: 0.3,
    }
}

const fn modal(
    ratios: [f32; 4],
    gains: [f32; 4],
    decays: [f32; 4],
    hardness: f32,
    trem: f32,
) -> Sound {
    let mut p = modal_patch(ratios, gains, decays, hardness);
    p.trem_depth = trem;
    p.trem_hz = 5.0;
    Sound::Modal(p)
}

impl Inst {
    pub const ALL: [Inst; 29] = [
        Inst::EPiano,
        Inst::Vibes,
        Inst::Bells,
        Inst::Organ,
        Inst::Nylon,
        Inst::MutedGuitar,
        Inst::Harp,
        Inst::Flute,
        Inst::WarmPad,
        Inst::StringPad,
        Inst::RoundBass,
        Inst::SubBass,
        Inst::PluckBass,
        Inst::Marimba,
        Inst::ModalVibes,
        Inst::Kalimba,
        Inst::Glockenspiel,
        Inst::Celesta,
        Inst::MusicBox,
        Inst::PickupEPiano,
        Inst::Wurli,
        Inst::JunoPad,
        Inst::TapeFlute,
        Inst::TapeStrings,
        Inst::VowelPad,
        Inst::FingerBass,
        Inst::PickBass,
        Inst::MutedBass,
        Inst::LadderBass,
    ];

    /// The instrument with this `name()`.
    pub fn from_name(name: &str) -> Option<Inst> {
        Inst::ALL.into_iter().find(|i| i.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Inst::EPiano => "e-piano",
            Inst::Vibes => "vibraphone",
            Inst::Bells => "bells",
            Inst::Organ => "organ",
            Inst::Nylon => "nylon pluck",
            Inst::MutedGuitar => "muted guitar",
            Inst::Harp => "harp",
            Inst::Flute => "flute",
            Inst::WarmPad => "warm pad",
            Inst::StringPad => "string pad",
            Inst::RoundBass => "round bass",
            Inst::SubBass => "sub bass",
            Inst::PluckBass => "pluck bass",
            Inst::Marimba => "marimba",
            Inst::ModalVibes => "modal vibraphone",
            Inst::Kalimba => "kalimba",
            Inst::Glockenspiel => "glockenspiel",
            Inst::Celesta => "celesta",
            Inst::MusicBox => "music box",
            Inst::PickupEPiano => "pickup e-piano",
            Inst::Wurli => "wurlitzer",
            Inst::JunoPad => "juno pad",
            Inst::TapeFlute => "tape flute",
            Inst::TapeStrings => "tape strings",
            Inst::VowelPad => "vowel pad",
            Inst::FingerBass => "finger bass",
            Inst::PickBass => "pick bass",
            Inst::MutedBass => "muted bass",
            Inst::LadderBass => "ladder bass",
        }
    }

    /// False for instruments whose notes die out quickly; those need a
    /// rhythmic comping style rather than chords held for a whole bar.
    pub fn sustains(self) -> bool {
        !matches!(
            self,
            Inst::MutedGuitar
                | Inst::Bells
                | Inst::Marimba
                | Inst::Kalimba
                | Inst::Glockenspiel
                | Inst::MusicBox
        )
    }

    /// The preset, unvaried.
    pub fn preset(self) -> Patch {
        const EP: FmPatch = FmPatch {
            mod_ratio: 1.0,
            index: 1.2,
            index_vel: 2.0,
            index_decay: 3.0,
            index_floor: 0.3,
            tine_ratio: 14.0,
            tine_level: 0.15,
            tine_decay: 40.0,
            decay_s: 2.2,
            release_s: 0.25,
            trem_hz: 4.5,
            trem_depth: 0.0,
        };
        const NYLON: PluckPatch = PluckPatch {
            damp: 0.996,
            smooth: 1,
            tone: 0.5,
            max_s: 4.0,
            release_s: 0.15,
            pick: 0.18,
            body: 0.6,
            body_hz: [105.0, 215.0],
        };
        const RHODES: RhodesPatch = RhodesPatch {
            body_index: 1.6,
            body_decay: 2.5,
            body_floor: 0.25,
            tine_ratio: 14.0,
            tine_index: 1.2,
            tine_decay: 18.0,
            tine_level: 0.35,
            detune_cents: 7.0,
            detune_level: 0.3,
            decay_s: 2.4,
            release_s: 0.25,
            trem_hz: 4.2,
            trem_depth: 0.12,
            bark: 0.35,
        };
        const ROUND: BassPatch = BassPatch {
            h2: 0.25,
            saw: 0.0,
            cutoff: 400.0,
            cutoff_env: 0.0,
            cutoff_decay: 0.1,
            sustain: 0.6,
            decay_s: 0.4,
            release_s: 0.08,
        };
        // Gains balance the first 200 ms of a note (roughly how loud it
        // sounds) against the first preset of the same role: e-piano, warm
        // pad, round bass. See the `presets_are_balanced` test. The plucks
        // need large gains because a Karplus-Strong burst is quiet.
        let (sound, gain) = match self {
            Inst::EPiano => (Sound::Rhodes(RHODES), 1.57),
            Inst::Vibes => (
                // Vibraphone bars ring at partials 1 : 4 (: 10); the motor
                // adds a ~5 Hz tremolo.
                Sound::Fm(FmPatch {
                    index: 0.3,
                    index_vel: 0.6,
                    index_decay: 6.0,
                    index_floor: 0.05,
                    tine_ratio: 4.0,
                    tine_level: 0.3,
                    tine_decay: 5.0,
                    decay_s: 2.8,
                    release_s: 0.4,
                    trem_hz: 5.2,
                    trem_depth: 0.35,
                    ..EP
                }),
                1.0,
            ),
            Inst::Bells => (
                // Inharmonic modulator ratio gives a glockenspiel/celesta shimmer.
                Sound::Fm(FmPatch {
                    mod_ratio: 3.5,
                    index: 1.0,
                    index_vel: 1.5,
                    index_decay: 3.5,
                    index_floor: 0.1,
                    tine_ratio: 2.76,
                    tine_level: 0.2,
                    tine_decay: 8.0,
                    decay_s: 1.2,
                    release_s: 0.5,
                    ..EP
                }),
                0.8,
            ),
            Inst::Organ => (
                Sound::Organ(OrganPatch {
                    ratios: [1.0, 2.0, 3.0],
                    levels: [1.0, 0.5, 0.2],
                    perc: 0.35,
                    trem_hz: 0.8,
                    trem_depth: 0.15,
                    release_s: 0.06,
                }),
                0.65,
            ),
            Inst::Nylon => (Sound::Pluck(NYLON), 2.85),
            Inst::MutedGuitar => (
                Sound::Pluck(PluckPatch {
                    damp: 0.975,
                    smooth: 2,
                    tone: 0.3,
                    max_s: 1.0,
                    release_s: 0.05,
                    pick: 0.12,
                    body: 0.4,
                    body_hz: [110.0, 230.0],
                }),
                5.8,
            ),
            Inst::Harp => (
                Sound::Pluck(PluckPatch {
                    damp: 0.998,
                    smooth: 0,
                    tone: 0.7,
                    max_s: 5.0,
                    release_s: 0.4,
                    // Plucked near the middle: rounder, a little hollow.
                    pick: 0.45,
                    body: 0.25,
                    body_hz: [180.0, 360.0],
                }),
                2.7,
            ),
            Inst::Flute => (
                Sound::Flute(FlutePatch {
                    h2: 0.2,
                    h3: 0.08,
                    breath: 0.08,
                    vib_hz: 5.0,
                    vib_depth: 0.004,
                    attack_s: 0.06,
                    release_s: 0.15,
                }),
                0.85,
            ),
            Inst::WarmPad => (
                Sound::Pad(PadPatch {
                    detune: 0.005,
                    cutoff: 900.0,
                    lfo_hz: 0.3,
                    lfo_depth: 300.0,
                    attack_s: 1.5,
                    release_s: 1.2,
                }),
                1.0,
            ),
            Inst::StringPad => (
                Sound::Pad(PadPatch {
                    detune: 0.008,
                    cutoff: 2000.0,
                    lfo_hz: 0.15,
                    lfo_depth: 500.0,
                    attack_s: 2.2,
                    release_s: 1.8,
                }),
                1.07,
            ),
            Inst::RoundBass => (Sound::Bass(ROUND), 1.0),
            Inst::SubBass => (
                Sound::Bass(BassPatch {
                    h2: 0.05,
                    sustain: 0.75,
                    decay_s: 0.6,
                    release_s: 0.12,
                    ..ROUND
                }),
                1.0,
            ),
            Inst::PluckBass => (
                // Saw through a closing filter: a plucked, upright-ish attack.
                Sound::Bass(BassPatch {
                    h2: 0.15,
                    saw: 0.7,
                    cutoff: 220.0,
                    cutoff_env: 1400.0,
                    cutoff_decay: 0.08,
                    sustain: 0.35,
                    decay_s: 0.35,
                    release_s: 0.06,
                }),
                1.4,
            ),
            Inst::Marimba => (
                modal(
                    [1.0, 3.99, 10.65, 18.0],
                    [1.0, 0.35, 0.12, 0.04],
                    [0.9, 0.25, 0.08, 0.04],
                    1.2,
                    0.0,
                ),
                2.09,
            ),
            Inst::ModalVibes => (
                Sound::Modal(ModalPatch {
                    trem_hz: 5.2,
                    trem_depth: 0.35,
                    ..modal_patch(
                        [1.0, 4.0, 10.0, 15.6],
                        [1.0, 0.3, 0.1, 0.04],
                        [3.5, 1.0, 0.3, 0.1],
                        1.0,
                    )
                }),
                1.4,
            ),
            Inst::Kalimba => (
                modal(
                    [1.0, 5.6, 15.1, 27.0],
                    [1.0, 0.25, 0.08, 0.03],
                    [1.8, 0.2, 0.06, 0.03],
                    0.8,
                    0.0,
                ),
                1.35,
            ),
            Inst::Glockenspiel => (
                modal(
                    [1.0, 2.32, 4.25, 6.63],
                    [1.0, 0.5, 0.3, 0.2],
                    [2.5, 1.2, 0.6, 0.35],
                    0.6,
                    0.0,
                ),
                1.1,
            ),
            Inst::Celesta => (
                modal(
                    [1.0, 3.0, 6.12, 9.5],
                    [1.0, 0.2, 0.1, 0.05],
                    [1.6, 0.6, 0.25, 0.1],
                    0.6,
                    0.0,
                ),
                1.33,
            ),
            Inst::MusicBox => (
                modal(
                    [1.0, 6.27, 17.55, 34.4],
                    [1.0, 0.3, 0.1, 0.03],
                    [2.2, 0.5, 0.15, 0.06],
                    0.5,
                    0.0,
                ),
                1.17,
            ),
            Inst::PickupEPiano => (
                Sound::Pickup(PickupPatch {
                    tine_ratio: 7.2,
                    tine_level: 0.25,
                    tine_decay_s: 0.15,
                    tink_level: 0.15,
                    decay_s: 2.6,
                    drive: 1.4,
                    offset: 0.5,
                    lp_hz: 5000.0,
                    release_s: 0.25,
                    trem_hz: 4.2,
                    trem_depth: 0.1,
                    reed: false,
                }),
                1.45,
            ),
            Inst::Wurli => (
                Sound::Pickup(PickupPatch {
                    tine_ratio: 3.9,
                    tine_level: 0.2,
                    tine_decay_s: 0.1,
                    tink_level: 0.1,
                    decay_s: 1.4,
                    drive: 1.8,
                    offset: 0.3,
                    lp_hz: 4000.0,
                    release_s: 0.15,
                    trem_hz: 5.5,
                    trem_depth: 0.15,
                    reed: true,
                }),
                1.24,
            ),
            Inst::FingerBass => (
                Sound::String(StringPatch {
                    pluck: 0.25,
                    pickup: 0.18,
                    finger_hz: 700.0,
                    t60: 3.0,
                    damp: 0.5,
                    inharm: 0.000_12,
                    glide_cents: 6.0,
                    thump: 0.06,
                    thump_hz: 300.0,
                    tone_hz: 2500.0,
                    release_s: 0.08,
                }),
                1.53,
            ),
            Inst::PickBass => (
                Sound::String(StringPatch {
                    pluck: 0.12,
                    pickup: 0.15,
                    finger_hz: 2400.0,
                    t60: 2.5,
                    damp: 0.35,
                    inharm: 0.000_12,
                    glide_cents: 10.0,
                    thump: 0.1,
                    thump_hz: 2500.0,
                    tone_hz: 4500.0,
                    release_s: 0.07,
                }),
                2.32,
            ),
            Inst::MutedBass => (
                // Flatwounds under a palm mute: short, round and thumpy.
                Sound::String(StringPatch {
                    pluck: 0.2,
                    pickup: 0.25,
                    finger_hz: 500.0,
                    t60: 0.45,
                    damp: 1.5,
                    inharm: 0.000_08,
                    glide_cents: 3.0,
                    thump: 0.08,
                    thump_hz: 200.0,
                    tone_hz: 1200.0,
                    release_s: 0.05,
                }),
                3.05,
            ),
            Inst::LadderBass => (
                Sound::Ladder(LadderPatch {
                    square: 0.3,
                    sub: 0.3,
                    cutoff: 180.0,
                    env: 900.0,
                    env_decay: 0.12,
                    res: 0.45,
                    drive: 1.5,
                    sustain: 0.6,
                    decay_s: 0.5,
                    release_s: 0.08,
                }),
                2.16,
            ),
            Inst::JunoPad => (
                Sound::Juno(JunoPatch {
                    pulse: 0.6,
                    pwm_hz: 0.4,
                    pwm_depth: 0.6,
                    sub: 0.35,
                    cutoff: 900.0,
                    env: 500.0,
                    attack_s: 1.2,
                    release_s: 1.5,
                }),
                1.0,
            ),
            Inst::TapeFlute => (
                Sound::Tron(TronPatch {
                    strings: false,
                    wow_cents: 8.0,
                    hiss: 0.03,
                    attack_s: 0.12,
                    release_s: 0.4,
                }),
                0.59,
            ),
            Inst::TapeStrings => (
                Sound::Tron(TronPatch {
                    strings: true,
                    wow_cents: 6.0,
                    hiss: 0.03,
                    attack_s: 0.2,
                    release_s: 0.5,
                }),
                1.0,
            ),
            Inst::VowelPad => (
                Sound::Vowel(VowelPatch {
                    noise: 0.15,
                    morph_hz: 0.07,
                    q: 0.15,
                    attack_s: 1.4,
                    release_s: 1.6,
                }),
                1.48,
            ),
        };
        Patch { sound, gain }
    }

    /// Where this instrument's part is low-passed (Hz, lowest and highest),
    /// one cutoff rolled per track (docs/PLAN2.md M1): in the references
    /// the keys stop between 1 and 3 kHz, and only drums, crackle and
    /// reverb reach higher. Scaled per mood by `MoodParams::tone`. The
    /// basses are not filtered here (`None`).
    pub fn tone_range(self) -> Option<(f32, f32)> {
        match self {
            Inst::EPiano | Inst::Organ => Some((1800.0, 3500.0)),
            Inst::Vibes | Inst::Bells => Some((2500.0, 4500.0)),
            Inst::Nylon | Inst::MutedGuitar | Inst::Harp => Some((2000.0, 3500.0)),
            Inst::Flute => Some((2500.0, 4000.0)),
            Inst::WarmPad | Inst::StringPad => Some((900.0, 2000.0)),
            Inst::RoundBass
            | Inst::SubBass
            | Inst::PluckBass
            | Inst::FingerBass
            | Inst::PickBass
            | Inst::MutedBass
            | Inst::LadderBass => None,
            Inst::Marimba | Inst::Kalimba => Some((1800.0, 3500.0)),
            Inst::ModalVibes | Inst::Celesta => Some((2500.0, 4500.0)),
            Inst::Glockenspiel | Inst::MusicBox => Some((3000.0, 5000.0)),
            Inst::PickupEPiano | Inst::Wurli => Some((1800.0, 3500.0)),
            Inst::JunoPad | Inst::TapeFlute | Inst::TapeStrings | Inst::VowelPad => {
                Some((900.0, 2000.0))
            }
        }
    }

    /// The preset with small random changes, rolled once per track.
    /// Only timbre varies, never pitch, so chords stay in tune.
    pub fn patch(self, rng: &mut Rng) -> Patch {
        let mut p = self.preset();
        let mut r = |lo: f32, hi: f32| rng.range(lo, hi);
        match &mut p.sound {
            Sound::Fm(f) => {
                f.index *= r(0.8, 1.2);
                f.tine_level *= r(0.7, 1.3);
                f.decay_s *= r(0.8, 1.25);
                f.trem_depth *= r(0.7, 1.3);
            }
            // Four draws, like the FM patch it replaced, so a seed's
            // music stays the same.
            Sound::Rhodes(e) => {
                e.body_index *= r(0.8, 1.2);
                let t = r(0.7, 1.3);
                e.tine_level *= t;
                e.bark *= t;
                e.decay_s *= r(0.8, 1.25);
                let w = r(0.5, 1.5);
                e.trem_depth *= w;
                e.detune_cents *= w.sqrt();
            }
            Sound::Pluck(k) => {
                // Scale the loss, not the gain, so damp stays below 1.
                k.damp = 1.0 - (1.0 - k.damp) * r(0.7, 1.4);
                k.tone = (k.tone * r(0.85, 1.15)).min(0.95);
            }
            Sound::Pad(d) => {
                d.cutoff *= r(0.8, 1.25);
                d.detune *= r(0.7, 1.4);
                d.lfo_hz *= r(0.7, 1.4);
            }
            Sound::Bass(b) => {
                b.h2 *= r(0.7, 1.3);
                b.cutoff *= r(0.8, 1.25);
                b.decay_s *= r(0.8, 1.25);
            }
            Sound::Organ(o) => {
                o.levels[1] *= r(0.6, 1.4);
                o.levels[2] *= r(0.5, 1.5);
                o.perc *= r(0.5, 1.3);
            }
            Sound::Flute(f) => {
                f.breath *= r(0.7, 1.4);
                f.vib_hz *= r(0.85, 1.15);
                f.vib_depth *= r(0.7, 1.3);
            }
            Sound::Modal(m) => {
                m.hardness *= r(0.7, 1.4);
                let d = r(0.8, 1.25);
                for x in &mut m.decays {
                    *x *= d;
                }
                m.trem_depth *= r(0.7, 1.3);
            }
            Sound::String(b) => {
                b.pickup *= r(0.85, 1.15);
                b.finger_hz *= r(0.8, 1.25);
                b.tone_hz *= r(0.8, 1.25);
            }
            Sound::Ladder(l) => {
                l.cutoff *= r(0.8, 1.25);
                l.res *= r(0.7, 1.2);
                l.env *= r(0.8, 1.25);
            }
            Sound::Juno(j) => {
                j.cutoff *= r(0.8, 1.25);
                j.pwm_hz *= r(0.7, 1.4);
                j.sub *= r(0.6, 1.3);
            }
            Sound::Tron(t) => {
                t.wow_cents *= r(0.6, 1.5);
                t.hiss *= r(0.5, 1.5);
            }
            Sound::Vowel(v) => {
                v.morph_hz *= r(0.6, 1.5);
                v.noise *= r(0.6, 1.4);
            }
            Sound::Pickup(e) => {
                e.drive *= r(0.85, 1.2);
                e.tine_level *= r(0.7, 1.3);
                e.decay_s *= r(0.8, 1.25);
                e.trem_depth *= r(0.5, 1.5);
            }
        }
        p
    }
}

/// A4 prototype shared by the dry study and the production audition.
#[cfg(feature = "listening")]
#[derive(Clone)]
pub struct FluteArticulation {
    air_hp: crate::fx::Biquad,
    air_lp: crate::fx::Biquad,
    phase: f32,
    register: f32,
    delay: f32,
    attack: f32,
    chiff: f32,
    vib_hz: f32,
    vib_depth: f32,
}

#[cfg(feature = "listening")]
impl FluteArticulation {
    pub const CONNECT_S: f32 = 0.1;
    pub const TAIL_S: f32 = 0.8;

    pub fn new(sr: f32, midi: f32, connected: bool, vib_hz: f32, vib_depth: f32) -> Self {
        let hz = crate::theory::midi_to_hz(midi);
        let (delay, attack, chiff) = if connected {
            (0.0, 0.028, 0.24)
        } else {
            (0.014, 0.064, 0.72)
        };
        Self {
            air_hp: crate::fx::Biquad::highpass(sr, hz * 0.9, 0.707),
            air_lp: crate::fx::Biquad::lowpass(sr, hz * 3.2, 0.707),
            phase: 0.0,
            register: ((midi - 67.0) / 18.0).clamp(0.0, 1.0),
            delay,
            attack,
            chiff,
            vib_hz,
            vib_depth,
        }
    }

    /// Render at the performed frequency. The caller applies voice gain.
    pub fn next(
        &mut self,
        sr: f32,
        hz: f32,
        t: f32,
        release: f32,
        velocity: f32,
        noise: f32,
    ) -> f32 {
        let smooth = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let grow = smooth((t - self.delay) / self.attack);
        let hold = (-release / 0.135).exp();
        let pressure = (0.32 + 0.47 * velocity + 0.21 * self.register) * grow * hold;
        let tone = (self.phase * TAU).sin()
            + (0.085 + 0.26 * pressure) * (2.0 * self.phase * TAU).sin()
            + (0.028 + 0.11 * pressure) * (3.0 * self.phase * TAU).sin();
        let vib = ((t - 0.25) / 0.4).clamp(0.0, 1.0);
        self.phase = (self.phase
            + hz * (1.0 + self.vib_depth * vib * (TAU * self.vib_hz * t).sin()) / sr)
            .fract();
        let air = self.air_lp.process(self.air_hp.process(noise));
        let breath = smooth(t / 0.007) * (0.10 * pressure + self.chiff * (-t / 0.047).exp());
        tone * grow * hold + air * breath
    }
}

// Intentionally unboxed: a fixed-size buffer avoids heap allocation per note.
#[allow(clippy::large_enum_variant)]
#[derive(Clone)]
pub enum Kind {
    Fm {
        p: FmPatch,
        phase_c: Phase,
        phase_m: Phase,
        phase_t: Phase,
        /// The index, tine and decay envelopes, and the tremolo.
        env: [Fall; 3],
        trem: Turn,
    },
    Rhodes {
        p: RhodesPatch,
        /// Carrier and modulator phases of the three pairs.
        phases: [Phase; 6],
        /// The body index, tine index, tine level and decay envelopes, and
        /// the tremolo.
        env: [Fall; 4],
        trem: Turn,
    },
    Bass {
        p: BassPatch,
        phase: f32,
        lp: f32,
    },
    Pad {
        p: PadPatch,
        phases: [Phase; 3],
        lp: f32,
    },
    /// Karplus-Strong plucked string, tuned with a fractional-delay all-pass.
    Pluck {
        p: PluckPatch,
        buf: [f32; KS_LEN],
        len: usize,
        idx: usize,
        /// Previous delay-line output, for the two-point average.
        avg_prev: f32,
        /// Tuning all-pass coefficient and state.
        ap_coef: f32,
        ap_x1: f32,
        ap_y1: f32,
        last: f32,
        /// Body resonators: (low, band) state and frequency coefficient.
        body: [[f32; 2]; 2],
        body_f: [f32; 2],
    },
    Organ {
        p: OrganPatch,
        phases: [f32; 3],
    },
    Flute {
        p: FlutePatch,
        phase: f32,
        breath_lp: f32,
    },
    #[cfg(feature = "listening")]
    ArticulatedFlute(FluteArticulation),
    /// Four resonators (state `y`, coefficients `c` = [a1, a2, b0] set on
    /// the first sample) struck by a pulse `w` samples wide.
    Modal {
        p: ModalPatch,
        y: [[f32; 2]; 4],
        /// Per partial: the resonator's two feedback coefficients, its
        /// input gain, and the square of `sin ω` times the amplitude
        /// under which it counts as silent.
        c: [[f32; 4]; 4],
        w: f32,
        ready: bool,
        trem: Turn,
    },
    /// Per partial: the oscillator (re, im), its base angle per sample,
    /// decay per sample and rotation (cos, sin) at the current pitch.
    String {
        p: StringPatch,
        re: [f32; STRING_PARTIALS],
        im: [f32; STRING_PARTIALS],
        w: [f32; STRING_PARTIALS],
        d: [f32; STRING_PARTIALS],
        rot: [[f32; 2]; STRING_PARTIALS],
        n: usize,
        f0: f32,
        ratio: f32,
        lp: [f32; 3],
        noise: u32,
    },
    Ladder {
        p: LadderPatch,
        phases: [f32; 2],
        y: [f32; 4],
    },
    Juno {
        p: JunoPatch,
        phases: [Phase; 2],
        lp: [f32; 2],
        pwm_phase: Phase,
    },
    /// `wow`: this note's rate (Hz) and phase; `bp`: high-pass and low-pass
    /// states; `noise`: the hiss's generator.
    Tron {
        p: TronPatch,
        phases: [f32; 3],
        wow: [f32; 2],
        bp: [f32; 3],
        noise: u32,
    },
    /// State-variable formant filters (low, band) and the morph's phase.
    Vowel {
        p: VowelPatch,
        phase: f32,
        svf: [[f32; 2]; 3],
        morph: f32,
        noise: u32,
    },
    Pickup {
        p: PickupPatch,
        phases: [Phase; 3],
        prev: f32,
        lp: f32,
        /// The body (also the note's decay), tine and tink envelopes, and
        /// the tremolo.
        env: [Fall; 3],
        trem: Turn,
    },
    /// 808-style kick: a sine whose pitch falls fast to the kit's note,
    /// a click on top, driven into a soft clipper.
    Kick {
        k: DrumKit,
        phase: f32,
        hp: f32,
        prev: f32,
    },
    /// 808-style snare: two tuned head modes and band-passed noise.
    Snare {
        k: DrumKit,
        lp: f32,
        hp: f32,
        phases: [f32; 2],
    },
    /// 808-style hi-hat: six square oscillators and noise, high-passed.
    /// The open hat has a long tail that its gate cuts short (choke).
    Hat {
        k: DrumKit,
        open: bool,
        phases: [f32; 6],
        hp: [f32; 2],
        prev: [f32; 2],
        lp: f32,
    },
    /// Rimshot / side stick: a click and two short wooden tones.
    Rim {
        phases: [f32; 2],
        hp: f32,
        prev: f32,
    },
    /// Shaker: band-passed noise with a soft attack.
    Shaker {
        lp: f32,
        hp: f32,
    },
    /// Tambourine, shaken: bright noise and three inharmonic jingle tones
    /// it rattles (the sines ride on the noise's envelope).
    Tambourine {
        lp: f32,
        hp: f32,
        phases: [f32; 3],
    },
    /// Conga or tumba: a drum head at `hz` whose pitch falls a little
    /// after the strike, and a short slap of noise.
    Conga {
        hz: f32,
        decay: f32,
        phase: f32,
        lp: f32,
    },
    /// A recorded hit from the engine's `SampleBank`, read at `pos` and
    /// advanced by `step` source samples per output sample (its rate over
    /// ours, times the kit's pitch). `open` marks an open hat, which a
    /// closed hat chokes. Rendered by `Voice::tick_sample`.
    Sample {
        buf: usize,
        pos: f64,
        step: f64,
        open: bool,
        /// Release time constant once the gate closes (s): 10 ms for
        /// drums (a choked open hat), an instrument's damper for notes.
        release: f32,
    },
}

impl Kind {
    pub(crate) fn recorded_step(source_rate: f32, sr: f32, semitones: f32) -> f64 {
        source_rate as f64 / sr as f64 * 2f64.powf((semitones / 12.0) as f64)
    }

    /// A melodic recording shifted by `semitones` at the output rate.
    #[inline]
    pub fn recorded_note(
        buf: usize,
        source_rate: f32,
        sr: f32,
        semitones: f32,
        release: f32,
    ) -> Self {
        Self::Sample {
            buf,
            pos: 0.0,
            step: Self::recorded_step(source_rate, sr, semitones),
            open: false,
            release,
        }
    }

    /// Fresh voice state for a melodic patch. `rng` sets free-running
    /// oscillator phases (pads), so stacked pad notes don't phase-lock.
    pub fn from_patch(patch: &Patch, rng: &mut Rng) -> Kind {
        match patch.sound {
            Sound::Fm(p) => Kind::Fm {
                p,
                phase_c: Phase(0),
                phase_m: Phase(0),
                phase_t: Phase(0),
                env: [Fall::START; 3],
                trem: Turn::START,
            },
            Sound::Bass(p) => Kind::Bass {
                p,
                phase: 0.0,
                lp: 0.0,
            },
            Sound::Pad(p) => Kind::Pad {
                p,
                phases: [
                    Phase::at(rng.f32()),
                    Phase::at(rng.f32()),
                    Phase::at(rng.f32()),
                ],
                lp: 0.0,
            },
            Sound::Rhodes(p) => Kind::Rhodes {
                p,
                phases: [Phase(0); 6],
                env: [Fall::START; 4],
                trem: Turn::START,
            },
            Sound::Pluck(p) => Kind::Pluck {
                p,
                buf: [0.0; KS_LEN],
                len: 0,
                idx: 0,
                avg_prev: 0.0,
                ap_coef: 0.0,
                ap_x1: 0.0,
                ap_y1: 0.0,
                last: 0.0,
                body: [[0.0; 2]; 2],
                body_f: [0.0; 2],
            },
            Sound::Organ(p) => Kind::Organ {
                p,
                phases: [0.0; 3],
            },
            Sound::Flute(p) => Kind::Flute {
                p,
                phase: 0.0,
                breath_lp: 0.0,
            },
            Sound::String(p) => Kind::String {
                p,
                re: [0.0; STRING_PARTIALS],
                im: [0.0; STRING_PARTIALS],
                w: [0.0; STRING_PARTIALS],
                d: [0.0; STRING_PARTIALS],
                rot: [[1.0, 0.0]; STRING_PARTIALS],
                n: 0,
                f0: 0.0,
                ratio: 0.0,
                lp: [0.0; 3],
                noise: rng.below(1 << 30) as u32 | 1,
            },
            Sound::Ladder(p) => Kind::Ladder {
                p,
                phases: [rng.f32(), rng.f32()],
                y: [0.0; 4],
            },
            Sound::Juno(p) => Kind::Juno {
                p,
                phases: [Phase::at(rng.f32()), Phase::at(rng.f32())],
                lp: [0.0; 2],
                pwm_phase: Phase::at(rng.f32()),
            },
            Sound::Tron(p) => Kind::Tron {
                p,
                phases: [rng.f32(), rng.f32(), rng.f32()],
                wow: [rng.range(0.4, 1.0), rng.f32()],
                bp: [0.0; 3],
                noise: rng.below(1 << 30) as u32 | 1,
            },
            Sound::Vowel(p) => Kind::Vowel {
                p,
                phase: rng.f32(),
                svf: [[0.0; 2]; 3],
                morph: rng.f32(),
                noise: rng.below(1 << 30) as u32 | 1,
            },
            Sound::Modal(p) => Kind::Modal {
                p,
                y: [[0.0; 2]; 4],
                c: [[0.0; 4]; 4],
                w: 1.0,
                ready: false,
                trem: Turn::START,
            },
            Sound::Pickup(p) => Kind::Pickup {
                p,
                phases: [Phase(0); 3],
                prev: 0.0,
                lp: 0.0,
                env: [Fall::START; 3],
                trem: Turn::START,
            },
        }
    }
}

/// PolyBLEP correction for a saw at phase `t` (0..1) with phase step `dt`.
/// Smooths the discontinuity to cut aliasing (Välimäki & Huovilainen 2007).
fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// Band-limited saw in [-1, 1].
fn saw(phase: f32, dt: f32) -> f32 {
    2.0 * phase - 1.0 - poly_blep(phase, dt)
}

/// One-pole low-pass coefficient for `cutoff` Hz.
/// Key scaling around middle C at frequency `f`, ks = 261.6 / f within
/// 0.25 to 4, raised to 0.4 and to 0.5 (Rhodes, pickup e-piano).
/// e^(−rate·t) at t = 0, 1/sr, 2/sr, …: a running product, one multiply
/// a sample in place of an `exp` (docs/PLAN3.md R0). In `f64`, so after
/// minutes it is still within an `f32` rounding of the `exp`. The rate is
/// read on the first sample and must not change after.
#[derive(Clone, Copy)]
pub struct Fall {
    v: f64,
    k: f64,
}

impl Fall {
    pub const START: Fall = Fall { v: 1.0, k: -1.0 };

    #[inline]
    pub fn next(&mut self, rate: f32, sr: f32) -> f32 {
        if self.k < 0.0 {
            self.k = (-f64::from(rate) / f64::from(sr)).exp();
        }
        let y = self.v as f32;
        self.v = if self.v < 1e-30 { 0.0 } else { self.v * self.k };
        y
    }
}

/// cos(2π·hz·t) at t = 0, 1/sr, 2/sr, …: an integer phase (Q5), so it
/// neither drifts nor grows over a note. `hz` is read on the first sample.
#[derive(Clone, Copy)]
pub struct Turn {
    phase: u32,
    inc: Option<u32>,
}

impl Turn {
    pub const START: Turn = Turn {
        phase: 0,
        inc: None,
    };

    #[inline]
    pub fn next(&mut self, hz: f32, sr: f32) -> f32 {
        let inc = *self.inc.get_or_insert_with(|| sine::inc(hz, sr));
        let y = sine::cosine(self.phase);
        self.phase = self.phase.wrapping_add(inc);
        y
    }
}

fn ks_powers(f: f32) -> [f32; 2] {
    let ks = (261.6 / f).clamp(0.25, 4.0);
    [ks.powf(0.4), ks.powf(0.5)]
}

fn one_pole(cutoff: f32, sr: f32) -> f32 {
    1.0 - (-TAU * cutoff.min(sr * 0.45) / sr).exp()
}

#[derive(Clone)]
pub struct Voice {
    #[cfg(feature = "listening")]
    pub(crate) score: Option<crate::score_trace::ScoreVoice>,
    #[cfg(feature = "listening")]
    pub(crate) listening_muted: bool,
    pub kind: Kind,
    pub bus: Bus,
    /// Samples since note-on. Negative = still waiting (swing/humanize delay).
    t: i64,
    freq: f32,
    vel: f32,
    /// Note length in samples (gate). Release starts after this.
    gate: i64,
    pub pan: f32,
    gain: f32,
    noise: Rng,
    done: bool,
    /// The loudest sample so far in this stretch of 256 frames, and in
    /// the last whole one: how loud the voice is now, for telling whether
    /// stealing it can be heard (`Engine::stolen`).
    peak_now: f32,
    peak_last: f32,
    /// Brightness that follows the playing (`set_tone`): a one-pole
    /// low-pass at `tone_hz` (0 = none) that closes by `tone_close`
    /// octaves over the note's first `TONE_CLOSE_S`.
    tone_hz: f32,
    tone_close: f32,
    tone_a: f32,
    tone_lp: f32,
    /// Articulation (docs/PLAN2.md P2): a bend from `bend_cents` back to
    /// the note over `bend_s` (a scoop or a slide), and vibrato of
    /// `vib_cents` at `vib_hz` that fades in from `vib_delay_s`.
    bend_cents: f32,
    bend_s: f32,
    vib_cents: f32,
    vib_hz: f32,
    vib_delay_s: f32,
    detune_cents: f32,
    /// A slow fade in over this many samples (0 = none, C5).
    attack: f32,
    /// Values kept until their input changes (docs/PLAN3.md R0), so the
    /// voice computes them once a note, not once a sample:
    /// - `by_f`, from the frequency: the key-scaling powers ks^0.4 and
    ///   ks^0.5 (Rhodes, pickup e-piano);
    /// - `by_sr`, from the sample rate with the patch fixed: the Rhodes's
    ///   detune ratio, the pickup's and the string's one-pole coefficients;
    /// - `pan`, from the pan: the left and right gains.
    by_f: Memo<2>,
    by_sr: Memo<2>,
    pan_gains: Memo<2>,
}

/// A modal resonator under this amplitude is silent; a note ends when
/// all of them are.
const MODAL_QUIET: f32 = 1e-5;

/// How long vibrato takes to reach its depth once it starts (s).
const VIB_FADE_S: f32 = 0.3;

/// How long a note's brightness takes to close (s), see `Voice::set_tone`.
const TONE_CLOSE_S: f32 = 1.5;
/// The tone filter's coefficient is updated every this many samples.
const TONE_EVERY: i64 = 32;

impl Voice {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        kind: Kind,
        bus: Bus,
        freq: f32,
        vel: f32,
        delay: i64,
        gate: i64,
        pan: f32,
        gain: f32,
        seed: u64,
    ) -> Self {
        Self {
            #[cfg(feature = "listening")]
            score: None,
            #[cfg(feature = "listening")]
            listening_muted: false,
            kind,
            bus,
            t: -delay.max(0),
            freq,
            vel,
            gate,
            pan,
            gain,
            noise: Rng::new(seed),
            done: false,
            peak_now: 0.0,
            peak_last: 0.0,
            tone_hz: 0.0,
            tone_close: 0.0,
            tone_a: 1.0,
            tone_lp: 0.0,
            bend_cents: 0.0,
            bend_s: 0.0,
            vib_cents: 0.0,
            vib_hz: 0.0,
            vib_delay_s: 0.0,
            detune_cents: 0.0,
            attack: 0.0,
            by_f: Memo::new(),
            by_sr: Memo::new(),
            pan_gains: Memo::new(),
        }
    }

    /// The equal-power gains of `pan`, left and right.
    #[inline]
    pub fn pan_gains(&mut self) -> [f32; 2] {
        self.pan_gains.get(self.pan, |pan| {
            [(0.5 * (1.0 - pan)).sqrt(), (0.5 * (1.0 + pan)).sqrt()]
        })
    }

    /// Fade the note in over `seconds`, whatever its instrument (C5).
    pub fn set_attack(&mut self, sr: f32, seconds: f32) {
        self.attack = seconds * sr;
    }

    /// The fade-in's gain at sample `t` of the note.
    fn fade_in(&self, t: i64) -> f32 {
        if self.attack > 0.0 {
            let x = (t as f32 / self.attack).min(1.0);
            x * x * (3.0 - 2.0 * x)
        } else {
            1.0
        }
    }

    /// Play the note `cents` off its pitch throughout.
    pub fn set_detune(&mut self, cents: f32) {
        self.detune_cents = cents;
    }

    /// Start the note `cents` off its pitch and bend to it over `seconds`
    /// (a scoop of a few tens of cents, or a slide from a semitone below).
    pub fn set_bend(&mut self, cents: f32, seconds: f32) {
        self.bend_cents = cents;
        self.bend_s = seconds.max(1e-3);
    }

    /// Vibrato of ±`cents` at `hz`, starting `delay_s` into the note and
    /// fading in over 0.3 s.
    pub fn set_vibrato(&mut self, cents: f32, hz: f32, delay_s: f32) {
        self.vib_cents = cents;
        self.vib_hz = hz;
        self.vib_delay_s = delay_s;
    }

    /// The pitch factor at `ts` seconds into the note: 1 without a bend or
    /// vibrato.
    fn pitch(&self, ts: f32) -> f32 {
        let mut cents = self.detune_cents;
        if ts < self.bend_s {
            cents += self.bend_cents * (1.0 - ts / self.bend_s);
        }
        if self.vib_cents > 0.0 && ts > self.vib_delay_s {
            let t = ts - self.vib_delay_s;
            let fade = (t / VIB_FADE_S).min(1.0);
            cents += self.vib_cents * fade * sine::sin_turns(self.vib_hz * t);
        }
        if cents == 0.0 {
            1.0
        } else {
            // 2^(c / 1200) to second order: within 0.02 cents up to a
            // semitone.
            let x = cents * (std::f32::consts::LN_2 / 1200.0);
            1.0 + x * (1.0 + 0.5 * x)
        }
    }

    /// Give the voice a brightness of its own: a one-pole low-pass at
    /// `hz` that closes by `close` octaves over the note's first 1.5 s, as
    /// a struck string or tine loses its highs while it rings. The caller
    /// sets `hz` from the velocity (soft notes darker). 0 turns it off.
    pub fn set_tone(&mut self, hz: f32, close: f32) {
        self.tone_hz = hz;
        self.tone_close = close;
    }

    /// The tone filter on one output sample (`set_tone`).
    fn tone(&mut self, x: f32, sr: f32) -> f32 {
        if self.tone_hz <= 0.0 {
            return x;
        }
        // `t` has already moved past this sample.
        let t = self.t - 1;
        if t % TONE_EVERY == 0 {
            let closing = (t as f32 / (TONE_CLOSE_S * sr)).min(1.0);
            let hz = self.tone_hz * 2f32.powf(-self.tone_close * closing);
            self.tone_a = one_pole(hz, sr);
        }
        self.tone_lp += self.tone_a * (x - self.tone_lp);
        self.tone_lp
    }

    #[cfg(feature = "listening")]
    pub(crate) fn score_pitch(
        &self,
        sr: f32,
        frame: u64,
        interval: i64,
    ) -> Option<crate::movement::PitchObservation> {
        let id = self.score.as_ref()?.id;
        // The beginning of a note, sampled every 5 ms, covers the bend
        // and the fade into vibrato. Use the same factor as the next tick.
        if self.done || self.t < 0 || self.t > (sr * 1.5) as i64 || self.t % interval != 0 {
            return None;
        }
        let ratio = self.pitch(self.t as f32 / sr);
        let source_samples_per_frame = match self.kind {
            Kind::Sample { step, .. } => Some(step * f64::from(ratio)),
            _ => None,
        };
        Some(crate::movement::PitchObservation {
            id,
            frame,
            age_frames: self.t,
            ratio,
            source_samples_per_frame,
        })
    }

    // Called after a tick. The first release sample is at gate + 1.
    #[cfg(feature = "listening")]
    pub(crate) fn score_releasing(&self) -> bool {
        self.t - 1 > self.gate
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    /// Note one output sample for `level`.
    #[inline]
    pub fn note_level(&mut self, s: f32) {
        self.peak_now = self.peak_now.max(s.abs());
    }

    /// Start a new stretch for `level` (every 256 frames).
    pub fn roll_level(&mut self) {
        self.peak_last = self.peak_now;
        self.peak_now = 0.0;
    }

    /// The voice's recent peak (linear, full scale 1): the larger of the
    /// stretch so far and the last whole one.
    pub fn level(&self) -> f32 {
        self.peak_now.max(self.peak_last)
    }

    /// End the note `after` samples from now (an open hat choked by the
    /// next closed hat). Never lengthens it.
    pub fn choke(&mut self, after: i64) {
        self.gate = self.gate.min(self.t + after);
    }

    /// Render one sample of a `Kind::Sample` voice from its buffer: cubic
    /// interpolation, scaled by velocity and gain, with an exponential
    /// release once the gate closes (a choked open hat, a key let go).
    pub fn tick_sample(&mut self, sr: f32, data: &[i16]) -> f32 {
        if self.done {
            return 0.0;
        }
        if self.t < 0 {
            self.t += 1;
            return 0.0;
        }
        let ratio = self.pitch(self.t as f32 / sr) as f64;
        let Kind::Sample {
            pos, step, release, ..
        } = &mut self.kind
        else {
            self.done = true;
            return 0.0;
        };
        let i = *pos as usize;
        if i + 1 >= data.len() {
            self.done = true;
            return 0.0;
        }
        let frac = (*pos - i as f64) as f32;
        // Cubic (Hermite) between the four nearest samples: playing 22 to
        // 26 kHz recordings at 44.1 kHz, linear interpolation leaves images
        // of the highs that sound fizzy, on hats most of all.
        let x0 = pcm(if i > 0 { data[i - 1] } else { data[i] });
        let (x1, x2) = (pcm(data[i]), pcm(data[i + 1]));
        let x3 = data.get(i + 2).map_or(x2, |&s| pcm(s));
        let c1 = 0.5 * (x2 - x0);
        let c2 = x0 - 2.5 * x1 + 2.0 * x2 - 0.5 * x3;
        let c3 = 0.5 * (x3 - x0) + 1.5 * (x1 - x2);
        let s = ((c3 * frac + c2) * frac + c1) * frac + x1;
        *pos += *step * ratio;
        let env = if self.t > self.gate {
            let e = (-((self.t - self.gate) as f32) / (*release * sr)).exp();
            if e < 1e-3 {
                self.done = true;
            }
            e
        } else {
            1.0
        };
        let out = s * env * self.vel * self.gain * self.fade_in(self.t);
        self.t += 1;
        self.tone(out, sr)
    }

    /// Render one sample at sample rate `sr`.
    pub fn tick(&mut self, sr: f32) -> f32 {
        if self.done {
            return 0.0;
        }
        if self.t < 0 {
            self.t += 1;
            return 0.0;
        }
        let ts = self.t as f32 / sr; // seconds since note-on
        let released = self.t > self.gate;
        let rel_t = if released {
            (self.t - self.gate) as f32 / sr
        } else {
            0.0
        };
        // Release envelope for a given release time constant.
        let release = |tau: f32| {
            if released {
                (-rel_t / tau).exp()
            } else {
                1.0
            }
        };
        self.t += 1;
        let f = self.freq * self.pitch(ts);
        let vel = self.vel;

        let out = match &mut self.kind {
            Kind::Fm {
                p,
                phase_c,
                phase_m,
                phase_t,
                env,
                trem,
            } => {
                let index =
                    (p.index + p.index_vel * vel) * env[0].next(p.index_decay, sr) + p.index_floor;
                let m = phase_m.sin();
                let tine = phase_t.sin() * env[1].next(p.tine_decay, sr) * p.tine_level * vel;
                let c = sine::sine(phase_c.0.wrapping_add(sine::radians(index * m)));
                phase_c.step(f, sr);
                phase_m.step(f * p.mod_ratio, sr);
                phase_t.step(f * p.tine_ratio, sr);
                let attack = (ts / 0.003).min(1.0);
                let decay = env[2].next(1.0 / p.decay_s, sr);
                let trem = 1.0 - p.trem_depth * 0.5 * (1.0 - trem.next(p.trem_hz, sr));
                let rel = release(p.release_s);
                if released && rel < 1e-4 || decay < 1e-4 {
                    self.done = true;
                }
                (c + tine) * attack * decay * trem * rel * vel
            }
            Kind::Rhodes {
                p,
                phases,
                env,
                trem,
            } => {
                // Key scaling around middle C: higher notes darker, shorter.
                // From the note's own pitch, not the bent or vibrating one.
                let [ks04, ks05] = self.by_f.get(self.freq, ks_powers);
                let bright = ks04.min(1.5);
                let v2 = vel * vel;
                let body_i = (p.body_index * (0.3 + 0.7 * v2) * env[0].next(p.body_decay, sr)
                    + p.body_floor)
                    * bright;
                let tine_i = p.tine_index * vel * env[1].next(p.tine_decay, sr) * bright;
                let [det, _] = self
                    .by_sr
                    .get(sr, |_| [2f32.powf(p.detune_cents / 1200.0), 0.0]);
                let pm = |c: Phase, i: f32, m: Phase| {
                    sine::sine(c.0.wrapping_add(sine::radians(i * m.sin())))
                };
                let s1 = pm(phases[0], body_i, phases[1]);
                let s2 = pm(phases[2], tine_i, phases[3]);
                let s3 = pm(phases[4], 0.5 * body_i, phases[5]);
                let ratios = [1.0, 1.0, 1.0, p.tine_ratio, det, det];
                for (ph, r) in phases.iter_mut().zip(ratios) {
                    ph.step(f * r, sr);
                }
                let tine_env = env[2].next(p.tine_decay * 0.4, sr);
                let mut x = (s1 + p.tine_level * tine_env * s2 + p.detune_level * s3)
                    / (1.0 + p.tine_level + p.detune_level);
                // Bark: a touch of even-harmonic drive on hard notes.
                let drive = p.bark * v2;
                x = (x + drive * x * x) / (1.0 + drive);
                let attack = (ts / 0.002).min(1.0);
                let decay = env[3].next(1.0 / (p.decay_s * ks05.clamp(0.35, 1.6)), sr);
                let trem = 1.0 - p.trem_depth * 0.5 * (1.0 - trem.next(p.trem_hz, sr));
                let rel = release(p.release_s);
                if released && rel < 1e-4 || decay < 1e-4 {
                    self.done = true;
                }
                x * attack * decay * trem * rel * vel
            }
            Kind::String {
                p,
                re,
                im,
                w,
                d,
                rot,
                n,
                f0,
                ratio,
                lp,
                noise,
            } => {
                if *f0 == 0.0 {
                    // Pluck the string: each partial's level and decay.
                    *f0 = f;
                    // Softer plucks are much rounder.
                    let fc = p.finger_hz * (0.15 + vel).powf(1.5);
                    let t60 = p.t60 * (41.2 / f).powf(0.3);
                    let mut sum = 0.0;
                    for k in 0..STRING_PARTIALS {
                        let kf = (k + 1) as f32;
                        let hz = f * kf * (1.0 + p.inharm * kf * kf).sqrt();
                        if hz > (sr * 0.45).min(8000.0) {
                            break;
                        }
                        let shape = (PI * kf * p.pluck).sin() / (kf * kf);
                        let finger = 1.0 / (1.0 + (hz / fc).powi(2));
                        let pickup = (PI * kf * p.pickup).sin().abs() * kf;
                        let a = shape * finger * pickup;
                        // Start at zero phase on the imaginary part: no click.
                        re[k] = a;
                        im[k] = 0.0;
                        w[k] = TAU * hz / sr;
                        let t = t60 / (1.0 + p.damp * (hz / 1000.0).powi(2));
                        d[k] = (-6.91 / (t * sr)).exp();
                        sum += a.abs();
                        *n = k + 1;
                    }
                    let norm = 1.0 / sum.max(1e-6);
                    for a in re.iter_mut().take(*n) {
                        *a *= norm;
                    }
                }
                // The pitch: bends and vibrato, and the tension glide.
                let glide = p.glide_cents * vel * (-ts / 0.04).exp();
                let g = f / *f0 * (1.0 + glide / 1731.0);
                if (g - *ratio).abs() > 1e-6 {
                    *ratio = g;
                    for (r, &wk) in rot.iter_mut().zip(w.iter()).take(*n) {
                        let (s, c) = (wk * g).sin_cos();
                        *r = [c, s];
                    }
                }
                let mut out = 0.0;
                for k in 0..*n {
                    let [c, s] = rot[k];
                    let (a, b) = (re[k], im[k]);
                    re[k] = flush(d[k] * (a * c - b * s));
                    im[k] = flush(d[k] * (a * s + b * c));
                    out += im[k];
                }
                // The thump's and the tone's one-pole coefficients.
                let [thump_k, tone_k] = self
                    .by_sr
                    .get(sr, |sr| [one_pole(p.thump_hz, sr), one_pole(p.tone_hz, sr)]);
                // The thump of the finger or the click of the pick.
                let len = 0.004 * sr;
                let i = ts * sr;
                if i < len {
                    *noise ^= *noise << 13;
                    *noise ^= *noise >> 17;
                    *noise ^= *noise << 5;
                    let x = (*noise as f32 / u32::MAX as f32) * 2.0 - 1.0;
                    let env = (1.0 - i / len).powi(2);
                    lp[2] += thump_k * (x * env - lp[2]);
                }
                out += p.thump * vel * lp[2] * 4.0;
                if i >= len {
                    lp[2] *= 0.99;
                }
                lp[0] += tone_k * (out - lp[0]);
                lp[1] += tone_k * (lp[0] - lp[1]);
                let rel = release(p.release_s);
                let quiet = re[0] * re[0] + im[0] * im[0] < 1e-10 && ts > 0.1;
                if (released && rel < 1e-4) || quiet {
                    self.done = true;
                }
                lp[1] * rel * vel * 1.6
            }
            Kind::Ladder { p, phases, y } => {
                let dt = f / sr;
                let saw1 = saw(phases[0], dt);
                let square = saw1 - saw(fract(phases[0] + 0.5), dt);
                let sub = sine::sin_turns(phases[1]);
                phases[0] = fract(phases[0] + dt);
                phases[1] = fract(phases[1] + dt * 0.5);
                let x = (1.0 - p.square) * saw1 + p.square * 0.5 * square + p.sub * sub;
                let fc = (p.cutoff + p.env * vel * (-ts / p.env_decay).exp()).min(sr * 0.3);
                let g = 1.0 - (-TAU * fc / sr).exp();
                let k = 3.6 * p.res;
                let u = (p.drive * (x - k * y[3])).tanh();
                y[0] += g * (u - y[0].tanh());
                y[1] += g * (y[0].tanh() - y[1].tanh());
                y[2] += g * (y[1].tanh() - y[2].tanh());
                y[3] += g * (y[2].tanh() - y[3].tanh());
                let attack = (ts / 0.003).min(1.0);
                let decay = p.sustain + (1.0 - p.sustain) * (-ts / p.decay_s).exp();
                let rel = release(p.release_s);
                if released && rel < 1e-4 {
                    self.done = true;
                }
                y[3] * (1.0 + 0.5 * k) * attack * decay * rel * vel * 0.7
            }
            Kind::Juno {
                p,
                phases,
                lp,
                pwm_phase,
            } => {
                let dt = f / sr;
                pwm_phase.step(p.pwm_hz, sr);
                let width = 0.5 + 0.4 * p.pwm_depth * pwm_phase.sin();
                // A pulse as the difference of two saws `width` apart.
                let (p0, p1) = (phases[0].turns(), phases[1].turns());
                let saw1 = saw(p0, dt);
                let pulse = saw1 - saw(fract(p0 + width), dt);
                // The sub: a square an octave down, from two saws.
                let sub = saw(p1, dt * 0.5) - saw(fract(p1 + 0.5), dt * 0.5);
                phases[0].step(f, sr);
                phases[1].step(f * 0.5, sr);
                let x = (1.0 - p.pulse) * saw1 + p.pulse * pulse * 0.5 + p.sub * sub * 0.5;
                let open = (ts / p.attack_s).min(1.0);
                let a = one_pole(p.cutoff + p.env * open, sr);
                lp[0] += a * (x - lp[0]);
                lp[1] += a * (lp[0] - lp[1]);
                let attack = open;
                let rel = release(p.release_s);
                if released && rel < 1e-4 {
                    self.done = true;
                }
                lp[1] * attack * rel * vel * 0.6
            }
            Kind::Tron {
                p,
                phases,
                wow,
                bp,
                noise,
            } => {
                // This note's tape: a slow wow of its own.
                wow[1] = fract(wow[1] + wow[0] / sr);
                let bend = 1.0 + p.wow_cents / 1731.0 * sine::sin_turns(wow[1]);
                let ff = f * bend;
                let x = if p.strings {
                    let mut x = 0.0;
                    for (ph, d) in phases.iter_mut().zip([0.996, 1.0, 1.004]) {
                        let dt = ff * d / sr;
                        x += saw(*ph, dt);
                        *ph = fract(*ph + dt);
                    }
                    x / 3.0
                } else {
                    let x = sine::sin_turns(phases[0])
                        + 0.3 * sine::sin_turns(phases[1])
                        + 0.1 * sine::sin_turns(phases[2]);
                    for (ph, h) in phases.iter_mut().zip([1.0, 2.0, 3.0]) {
                        *ph = fract(*ph + ff * h / sr);
                    }
                    x / 1.4
                };
                // Hiss while the note sounds.
                *noise ^= *noise << 13;
                *noise ^= *noise >> 17;
                *noise ^= *noise << 5;
                let n = (*noise as f32 / u32::MAX as f32) * 2.0 - 1.0;
                let x = x + p.hiss * n;
                // 150 Hz to 6 kHz: one-pole high-pass, two-pole low-pass.
                bp[0] += one_pole(150.0, sr) * (x - bp[0]);
                let hp = x - bp[0];
                let a = one_pole(6000.0, sr);
                bp[1] += a * (hp - bp[1]);
                bp[2] += a * (bp[1] - bp[2]);
                let attack = (ts / p.attack_s).min(1.0);
                // The tape runs out at 8 s (fading from 7 s).
                let tape = ((8.0 - ts).clamp(0.0, 1.0)).powi(2);
                let rel = release(p.release_s);
                if (released && rel < 1e-4) || ts >= 8.0 {
                    self.done = true;
                }
                bp[2] * attack * tape * rel * vel
            }
            Kind::Vowel {
                p,
                phase,
                svf,
                morph,
                noise,
            } => {
                let dt = f / sr;
                let s = saw(*phase, dt);
                *phase = fract(*phase + dt);
                *noise ^= *noise << 13;
                *noise ^= *noise >> 17;
                *noise ^= *noise << 5;
                let n = (*noise as f32 / u32::MAX as f32) * 2.0 - 1.0;
                let x = s + p.noise * n;
                *morph = fract(*morph + p.morph_hz / sr);
                let m = 0.5 - 0.5 * sine::cos_turns(*morph);
                // "oo" to "ah": formant centres and levels.
                const OO: [f32; 3] = [300.0, 870.0, 2240.0];
                const AH: [f32; 3] = [730.0, 1090.0, 2440.0];
                const LEVELS: [f32; 3] = [1.0, 0.5, 0.25];
                let mut out = 0.0;
                for (i, st) in svf.iter_mut().enumerate() {
                    let fc = OO[i] + (AH[i] - OO[i]) * m;
                    let g = 2.0 * (PI * fc.min(sr * 0.2) / sr).sin();
                    let high = x - st[0] - p.q * st[1];
                    st[1] += g * high;
                    st[0] += g * st[1];
                    out += LEVELS[i] * st[1];
                }
                let attack = (ts / p.attack_s).min(1.0);
                let rel = release(p.release_s);
                if released && rel < 1e-4 {
                    self.done = true;
                }
                out * p.q * attack * rel * vel
            }
            Kind::Modal {
                p,
                y,
                c,
                w,
                ready,
                trem,
            } => {
                let ks = (261.6 / f).clamp(0.25, 4.0);
                if !*ready {
                    *ready = true;
                    // Harder (louder) strokes are shorter pulses.
                    *w = (p.hardness * 0.001 * sr * (1.8 - vel)).max(1.0);
                    for (k, ((&ratio, &gain), &decay)) in c
                        .iter_mut()
                        .zip(p.ratios.iter().zip(&p.gains).zip(&p.decays))
                    {
                        let hz = f * ratio;
                        if hz >= sr * 0.45 {
                            *k = [0.0; 4];
                            continue;
                        }
                        let t60 = decay * ks.powf(0.5).clamp(0.3, 2.0);
                        let r = (-6.91 / (t60 * sr)).exp();
                        let om = TAU * hz / sr;
                        let quiet = MODAL_QUIET * om.sin();
                        *k = [2.0 * r * om.cos(), -r * r, gain * om.sin(), quiet * quiet];
                    }
                }
                // The stroke: a raised cosine with unit area.
                let n = ts * sr;
                let x = if n < *w {
                    (1.0 - sine::cos_turns(n / *w)) / *w
                } else {
                    0.0
                };
                let mut out = 0.0;
                let mut alive = false;
                for (st, k) in y.iter_mut().zip(c.iter()) {
                    let v = k[0] * st[0] + k[1] * st[1] + k[2] * x;
                    // The amplitude whatever the phase: for y = A rⁿ cos(ωn),
                    // y₀² − k₀ y₀ y₁ − k₁ y₁² is (A rⁿ sin ω)². One sample
                    // alone is near 0 at every zero crossing.
                    alive |= v * v - k[0] * v * st[0] - k[1] * st[0] * st[0] > k[3];
                    st[1] = st[0];
                    st[0] = v;
                    out += v;
                }
                let trem = 1.0 - p.trem_depth * 0.5 * (1.0 - trem.next(p.trem_hz, sr));
                let rel = release(p.release_s);
                if (released && rel < 1e-4) || (!alive && n > *w + sr * 0.05) {
                    self.done = true;
                }
                out * trem * rel * vel
            }
            Kind::Pickup {
                p,
                phases,
                prev,
                lp,
                env,
                trem,
            } => {
                let [_, ks05] = self.by_f.get(self.freq, ks_powers);
                let decay = env[0].next(1.0 / (p.decay_s * ks05.clamp(0.35, 1.6)), sr);
                let body = phases[0].sin() * decay;
                // Displacements: each partial's level over its ratio, so
                // after the pickup's differentiation it sounds at its level.
                let tine = p.tine_level / p.tine_ratio
                    * phases[1].sin()
                    * env[1].next(1.0 / p.tine_decay_s, sr);
                let tink = p.tink_level / 13.0 * phases[2].sin() * env[2].next(50.0, sr);
                for (ph, r) in phases.iter_mut().zip([1.0, p.tine_ratio, 13.0]) {
                    ph.step(f * r, sr);
                }
                let u = p.drive * vel * (body + tine + tink) + p.offset;
                // The pickup: a Rhodes's bell of flux around the tine, or
                // a Wurlitzer reed's saturating curve.
                let flux = if p.reed { u.tanh() } else { u / (1.0 + u * u) };
                // Voltage: the change of flux, scaled to unity at the note.
                let v = (flux - *prev) * sr / (TAU * f) / p.drive;
                let first = ts == 0.0;
                *prev = flux;
                let v = if first { 0.0 } else { v };
                let [a, _] = self.by_sr.get(sr, |sr| [one_pole(p.lp_hz, sr), 0.0]);
                *lp += a * (v - *lp);
                let attack = (ts / 0.002).min(1.0);
                let trem = 1.0 - p.trem_depth * 0.5 * (1.0 - trem.next(p.trem_hz, sr));
                let rel = release(p.release_s);
                if (released && rel < 1e-4) || decay < 1e-4 {
                    self.done = true;
                }
                *lp * attack * trem * rel
            }
            Kind::Bass { p, phase, lp } => {
                let dt = f / sr;
                let body = sine::sin_turns(*phase) + p.h2 * sine::sin_turns(*phase * 2.0);
                let cutoff = p.cutoff + p.cutoff_env * (-ts / p.cutoff_decay).exp();
                *lp += one_pole(cutoff, sr) * (saw(*phase, dt) - *lp);
                *phase = fract(*phase + dt);
                let s = (1.0 - p.saw) * body + p.saw * 2.0 * *lp;
                let attack = (ts / 0.006).min(1.0);
                let decay = p.sustain + (1.0 - p.sustain) * (-ts / p.decay_s).exp();
                let rel = release(p.release_s);
                if released && rel < 1e-4 {
                    self.done = true;
                }
                s * attack * decay * rel * vel
            }
            Kind::Pad { p, phases, lp } => {
                let detune = [1.0 - p.detune * 0.8, 1.0, 1.0 + p.detune];
                let mut s = 0.0;
                for (ph, d) in phases.iter_mut().zip(detune) {
                    s += saw(ph.turns(), f * d / sr);
                    ph.step(f * d, sr);
                }
                s /= 3.0;
                let cutoff = p.cutoff + p.lfo_depth * sine::sin_turns(ts * p.lfo_hz);
                *lp += one_pole(cutoff, sr) * (s - *lp);
                let attack = (ts / p.attack_s).min(1.0);
                let rel = release(p.release_s);
                if released && rel < 1e-4 {
                    self.done = true;
                }
                *lp * attack * rel * vel
            }
            Kind::Pluck {
                p,
                buf,
                len,
                idx,
                avg_prev,
                ap_coef,
                ap_x1,
                ap_y1,
                last,
                body,
                body_f,
            } => {
                if *len == 0 {
                    // Loop delay must equal one period P = sr / f samples:
                    //   N (delay line) + 0.5 (two-point average) + Δ (all-pass).
                    // Keep Δ in [0.1, 1.1): near 0 the all-pass coefficient
                    // approaches 1 and the filter rings (Jaffe & Smith 1983).
                    let period = sr / f;
                    let n = ((period - 0.6).floor() as usize).clamp(2, KS_LEN);
                    let delta = (period - 0.5 - n as f32).clamp(0.1, 1.1);
                    // First-order all-pass with exactly Δ samples of phase
                    // delay at the fundamental w = 2π f / sr (not just the
                    // low-frequency approximation (1 - Δ) / (1 + Δ)).
                    let w = TAU * f / sr;
                    *ap_coef = ((1.0 - delta) * w / 2.0).sin() / ((1.0 + delta) * w / 2.0).sin();
                    *len = n;
                    for x in buf.iter_mut().take(n) {
                        *x = self.noise.bipolar();
                    }
                    // Smooth the excitation: each pass darkens the pick.
                    for _ in 0..p.smooth {
                        for i in 1..n {
                            buf[i] = 0.5 * (buf[i] + buf[i - 1]);
                        }
                    }
                    // Pick position: a comb on the excitation, x[i] - x[i - d],
                    // cancels the harmonics with a node at the pick point
                    // (Jaffe & Smith 1983). Backwards, so it works in place.
                    if p.pick > 0.0 {
                        let d = ((p.pick * n as f32).round() as usize).clamp(1, n - 1);
                        for i in (d..n).rev() {
                            buf[i] -= buf[i - d];
                        }
                    }
                    for (bf, hz) in body_f.iter_mut().zip(p.body_hz) {
                        *bf = 2.0 * (std::f32::consts::PI * hz / sr).sin();
                    }
                }
                // Output of the N-sample delay line.
                let cur = buf[*idx];
                // Two-point average: the string's lowpass loss, 0.5 samples delay.
                let avg = 0.5 * (cur + *avg_prev);
                *avg_prev = cur;
                // Fractional-delay tuning all-pass: y = C·x + x[n-1] − C·y[n-1].
                let ap = *ap_coef * avg + *ap_x1 - *ap_coef * *ap_y1;
                *ap_x1 = avg;
                *ap_y1 = ap;
                buf[*idx] = p.damp * ap;
                *idx = wrap_index(*idx + 1, *len);
                *last += p.tone * (cur - *last); // output tone control
                                                 // Body: two resonant band-passes (state-variable, Q ≈ 3).
                let mut res = 0.0;
                for ((st, &bf), w) in body.iter_mut().zip(body_f.iter()).zip([0.6, 0.4]) {
                    let hp = *last - st[0] - 0.33 * st[1];
                    st[1] += bf * hp;
                    st[0] += bf * st[1];
                    res += w * st[1];
                }
                let out = *last + p.body * res;
                let rel = release(p.release_s);
                if ts > p.max_s || (released && rel < 1e-4) {
                    self.done = true;
                }
                out * rel * vel
            }
            Kind::Organ { p, phases } => {
                let mut s = 0.0;
                for ((ph, level), ratio) in phases.iter_mut().zip(p.levels).zip(p.ratios) {
                    s += level * sine::sin_turns(*ph);
                    *ph = fract(*ph + f * ratio / sr);
                }
                // Percussion: the 3rd partial again, decaying in ~0.2 s.
                s += p.perc * sine::sin_turns(phases[2]) * (-ts / 0.2).exp();
                let trem = 1.0 - p.trem_depth * 0.5 * (1.0 - sine::cos_turns(ts * p.trem_hz));
                let attack = (ts / 0.01).min(1.0);
                let rel = release(p.release_s);
                if released && rel < 1e-4 {
                    self.done = true;
                }
                s * trem * attack * rel * vel
            }
            Kind::Flute {
                p,
                phase,
                breath_lp,
            } => {
                // Vibrato fades in after ~0.25 s, like a player settling the note.
                let vib_amt = ((ts - 0.25) / 0.4).clamp(0.0, 1.0);
                let fv = f * (1.0 + p.vib_depth * vib_amt * sine::sin_turns(ts * p.vib_hz));
                let x = *phase;
                let tone = sine::sin_turns(x)
                    + p.h2 * sine::sin_turns(2.0 * x)
                    + p.h3 * sine::sin_turns(3.0 * x);
                *phase = fract(*phase + fv / sr);
                // Breath: noise low-passed near 3 kHz, louder in the attack.
                *breath_lp += one_pole(3000.0, sr) * (self.noise.bipolar() - *breath_lp);
                let chiff = 0.4 + 0.6 * (-ts / 0.08).exp();
                let attack = (ts / p.attack_s).min(1.0);
                let rel = release(p.release_s);
                if released && rel < 1e-4 {
                    self.done = true;
                }
                (tone + p.breath * chiff * *breath_lp * 4.0) * attack * rel * vel
            }
            #[cfg(feature = "listening")]
            Kind::ArticulatedFlute(flute) => {
                if rel_t >= FluteArticulation::TAIL_S {
                    self.done = true;
                    0.0
                } else {
                    flute.next(sr, f, ts, rel_t, vel, self.noise.bipolar()) * vel
                }
            }
            Kind::Kick { k, phase, hp, prev } => {
                let pitch = k.kick_hz * (1.0 + k.kick_sweep * (-ts * 30.0).exp());
                let body = sine::sin_turns(*phase) * (-ts / k.kick_decay).exp();
                *phase = fract(*phase + pitch / sr);
                // Click: a 1.5 ms noise burst, high-passed so it ticks
                // rather than thumps.
                let n = self.noise.bipolar() * (-ts / 0.0015).exp();
                *hp = 0.7 * (*hp + n - *prev);
                *prev = n;
                let x = body + k.kick_click * *hp;
                if ts > 5.0 * k.kick_decay {
                    self.done = true;
                }
                0.8 * (x * k.kick_drive).tanh() / k.kick_drive.tanh() * vel
            }
            Kind::Snare { k, lp, hp, phases } => {
                // Heads: the first drops a little in pitch as it rings.
                let drop = 1.0 + 0.15 * (-ts * 40.0).exp();
                let m1 = sine::sin_turns(phases[0]) * (-ts / 0.1).exp();
                let m2 = sine::sin_turns(phases[1]) * (-ts / 0.06).exp();
                phases[0] = fract(phases[0] + k.snare_hz[0] * drop / sr);
                phases[1] = fract(phases[1] + k.snare_hz[1] / sr);
                // Snappy: noise band-limited to about 1–7 kHz.
                let n = self.noise.bipolar();
                *lp += 0.6 * (n - *lp);
                *hp += 0.15 * (*lp - *hp);
                let noise = (*lp - *hp) * (-ts / 0.14).exp();
                let x = 0.55 * m1 + 0.35 * m2 + 1.6 * k.snappy * noise;
                if ts > 0.9 {
                    self.done = true;
                }
                0.84 * x * vel
            }
            Kind::Hat {
                k,
                open,
                phases,
                hp,
                prev,
                lp,
            } => {
                let mut metal = 0.0;
                for (ph, f) in phases.iter_mut().zip(HAT_OSC) {
                    metal += if *ph < 0.5 { 1.0 } else { -1.0 };
                    *ph = fract(*ph + f * k.hat_tune / sr);
                }
                let x = k.hat_metal * metal / 6.0 + (1.0 - k.hat_metal) * self.noise.bipolar();
                // Two one-pole high-passes (~6–7 kHz), then a gentle top cut.
                let mut y = x;
                for (h, p) in hp.iter_mut().zip(prev.iter_mut()) {
                    *h = 0.45 * (*h + y - *p);
                    *p = y;
                    y = *h;
                }
                *lp += 0.7 * (y - *lp);
                let decay = if *open { k.open_decay } else { k.hat_decay };
                let env = (-ts / decay).exp() * if *open { release(0.015) } else { 1.0 };
                if env < 1e-4 {
                    self.done = true;
                }
                // Levels match the noise hats this kit replaced.
                let level = if *open { 3.0 } else { 4.5 };
                *lp * env * level * vel
            }
            Kind::Rim { phases, hp, prev } => {
                let click = if ts < 0.002 {
                    self.noise.bipolar() * (1.0 - ts / 0.002)
                } else {
                    0.0
                };
                let tone = sine::sin_turns(phases[0]) * 0.6 + sine::sin_turns(phases[1]) * 0.4;
                phases[0] = fract(phases[0] + 1720.0 / sr);
                phases[1] = fract(phases[1] + 830.0 / sr);
                let env = (-ts / 0.022).exp();
                if env < 1e-4 {
                    self.done = true;
                }
                let x = click * 0.5 + tone * env;
                // Gentle high-pass to keep it woody, not boomy.
                *hp = 0.9 * (*hp + x - *prev);
                *prev = x;
                *hp * vel
            }
            Kind::Shaker { lp, hp } => {
                let n = self.noise.bipolar();
                // Band-pass around 5–9 kHz.
                *lp += 0.7 * (n - *lp);
                *hp += 0.35 * (*lp - *hp);
                let attack = (ts / 0.008).min(1.0);
                let env = attack * (-ts / 0.05).exp();
                if ts > 0.05 && env < 1e-4 {
                    self.done = true;
                }
                (*lp - *hp) * env * vel
            }
            Kind::Tambourine { lp, hp, phases } => {
                let n = self.noise.bipolar();
                // Band-pass around 7–10 kHz.
                *lp += 0.85 * (n - *lp);
                *hp += 0.5 * (*lp - *hp);
                let bright = *lp - *hp;
                let mut ring = 0.0;
                for (p, (hz, a)) in phases.iter_mut().zip(TAMB_JINGLES) {
                    ring += sine::sin_turns(*p) * a;
                    *p = fract(*p + hz / sr);
                }
                let attack = (ts / 0.004).min(1.0);
                let env = attack * (-ts / 0.07).exp();
                if ts > 0.05 && env < 1e-4 {
                    self.done = true;
                }
                (bright * 0.9 + ring * n.abs() * 0.5) * env * vel
            }
            Kind::Conga {
                hz,
                decay,
                phase,
                lp,
            } => {
                let f = *hz * (1.0 + 0.3 * (-ts / 0.01).exp());
                let tone = sine::sin_turns(*phase);
                *phase = fract(*phase + f / sr);
                *lp += 0.3 * (self.noise.bipolar() - *lp);
                let slap = *lp * (-ts / 0.004).exp();
                let env = (-ts / *decay).exp();
                if env < 1e-4 {
                    self.done = true;
                }
                (tone * env * 0.8 + slap * 0.6) * vel
            }
            // Needs the bank's buffer: rendered by `tick_sample`.
            Kind::Sample { .. } => {
                self.done = true;
                0.0
            }
        };
        if !out.is_finite() {
            self.done = true;
            return 0.0;
        }
        // `t` has already moved past this sample.
        let out = out * self.gain * self.fade_in(self.t - 1);
        self.tone(out, sr)
    }
}

/// The synthesized tambourine's jingles (Hz) and their levels.
const TAMB_JINGLES: [(f32, f32); 3] = [(4130.0, 0.5), (6370.0, 0.35), (8890.0, 0.25)];

/// The synthesized congas: the high drum's and the tumba's head (Hz) and
/// decay (s).
pub const CONGA: (f32, f32) = (330.0, 0.16);
pub const TUMBA: (f32, f32) = (205.0, 0.22);

/// The 808's six hi-hat square oscillators (Hz): inharmonic, so their sum
/// rings metallic once high-passed.
const HAT_OSC: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

/// A drum kit in the style of a TR-808, varied per track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrumKit {
    /// Kick: resting pitch (Hz), how far above it the pitch starts (ratio
    /// − 1), decay time (s), click level and drive.
    pub kick_hz: f32,
    pub kick_sweep: f32,
    pub kick_decay: f32,
    pub kick_click: f32,
    pub kick_drive: f32,
    /// Snare: two drum-head modes (Hz) and the level of the noise
    /// ("snappy") against them.
    pub snare_hz: [f32; 2],
    pub snappy: f32,
    /// Hats: oscillator tuning (× the 808's), metal against noise (0..1),
    /// and closed and open decay times (s).
    pub hat_tune: f32,
    pub hat_metal: f32,
    pub hat_decay: f32,
    pub open_decay: f32,
}

impl Default for DrumKit {
    fn default() -> Self {
        DrumKit {
            kick_hz: 52.0,
            kick_sweep: 1.4,
            kick_decay: 0.3,
            kick_click: 0.25,
            kick_drive: 1.6,
            snare_hz: [190.0, 340.0],
            snappy: 0.7,
            hat_tune: 1.0,
            hat_metal: 0.5,
            hat_decay: 0.04,
            open_decay: 0.3,
        }
    }
}

impl DrumKit {
    /// A kit for a track in `key` (0 = C): the kick sits on the key's root
    /// or fifth, between 44 and 62 Hz.
    pub fn roll(rng: &mut Rng, key: i32) -> DrumKit {
        let mut r = |lo: f32, hi: f32| rng.range(lo, hi);
        // MIDI 29..=35 (F1..B1) holds either the root or the fifth of
        // every key.
        let root = key.rem_euclid(12);
        let pc = if (5..=11).contains(&root) {
            root
        } else {
            root + 7
        };
        let note = 24 + pc;
        let snare = r(170.0, 215.0);
        DrumKit {
            kick_hz: 440.0 * 2f32.powf((note as f32 - 69.0) / 12.0),
            kick_sweep: r(1.0, 1.8),
            kick_decay: r(0.22, 0.42),
            kick_click: r(0.1, 0.45),
            kick_drive: r(1.2, 2.4),
            // The 808's second head mode sits a little under 2× the first.
            snare_hz: [snare, snare * r(1.7, 1.85)],
            snappy: r(0.5, 0.9),
            hat_tune: r(0.9, 1.15),
            hat_metal: r(0.3, 0.75),
            hat_decay: r(0.03, 0.055),
            open_decay: r(0.22, 0.4),
        }
    }
}

/// RMS over the first `window` seconds of the synthesized voice of a drum
/// lane (default kit, full velocity): the level sampled kits are matched to.
pub fn reference_rms(lane: crate::drums::Lane, sr: f32, window: f32) -> f32 {
    use crate::drums::Lane;
    let kit = DrumKit::default();
    let kind = match lane {
        Lane::Kick => kick(&kit),
        Lane::Snare => snare(&kit),
        Lane::Rim => rim(),
        Lane::Hat => hat(&kit),
        Lane::OpenHat => open_hat(&kit),
        Lane::Shaker => shaker(),
        Lane::Tambourine => tambourine(),
        Lane::Conga => conga(CONGA),
        Lane::Tumba => conga(TUMBA),
    };
    let n = (window * sr) as usize;
    let mut v = Voice::new(kind, Bus::Drums, 0.0, 1.0, 0, n as i64 * 4, 0.0, 1.0, 7);
    let energy: f32 = (0..n).map(|_| v.tick(sr).powi(2)).sum();
    (energy / n as f32).sqrt()
}

/// RMS over the first `window` seconds of a note of the synthesized
/// instrument `inst` (its preset, output gain included) at MIDI `note` and
/// velocity `vel`: the level its sampled stand-in is matched to.
pub fn note_rms(inst: Inst, note: f32, vel: f32, sr: f32, window: f32) -> f32 {
    let patch = inst.preset();
    let kind = Kind::from_patch(&patch, &mut Rng::new(7));
    let n = (window * sr) as usize;
    let freq = crate::theory::midi_to_hz(note);
    let mut v = Voice::new(
        kind,
        Bus::Keys,
        freq,
        vel,
        0,
        n as i64 * 4,
        0.0,
        patch.gain,
        7,
    );
    let energy: f32 = (0..n).map(|_| v.tick(sr).powi(2)).sum();
    (energy / n as f32).sqrt()
}

pub fn kick(kit: &DrumKit) -> Kind {
    Kind::Kick {
        k: *kit,
        phase: 0.0,
        hp: 0.0,
        prev: 0.0,
    }
}
pub fn snare(kit: &DrumKit) -> Kind {
    Kind::Snare {
        k: *kit,
        lp: 0.0,
        hp: 0.0,
        phases: [0.0; 2],
    }
}
pub fn hat(kit: &DrumKit) -> Kind {
    Kind::Hat {
        k: *kit,
        open: false,
        phases: [0.0; 6],
        hp: [0.0; 2],
        prev: [0.0; 2],
        lp: 0.0,
    }
}
pub fn open_hat(kit: &DrumKit) -> Kind {
    Kind::Hat {
        k: *kit,
        open: true,
        phases: [0.0; 6],
        hp: [0.0; 2],
        prev: [0.0; 2],
        lp: 0.0,
    }
}
pub fn rim() -> Kind {
    Kind::Rim {
        phases: [0.0; 2],
        hp: 0.0,
        prev: 0.0,
    }
}
pub fn shaker() -> Kind {
    Kind::Shaker { lp: 0.0, hp: 0.0 }
}
pub fn tambourine() -> Kind {
    Kind::Tambourine {
        lp: 0.0,
        hp: 0.0,
        phases: [0.0; 3],
    }
}
/// A conga voice, from `CONGA` or `TUMBA`: (head Hz, decay s).
pub fn conga((hz, decay): (f32, f32)) -> Kind {
    Kind::Conga {
        hz,
        decay,
        phase: 0.0,
        lp: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Fall` and `Turn` stay within an `f32` rounding of the `exp` and
    /// `cos` they replace over a ten-minute note (`Turn` at the rate its
    /// whole-number step gives).
    #[test]
    fn running_envelopes_follow_exp_and_cos() {
        let sr = 48_000.0f32;
        for rate in [0.05f32, 0.7, 3.0, 50.0] {
            let mut fall = Fall::START;
            for n in 0..600 * 48_000u32 {
                let want = (-f64::from(rate) * f64::from(n) / f64::from(sr)).exp();
                let got = f64::from(fall.next(rate, sr));
                assert!(
                    (got - want).abs() <= 1e-6 * want + 1e-30,
                    "rate {rate} at {n}: {got} vs {want}"
                );
            }
        }
        for hz in [0.3f32, 4.8, 6.0] {
            let mut turn = Turn::START;
            // At the rate the whole-number step gives (within 1.1e-5 Hz).
            let step = f64::from(sine::inc(hz, sr));
            for n in 0..600 * 48_000u32 {
                let turns = (step * f64::from(n) / 4_294_967_296.0).fract();
                let want = (std::f64::consts::TAU * turns).cos();
                let got = f64::from(turn.next(hz, sr));
                assert!((got - want).abs() < 1e-6, "{hz} Hz at {n}: {got} vs {want}");
            }
        }
    }

    /// How bright a signal is: energy of its first difference over its
    /// energy (rises with frequency).
    fn brightness(x: &[f32]) -> f32 {
        let d: f32 = x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
        d / x.iter().map(|s| s * s).sum::<f32>().max(1e-12)
    }

    fn toned(hz: f32, close: f32, from: f32, to: f32) -> Vec<f32> {
        let sr = 44_100.0;
        let patch = Inst::Harp.preset();
        let kind = Kind::from_patch(&patch, &mut Rng::new(1));
        let mut v = Voice::new(kind, Bus::Lead, 220.0, 0.8, 0, 44_100, 0.0, 1.0, 9);
        v.set_tone(hz, close);
        let x: Vec<f32> = (0..(to * sr) as usize).map(|_| v.tick(sr)).collect();
        x[(from * sr) as usize..].to_vec()
    }

    #[test]
    fn the_tone_filter_darkens_and_closes_as_the_note_rings() {
        let open = brightness(&toned(0.0, 0.0, 0.0, 0.3));
        let dark = brightness(&toned(1500.0, 0.0, 0.0, 0.3));
        assert!(dark < open * 0.7, "{dark} vs {open}");
        // Closing: late in the note, darker than a filter that holds.
        let held = brightness(&toned(3000.0, 0.0, 1.5, 1.8));
        let closed = brightness(&toned(3000.0, 1.0, 1.5, 1.8));
        assert!(closed < held * 0.95, "{closed} vs {held}");
    }

    /// Render one note of a preset and return its mono samples.
    fn render(inst: Inst, freq: f32, sr: f32, seconds: f32, gate_s: f32) -> Vec<f32> {
        render_seeded(inst, freq, sr, seconds, gate_s, 7)
    }

    /// `render` with a given seed for the note's random parts: oscillator
    /// phases and detune, and the noise that excites plucks.
    fn render_seeded(
        inst: Inst,
        freq: f32,
        sr: f32,
        seconds: f32,
        gate_s: f32,
        seed: u64,
    ) -> Vec<f32> {
        let n = (sr * seconds) as usize;
        let patch = inst.preset();
        let kind = Kind::from_patch(&patch, &mut Rng::new(seed));
        let gate = (gate_s * sr) as i64;
        let mut v = Voice::new(kind, Bus::Keys, freq, 0.8, 0, gate, 0.0, patch.gain, seed);
        (0..n).map(|_| v.tick(sr)).collect()
    }

    /// Frequency of the strongest spectral peak within ±60 cents of `target`:
    /// a Hann-windowed DFT scanned in 1-cent steps, then 0.05-cent steps.
    fn peak_freq(x: &[f32], sr: f32, target: f32) -> f32 {
        let n = x.len();
        let windowed: Vec<f64> = x
            .iter()
            .enumerate()
            .map(|(i, &s)| s as f64 * (0.5 - 0.5 * (TAU as f64 * i as f64 / n as f64).cos()))
            .collect();
        let power = |cents: f64| -> f64 {
            let w = std::f64::consts::TAU * target as f64 * 2f64.powf(cents / 1200.0) / sr as f64;
            let (mut re, mut im) = (0.0, 0.0);
            for (i, &s) in windowed.iter().enumerate() {
                let (sin, cos) = (w * i as f64).sin_cos();
                re += s * cos;
                im -= s * sin;
            }
            re * re + im * im
        };
        let scan = |from: f64, to: f64, step: f64| -> f64 {
            let mut best = (f64::MIN, from);
            let mut c = from;
            while c <= to {
                let p = power(c);
                if p > best.0 {
                    best = (p, c);
                }
                c += step;
            }
            best.1
        };
        let coarse = scan(-60.0, 60.0, 1.0);
        let fine = scan(coarse - 1.0, coarse + 1.0, 0.05);
        target * 2f32.powf(fine as f32 / 1200.0)
    }

    fn cents(measured: f32, target: f32) -> f32 {
        1200.0 * (measured / target).log2()
    }

    /// The pluck must be in tune across its range at common sample rates.
    /// Before the tuning all-pass, notes were up to +139 cents sharp (C7, 48 kHz).
    #[test]
    fn pluck_is_in_tune() {
        for inst in [Inst::Nylon, Inst::MutedGuitar, Inst::Harp] {
            pluck_preset_is_in_tune(inst);
        }
    }

    fn pluck_preset_is_in_tune(inst: Inst) {
        for sr in [44_100.0f32, 48_000.0] {
            for midi in [36, 48, 57, 60, 66, 72, 78, 81, 84, 90, 93, 96] {
                let f = 440.0 * 2f32.powf((midi as f32 - 69.0) / 12.0);
                let x = render(inst, f, sr, 0.35, 0.35);
                let seg = &x[(sr * 0.05) as usize..];
                let h1 = cents(peak_freq(seg, sr, f), f);
                let h2 = cents(peak_freq(seg, sr, 2.0 * f), 2.0 * f);
                assert!(
                    h1.abs() < 1.0,
                    "{inst:?} sr {sr}, midi {midi}: fundamental off by {h1:+.2} cents"
                );
                assert!(
                    h2.abs() < 2.0,
                    "{inst:?} sr {sr}, midi {midi}: 2nd harmonic off by {h2:+.2} cents"
                );
            }
        }
    }

    const ALL: [Inst; 13] = [
        Inst::EPiano,
        Inst::Vibes,
        Inst::Bells,
        Inst::Organ,
        Inst::Nylon,
        Inst::MutedGuitar,
        Inst::Harp,
        Inst::Flute,
        Inst::WarmPad,
        Inst::StringPad,
        Inst::RoundBass,
        Inst::SubBass,
        Inst::PluckBass,
    ];

    fn rms_db(x: &[f32]) -> f32 {
        let ms = x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32;
        10.0 * ms.max(1e-12).log10()
    }

    /// Every preset, varied or not, renders finite, bounded, non-silent audio
    /// and finishes after its note is released.
    #[test]
    fn presets_render_and_end() {
        let mut rng = Rng::new(9);
        for inst in ALL {
            for _ in 0..4 {
                let patch = inst.patch(&mut rng);
                let kind = Kind::from_patch(&patch, &mut rng);
                let sr = 44_100.0;
                let mut v = Voice::new(kind, Bus::Keys, 220.0, 1.0, 0, 22_050, 0.0, patch.gain, 3);
                let x: Vec<f32> = (0..(sr as usize * 20)).map(|_| v.tick(sr)).collect();
                let peak = x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                // Plucks start with a noise burst whose peaks sit far above
                // its loudness; this only catches instability.
                assert!(
                    x.iter().all(|s| s.is_finite()) && peak < 6.0,
                    "{inst:?} peak {peak}"
                );
                assert!(rms_db(&x[..88_200]) > -40.0, "{inst:?} is silent");
                assert!(v.is_done(), "{inst:?} never ends");
            }
        }
    }

    /// Presets that share a role sit within a few dB of each other over the
    /// first 200 ms of a note, so swapping instruments between tracks
    /// doesn't jump the mix level.
    #[test]
    fn every_instrument_is_listed_once() {
        for (i, inst) in Inst::ALL.iter().enumerate() {
            assert_eq!(Inst::from_name(inst.name()), Some(*inst));
            assert!(!Inst::ALL[..i].contains(inst));
        }
    }

    #[test]
    fn presets_are_balanced() {
        let sr = 44_100.0;
        let level = |inst: Inst, midi: f32| {
            let f = 440.0 * 2f32.powf((midi - 69.0) / 12.0);
            // Pads by their sustain (2 to 3 s in: their attacks differ a
            // lot), everything else by its first 200 ms.
            let pad = inst.tone_range() == Some((900.0, 2000.0));
            let (seconds, from) = if pad { (3.0, 2.0) } else { (0.2, 0.0) };
            // Average power over several notes: a single note's start
            // depends on random phases and noise, by several dB for pads.
            let power: f32 = (1..=8)
                .map(|seed| {
                    let x = render_seeded(inst, f, sr, seconds, seconds + 0.5, seed);
                    let x = &x[(from * sr) as usize..];
                    x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32
                })
                .sum::<f32>()
                / 8.0;
            10.0 * power.log10()
        };
        let groups: [(&[Inst], f32); 3] = [
            (
                &[
                    Inst::EPiano,
                    Inst::Vibes,
                    Inst::Bells,
                    Inst::Organ,
                    Inst::Nylon,
                    Inst::MutedGuitar,
                    Inst::Harp,
                    Inst::Flute,
                    Inst::Marimba,
                    Inst::ModalVibes,
                    Inst::Kalimba,
                    Inst::Glockenspiel,
                    Inst::Celesta,
                    Inst::MusicBox,
                    Inst::PickupEPiano,
                    Inst::Wurli,
                ],
                72.0,
            ),
            (
                &[
                    Inst::WarmPad,
                    Inst::StringPad,
                    Inst::JunoPad,
                    Inst::TapeFlute,
                    Inst::TapeStrings,
                    Inst::VowelPad,
                ],
                60.0,
            ),
            (
                &[
                    Inst::RoundBass,
                    Inst::SubBass,
                    Inst::PluckBass,
                    Inst::FingerBass,
                    Inst::PickBass,
                    Inst::MutedBass,
                    Inst::LadderBass,
                ],
                40.0,
            ),
        ];
        for (group, midi) in groups {
            let reference = level(group[0], midi);
            for &inst in group {
                let d = level(inst, midi) - reference;
                eprintln!("{inst:?}: {d:+.1} dB vs {:?}", group[0]);
                assert!(d.abs() < 3.0, "{inst:?} is {d:+.1} dB off {:?}", group[0]);
            }
        }
    }

    /// Every drum voice ends by itself, and the new ones (rim, open hat,
    /// shaker) sit between the closed hat and the snare in level.
    #[test]
    fn drum_voices_end_and_sit_in_the_kit() {
        let sr = 44_100.0;
        let play = |name: &str, kind: Kind, gate_s: f32| {
            let gate = (gate_s * sr) as i64;
            let mut v = Voice::new(kind, Bus::Drums, 0.0, 0.8, 0, gate, 0.0, 1.0, 11);
            let x: Vec<f32> = (0..(3.0 * sr) as usize).map(|_| v.tick(sr)).collect();
            assert!(v.is_done(), "{name} rings past 3 s");
            let peak = x.iter().fold(0f32, |m, s| m.max(s.abs()));
            let n = (0.1 * sr) as usize;
            let rms = (x[..n].iter().map(|s| s * s).sum::<f32>() / n as f32).sqrt();
            eprintln!(
                "{name}: peak {peak:.2}, rms(100 ms) {:.1} dB",
                20.0 * rms.log10()
            );
            (peak, rms)
        };
        let kit = DrumKit::default();
        play("kick", kick(&kit), 0.5);
        let (snare_peak, snare) = play("snare", snare(&kit), 0.3);
        let (_, hat) = play("hat", hat(&kit), 0.1);
        let new = [
            ("rim", rim(), 0.1),
            ("open hat", open_hat(&kit), 1.0),
            ("shaker", shaker(), 0.1),
            ("tambourine", tambourine(), 0.1),
            ("conga", conga(CONGA), 0.3),
            ("tumba", conga(TUMBA), 0.3),
        ];
        for (name, kind, gate) in new {
            let (peak, rms) = play(name, kind, gate);
            assert!(peak < snare_peak, "{name} peaks above the snare");
            assert!(rms > hat * 0.25 && rms < snare * 2.0, "{name}: rms {rms}");
        }
        // A choked open hat stops quickly.
        let mut v = Voice::new(
            open_hat(&kit),
            Bus::Drums,
            0.0,
            0.8,
            0,
            44_100,
            0.0,
            1.0,
            11,
        );
        for _ in 0..4410 {
            v.tick(sr);
        }
        v.choke(0);
        for _ in 0..(0.2 * sr) as usize {
            v.tick(sr);
        }
        assert!(v.is_done());
    }

    /// Render `seconds` of one note of `sound` at `freq` and velocity `vel`.
    fn render_sound(sound: Sound, freq: f32, vel: f32, seconds: f32) -> Vec<f32> {
        let sr = 44_100.0;
        let patch = Patch { sound, gain: 1.0 };
        let kind = Kind::from_patch(&patch, &mut Rng::new(1));
        let mut v = Voice::new(kind, Bus::Keys, freq, vel, 0, 88_200, 0.0, 1.0, 5);
        (0..(seconds * sr) as usize).map(|_| v.tick(sr)).collect()
    }

    /// Magnitude of the component at `freq` (Hann-windowed DFT bin).
    fn magnitude(x: &[f32], freq: f32) -> f64 {
        let n = x.len();
        let w = std::f64::consts::TAU * freq as f64 / 44_100.0;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, &s) in x.iter().enumerate() {
            let win = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
            let (sin, cos) = (w * i as f64).sin_cos();
            re += s as f64 * win * cos;
            im -= s as f64 * win * sin;
        }
        (re * re + im * im).sqrt()
    }

    fn rhodes() -> RhodesPatch {
        match Inst::EPiano.preset().sound {
            Sound::Rhodes(p) => p,
            _ => unreachable!("the e-piano is a Rhodes patch"),
        }
    }

    #[test]
    fn epiano_is_brighter_when_played_harder() {
        // Upper harmonics (3rd to 8th) against the fundamental, first 100 ms.
        let brightness = |vel: f32| {
            let x = render_sound(Sound::Rhodes(rhodes()), 220.0, vel, 0.1);
            let upper: f64 = (3..=8).map(|h| magnitude(&x, 220.0 * h as f32)).sum();
            upper / magnitude(&x, 220.0)
        };
        let (soft, hard) = (brightness(0.3), brightness(1.0));
        assert!(hard > soft * 1.5, "soft {soft:.3}, hard {hard:.3}");
    }

    #[test]
    fn epiano_high_notes_fade_sooner() {
        // Level after a second against the first 100 ms.
        let sustain = |freq: f32| {
            let x = render_sound(Sound::Rhodes(rhodes()), freq, 0.7, 1.2);
            let rms = |s: &[f32]| (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
            rms(&x[44_100..]) / rms(&x[..4_410])
        };
        let (mid, high) = (sustain(261.6), sustain(1046.5));
        assert!(high < mid * 0.8, "C4 {mid:.3}, C6 {high:.3}");
    }

    #[test]
    fn pick_position_cancels_harmonics_with_a_node_there() {
        // Plucked at the middle, the even harmonics vanish from the
        // excitation; plucked near the bridge, they stay.
        let h2_over_h1 = |pick: f32| {
            let p = PluckPatch {
                damp: 0.996,
                smooth: 0,
                tone: 0.9,
                max_s: 2.0,
                release_s: 0.1,
                pick,
                body: 0.0,
                body_hz: [100.0, 200.0],
            };
            let x = render_sound(Sound::Pluck(p), 196.0, 0.8, 0.5);
            magnitude(&x, 392.0) / magnitude(&x, 196.0)
        };
        let (middle, bridge) = (h2_over_h1(0.5), h2_over_h1(0.15));
        assert!(
            middle < bridge * 0.3,
            "middle {middle:.3}, bridge {bridge:.3}"
        );
    }

    #[test]
    fn kick_is_tuned_to_the_key_and_lands_on_its_note() {
        let mut rng = Rng::new(4);
        for key in 0..12 {
            let kit = DrumKit::roll(&mut rng, key);
            assert!((43.0..63.0).contains(&kit.kick_hz), "{}", kit.kick_hz);
            let midi = 69.0 + 12.0 * (kit.kick_hz / 440.0).log2();
            let pc = (midi.round() as i32 - key).rem_euclid(12);
            assert!(pc == 0 || pc == 7, "key {key}: kick on {pc}");
            // After the pitch drop, the kick rings at its note: count zero
            // crossings between 100 and 200 ms.
            let sr = 44_100.0;
            let mut v = Voice::new(kick(&kit), Bus::Drums, 0.0, 0.8, 0, 22_050, 0.0, 1.0, 3);
            let x: Vec<f32> = (0..(0.2 * sr) as usize).map(|_| v.tick(sr)).collect();
            let tail = &x[(0.1 * sr) as usize..];
            let crossings = tail
                .windows(2)
                .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
                .count();
            let hz = crossings as f32 / 0.1;
            assert!((hz - kit.kick_hz).abs() < 10.0, "{hz} vs {}", kit.kick_hz);
        }
    }

    #[test]
    fn a_sample_voice_interpolates_and_can_be_choked() {
        // A straight line: sample i is 300·i / 32767.
        let data: Vec<i16> = (0..100).map(|i| i * 300).collect();
        let kind = Kind::Sample {
            buf: 0,
            pos: 1.0,
            step: 0.5,
            open: true,
            release: 0.01,
        };
        let mut v = Voice::new(kind, Bus::Drums, 0.0, 1.0, 2, 10_000, 0.0, 2.0, 1);
        let out: Vec<f32> = (0..6).map(|_| v.tick_sample(1000.0, &data)).collect();
        // Two samples of delay, then half speed from the second sample, ×2
        // gain. The cubic interpolation is exact on a straight line.
        assert_eq!(&out[..2], &[0.0, 0.0]);
        for (got, want) in out[2..].iter().zip([600.0, 900.0, 1200.0, 1500.0]) {
            let want = want / 32767.0;
            assert!((got - want).abs() < 1e-6, "{out:?}");
        }
        // Choked: fades within ~70 ms (10 ms time constant) and ends.
        v.choke(0);
        let mut n = 0;
        while !v.is_done() && n < 1000 {
            v.tick_sample(1000.0, &data);
            n += 1;
        }
        assert!(v.is_done() && n < 80, "{n}");
    }

    /// A bend starts its cents off and lands on the note; vibrato waits,
    /// then swings by its depth; detune holds throughout.
    #[test]
    fn bends_and_vibrato_move_the_pitch_as_set() {
        let cents = |r: f32| 1200.0 * r.log2();
        let mut v = Voice::new(
            Kind::Rim {
                phases: [0.0; 2],
                hp: 0.0,
                prev: 0.0,
            },
            Bus::Keys,
            440.0,
            0.5,
            0,
            1000,
            0.0,
            1.0,
            1,
        );
        v.set_bend(-100.0, 0.06);
        assert!((cents(v.pitch(0.0)) + 100.0).abs() < 0.5);
        assert!((cents(v.pitch(0.03)) + 50.0).abs() < 0.5);
        assert_eq!(v.pitch(0.07), 1.0);
        v.set_vibrato(12.0, 5.0, 0.3);
        assert_eq!(v.pitch(0.29), 1.0);
        let peak = (0..2000)
            .map(|i| cents(v.pitch(0.7 + i as f32 * 0.0005)).abs())
            .fold(0.0f32, f32::max);
        assert!((peak - 12.0).abs() < 0.3, "{peak}");
        v.set_detune(3.0);
        assert!((cents(v.pitch(0.1)) - 3.0).abs() < 0.05);
    }

    /// Render `seconds` of one note of `inst` at velocity `vel`.
    fn render_vel(inst: Inst, freq: f32, vel: f32, seconds: f32) -> Vec<f32> {
        let sr = 44_100.0;
        let patch = inst.preset();
        let kind = Kind::from_patch(&patch, &mut Rng::new(3));
        let mut v = Voice::new(
            kind,
            Bus::Keys,
            freq,
            vel,
            0,
            (sr * seconds) as i64,
            0.0,
            patch.gain,
            3,
        );
        (0..(sr * seconds) as usize).map(|_| v.tick(sr)).collect()
    }

    /// A modal voice rings at its ratios, and a harder stroke is brighter
    /// (I1).
    #[test]
    fn modal_voices_ring_at_their_ratios_and_brighten_when_hard() {
        let f = 220.0;
        for inst in [
            Inst::Marimba,
            Inst::ModalVibes,
            Inst::Kalimba,
            Inst::Glockenspiel,
        ] {
            let Sound::Modal(p) = inst.preset().sound else {
                panic!("{inst:?}")
            };
            let x = render_vel(inst, f, 0.8, 0.5);
            let seg = &x[441..8820];
            let ref_mag = magnitude(seg, f);
            for (&r, &g) in p.ratios.iter().zip(&p.gains).take(2) {
                let m = magnitude(seg, f * r);
                let off = magnitude(seg, f * r * 1.07);
                assert!(
                    m > 3.0 * off,
                    "{inst:?}: mode {r} not above its neighbourhood"
                );
                assert!(m > 0.01 * g as f64 * ref_mag, "{inst:?}: mode {r} too weak");
            }
            // The first 30 ms, before the high modes die away.
            let soft = render_vel(inst, f, 0.3, 0.03);
            let hard = render_vel(inst, f, 1.0, 0.03);
            let (b_soft, b_hard) = (brightness(&soft), brightness(&hard));
            assert!(b_hard > 1.2 * b_soft, "{inst:?}: {b_hard} vs {b_soft}");
        }
    }

    /// A modal note held down rings until it has died away: it does not
    /// end at a zero crossing while it still sounds (it did, R2), and it
    /// does end.
    #[test]
    fn modal_notes_ring_until_they_have_died_away() {
        let sr = 44_100.0;
        for inst in [
            Inst::Marimba,
            Inst::ModalVibes,
            Inst::Kalimba,
            Inst::Glockenspiel,
            Inst::Celesta,
            Inst::MusicBox,
        ] {
            for f in [220.0, 587.3, 1046.5] {
                let patch = inst.preset();
                let kind = Kind::from_patch(&patch, &mut Rng::new(3));
                let mut v = Voice::new(kind, Bus::Keys, f, 0.5, 0, i64::MAX / 2, 0.0, 1.0, 3);
                let out: Vec<f32> = (0..(sr * 30.0) as usize)
                    .map_while(|_| (!v.is_done()).then(|| v.tick(sr)))
                    .collect();
                assert!(v.is_done(), "{inst:?} at {f} Hz never ends");
                let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
                // The last 20 ms before it ended: 80 dB under its peak.
                let tail = &out[out.len().saturating_sub(882)..];
                let last = tail.iter().fold(0.0f32, |m, x| m.max(x.abs()));
                assert!(
                    last < 1e-4 * peak,
                    "{inst:?} at {f} Hz ended {:.2} s in, still at {:.1} dB",
                    out.len() as f32 / sr,
                    20.0 * (last / peak).log10()
                );
            }
        }
    }

    /// The pickup e-pianos are in tune, and a hard note has more
    /// harmonics than a soft one (the bark).
    #[test]
    fn pickup_epiano_is_in_tune_and_barks_when_hard() {
        let f = 261.6;
        for inst in [Inst::PickupEPiano, Inst::Wurli] {
            let x = render_vel(inst, f, 0.8, 0.6);
            let seg = &x[4410..26_460];
            let peak = peak_freq(seg, 44_100.0, f);
            assert!((1200.0 * (peak / f).log2()).abs() < 5.0, "{inst:?}: {peak}");
            let ratio = |v: f32| {
                let x = render_vel(inst, f, v, 0.6);
                let seg = &x[4410..26_460];
                (magnitude(seg, 2.0 * f) + magnitude(seg, 3.0 * f)) / magnitude(seg, f)
            };
            assert!(
                ratio(1.0) > 1.3 * ratio(0.3),
                "{inst:?}: {} vs {}",
                ratio(1.0),
                ratio(0.3)
            );
        }
    }

    /// The string basses (B1) settle in tune after the tension glide, are
    /// brighter when played harder, and the palm-muted one dies first.
    #[test]
    fn string_basses_are_in_tune_brighten_when_hard_and_mute_short() {
        let f = 55.0;
        let tail = |inst: Inst| {
            let x = render_vel(inst, f, 0.8, 1.0);
            rms_db(&x[26_460..39_690]) - rms_db(&x[441..4410])
        };
        for inst in [Inst::FingerBass, Inst::PickBass, Inst::MutedBass] {
            let x = render_vel(inst, f, 0.8, 1.0);
            let peak = peak_freq(&x[8820..44_100], 44_100.0, f);
            assert!(cents(peak, f).abs() < 4.0, "{inst:?}: {peak}");
            // Sharp at the start, by about the glide.
            let early = peak_freq(&x[..1764], 44_100.0, f);
            assert!(cents(early, f) > 0.5, "{inst:?}: {early}");
            // Partials 7 and 10, where the stiff string puts them.
            let Sound::String(sp) = inst.preset().sound else {
                unreachable!()
            };
            let at = |k: f32| k * f * (1.0 + sp.inharm * k * k).sqrt();
            let ratio = |v: f32| {
                let x = render_vel(inst, f, v, 0.4);
                let seg = &x[441..13_230];
                (magnitude(seg, at(7.0)) + magnitude(seg, at(10.0))) / magnitude(seg, f)
            };
            assert!(
                ratio(1.0) > 1.3 * ratio(0.3),
                "{inst:?}: {} vs {}",
                ratio(1.0),
                ratio(0.3)
            );
        }
        assert!(tail(Inst::MutedBass) < tail(Inst::FingerBass) - 10.0);
    }

    /// The ladder bass is in tune, and its filter opens on the attack and
    /// closes as the note holds.
    #[test]
    fn ladder_bass_opens_and_closes() {
        let f = 55.0;
        let x = render_vel(Inst::LadderBass, f, 0.9, 1.0);
        let peak = peak_freq(&x[8820..44_100], 44_100.0, f);
        assert!(cents(peak, f).abs() < 4.0, "{peak}");
        let open = brightness(&x[441..2646]);
        let closed = brightness(&x[30_870..35_280]);
        assert!(open > 1.5 * closed, "{open} vs {closed}");
    }
}
