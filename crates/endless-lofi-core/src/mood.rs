//! Moods and the musical parameter ranges they map to.
//! See `docs/MOODS.md` for the rationale behind the numbers.

use crate::drums::FeelRange;
use crate::groove;

const HIP_HOP: u8 = groove::Style::HipHop.bit();
const SOUL: u8 = groove::Style::Soul.bit();
const FUNK: u8 = groove::Style::Funk.bit();
use crate::synth::Inst;
use crate::theory;
use crate::voicing::Style;

#[cfg(feature = "listening")]
pub(crate) const WORK_LONG_FORM_SECONDS: f32 = 300.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mood {
    Focus,
    Work,
    Energize,
    Relax,
    Sleep,
}

impl Mood {
    pub const ALL: [Mood; 5] = [
        Mood::Focus,
        Mood::Work,
        Mood::Energize,
        Mood::Relax,
        Mood::Sleep,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Mood::Focus => "focus",
            Mood::Work => "work",
            Mood::Energize => "energize",
            Mood::Relax => "relax",
            Mood::Sleep => "sleep",
        }
    }

    /// This mood's tag in `theory::Progression::moods`.
    pub fn bit(self) -> u8 {
        match self {
            Mood::Focus => theory::FOCUS,
            Mood::Work => theory::WORK,
            Mood::Energize => theory::ENERGIZE,
            Mood::Relax => theory::RELAX,
            Mood::Sleep => theory::SLEEP,
        }
    }

    pub fn from_name(s: &str) -> Option<Mood> {
        Mood::ALL
            .into_iter()
            .find(|m| m.name().eq_ignore_ascii_case(s))
    }

    pub fn params(self) -> MoodParams {
        match self {
            Mood::Focus => MoodParams {
                bpm: (70.0, 85.0),
                swing: (0.55, 0.60),
                master_lpf_hz: (6500.0, 9000.0),
                drums: true,
                feel: FeelRange {
                    hat_swing: (0.56, 0.60),
                    hat_ms: (-4.0, 6.0),
                    snare_ms: (12.0, 22.0),
                    snare_early: 0.2,
                    snare_early_ms: (5.0, 12.0),
                    bass_ms: (2.0, 6.0),
                    offbeat: (0.4, 0.6),
                },
                kit_808: 0.0,
                sampled_keys: 0.75,
                sampled_bass: 0.6,
                sampled_lead: 0.2,
                percussion: 0.25,
                resample: 0.35,
                groove: HIP_HOP | SOUL,
                hat_density: 0.8,
                melody_density: 0.30,
                alternate_hook_rests: false,
                harmonic_rhythm: &[1, 1, 2],
                pad: 0.25,
                reverb: 0.25,
                reverb_decay: (0.5, 0.8),
                reverb_damp: 0.35,
                loops: false,
                pad_tail: None,
                freeze: 0.0,
                duck_db: (4.0, 7.0),
                duck_release: (0.15, 0.25),
                tone: 1.0,
                texture_db: -6.0,
                keys_chorus: 0.55,
                keys_tremolo: 0.35,
                glue_db: (3.5, 5.5),
                glue_wet: (0.55, 0.75),
                drum_crush: 0.25,
                bloom: 0.3,
                crackle: 0.5,
                drum_lpf_hz: (9000.0, 12000.0),
                crunch: (0.3, 0.7),
                level_db: -2.2,
                reharm: 0.3,
                slip: 0.15,
                planing: 0.15,
                last_bar: 0.25,
                pass_reharm: 0.5,
                figure: 0.2,
                ostinato: 0.0,
                chops: 0.1,
                walk_ups: 0.5,
                comping: &[0, 1, 3, 4, 6],
                voicings: &[
                    Style::Rootless,
                    Style::Drop2,
                    Style::Close,
                    Style::Shell,
                    Style::Colour,
                ],
                counter: 0.5,
                keys: &[
                    Inst::EPiano,
                    Inst::Vibes,
                    Inst::Organ,
                    Inst::MutedGuitar,
                    Inst::Nylon,
                    Inst::Harp,
                    Inst::Wurli,
                ],
                leads: &[
                    Inst::EPiano,
                    Inst::Nylon,
                    Inst::Vibes,
                    Inst::Flute,
                    Inst::Bells,
                    Inst::Harp,
                    Inst::Kalimba,
                    Inst::Marimba,
                ],
                pads: &[
                    Inst::WarmPad,
                    Inst::StringPad,
                    Inst::JunoPad,
                    Inst::TapeStrings,
                    Inst::VowelPad,
                ],
                basses: &[
                    Inst::RoundBass,
                    Inst::SubBass,
                    Inst::PluckBass,
                    Inst::FingerBass,
                    Inst::MutedBass,
                ],
                auto_textures: true,
                textures: [0.35, 0.6, 0.5],
                track_length: 1.0,
            },
            Mood::Work => MoodParams {
                bpm: (80.0, 92.0),
                swing: (0.54, 0.60),
                master_lpf_hz: (8000.0, 11000.0),
                drums: true,
                feel: FeelRange {
                    hat_swing: (0.55, 0.60),
                    hat_ms: (-4.0, 4.0),
                    snare_ms: (10.0, 18.0),
                    snare_early: 0.25,
                    snare_early_ms: (5.0, 10.0),
                    bass_ms: (2.0, 5.0),
                    offbeat: (0.4, 0.6),
                },
                kit_808: 0.0,
                sampled_keys: 0.75,
                sampled_bass: 0.5,
                sampled_lead: 0.25,
                percussion: 0.3,
                resample: 0.3,
                groove: HIP_HOP | SOUL,
                hat_density: 0.9,
                melody_density: 0.45,
                alternate_hook_rests: true,
                harmonic_rhythm: &[1],
                pad: 0.15,
                reverb: 0.2,
                reverb_decay: (0.4, 0.7),
                reverb_damp: 0.4,
                loops: false,
                pad_tail: None,
                freeze: 0.0,
                duck_db: (5.0, 8.0),
                duck_release: (0.15, 0.25),
                tone: 1.05,
                texture_db: 2.0,
                keys_chorus: 0.55,
                keys_tremolo: 0.35,
                glue_db: (3.5, 5.5),
                glue_wet: (0.55, 0.75),
                drum_crush: 0.3,
                bloom: 0.15,
                crackle: 0.0,
                drum_lpf_hz: (9000.0, 12000.0),
                crunch: (0.2, 0.6),
                level_db: -3.5,
                reharm: 0.4,
                slip: 0.15,
                planing: 0.15,
                last_bar: 0.25,
                pass_reharm: 0.5,
                figure: 0.15,
                ostinato: 0.25,
                chops: 0.12,
                walk_ups: 0.6,
                comping: &[1, 2, 3, 5, 7],
                voicings: &[Style::Rootless, Style::Drop2, Style::Close, Style::Colour],
                counter: 0.6,
                keys: &[
                    Inst::EPiano,
                    Inst::Vibes,
                    Inst::Organ,
                    Inst::MutedGuitar,
                    Inst::Nylon,
                    Inst::Wurli,
                ],
                leads: &[
                    Inst::EPiano,
                    Inst::Nylon,
                    Inst::Vibes,
                    Inst::Flute,
                    Inst::Bells,
                    Inst::Harp,
                    Inst::Marimba,
                    Inst::Celesta,
                ],
                pads: &[
                    Inst::WarmPad,
                    Inst::StringPad,
                    Inst::JunoPad,
                    Inst::TapeStrings,
                    Inst::TapeFlute,
                ],
                basses: &[
                    Inst::RoundBass,
                    Inst::PluckBass,
                    Inst::SubBass,
                    Inst::FingerBass,
                    Inst::PickBass,
                    Inst::LadderBass,
                ],
                auto_textures: false,
                textures: [0.2, 0.5, 0.4],
                track_length: 1.6,
            },
            Mood::Energize => MoodParams {
                bpm: (90.0, 106.0),
                swing: (0.52, 0.57),
                master_lpf_hz: (8500.0, 11500.0),
                drums: true,
                feel: FeelRange {
                    hat_swing: (0.54, 0.58),
                    hat_ms: (-5.0, 3.0),
                    snare_ms: (10.0, 16.0),
                    snare_early: 0.3,
                    snare_early_ms: (5.0, 10.0),
                    bass_ms: (1.0, 4.0),
                    offbeat: (0.4, 0.55),
                },
                kit_808: 0.35,
                sampled_keys: 0.6,
                sampled_bass: 0.4,
                sampled_lead: 0.2,
                percussion: 0.35,
                resample: 0.2,
                groove: HIP_HOP | SOUL | FUNK,
                hat_density: 1.0,
                melody_density: 0.55,
                alternate_hook_rests: false,
                harmonic_rhythm: &[1],
                pad: 0.0,
                reverb: 0.15,
                reverb_decay: (0.4, 0.6),
                reverb_damp: 0.45,
                loops: false,
                pad_tail: None,
                freeze: 0.0,
                duck_db: (6.0, 8.0),
                duck_release: (0.15, 0.25),
                tone: 1.1,
                texture_db: 0.5,
                keys_chorus: 0.5,
                keys_tremolo: 0.3,
                glue_db: (2.0, 3.0),
                glue_wet: (0.25, 0.35),
                drum_crush: 0.0,
                bloom: 0.15,
                crackle: 0.35,
                drum_lpf_hz: (6500.0, 9000.0),
                crunch: (0.1, 0.5),
                level_db: -3.5,
                reharm: 0.35,
                slip: 0.1,
                planing: 0.1,
                last_bar: 0.2,
                pass_reharm: 0.4,
                figure: 0.1,
                ostinato: 0.3,
                chops: 0.15,
                walk_ups: 0.5,
                comping: &[1, 2, 5, 7],
                voicings: &[Style::Close, Style::Drop2, Style::Shell],
                counter: 0.7,
                keys: &[
                    Inst::EPiano,
                    Inst::Organ,
                    Inst::MutedGuitar,
                    Inst::Nylon,
                    Inst::Vibes,
                ],
                leads: &[
                    Inst::Nylon,
                    Inst::Bells,
                    Inst::Vibes,
                    Inst::Flute,
                    Inst::EPiano,
                ],
                pads: &[
                    Inst::WarmPad,
                    Inst::StringPad,
                    Inst::JunoPad,
                    Inst::TapeStrings,
                ],
                basses: &[
                    Inst::PluckBass,
                    Inst::RoundBass,
                    Inst::PickBass,
                    Inst::LadderBass,
                ],
                auto_textures: true,
                textures: [0.1, 0.4, 0.2],
                track_length: 1.0,
            },
            Mood::Relax => MoodParams {
                bpm: (65.0, 78.0),
                swing: (0.57, 0.62),
                master_lpf_hz: (5000.0, 7500.0),
                drums: true,
                feel: FeelRange {
                    hat_swing: (0.58, 0.62),
                    hat_ms: (0.0, 8.0),
                    snare_ms: (16.0, 25.0),
                    snare_early: 0.1,
                    snare_early_ms: (5.0, 12.0),
                    bass_ms: (3.0, 8.0),
                    offbeat: (0.45, 0.6),
                },
                kit_808: 0.0,
                sampled_keys: 0.8,
                sampled_bass: 0.7,
                sampled_lead: 0.35,
                percussion: 0.3,
                resample: 0.45,
                groove: HIP_HOP | SOUL,
                hat_density: 0.55,
                melody_density: 0.22,
                alternate_hook_rests: false,
                harmonic_rhythm: &[1, 2],
                pad: 0.6,
                reverb: 0.4,
                reverb_decay: (0.6, 0.8),
                reverb_damp: 0.3,
                loops: false,
                pad_tail: Some((3.0, 5.0)),
                freeze: 0.35,
                duck_db: (4.0, 6.0),
                duck_release: (0.15, 0.25),
                tone: 0.7,
                texture_db: -6.0,
                keys_chorus: 0.55,
                keys_tremolo: 0.4,
                glue_db: (3.0, 4.5),
                glue_wet: (0.5, 0.65),
                drum_crush: 0.2,
                bloom: 0.3,
                crackle: 0.6,
                drum_lpf_hz: (6500.0, 9000.0),
                crunch: (0.4, 0.8),
                level_db: -1.2,
                reharm: 0.3,
                slip: 0.15,
                planing: 0.2,
                last_bar: 0.25,
                pass_reharm: 0.5,
                figure: 0.25,
                ostinato: 0.0,
                chops: 0.08,
                walk_ups: 0.4,
                comping: &[0, 3, 4, 6],
                voicings: &[Style::Spread, Style::Rootless, Style::Drop2, Style::Colour],
                counter: 0.6,
                keys: &[Inst::EPiano, Inst::Vibes, Inst::Nylon, Inst::Harp],
                leads: &[
                    Inst::Flute,
                    Inst::Vibes,
                    Inst::Nylon,
                    Inst::EPiano,
                    Inst::Harp,
                    Inst::Kalimba,
                    Inst::Celesta,
                ],
                pads: &[
                    Inst::WarmPad,
                    Inst::StringPad,
                    Inst::JunoPad,
                    Inst::TapeFlute,
                    Inst::VowelPad,
                ],
                basses: &[
                    Inst::SubBass,
                    Inst::RoundBass,
                    Inst::PluckBass,
                    Inst::FingerBass,
                    Inst::MutedBass,
                ],
                auto_textures: true,
                textures: [0.6, 0.5, 0.6],
                track_length: 1.0,
            },
            Mood::Sleep => MoodParams {
                bpm: (55.0, 65.0),
                swing: (0.5, 0.55),
                master_lpf_hz: (4500.0, 6500.0),
                drums: false,
                feel: FeelRange::NONE,
                kit_808: 0.0,
                sampled_keys: 0.8,
                sampled_bass: 0.0,
                sampled_lead: 0.0,
                percussion: 0.0,
                resample: 0.5,
                groove: 0,
                hat_density: 0.0,
                melody_density: 0.10,
                alternate_hook_rests: false,
                harmonic_rhythm: &[2],
                pad: 1.0,
                reverb: 0.55,
                reverb_decay: (1.0, 1.4),
                reverb_damp: 0.25,
                loops: true,
                pad_tail: Some((5.0, 8.0)),
                freeze: 0.5,
                duck_db: (0.0, 0.0),
                duck_release: (0.15, 0.25),
                tone: 0.8,
                texture_db: -10.0,
                keys_chorus: 0.6,
                keys_tremolo: 0.3,
                glue_db: (2.0, 2.0),
                glue_wet: (1.0, 1.0),
                drum_crush: 0.0,
                bloom: 0.0,
                crackle: 0.4,
                drum_lpf_hz: (8000.0, 8000.0),
                crunch: (0.0, 0.0),
                level_db: 0.9,
                reharm: 0.0,
                slip: 0.0,
                planing: 0.0,
                last_bar: 0.0,
                pass_reharm: 0.0,
                figure: 0.0,
                ostinato: 0.0,
                chops: 0.0,
                walk_ups: 0.2,
                comping: &[0, 4, 6],
                voicings: &[Style::Spread, Style::Close],
                counter: 0.4,
                keys: &[Inst::EPiano, Inst::Vibes, Inst::Harp, Inst::Nylon],
                leads: &[
                    Inst::Vibes,
                    Inst::Flute,
                    Inst::Harp,
                    Inst::Bells,
                    Inst::EPiano,
                    Inst::MusicBox,
                    Inst::Celesta,
                    Inst::Kalimba,
                ],
                pads: &[
                    Inst::WarmPad,
                    Inst::StringPad,
                    Inst::VowelPad,
                    Inst::TapeFlute,
                ],
                basses: &[Inst::SubBass],
                auto_textures: true,
                textures: [0.7, 0.3, 0.7],
                track_length: 1.0,
            },
        }
    }
}

/// Ranges are `(min, max)`; the conductor samples inside them per track.
#[derive(Clone, Copy, Debug)]
pub struct MoodParams {
    pub bpm: (f32, f32),
    /// 0.5 = straight 16ths, ~0.6 = lazy swing.
    pub swing: (f32, f32),
    pub master_lpf_hz: (f32, f32),
    pub drums: bool,
    /// Per-instrument timing and velocity shape of the drums and bass,
    /// rolled per track (`drums::Feel`).
    pub feel: FeelRange,
    /// Chance that a track plays the 808 voices instead of a sampled kit
    /// (when kits are loaded).
    pub kit_808: f32,
    /// Share of tracks on which an instrument with a sampled stand-in
    /// (the e-piano: a Wurlitzer or an upright piano, one per track) plays
    /// the samples instead of the synth, when they are loaded. The rest keep
    /// the synth, for variety.
    pub sampled_keys: f32,
    /// The same for the bass (the round bass: an upright), rolled apart
    /// from the keys.
    pub sampled_bass: f32,
    /// The same for the rare lead, the flute's sampled stand-in (a tenor
    /// sax), rolled apart again: of the tracks that pick the flute for the
    /// lead or the counter-melody, the share that plays the sax. Set so
    /// that about one track in twelve plays it (the flute is picked on 22%
    /// to 43% of tracks, by mood); `the_rare_lead_is_rare` checks it.
    pub sampled_lead: f32,
    /// Share of tracks with a hand-percussion part over the groove
    /// (`drums::PERCUSSION`, PLAN2 I3): a tambourine, congas or both,
    /// from the drums' entry or only in the B sections.
    pub percussion: f32,
    /// Share of tracks whose sampled keys part is "resampled": each note
    /// plays the recording from 2 to 5 semitones higher, slowed down to
    /// its pitch, as when producers pitch a bounced keys part down. Darker,
    /// longer and softer in the attack; the notes stay the same.
    pub resample: f32,
    /// The styles of the drummers' templates a track picks its groove
    /// from (`groove::Style::bit`s); 0 for none.
    pub groove: u8,
    pub hat_density: f32,
    pub melody_density: f32,
    /// Leave alternate hook and return loop passes without new lead attacks.
    pub alternate_hook_rests: bool,
    /// How long each written chord lasts, picked per track: 1 = as
    /// written in the progression, 2 = twice as long.
    pub harmonic_rhythm: &'static [u32],
    /// Pad level 0..1.
    pub pad: f32,
    /// Reverb send 0..1.
    pub reverb: f32,
    /// Reverb decay time (RT60, s), rolled per track. Short on moods with
    /// drums (a small plate), long for sleep.
    pub reverb_decay: (f32, f32),
    /// The plate's damping (0..1, more is darker, M5).
    pub reverb_damp: f32,
    /// Sleep's own music (docs/PLAN2.md C5): loops of unequal length over
    /// the pad and a sine sub, in place of the hook, counter, comping and
    /// bass.
    pub loops: bool,
    /// A long pad tail: the pads through an 8-line feedback delay network
    /// with this decay (RT60, s, rolled per track), or `None`.
    pub pad_tail: Option<(f32, f32)>,
    /// Share of tracks with a frozen pad under the chords: the track's
    /// root and fifth, smeared into a still loop (I2).
    pub freeze: f32,
    /// How far the kick ducks keys, pad and bass (dB), and how fast they
    /// come back (s), rolled per track.
    pub duck_db: (f32, f32),
    pub duck_release: (f32, f32),
    /// Scales every instrument's low-pass range (`Inst::tone_range`):
    /// below 1 darker (relax, sleep), above 1 brighter (energize).
    pub tone: f32,
    /// Level of the noise bed (textures and vinyl) against the music (dB),
    /// so its floor sits 22 to 36 dB under the music (docs/PLAN2.md
    /// section 4).
    pub texture_db: f32,
    /// Share of tracks whose keys go through the chorus, and (e-pianos
    /// only, drawn first) through a stereo tremolo instead.
    pub keys_chorus: f32,
    pub keys_tremolo: f32,
    /// The glue (M3): reduction on the kicks (dB) and the wet share, per
    /// track. Without drums it is a slow leveller instead.
    pub glue_db: (f32, f32),
    pub glue_wet: (f32, f32),
    /// The drums' parallel crush, blended under the dry drums.
    pub drum_crush: f32,
    /// Share of the noise bed that blooms with each drum hit.
    pub bloom: f32,
    /// Vinyl crackle level 0..1.
    pub crackle: f32,
    /// The drum bus's low-pass after the crunch (Hz, rolled per track),
    /// as a sampler's output filter: the hats and the crackle keep the air,
    /// but the sampler's images and the saturation's fizz don't.
    pub drum_lpf_hz: (f32, f32),
    /// Range of the drum bus crunch (12-bit sampler grit), 0..1, per track.
    pub crunch: (f32, f32),
    /// Output level (dB), applied after the bus compressor and before the
    /// limiter. Set so
    /// each mood measures −16 LUFS integrated (sleep −20); see
    /// `cargo xtask loudness` and the loudness test in `xtask`.
    pub level_db: f32,
    /// Chance (0..1) per track of each reharmonisation: tritone
    /// substitutes for dominants, and an approach chord into each section.
    /// Progressions come from `theory::PROGRESSIONS`, by their mood tags.
    pub reharm: f32,
    /// Harmony colour (docs/PLAN2.md C4): the share of chord changes
    /// side-slipped into (`harmony::Reharm::slip`), the share of tracks
    /// whose loop planes into its first chord, the chance per 4-bar pass
    /// of a last-bar event (a backdoor ♭VII9 or a borrowed iv before the
    /// tonic), and the share of tracks that reharmonise one chord on their
    /// last full pass.
    pub slip: f32,
    pub planing: f32,
    pub last_bar: f32,
    pub pass_reharm: f32,
    /// Layers and chops (docs/PLAN2.md C6): the share of tracks with a
    /// texture figure of its own length (3 bars or 5 beats, on a bell or a
    /// pluck, very soft), with a piano ostinato cell in place of the
    /// comping (3 or 5 eighths, reset every 8 bars), and with one chop
    /// effect on the hook (a stutter, a reverse swell, or slices replayed
    /// 1-3-2-4 in the B section).
    pub figure: f32,
    pub ostinato: f32,
    pub chops: f32,
    /// Chance (0..1) that the bass walks up into a new section.
    pub walk_ups: f32,
    /// Indices into `arrange::COMPS`: how the keys may accompany.
    pub comping: &'static [usize],
    /// How the keys voice chords, one pick per track (pads always spread).
    pub voicings: &'static [Style],
    /// Chance (0..1) that a track has a counter-melody: answers written
    /// once into the hook's rests.
    pub counter: f32,
    /// Instrument pools, one pick per track. Repeats weight the choice.
    /// The counter-melody also comes from `leads`, never the lead itself.
    pub keys: &'static [Inst],
    pub leads: &'static [Inst],
    pub pads: &'static [Inst],
    pub basses: &'static [Inst],
    /// Play the station's automatic ambience. Explicit overrides still apply.
    pub auto_textures: bool,
    /// Chance (0..1) per track of each background texture, in
    /// `fx::Texture` order: rain, tape hiss, room tone.
    pub textures: [f32; 3],
    /// Track length, as a share of the engine's 130 to 170 s. Work's
    /// tracks run longer, so its sections do and the loop comes round
    /// between changes (PLAN3 K3).
    pub track_length: f32,
}
