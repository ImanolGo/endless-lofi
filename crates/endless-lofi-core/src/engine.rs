//! The engine: conductor (a loop per track, arranged into sections, see
//! `song`), composers (chords, bass, the hook and its answers, drums),
//! performer (feel, swing, humanize) and renderer (voices + FX).
//!
//! Everything here is deliberately simple and rule-based. It is the baseline
//! that any ML model must beat (see docs/ROADMAP.md, Phase 3).

use crate::arrange::{self, Comp, Layers, Pick, COMPS};
use crate::bassline::{self, Approach, Lock, Touch, WalkUp, WALK_NOTES};
use crate::control::{Command, ReplayVersion, PAUSE_FADE_S};
use crate::drums::{self, Feel, Lane, FILLS, PATTERNS, PERCUSSION};
use crate::focus::FocusPlan;
use crate::fx::{
    drive, one_sided, Ambience, AutoPan, Azimuth, BassHarmonics, Biquad, Chorus, Crunch, Delay,
    Ducker, Fdn, Freeze, Glue, Limiter, Lowpass, MovingLowpass, Place, Plate, Restore, Tape,
    TapeEcho, TapeStop, Texture, Vinyl, Wear, WowFlutter,
};
use crate::groove;
use crate::harmony::{self, Harmony, Reharm};
use crate::melody::{self, Bar, Dev, Line, Motif, FIRST_ANSWERING_FORM, FORMS};
use crate::memo::Memo1;
use crate::mood::{Mood, MoodParams};
use crate::rng::{Pink, Rng};
use crate::sampler::{pcm, SampleBank};
use crate::song::{self as form, Device, Part, Section, Song};
use crate::synth::{self, Bus, DrumKit, Inst, Kind, Patch, Voice};
use crate::theory::{self, midi_to_hz, Progression, PROGRESSIONS};
use crate::voicing::{self, Style, Voicing, PAD_REGISTER};

mod energize_playback;
mod focus_playback;
mod relax_playback;
mod sleep_playback;

use crate::sleep::SleepTrack;

#[cfg(feature = "listening")]
use crate::movement::{DelayObservation, Movement, PitchSource};
#[cfg(feature = "listening")]
use crate::score_trace::{ScoreChord, ScoreEvent, ScoreNote, ScoreSample, ScoreTrace, ScoreVoice};

/// FNV-1a, for `note_hash`.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const STEPS_PER_BAR: u32 = 16;
/// Most bars in a loop.
const MAX_LOOP_BARS: usize = 8;
/// Developed versions of the hook per track, and most 4-bar passes planned.
const VARIANTS: usize = 3;
const MAX_PASSES: usize = 32;
/// Share of keys-only intros that reveal the hook note by note, and of
/// returns that double it.
const REVEAL: f32 = 0.6;
const DOUBLE: f32 = 0.4;
/// The doubling's level against the hook: a third or sixth below, an
/// octave above on another instrument.
const DOUBLE_BELOW_VEL: f32 = 0.15;
const DOUBLE_ABOVE_VEL: f32 = 0.25;
/// The music fades in over the intro from this level (dB), and out over
/// the outro to `OUTRO_DB`, over the steady noise bed.
const INTRO_DB: f32 = -8.0;
const OUTRO_DB: f32 = -10.0;
/// A change the listener asks for (a mood, a skip, a seed) fades the
/// music out over `SWITCH_OUT_S` and starts the next track at once, its
/// first notes coming up over `SWITCH_IN_S` (the old reverb tails stay
/// under it). Tracks that end by themselves keep their outro.
const SWITCH_OUT_S: f32 = 0.6;
const SWITCH_IN_S: f32 = 0.2;
/// How long a track lasts (s), rolled per track, times the mood's
/// `track_length`.
const TRACK_SECONDS: (f32, f32) = (130.0, 170.0);
const MAX_VOICES: usize = 96;
/// Release of a sampled drum hit once its gate closes (s).
const DRUM_SAMPLE_RELEASE_S: f32 = 0.01;
/// Each note of a sampled instrument is detuned by up to this much (cents),
/// differently per note, as a tape machine or an old instrument would.
const SAMPLE_DRIFT_CENTS: f32 = 4.0;
/// Every note is scheduled this far behind its step, so a part can also sit
/// ahead of the grid (an early snare, jitter in both directions). It shifts
/// the whole music by the same amount, so nothing is heard of it.
const LOOKAHEAD_MS: f32 = 30.0;
/// Random timing of drums and bass on top of their feel (± ms).
const DRUM_JITTER_MS: f32 = 2.0;

// Mix (docs/PLAN.md S1). Bus levels put the drums about level with the
// music (`cargo xtask audit` reports the ratio); `MoodParams::level_db` then
// sets the loudness.
/// The drum bus: turned down by `DRUM_TRIM` before the one-sided clip and
/// the saturator, so the loudest hits (the voices sum to peaks near 2.2)
/// reach them at about 1.0 and bend gently instead of clipping flat, then
/// brought back up by `DRUM_MAKEUP`, to sit about 3 dB under the music.
/// Before, the clip squashed every positive peak and the saturator ran
/// 17 dB into clipping, which made the drums harsh.
const DRUM_TRIM: f32 = 0.35;
const DRUM_GAIN: f32 = 1.0;
const DRUM_DRIVE: f32 = 1.5;
const DRUM_MAKEUP: f32 = 2.23;
/// Bass bus: a little warmth. Most notes stay in the saturator's gentle
/// part; `BASS_MAKEUP` keeps the level of the quieter notes where it was.
const BASS_GAIN: f32 = 0.6;
const BASS_DRIVE: f32 = 1.4;
const BASS_MAKEUP: f32 = 0.85 / 0.6;
/// Level into the master stage.
const MASTER: f32 = 0.8;
/// Seeds the hook-development stream (`Engine::hook_rng`).
const HOOK_SEED: u64 = 0x40C1_DE7E_0005;

/// Seeds the tape stream (`Engine::tape_rng`, M4).
const TAPE_SEED: u64 = 0x7A9E_0A6E_0007;
/// Tape age (0 new .. 1 worn) sets the wow, drift and flutter depths
/// (ms at age 0 and 1) and the tape chain's drive; past `WORN` the tape
/// wobbles and drops out.
const WOW_MS: (f32, f32) = (0.6, 2.0);
const WOW_DRIFT_MS: (f32, f32) = (0.3, 1.2);
const FLUTTER_MS: (f32, f32) = (0.03, 0.1);
const TAPE_DRIVE: (f32, f32) = (1.0, 2.2);
const WORN: f32 = 0.7;
/// Over a track the low-pass falls by up to this much (Hz, and at most 15%
/// of the track's ceiling), and the drive
/// rises by this share: the needle moving toward the inner groove.
const INNER_GROOVE_HZ: f32 = 1000.0;
const INNER_GROOVE_DRIVE: f32 = 0.3;
/// Share of tracks that end in a tape stop (a beat tape, others), and of
/// the rest that start with a needle drop.
const TAPE_STOP: (f32, f32) = (0.6, 0.12);
const NEEDLE: f32 = 0.3;
/// The drums' one-sided clip before the crunch.
const DRUM_CLIP: f32 = 1.4;

/// Seeds the space stream (`Engine::space_rng`, M5).
const SPACE_SEED: u64 = 0x5BAC_E5AC_0008;
/// The plate's pre-delay (ms).
const PREDELAY_MS: (f32, f32) = (15.0, 40.0);
/// The reverb return dips this far (dB) under a loud dry signal: its
/// envelope (10 ms in, 300 ms out) against twice its 2 s mean.
const REVERB_DUCK_DB: (f32, f32) = (3.0, 6.0);
/// The pad tail's lines (ms), where its highs start (Hz), and its level.
const PAD_TAIL_MS: [f32; 8] = [29.7, 37.1, 41.1, 43.7, 53.0, 59.3, 67.7, 73.1];
const PAD_TAIL_SPLIT_HZ: f32 = 2500.0;
const PAD_TAIL_WET: f32 = 0.5;
/// The tape echo on the lead and counter: on this share of tracks, a
/// dotted eighth or a quarter, with this feedback and send; and a throw
/// on the last half bar before a breakdown, on every track with a lead.
const ECHO_SHARE: f32 = 0.35;
const ECHO_FEEDBACK: (f32, f32) = (0.3, 0.45);
const ECHO_SEND: (f32, f32) = (0.15, 0.3);
const THROW_SEND: f32 = 0.6;
const THROW_FEEDBACK: f32 = 0.55;
/// The echo's tape (Q6): its wobble's rate (Hz) and depth (ms of delay),
/// and on this share of tracks the first throw before a breakdown is held
/// for the breakdown's first bar (`TapeEcho::hold`), then let go.
const ECHO_WOBBLE_HZ: (f32, f32) = (0.3, 1.0);
const ECHO_WOBBLE_MS: (f32, f32) = (0.4, 1.2);
const ECHO_HOLD_SHARE: f32 = 0.25;
/// Seeds the echo's tape stream (`Engine::echo_rng`, Q6).
const ECHO_SEED: u64 = 0xEC40_7A9E_0006;
/// The snare's room: four short lines, a quarter of a second, band-passed
/// 400 Hz to 4 kHz, and its level.
const ROOM_MS: [f32; 4] = [7.1, 9.7, 11.3, 13.9];
const ROOM_RT60: f32 = 0.3;
const ROOM_WET: f32 = 0.3;

/// Seeds the loops stream (`Engine::loop_rng`, C5).
const LOOP_SEED: u64 = 0x100B_5EED_0009;
/// Seeds the bass's stream (`Engine::bass_rng`, B2): its lock to the kick,
/// riff, walking bars and phrase-end fills.
const BASS_SEED: u64 = 0xBA55_11E5_000B;
/// Shares of tracks whose bass lands with the kick, or fills its gaps.
const LOCK_KICK: f32 = 0.25;
const LOCK_GAPS: f32 = 0.15;
/// Share of the other focus, work and energize tracks with a bass riff in
/// their A sections.
const RIFF_SHARE: f32 = 0.3;
/// The longest note of a bass locked to the kick (steps): a dotted 8th.
const KICK_BASS_STEPS: f32 = 3.0;
/// Share of phrase ends (every fourth bar) with a bass fill.
const BASS_FILL: f32 = 0.35;
/// Dead notes: velocity and length (steps). Octave pops: the same.
const DEAD_VEL: f32 = 0.15;
const DEAD_STEPS: f32 = 0.5;
const POP_VEL: f32 = 0.68;
const POP_STEPS: f32 = 1.5;
/// Seeds the frozen pad's stream (`Engine::freeze_rng`, I2).
const FREEZE_SEED: u64 = 0xF2EE_2E00_000A;
/// Seeds the harmony colour stream (`Engine::colour_rng`, C4): side-slips,
/// planing, last-bar events and the last pass's reharmonised chord.
const COLOUR_SEED: u64 = 0xC0_10C4_000C;
/// Seeds the layers stream (`Engine::layer_rng`, C6): the texture figure,
/// the ostinato cell and the hook's chop.
const LAYER_SEED: u64 = 0x1A_7E2C_600D;
/// The synthesized instrument whose sampled stand-in is the rare lead (a
/// tenor sax, PLAN2 I3): it plays on the mood's `sampled_lead` share of
/// the tracks that pick the flute, for the lead or the counter-melody.
const RARE_LEAD: Inst = Inst::Flute;

/// A bass the moods still list but no track plays (see where instruments
/// are picked): the synthesized pluck bass, a saw through a one-pole
/// filter, sounded like a General MIDI synth bass.
const RETIRED_BASS: Inst = Inst::PluckBass;

/// The texture figure's instruments (C6): bells and plucks.
const FIGURE_INSTS: [Inst; 6] = [
    Inst::Bells,
    Inst::Glockenspiel,
    Inst::Celesta,
    Inst::MusicBox,
    Inst::Kalimba,
    Inst::Harp,
];
/// The figure's register (midi) and velocity: high, and very soft.
const FIGURE_REGISTER: (i32, i32) = (74, 88);
const FIGURE_VEL: f32 = 0.16;
/// The ostinato's velocities (its first note accented), and its bass
/// doubling's register.
const OSTINATO_VEL: (f32, f32) = (0.24, 0.32);
const OSTINATO_BASS: (i32, i32) = (33, 50);
/// The stutter's repeats: three 16ths, each softer.
const STUTTER_VEL: [f32; 3] = [1.0, 0.8, 0.65];
/// The reverse swell: half a bar into the hook, this loud.
const SWELL_VEL: f32 = 0.3;
/// The B section's sliced bars: output slice k plays slice `SLICE_ORDER[k]`.
const SLICE_ORDER: [usize; 4] = [0, 2, 1, 3];

/// A texture layer with its own length (C6): a figure that cycles every
/// `cycle` steps from the start of each section, against the 4-bar loop.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Figure {
    inst: Inst,
    /// 48 (3 bars) or 20 (5 beats).
    cycle: u32,
    /// (step in the cycle, chord-tone degree, length in steps).
    notes: [(u8, u8, u8); 4],
    len: usize,
    pan: f32,
}

/// A piano ostinato (C6): chord-tone degrees (indices into the keys'
/// voicing, low to high), one per 8th, restarting with every pass of the
/// loop; and the section (its first and last bar + 1) the bass doubles it
/// through.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ostinato {
    cell: [u8; 5],
    len: usize,
    bass: Option<(u32, u32)>,
}

/// The hook's chop effect (C6), at most one kind per track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chop {
    None,
    /// The last hook bar of each hook section opens its longest note with
    /// three 16th repeats.
    Stutter,
    /// A swell into the first note of each hook section, over the half bar
    /// before it.
    Swell,
    /// Two bars of the B section, from this one, echo the hook's first two
    /// bars with their half-bar slices replayed 1-3-2-4.
    Slices(u32),
}
/// The frozen pad's level under the chords, times the mood's pad level.
const FREEZE_LEVEL: f32 = 0.5;
/// Its partials stop here (Hz): a dark cloud.
const FREEZE_CUTOFF: f32 = 1500.0;
/// Sleep's loops (after Eno's *Music for Airports*): five to seven voices,
/// each a phrase of one to four notes, on loop lengths in beats that share
/// no factor, so the whole never repeats within a track.
const LOOP_BEATS: [u32; 7] = [17, 19, 23, 29, 31, 37, 41];
const LOOP_VOICES: (usize, usize) = (5, 7);
/// From C4: lower notes feed the plate's wide tail below 250 Hz.
const LOOP_REGISTER: (i32, i32) = (60, 81);
/// Each voice's level, a little apart, and its notes' slow fade-in (s).
const LOOP_VEL: (f32, f32) = (0.22, 0.3);
const LOOP_ATTACK_S: (f32, f32) = (0.05, 0.4);
/// The sub under the loops: a sine an octave under the root, 35 to 60 Hz
/// (MIDI 26 to 34), faded in.
const SUB_RANGE: (i32, i32) = (26, 34);
const SUB_VEL: f32 = 0.3;
const SUB_ATTACK_S: f32 = 0.5;
/// The most notes in a loop voice's phrase.
const LOOP_NOTES: usize = 4;

/// Seeds the second-voice stream (`Engine::voice_rng`, C2).
const VOICE_SEED: u64 = 0x5EC0_4D00_0006;
/// Share of tracks with a counter-melody whose second voice is a
/// guide-tone line instead of answers, and of tracks whose bass follows the
/// hook in tenths for one bar in eight.
const GUIDE_SHARE: f32 = 0.4;
const TENTH_SHARE: f32 = 0.5;
/// The guide-tone line's register and level against the answers'.
const GUIDE_RANGE: (i32, i32) = (60, 76);
const GUIDE_VEL: f32 = 0.6;

/// Seeds the glue stream (`Engine::glue_rng`) from the engine seed.
const GLUE_SEED: u64 = 0x6C0E_A11B_0004;
// The glue (docs/PLAN2.md M3), drawn per track from the glue stream.
const GLUE_RATIO: (f32, f32) = (4.0, 8.0);
const GLUE_ATTACK_S: (f32, f32) = (0.005, 0.015);
/// Release as a share of the beat, so it recovers just before the next
/// kick, within these bounds (s).
const GLUE_RELEASE_BEATS: f32 = 0.3;
const GLUE_RELEASE_S: (f32, f32) = (0.12, 0.3);
const GLUE_BUMP_DB: f32 = 1.0;
const GLUE_CLIP: f32 = 1.2;
/// Without drums: a slow leveller.
const LEVELLER: (f32, f32, f32) = (2.0, 0.08, 2.0);
/// The drums' parallel crush: 8:1, 1 ms attack, 10 dB on the hits.
const CRUSH: (f32, f32, f32, f32) = (8.0, 10.0, 0.001, 0.06);
/// After the crush, this share of the dry drums' level changes is given
/// back (`fx::Restore`, Q6), followed 1 ms in and 20 ms out: the crush
/// thickens the tails without flattening the groove.
const CRUSH_RESTORE: (f32, f32, f32) = (0.5, 0.001, 0.02);
/// The bloom: the drum bus's envelope (attack, release in s), against its
/// own slow mean.
const BLOOM_ATTACK_S: f32 = 0.005;
const BLOOM_RELEASE_S: (f32, f32) = (0.08, 0.15);
/// Below this the side channel is cut: bass and kick sit in the middle.
const MONO_BELOW_HZ: f32 = 150.0;
/// Sampled kicks are matched to the 808 kick over 400 ms, then raised by
/// this much. A recorded kick has a sharper attack and less body than the
/// 808's sine at the same energy, so the drum bus bends it harder: +3 dB
/// brings the drum bus back within about 2.5 dB of the 808 mix (and the
/// punch back over 6.5 dB); +6 dB only gained 1 dB more, as clipping.
const SAMPLED_KICK_TRIM_DB: f32 = 3.0;
/// Melodic voices' own brightness (docs/PLAN2.md M1): a one-pole at this
/// many times the part's low-pass at full velocity, falling by
/// `TONE_VEL_OCTAVES` octaves from full to no velocity (soft notes about an
/// octave darker), and closing by `TONE_CLOSE` octaves as the note rings.
const TONE_OVER: f32 = 2.0;
const TONE_VEL_OCTAVES: f32 = 1.5;
const TONE_CLOSE: f32 = 0.7;
/// Hats: a one-pole from 6 kHz (soft) to 11 kHz (hard).
const HAT_TONE_HZ: (f32, f32) = (6000.0, 11_000.0);
/// Peak limiter ceiling: −1.5 dBFS sample peak keeps true peak under −1 dBTP.
const LIMIT_DB: f32 = -1.5;

/// Seeds the performance stream (`Performance`) from the engine seed.
const PERF_SEED: u64 = 0x9E7F_0B1A_0002;

/// Articulation (docs/PLAN2.md P2), drawn from `Performance::art`.
/// The melody overlaps the next note by this much (ms, per track).
const LEGATO_MS: (f32, f32) = (20.0, 40.0);
/// Comping stabs (hits shorter than a beat) last this share of the gap to
/// the next hit, at most a beat.
const STAB: (f32, f32) = (0.5, 0.7);
/// Bass notes last this share of their room; before a rest (more than a
/// beat of room) half of it.
const BASS_LEN: (f32, f32) = (0.8, 0.9);
/// A bass ghost note on the 16th before beat 3, on this share of bars.
const BASS_GHOST: f32 = 0.15;
const BASS_GHOST_VEL: f32 = 0.2;
const BASS_GHOST_S: f32 = 0.04;
/// A slide from a semitone below into this share of bass notes, over
/// 50 to 70 ms.
const BASS_SLIDE: f32 = 0.125;
const BASS_SLIDE_MS: (f32, f32) = (50.0, 70.0);
/// Hook notes a beat or longer: a grace note a step above, 30 to 50 ms
/// before, at 0.6 of the velocity (rare); else a scoop of 30 to 50 cents
/// over 40 to 80 ms (some).
const GRACE: f32 = 0.06;
const GRACE_MS: (f32, f32) = (30.0, 50.0);
const GRACE_VEL: f32 = 0.6;
const SCOOP: f32 = 0.25;
const SCOOP_CENTS: (f32, f32) = (30.0, 50.0);
const SCOOP_MS: (f32, f32) = (40.0, 80.0);
/// Vibrato on sustained lead notes over 0.6 s: starting 250 to 400 ms in,
/// 5 to 5.5 Hz, ±10 to 15 cents.
const VIB_MIN_S: f32 = 0.6;
const VIB_DELAY_S: (f32, f32) = (0.25, 0.4);
const VIB_HZ: (f32, f32) = (5.0, 5.5);
const VIB_CENTS: (f32, f32) = (10.0, 15.0);
/// Every pitched note: detune of up to ± this many cents, and its
/// brightness ± this share, from pink generators.
const DETUNE_CENTS: f32 = 3.0;
const CUTOFF_VAR: f32 = 0.05;
/// Held chords release this long after the chord change (ms).
const PEDAL_LAG_MS: (f32, f32) = (30.0, 60.0);

// Performance (docs/PLAN2.md P1): how the band plays the notes, from its
// own random stream, so nothing composed moves.
/// Band drift: each part's timing is 0.6 of a generator the band shares
/// plus 0.4 of its own (pink noise, stepped per eighth note), with this
/// deviation (ms, per track) and this for velocity.
const DRIFT_MS: (f32, f32) = (6.0, 10.0);
const DRIFT_VEL: f32 = 0.04;
/// The bass locks to the kick: it drifts half as far.
const BASS_DRIFT: f32 = 0.5;
/// A chord's top note is this much louder than the inner voices and this
/// early (ms); its lowest note 1.1 times louder; inner voices spread by up
/// to ± this (ms). On about one downbeat in ten the lowest note comes
/// early, as a pianist's left hand does.
const TOP_VEL: (f32, f32) = (1.25, 1.35);
const TOP_EARLY_MS: (f32, f32) = (15.0, 25.0);
const BOTTOM_VEL: f32 = 1.1;
const INNER_MS: (f32, f32) = (5.0, 10.0);
const ANTICIPATE: f32 = 0.1;
const ANTICIPATE_MS: (f32, f32) = (30.0, 60.0);
/// Rolled chords: ms per note at a phrase start or after a rest, and how
/// much tighter elsewhere.
const ROLL_MS: (f32, f32) = (10.0, 25.0);
const ROLL_TIGHT: f32 = 0.5;
/// Guitar up-strokes are this much softer.
const UPSTROKE_VEL: f32 = 0.85;
/// The hook's phrase: a velocity arch of ± this peaking at `ARCH_PEAK` of
/// the four bars, the last note softer and later, louder when higher and on
/// notes outside the chord, a breath before a leap of more than a fourth.
const ARCH: f32 = 0.08;
const ARCH_PEAK: f32 = 0.6;
const LAST_NOTE_VEL: f32 = 0.1;
const LAST_NOTE_MS: (f32, f32) = (30.0, 40.0);
const HEIGHT_VEL: f32 = 0.03 / 4.0;
const OUTSIDE_VEL: f32 = 0.05;
const BREATH_MS: (f32, f32) = (15.0, 30.0);
/// The hook leans back: its on-beat notes this late (ms, per track); and
/// it swings this much of the hats' swing.
const LAY_BACK_MS: (f32, f32) = (15.0, 35.0);
const MELODY_SWING: f64 = 0.8;
/// The outro slows to this share of the tempo over its last two bars.
/// Otherwise a track keeps its tempo, so its loop comes back in time
/// (PLAN3 K3: a 1.5% drift cost 0.04 to 0.06 of per-track loop corr).
const RITARD: (f32, f32) = (0.85, 0.9);

/// Seeds the width stream (`Engine::width_rng`) from the engine seed.
const WIDTH_SEED: u64 = 0x31D7_44C0_0003;
// Width (docs/PLAN2.md M2), drawn per track from the width stream.
/// About one track in eight stays narrow on purpose (the beat-tape
/// colour), its side channel at this level.
const MONO_SHARE: f32 = 0.125;
const MONO_SIDE: f32 = 0.2;
/// Chorus: the Juno's two rates (Hz), depth (ms) and wet level.
const CHORUS_HZ: [f32; 2] = [0.5, 0.83];
const CHORUS_DEPTH_MS: (f32, f32) = (1.5, 2.0);
const CHORUS_MIX: (f32, f32) = (0.55, 0.8);
/// Stereo tremolo: free rate (Hz) or synced to eighths or triplets, depth.
const TREMOLO_HZ: (f32, f32) = (2.0, 5.0);
const TREMOLO_DEPTH: (f32, f32) = (0.2, 0.5);
/// The hook on one side, its answers on the other; hats and shaker off
/// centre, on opposite sides.
const HOOK_PAN: (f32, f32) = (0.25, 0.45);
const HAT_PAN: (f32, f32) = (0.15, 0.3);
/// A chord's notes spread across the stereo field by this much, low to
/// high (pan of the lowest to the highest).
const KEYS_SPREAD: f32 = 0.9;
/// A doubled keys part on this share of tracks: the chords also played,
/// softer, by a second instrument (the counter-melody's, when it suits
/// chords) this many ms later and on the other side.
const DOUBLE_SHARE: f32 = 0.2;
const DOUBLE_MS: (f32, f32) = (10.0, 20.0);
const DOUBLE_VEL: f32 = 0.5;
/// Azimuth drift on the keys: largest gap (µs) and how slowly it moves.
const AZIMUTH_US: (f32, f32) = (0.0, 100.0);
const AZIMUTH_HZ: (f32, f32) = (0.03, 0.1);

/// Seeds the tone stream (`Engine::tone_rng`) from the engine seed.
const TONE_SEED: u64 = 0x70E5_D4A2_0001;

const KEY_NAMES: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];

/// The parts of the ensemble that play pitched notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Keys = 0,
    Lead = 1,
    Counter = 2,
    Pad = 3,
    Bass = 4,
}
const ROLES: usize = 5;

impl Role {
    const ALL: [Role; ROLES] = [Role::Keys, Role::Lead, Role::Counter, Role::Pad, Role::Bass];
}

/// Voices stolen at the voice limit (`Engine::take_stolen`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stolen {
    pub count: u64,
    /// The loudest stolen voice's recent peak (linear, full scale 1).
    pub loudest: f32,
}

/// Snapshot of what the engine is playing, for UIs.
#[derive(Clone, Debug)]
pub struct Status {
    pub mood: Mood,
    pub bpm: f32,
    pub key: &'static str,
    pub progression: &'static str,
    /// How long each written chord lasts (1 = as written, 2 = twice as long).
    pub harmonic_rhythm: u32,
    /// Section of the form playing now: intro, groove, hook, B,
    /// breakdown, return or outro.
    pub arrangement: &'static str,
    /// How the keys are comping right now.
    pub comping: &'static str,
    /// Drum pattern right now.
    pub drums: &'static str,
    /// How the keys voice chords in this track.
    pub voicing: &'static str,
    /// Bass pattern right now.
    pub bass: &'static str,
    /// Kick pitch (Hz) and drum crunch amount (0..1) of this track's kit.
    pub kick_hz: f32,
    pub crunch: f32,
    /// How far the kick ducks keys, pad and bass (dB) and how fast they
    /// return (s), and the reverb's decay time (s), all rolled per track.
    pub duck_db: f32,
    pub duck_release: f32,
    pub reverb_s: f32,
    /// The track's drum feel: hat swing (0.5 = straight), snare offset
    /// (ms, + = late) and how far the bass sits behind the kick (ms).
    pub hat_swing: f32,
    pub snare_ms: f32,
    pub bass_ms: f32,
    /// Sampled drum kit (index into the loaded bank), or `None` for the
    /// 808 voices. `Engine::drum_kit` gives its name.
    pub sample_kit: Option<usize>,
    /// Phrase form of the track's hook.
    pub melody: &'static str,
    /// Instruments of the current track: keys, lead, counter-melody, pad, bass.
    pub instruments: [&'static str; ROLES],
    /// Which of them a sampled stand-in plays on this track: its index in
    /// the loaded bank (`SampleBank::instrument`, whose name
    /// `Engine::instrument_name` gives), so a UI on another thread can name
    /// it without the engine.
    pub sampled: [Option<usize>; ROLES],
    /// Target level of each background texture (0 = off), in
    /// `fx::Texture::ALL` order: rain, tape hiss, room tone.
    pub textures: [f32; 3],
    /// The user's level for each texture, `None` while the mood decides
    /// (`Engine::texture`).
    pub user_textures: [Option<f32>; 3],
    pub track: u64,
    pub bar: u32,
    /// Index of the section playing now, in the track's form.
    pub section: u32,
    /// Bars in the loop (4 or 8), and in the whole track.
    pub loop_bars: u32,
    pub bars: u32,
    /// False once paused (or a sleep timer has run out).
    pub playing: bool,
    /// The seed the current run of tracks comes from: with `mood` and
    /// `track`, enough to find this track again.
    pub seed: u64,
    /// Output volume (0..1).
    pub volume: f32,
    /// Seconds played: in this session (pauses excluded), and in this track.
    pub elapsed_s: f32,
    pub track_elapsed_s: f32,
    /// Seconds until the sleep timer pauses playback, if one is set.
    pub sleep_remaining_s: Option<f32>,
    /// Output level (RMS over ~100 ms, linear 0..1), for visuals.
    pub rms: f32,
}

struct Track {
    key: i32,
    bpm: f32,
    swing: f32,
    focus: Option<FocusPlan>,
    relax: Option<(u64, f32)>,
    energize: Option<u64>,
    /// The loop's chords, and the B section's contrasting ones.
    harmony: [Harmony; 2],
    reharm: Reharm,
    /// The form: sections and their layers.
    song: Song,
    /// The hook and the counter's answers, written once.
    hook: Hook,
    lpf_hz: f32,
    /// Instrument per `Role`, and this track's varied patch of each.
    inst: [Inst; ROLES],
    patch: [Patch; ROLES],
    /// Indices into `drums::PATTERNS`: for the loop, and for section B.
    drums: [usize; 2],
    /// Which of each groove's hits play, per lane, over its two bars (bit
    /// = step 0..32). Chance hits are decided once, so the beat loops.
    keep: [[u32; 6]; 2],
    /// Loop bars in which held chords get a re-stab on the "and" of 3.
    restab: u8,
    /// The drum sounds.
    kit: DrumKit,
    /// Indices into `arrange::COMPS`: for the loop, and for section B.
    comp: [usize; 2],
    /// How the keys voice chords.
    voicing: Style,
    /// Indices into `bassline::PATTERNS`: for the loop, and section B.
    bass: [usize; 2],
    /// How the bass leads into chord changes.
    approach: Approach,
    /// Harmony colour (C4): per 4-bar pass, the chord of its last half
    /// bar when that pass ends on a last-bar event (a backdoor ♭VII9 or a
    /// borrowed iv into the tonic); and the one chord the last full pass
    /// reharmonises, as (first half bar, half bars, chord).
    events: [Option<theory::Chord>; MAX_PASSES],
    pass_reharm: Option<(usize, usize, theory::Chord)>,
    /// Layers and chops (C6).
    figure: Option<Figure>,
    ostinato: Option<Ostinato>,
    chop: Chop,
    /// Per-instrument timing and velocity shape of drums and bass.
    feel: Feel,
    /// Drums: the 808 voices, or a sampled kit. `kit_pick` chooses among
    /// whatever kits are loaded (it is drawn before any are), and
    /// `kit_pitch` tunes the whole kit (as a playback-rate ratio).
    use_808: bool,
    kit_pick: u32,
    kit_pitch: f32,
    /// Whether instruments with a sampled stand-in in the bank play it on
    /// this track: true when `sample_roll` is below the mood's
    /// `sampled_keys`. The roll is a hash of the seed and track number, so
    /// it takes nothing from the random streams and a seed's music is the
    /// same with or without samples loaded.
    sample_roll: f32,
    sampled_share: f32,
    /// The same for the bass, rolled apart from the other roles, against
    /// the mood's `sampled_bass`.
    bass_roll: f32,
    bass_share: f32,
    /// The same for the rare lead (`RARE_LEAD`'s stand-in, a tenor sax),
    /// rolled apart again, against the mood's `sampled_lead`.
    lead_roll: f32,
    lead_share: f32,
    /// The hand-percussion part (an index into `drums::PERCUSSION`), and
    /// whether it waits for the B sections. Hashed like `sample_roll`.
    perc: Option<usize>,
    perc_b_only: bool,
    /// Which stand-in plays when several could (`SampleBank::instrument_for`),
    /// hashed like `sample_roll`.
    sample_pick: u32,
    /// How many sampled instruments were loaded when the track started:
    /// only those play on it, so instruments added mid-track
    /// (`Engine::add_instruments`) don't change its sound halfway.
    instruments_ready: usize,
    /// Semitones the sampled keys part is "resampled" by on this track
    /// (`MoodParams::resample`), 0 for none. Hashed like `sample_roll`.
    resample: u8,
    /// Low-pass cutoff (Hz) and Q of the keys, pad, lead and counter
    /// parts (`TONE_ROLES`), rolled per track from the tone stream.
    tone_hz: [f32; 4],
    tone_q: [f32; 4],
    /// Where the hook and the hats sit (the answers and the shaker take
    /// the other side), and the side level (1, or `MONO_SIDE`).
    lead_pan: f32,
    hat_pan: f32,
    side: f32,
    /// The doubled keys part's delay (ms), or `None`.
    double_ms: Option<f32>,
    /// Tape (M4): the chain's drive before the inner-groove rise, how far
    /// the low-pass falls over the track, and a tape stop at its end (s).
    tape_drive: f32,
    groove_drop_hz: f32,
    tape_stop_s: Option<f32>,
    /// Sleep's loop voices (C5), the first `loop_count` of them.
    loops: [LoopVoice; LOOP_VOICES.1],
    loop_count: usize,
}

/// How the band plays this track (`PERF_SEED`'s stream): fixed per track
/// (`roll`), and drifting as it plays (`step`).
struct Performance {
    rng: Rng,
    /// The shared generator, and one per `Role`.
    band: Pink,
    own: [Pink; ROLES],
    /// Timing (ms) and velocity offsets per `Role`, renewed per eighth.
    drift_ms: [f32; ROLES],
    drift_vel: [f32; ROLES],
    deviation_ms: f32,
    top_vel: f32,
    top_early_ms: f32,
    inner_ms: f32,
    lay_back_ms: f32,
    ritard: f32,
    /// The tempo factor in effect (the outro's slowing down).
    tempo: f32,
    /// The last lead and counter notes, for breaths before leaps.
    last: [i32; 2],
    /// Frame of the last keys chord, to tell a chord after a rest.
    last_chord: u64,
    /// Articulation (P2): its own stream and generators, so the timing
    /// draws above don't move; the track's lengths.
    art: Rng,
    detune: Pink,
    cutoff: Pink,
    legato_s: f32,
    stab: f32,
    bass_len: f32,
    pedal_lag_s: f32,
    /// This bar has a bass ghost note.
    ghost_bar: bool,
}

impl Performance {
    fn new(seed: u64) -> Self {
        let s = seed ^ PERF_SEED;
        Self {
            rng: Rng::new(s),
            band: Pink::new(s ^ 1),
            own: [2u64, 3, 4, 5, 6].map(|k| Pink::new(s ^ k)),
            drift_ms: [0.0; ROLES],
            drift_vel: [0.0; ROLES],
            deviation_ms: 8.0,
            top_vel: 1.3,
            top_early_ms: 20.0,
            inner_ms: 7.0,
            lay_back_ms: 25.0,
            ritard: 0.875,
            tempo: 1.0,
            last: [0; 2],
            last_chord: 0,
            art: Rng::new(s ^ 8),
            detune: Pink::new(s ^ 9),
            cutoff: Pink::new(s ^ 10),
            legato_s: 0.03,
            stab: 0.6,
            bass_len: 0.85,
            pedal_lag_s: 0.045,
            ghost_bar: false,
        }
    }

    /// The track's way of playing.
    fn roll(&mut self) {
        let r = &mut self.rng;
        self.deviation_ms = r.range(DRIFT_MS.0, DRIFT_MS.1);
        self.top_vel = r.range(TOP_VEL.0, TOP_VEL.1);
        self.top_early_ms = r.range(TOP_EARLY_MS.0, TOP_EARLY_MS.1);
        self.inner_ms = r.range(INNER_MS.0, INNER_MS.1);
        self.lay_back_ms = r.range(LAY_BACK_MS.0, LAY_BACK_MS.1);
        self.ritard = r.range(RITARD.0, RITARD.1);
        let a = &mut self.art;
        self.legato_s = a.range(LEGATO_MS.0, LEGATO_MS.1) * 0.001;
        self.stab = a.range(STAB.0, STAB.1);
        self.bass_len = a.range(BASS_LEN.0, BASS_LEN.1);
        self.pedal_lag_s = a.range(PEDAL_LAG_MS.0, PEDAL_LAG_MS.1) * 0.001;
    }

    /// One eighth note on: the band's drift moves.
    fn step(&mut self) {
        // 0.6 and 0.4 of two unit generators have a deviation of 0.72.
        let band = self.band.sample();
        for (r, own) in self.own.iter_mut().enumerate() {
            let x = (0.6 * band + 0.4 * own.sample()) / 0.72;
            let weight = if r == Role::Bass as usize {
                BASS_DRIFT
            } else {
                1.0
            };
            self.drift_ms[r] = x * self.deviation_ms * weight;
            self.drift_vel[r] = x * DRIFT_VEL * weight;
        }
    }

    /// One bar on.
    fn bar(&mut self) {
        self.ghost_bar = self.art.chance(BASS_GHOST);
    }
}

/// The parts with a low-pass of their own, in `Track::tone_hz` order.
const TONE_ROLES: [Role; 4] = [Role::Keys, Role::Pad, Role::Lead, Role::Counter];

/// The buses of one frame before the master stage (see [`Engine::render_stems`]).
#[derive(Clone, Copy)]
struct Stems {
    music: [f32; 2],
    drums: [f32; 2],
}

impl Stems {
    const SILENT: Stems = Stems {
        music: [0.0; 2],
        drums: [0.0; 2],
    };
}

/// One bar boundary on the composition clock, before delays in the audio path.
#[cfg(feature = "listening")]
#[derive(Clone, Copy, Debug)]
pub struct ListeningBar {
    pub bar: u32,
    pub track_frame: u64,
    pub loop_bar: usize,
    pub loop_bars: usize,
}

/// Passive stereo taps for offline listening. All channels use one render clock.
#[cfg(feature = "listening")]
#[derive(Clone, Copy, Debug, Default)]
pub struct ListeningFrame {
    pub mix: [f32; 2],
    /// Keys, pad, lead, counter, bass and drums before bus effects.
    pub dry: [[f32; 2]; 6],
    /// Inputs to the pad tail, echo, plate and snare room, respectively.
    pub sends: [[f32; 2]; 4],
    /// Contributions from the same effects at their insertion levels.
    pub returns: [[f32; 2]; 4],
    /// Noise and ambience just before the glue compressor.
    pub bed: [f32; 2],
    pub bar_start: Option<ListeningBar>,
}

#[cfg(feature = "listening")]
struct FluteStudy {
    gain: f32,
    previous_gate_end: Option<(u64, u64)>,
    attacks: [usize; 2],
}

/// A running sleep timer, counted in frames.
#[derive(Clone, Copy, Debug)]
struct Sleep {
    remaining: f32,
    fade: f32,
}

/// The track's hook, written once over the loop: a line per loop bar
/// (empty where it rests), the counter's answers in those rests, and a
/// closing variant of the last bar for the end of the return.
#[derive(Clone, Copy)]
struct Hook {
    lines: [Line; MAX_LOOP_BARS],
    answers: [Line; MAX_LOOP_BARS],
    ending: Line,
    /// Index into `melody::FORMS`.
    form: usize,
    /// Semitones for a section that plays it an octave away.
    octave: i32,
    /// Developed versions of `lines` (docs/PLAN2.md C1): one operator on
    /// one bar of the phrase each, and whether it keeps the rhythm.
    variants: [[Line; MAX_LOOP_BARS]; VARIANTS],
    variant_ops: [Dev; VARIANTS],
    variant_count: usize,
    /// Which version plays on each 4-bar pass of the track: 0 the hook as
    /// written, `v` the variant `v - 1`.
    plan: [u8; MAX_PASSES],
    /// A keys-only intro reveals the hook note by note.
    reveal: bool,
    /// The return doubles the hook: 0 not, 1 a third below, 2 a sixth
    /// below, 3 an octave above on the counter-melody's instrument.
    double: u8,
    /// Where the counter-melody's line comes from (C2).
    second: Second,
    /// The bar of every 8 where the bass follows the hook's long notes a
    /// tenth below, if any.
    tenth_bar: Option<u32>,
}

/// One of sleep's loop voices (C5): its phrase, `(beat in the loop, midi
/// note, length in beats)`, repeating every `beats` beats from `offset`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LoopVoice {
    beats: u32,
    offset: u32,
    notes: [(u32, i32, u32); LOOP_NOTES],
    len: usize,
    role: Role,
    vel: f32,
    attack_s: f32,
    pan: f32,
}

impl LoopVoice {
    const SILENT: LoopVoice = LoopVoice {
        beats: 17,
        offset: 0,
        notes: [(0, 60, 1); LOOP_NOTES],
        len: 0,
        role: Role::Keys,
        vel: 0.0,
        attack_s: 0.1,
        pan: 0.0,
    };

    fn notes(&self) -> &[(u32, i32, u32)] {
        &self.notes[..self.len]
    }

    /// The note starting at track beat `beat`, if any.
    fn at(&self, beat: u32) -> Option<(i32, u32)> {
        let pos = (beat + self.offset) % self.beats;
        self.notes().iter().find(|n| n.0 == pos).map(|n| (n.1, n.2))
    }
}

/// The source of a track's second voice (docs/PLAN2.md C2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Second {
    /// Answers in the hook's rests.
    Answers,
    /// A guide-tone line: the 3rd or 7th of each chord in half or whole
    /// notes, soft, under the hook.
    Guide,
}

impl Hook {
    const EMPTY: Hook = Hook {
        lines: [Line::EMPTY; MAX_LOOP_BARS],
        answers: [Line::EMPTY; MAX_LOOP_BARS],
        ending: Line::EMPTY,
        form: 0,
        octave: 12,
        variants: [[Line::EMPTY; MAX_LOOP_BARS]; VARIANTS],
        variant_ops: [Dev::Repeat; VARIANTS],
        variant_count: 0,
        plan: [0; MAX_PASSES],
        reveal: false,
        double: 0,
        second: Second::Answers,
        tenth_bar: None,
    };

    /// The bar of the hook that pass `pass` plays at loop bar `bar`.
    fn line(&self, pass: usize, bar: usize) -> &Line {
        match self.plan[pass.min(MAX_PASSES - 1)] {
            0 => &self.lines[bar],
            v => &self.variants[v as usize - 1][bar],
        }
    }

    /// Plan the passes over `song`: the hook as written first, in every
    /// pass of the return and the B section (which changes the harmony),
    /// and every third or fourth pass; a variant otherwise, the ones that
    /// change the rhythm at most once in four passes. Then a section plays
    /// one version all through, the first variant planned in it (the
    /// first section the hook as written), so its loop repeats (K3).
    fn plan_passes(&mut self, song: &Song, rng: &mut Rng) {
        let passes = (song.bars as usize).div_ceil(4).min(MAX_PASSES);
        let mut since = 0;
        let mut gap = 3 + rng.below(2);
        let mut next = rng.below(VARIANTS);
        let mut last_rhythm: Option<usize> = None;
        for p in 0..passes {
            let part = song.at(p as u32 * 4).part;
            let plain = p == 0 || matches!(part, Part::Return | Part::B) || since + 1 >= gap;
            if plain || self.variant_count == 0 {
                self.plan[p] = 0;
                since = 0;
                gap = 3 + rng.below(2);
                continue;
            }
            let rhythm_ok = last_rhythm.map_or(true, |l| p >= l + 4);
            let mut pick = 0;
            for k in 0..self.variant_count {
                let v = (next + k) % self.variant_count;
                if rhythm_ok || self.variant_ops[v].keeps_rhythm() {
                    pick = v + 1;
                    next = v + 1;
                    break;
                }
            }
            if pick > 0 && !self.variant_ops[pick - 1].keeps_rhythm() {
                last_rhythm = Some(p);
            }
            self.plan[p] = pick as u8;
            since += 1;
        }
        let mut last_rhythm: Option<usize> = None;
        for sec in song.sections() {
            let p0 = (sec.start / 4) as usize;
            let p1 = (sec.end().div_ceil(4) as usize).min(passes);
            if p0 >= p1 {
                continue;
            }
            let rhythm_ok = last_rhythm.map_or(true, |l| p0 >= l + 4);
            let fits =
                |v: u8| v > 0 && (rhythm_ok || self.variant_ops[v as usize - 1].keeps_rhythm());
            let v = if p0 == 0 {
                0
            } else {
                self.plan[p0..p1]
                    .iter()
                    .copied()
                    .find(|&v| fits(v))
                    .unwrap_or(0)
            };
            if v > 0 && !self.variant_ops[v as usize - 1].keeps_rhythm() {
                last_rhythm = Some(p0);
            }
            self.plan[p0..p1].fill(v);
        }
    }

    fn has_answers(&self) -> bool {
        self.answers.iter().any(|l| !l.is_empty())
    }
}

/// How the last bar of a section marks the boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    None,
    /// A snare fill (index into `drums::FILLS`) over the last two beats.
    Fill(usize),
    /// Drums, bass and keys drop out for the last beat.
    Drop,
    /// The master filter dips over the last two beats.
    Filter,
}

/// A drum hit as the tests see it: lane, bar, step, delay, velocity.
#[cfg(test)]
type LoggedHit = (Lane, u32, u32, i64, f32);

/// Round-2 variations `Engine::new_without` can switch off, for measuring
/// what each costs (PLAN3 K2), by the names `cargo xtask audit` takes.
pub const VARIATIONS: [&str; 14] = [
    "detune",
    "drift",
    "phrase",
    "form",
    "fills",
    "chops",
    "perc-b",
    "counter",
    "textures",
    "tape",
    "drummer",
    "variants",
    "perc",
    "bass-vary",
];
const OFF_DETUNE: u16 = 1 << 0;
const OFF_DRIFT: u16 = 1 << 1;
const OFF_PHRASE: u16 = 1 << 2;
const OFF_FORM: u16 = 1 << 3;
const OFF_FILLS: u16 = 1 << 4;
const OFF_CHOPS: u16 = 1 << 5;
const OFF_PERC_B: u16 = 1 << 6;
const OFF_COUNTER: u16 = 1 << 7;
const OFF_TEXTURES: u16 = 1 << 8;
const OFF_TAPE: u16 = 1 << 9;
const OFF_DRUMMER: u16 = 1 << 10;
const OFF_VARIANTS: u16 = 1 << 11;
const OFF_PERC: u16 = 1 << 12;
const OFF_BASS_VARY: u16 = 1 << 13;

pub struct Engine {
    sr: f32,
    rng: Rng,
    mood: Mood,
    params: MoodParams,
    pending_mood: Option<Mood>,
    /// Requested by `Command::Skip` and `Command::SetSeed`: leave the
    /// track (after a quick fade, see `SWITCH_OUT_S`; before anything has
    /// played, at the next bar), and start over from a new seed.
    skip: bool,
    pending_seed: Option<u64>,
    replay_version: ReplayVersion,
    pending_replay_version: Option<ReplayVersion>,
    seed: u64,
    /// The track to reach after a new seed (`Command::SetTrack`): the
    /// engine composes up to it, silent, a few steps per frame.
    seek: Option<u64>,
    /// The place chosen for the room tone, or `None` for the mood's.
    place: Option<Place>,
    /// Transport (`Play`/`Pause` fade), sleep timer and output volume.
    playing: bool,
    transport: f32,
    sleep: Option<Sleep>,
    volume: f32,
    volume_target: f32,
    /// Output power, smoothed over ~100 ms, for `Status::rms`.
    meter: f32,
    /// Frames played in the session and in the current track.
    frames_played: u64,
    track_frames: u64,
    /// A running hash of every note started (`note_hash`, docs/PLAN3.md R2).
    note_hash: u64,
    #[cfg(feature = "listening")]
    listening: ListeningFrame,
    #[cfg(feature = "listening")]
    score: Option<ScoreTrace>,
    #[cfg(feature = "listening")]
    movement: Movement,
    #[cfg(feature = "listening")]
    flute_study: Option<FluteStudy>,
    #[cfg(feature = "listening")]
    work_arrival_study: bool,
    work_arrival_active: bool,
    #[cfg(feature = "listening")]
    mute_listening_bed: bool,
    #[cfg(feature = "listening")]
    sparse_work_hook: Option<bool>,
    track: Track,
    sleep_track: Option<SleepTrack>,
    track_count: u64,
    /// What the last tracks used, so a draw that repeats is drawn again.
    memory: Memory,

    bar: u32,
    step: u32,
    samples_to_step: f64,

    /// A bass walk-up into the next section, in this bar.
    walk: Option<[(u32, i32); WALK_NOTES]>,
    /// The last chord voicings of the keys and the pad, to lead from.
    keys_voicing: Voicing,
    pad_voicing: Voicing,
    /// The voicings of the section's first pass, per half bar of the loop
    /// (with their chord), which later passes play again so the loop
    /// comes back voiced the same (K3); and the section they belong to.
    voiced: [[Option<(theory::Chord, Voicing)>; 2]; 2 * MAX_LOOP_BARS],
    voiced_sec: u32,
    /// How this bar marks the end of its section, if it does.
    mark: Mark,

    voices: Vec<Voice>,
    voice_seed: u64,
    /// Voices stolen at the limit so far, and the loudest of them (its
    /// recent peak), for `cargo xtask soak`.
    stolen: Stolen,
    /// Sampled drum kits, handed over by `load_samples`.
    bank: SampleBank,
    /// Overrides the mood's `sampled_keys` share (`force_sampled`).
    sampled_force: Option<bool>,
    /// A sampled kit, by index, played on every track (`force_kit`).
    kit_force: Option<usize>,
    /// A percussion part on every track, or none (`force_percussion`).
    perc_force: Option<Option<usize>>,
    /// Overrides each track's `resample` (`force_resample`).
    resample_force: Option<u8>,
    /// `Some(false)`: no drummer's template (`force_groove`).
    groove_force: Option<bool>,
    /// Variations switched off (`new_without`, `OFF_*`): none in the apps.
    off: u16,

    duck: Ducker,
    /// The master low-pass, which moves (sections, the inner groove; Q2).
    lpf: MovingLowpass,
    /// Delays drums and bass by the wow line's centre delay, so the keys
    /// (which go through it) stay in time with them.
    dry_delay: [Delay; 2],
    /// Two high-passes on the side channel: lows are mono.
    side_hp: [Biquad; 2],
    glue: Glue,
    crush: Glue,
    crush_restore: Restore,
    glue_rng: Rng,
    /// The hook's development (C1): variants, the plan of passes, reveal
    /// and doubling.
    hook_rng: Rng,
    voice_rng: Rng,
    loop_rng: Rng,
    freeze_rng: Rng,
    bass_rng: Rng,
    colour_rng: Rng,
    layer_rng: Rng,
    /// This track's bass plan (B2) and the bar it is playing.
    bass_lock: Lock,
    bass_riff: Option<[u8; 32]>,
    bass_bar: [u8; 16],
    bass_walk: usize,
    /// The bass played the coming chord's root early: skip it on the change.
    bass_anticipated: bool,
    freeze: Freeze,
    freeze_on: bool,
    /// Tape and vinyl (M4).
    tape: Tape,
    wear: Wear,
    bass_harm: BassHarmonics,
    tape_stop: TapeStop,
    tape_rng: Rng,
    /// The drum bus's envelope, its slow mean, and their coefficients.
    bloom_env: f32,
    bloom_mean: f32,
    bloom_k: [f32; 2],
    limiter: Limiter,
    lpf_current: f32,
    wow: WowFlutter,
    reverb: Plate,
    /// Space (M5): the reverb return's ducker, the pad tail, the tape echo
    /// and the snare's room, from the space stream.
    space_rng: Rng,
    rev_env: f32,
    rev_mean: f32,
    rev_duck_db: f32,
    rev_k: [f32; 2],
    pad_tail: Fdn<8>,
    pad_tail_on: bool,
    echo: TapeEcho,
    echo_send: f32,
    echo_feedback: f32,
    throw: bool,
    /// The echo's tape (Q6): its own stream, whether this track holds its
    /// first throw, and the bar it holds (the breakdown's first).
    echo_rng: Rng,
    echo_holds: bool,
    hold_bar: Option<u32>,
    room: Fdn<4>,
    room_bp: [Biquad; 2],
    vinyl: Vinyl,
    ambience: Ambience,
    kit_rng: Rng,
    /// The parts' low-passes (`TONE_ROLES`), the noise bed's ceiling and
    /// its cutoff gliding toward the track's, and the stream their
    /// per-track choices come from (so they never change what is
    /// composed).
    tone: [Lowpass; 4],
    tex_lpf: MovingLowpass,
    tex_lpf_current: f32,
    /// The drum bus's low-pass (`MoodParams::drum_lpf_hz`).
    drum_lpf: Lowpass,
    tone_rng: Rng,
    perf: Performance,
    /// Width (M2): the chorus on the pad and the keys, the keys' tremolo
    /// and azimuth drift, and their per-track stream.
    pad_chorus: Chorus,
    keys_chorus: Chorus,
    keys_pan: AutoPan,
    azimuth: Azimuth,
    width_rng: Rng,
    /// Output gain, gliding toward the mood's `level_db`.
    out_gain: f32,
    /// Gain of the music (not the textures) through the intro and outro
    /// fades, and where it is heading.
    fade: f32,
    fade_target: f32,
    /// A listener's change under way: frames left of its fade-out.
    switching: Option<f32>,
    /// The music's gain through a switch: down to 0, then back up.
    switch_gain: f32,
    crunch: Crunch,
    frame: u64,
    /// The texture bed's and the output's gains from the mood's decibels,
    /// kept until those change.
    tex_gain: Memo1,
    level_gain: Memo1,
    /// Time per stage, when a clock is lent (`cargo xtask bench`).
    #[cfg(feature = "profile")]
    prof: crate::profile::Profile,
    /// Every drum hit as (lane, bar, step, delay, velocity), for tests.
    #[cfg(test)]
    hit_log: Vec<LoggedHit>,
    /// Every lead and counter note as (role, bar, step, note), for tests.
    #[cfg(test)]
    note_log: Vec<(Role, u32, u32, i32)>,
    /// Every bass note as (bar, step, note), for tests.
    #[cfg(test)]
    bass_log: Vec<(u32, u32, i32)>,
    /// Every keys chord note as (note, delay, velocity), for tests.
    #[cfg(test)]
    chord_log: Vec<(i32, i64, f32)>,
    /// Every note played, as (role, bar, step, note, velocity), for the
    /// loop's repeat test (K3).
    #[cfg(test)]
    play_log: Vec<(Role, u32, u32, i32, f32)>,
    /// What the bus curves get (bass drive, drums' clip, drums' drive),
    /// left channel, when a test asks (`oversampling_report`).
    #[cfg(test)]
    curve_taps: Option<Vec<[f32; 3]>>,
}

impl Engine {
    pub fn new(sample_rate: f32, seed: u64, mood: Mood) -> Self {
        Self::with_off(sample_rate, seed, mood, 0)
    }

    /// Start a saved seed using its arrangement version from the first note.
    pub fn new_versioned(sample_rate: f32, seed: u64, mood: Mood, version: ReplayVersion) -> Self {
        let mut engine = Self::unplanned(sample_rate, seed, mood, 0);
        engine.replay_version = version;
        engine.new_track();
        engine
    }

    pub fn replay_version(&self) -> ReplayVersion {
        self.replay_version
    }

    /// `new` with round-2 variations switched off from the first track,
    /// to measure what each costs (PLAN3 K2): `off` names some of
    /// `VARIATIONS`. Each still draws its random numbers, so only what
    /// depends on it moves:
    ///
    /// - `detune`: every note in tune and at its patch's brightness;
    /// - `drift`: the band's 1/f timing and velocity drift;
    /// - `phrase`: the hook's phrase arches and its laid-back beat notes;
    /// - `form`: every track on the classic template;
    /// - `fills`: the drums' and the bass's phrase-end fills;
    /// - `chops`: the hook's stutter, swell and slices;
    /// - `perc-b`: percussion that waits for the B sections never plays;
    /// - `counter`: the counter-melody, and the doubled keys and hook;
    /// - `textures`: the textures stay at the first track's levels;
    /// - `tape`: wow, drift and flutter off, the tape new;
    /// - `drummer`: the drums with the hand-written feel alone, no
    ///   drummer's template (as `force_groove(Some(false))`);
    /// - `variants`: the hook plays as written on every pass;
    /// - `perc`: no hand percussion;
    /// - `bass-vary`: the bass riff unvaried, and a walking bass on the
    ///   same walk every bar.
    ///
    /// An unknown name is an error.
    pub fn new_without(
        sample_rate: f32,
        seed: u64,
        mood: Mood,
        off: &[&str],
    ) -> Result<Self, String> {
        let mut bits = 0u16;
        for name in off {
            let i = VARIATIONS
                .iter()
                .position(|v| v == name)
                .ok_or_else(|| format!("no variation {name}: {}", VARIATIONS.join(", ")))?;
            bits |= 1 << i;
        }
        let mut e = Self::with_off(sample_rate, seed, mood, bits);
        if e.is_off(OFF_DRUMMER) {
            e.groove_force = Some(false);
        }
        Ok(e)
    }

    fn with_off(sample_rate: f32, seed: u64, mood: Mood, off: u16) -> Self {
        let mut engine = Self::unplanned(sample_rate, seed, mood, off);
        engine.new_track();
        engine
    }

    fn unplanned(sample_rate: f32, seed: u64, mood: Mood, off: u16) -> Self {
        let params = mood.params();
        let mut e = Self {
            sr: sample_rate,
            rng: Rng::new(seed),
            mood,
            params,
            pending_mood: None,
            skip: false,
            pending_seed: None,
            replay_version: ReplayVersion::CURRENT,
            pending_replay_version: None,
            seed,
            seek: None,
            place: None,
            playing: true,
            transport: 1.0,
            sleep: None,
            volume: 1.0,
            volume_target: 1.0,
            meter: 0.0,
            frames_played: 0,
            track_frames: 0,
            note_hash: FNV_OFFSET,
            #[cfg(feature = "listening")]
            listening: ListeningFrame::default(),
            #[cfg(feature = "listening")]
            score: None,
            #[cfg(feature = "listening")]
            movement: Movement::Stock,
            #[cfg(feature = "listening")]
            flute_study: None,
            #[cfg(feature = "listening")]
            work_arrival_study: false,
            work_arrival_active: false,
            #[cfg(feature = "listening")]
            mute_listening_bed: false,
            #[cfg(feature = "listening")]
            sparse_work_hook: None,
            track: Track {
                key: 0,
                bpm: 80.0,
                swing: 0.56,
                focus: None,
                relax: None,
                energize: None,
                harmony: [Harmony::empty(); 2],
                reharm: Reharm::default(),
                song: Song::empty(),
                hook: Hook::EMPTY,
                lpf_hz: 8000.0,
                inst: [Inst::EPiano; ROLES],
                patch: [Inst::EPiano.preset(); ROLES],
                drums: [0; 2],
                keep: [[0; 6]; 2],
                restab: 0,
                kit: DrumKit::default(),
                comp: [0; 2],
                voicing: Style::Close,
                bass: [0; 2],
                approach: Approach::Below,
                events: [None; MAX_PASSES],
                pass_reharm: None,
                figure: None,
                ostinato: None,
                chop: Chop::None,
                feel: Feel::STRAIGHT,
                use_808: true,
                kit_pick: 0,
                kit_pitch: 1.0,
                sample_roll: 1.0,
                sampled_share: 0.0,
                bass_roll: 1.0,
                bass_share: 0.0,
                lead_roll: 1.0,
                lead_share: 0.0,
                perc: None,
                perc_b_only: false,
                sample_pick: 0,
                instruments_ready: 0,
                resample: 0,
                tone_hz: [8000.0; 4],
                tone_q: [0.707; 4],
                lead_pan: 0.15,
                hat_pan: -0.25,
                side: 1.0,
                double_ms: None,
                tape_drive: 1.0,
                groove_drop_hz: 0.0,
                tape_stop_s: None,
                loops: [LoopVoice::SILENT; LOOP_VOICES.1],
                loop_count: 0,
            },
            sleep_track: None,
            track_count: 0,
            memory: Memory::default(),
            bar: 0,
            step: 0,
            samples_to_step: 0.0,
            walk: None,
            keys_voicing: Voicing::EMPTY,
            pad_voicing: Voicing::EMPTY,
            voiced: [[None; 2]; 2 * MAX_LOOP_BARS],
            voiced_sec: u32::MAX,
            mark: Mark::None,
            voices: Vec::with_capacity(MAX_VOICES),
            bank: SampleBank::new(),
            sampled_force: None,
            kit_force: None,
            perc_force: None,
            resample_force: None,
            groove_force: None,
            off,
            voice_seed: seed.wrapping_mul(31),
            stolen: Stolen::default(),
            duck: Ducker::new(),
            lpf: MovingLowpass::new(sample_rate, 8000.0),
            dry_delay: [(); 2]
                .map(|_| Delay::new((WowFlutter::CENTRE_MS * 0.001 * sample_rate) as usize)),
            side_hp: [Biquad::highpass(sample_rate, MONO_BELOW_HZ, 0.707); 2],
            glue: Glue::new(sample_rate),
            crush: Glue::new(sample_rate),
            crush_restore: Restore::new(
                sample_rate,
                CRUSH_RESTORE.0,
                CRUSH_RESTORE.1,
                CRUSH_RESTORE.2,
            ),
            glue_rng: Rng::new(seed ^ GLUE_SEED),
            hook_rng: Rng::new(seed ^ HOOK_SEED),
            voice_rng: Rng::new(seed ^ VOICE_SEED),
            loop_rng: Rng::new(seed ^ LOOP_SEED),
            freeze_rng: Rng::new(seed ^ FREEZE_SEED),
            bass_rng: Rng::new(seed ^ BASS_SEED),
            colour_rng: Rng::new(seed ^ COLOUR_SEED),
            layer_rng: Rng::new(seed ^ LAYER_SEED),
            bass_lock: Lock::Pattern,
            bass_riff: None,
            bass_bar: [b'.'; 16],
            bass_walk: 0,
            bass_anticipated: false,
            freeze: Freeze::new(sample_rate, seed ^ FREEZE_SEED ^ 0x1),
            freeze_on: false,
            tape: Tape::new(sample_rate),
            wear: Wear::new(seed ^ TAPE_SEED ^ 0x3A),
            bass_harm: BassHarmonics::new(sample_rate),
            tape_stop: TapeStop::new(sample_rate),
            tape_rng: Rng::new(seed ^ TAPE_SEED),
            bloom_env: 0.0,
            bloom_mean: 0.0,
            bloom_k: [0.0, 0.0],
            limiter: Limiter::new(sample_rate, LIMIT_DB),
            lpf_current: 1500.0,
            wow: WowFlutter::new(sample_rate),
            reverb: Plate::new(sample_rate),
            space_rng: Rng::new(seed ^ SPACE_SEED),
            rev_env: 0.0,
            rev_mean: 0.0,
            rev_duck_db: 4.0,
            rev_k: [
                1.0 - (-1.0 / (0.01 * sample_rate)).exp(),
                1.0 - (-1.0 / (0.3 * sample_rate)).exp(),
            ],
            pad_tail: Fdn::new(sample_rate, PAD_TAIL_MS, PAD_TAIL_SPLIT_HZ),
            pad_tail_on: false,
            echo: TapeEcho::new(sample_rate),
            echo_send: 0.0,
            echo_feedback: 0.35,
            throw: false,
            echo_rng: Rng::new(seed ^ ECHO_SEED),
            echo_holds: false,
            hold_bar: None,
            room: {
                let mut r = Fdn::new(sample_rate, ROOM_MS, 3000.0);
                r.set_decay(sample_rate, ROOM_RT60);
                r
            },
            room_bp: [
                Biquad::highpass(sample_rate, 400.0, 0.707),
                Biquad::lowpass(sample_rate, 4000.0, 0.707),
            ],
            vinyl: Vinyl::new(seed ^ 0xABCD),
            ambience: Ambience::new(seed ^ 0x7E87_0001),
            kit_rng: Rng::new(seed ^ 0xD8D8_0808),
            tone: [(); 4].map(|_| Lowpass::new(sample_rate, 8000.0)),
            tex_lpf: MovingLowpass::new(sample_rate, 8000.0),
            tex_lpf_current: 8000.0,
            drum_lpf: Lowpass::new(sample_rate, 12_000.0),
            tone_rng: Rng::new(seed ^ TONE_SEED),
            perf: Performance::new(seed),
            pad_chorus: Chorus::new(sample_rate),
            keys_chorus: Chorus::new(sample_rate),
            keys_pan: AutoPan::new(),
            azimuth: Azimuth::new(),
            width_rng: Rng::new(seed ^ WIDTH_SEED),
            out_gain: db_to_gain(params.level_db),
            fade: db_to_gain(INTRO_DB),
            fade_target: db_to_gain(INTRO_DB),
            switching: None,
            switch_gain: 1.0,
            crunch: Crunch::new(),
            frame: 0,
            tex_gain: Memo1::new(),
            level_gain: Memo1::new(),
            #[cfg(feature = "profile")]
            prof: crate::profile::Profile::default(),
            #[cfg(test)]
            hit_log: Vec::new(),
            #[cfg(test)]
            note_log: Vec::new(),
            #[cfg(test)]
            bass_log: Vec::new(),
            #[cfg(test)]
            chord_log: Vec::new(),
            #[cfg(test)]
            play_log: Vec::new(),
            #[cfg(test)]
            curve_taps: None,
        };
        e.track.key = e.rng.below(12) as i32;
        e
    }

    /// Apply a control command (see `control::Command`). Real-time safe:
    /// call it from the audio thread, between `render` calls.
    pub fn apply(&mut self, command: Command) {
        match command {
            Command::Play => self.playing = true,
            Command::Pause => self.playing = false,
            Command::SetMood(m) => {
                self.set_mood(m);
                if self.pending_mood.is_some() {
                    self.begin_switch();
                }
            }
            Command::SetTexture(t, level) => self.set_texture(t, level),
            Command::Skip => {
                self.skip = true;
                self.begin_switch();
            }
            Command::SetSeed(seed) => {
                self.pending_replay_version = None;
                self.queue_seed(seed);
            }
            Command::SetTrack { seed, track } => {
                self.pending_replay_version = None;
                self.seek_track(seed, track);
            }
            Command::SetReplay {
                seed,
                track,
                version,
            } => {
                self.pending_replay_version = Some(version);
                if track > 1 {
                    self.seek_track(seed, track);
                } else {
                    self.queue_seed(seed);
                }
            }
            Command::SleepTimer {
                seconds,
                fade_seconds,
            } => {
                self.sleep = (seconds > 0.0).then(|| Sleep {
                    remaining: seconds * self.sr,
                    fade: fade_seconds.clamp(0.0, seconds) * self.sr,
                });
            }
            Command::SetPlace(p) => self.set_place(p),
            Command::SetVolume(v) => {
                self.volume_target = if v.is_finite() {
                    v.clamp(0.0, 1.0)
                } else {
                    1.0
                }
            }
        }
    }

    fn queue_seed(&mut self, seed: u64) {
        self.pending_seed = Some(seed);
        self.seek = None;
        self.begin_switch();
    }

    fn seek_track(&mut self, seed: u64, track: u64) {
        self.pending_seed = Some(seed);
        self.seek = (track > 1).then_some(track);
        if self.track_count <= 1
            && self.bar == 0
            && (self.sleep_track.is_none() || self.track_frames == 0)
        {
            // Opening a saved track at startup can seek immediately.
            self.new_track();
            self.step = 0;
            self.samples_to_step = 0.0;
            self.track_frames = 0;
        } else {
            self.begin_switch();
        }
    }

    /// Fade into the next track. While paused, switch on the first played frame.
    fn begin_switch(&mut self) {
        if self.frames_played == 0 || self.switching.is_some() {
            return;
        }
        // Silent (paused and faded), there is nothing to fade out.
        let out = if self.transport > 0.0 {
            SWITCH_OUT_S * self.sr
        } else {
            0.0
        };
        self.switching = Some(out);
    }

    /// The music has faded out: drop what still rings, stop a tape stop,
    /// and start the next track (with the new mood or seed) on its first
    /// step.
    fn switch_now(&mut self) {
        #[cfg(feature = "listening")]
        if let Some(score) = &mut self.score {
            for voice in &mut self.voices {
                if let Some(voice) = &mut voice.score {
                    voice.flush(score);
                }
            }
            score.chord = None;
        }
        self.voices.clear();
        if self.tape_stop.is_stopping() {
            self.tape_stop.reset();
        }
        self.new_track();
        self.step = 0;
        self.samples_to_step = 0.0;
    }

    /// Set a background texture's level: `Some(level)` pins it (0 = off,
    /// up to `Ambience::MAX_LEVEL`; the mood picks 0.6–1.1), `None` hands it
    /// back to the mood. The level fades over about 4 s. The music is the
    /// same either way, and so are the mood's later texture choices.
    pub fn set_texture(&mut self, texture: Texture, level: Option<f32>) {
        self.ambience.set_user(texture, level);
    }

    /// Hear `Some(place)`'s sound as the room tone, or the mood's place
    /// (`None`, the default). Crossfades when it plays.
    pub fn set_place(&mut self, place: Option<Place>) {
        self.place = place;
        self.ambience
            .set_place(place.unwrap_or(Place::for_mood(self.mood, self.seed)));
    }

    /// The place whose sound is the room tone.
    pub fn place(&self) -> Place {
        self.ambience.place()
    }

    /// The user's setting for a texture: `None` when the mood decides.
    pub fn texture(&self, texture: Texture) -> Option<f32> {
        self.ambience.user(texture)
    }

    /// Hand over sampled drum kits (see `endless-lofi-assets`). Call it
    /// before playback, not from the audio thread: it allocates. Each
    /// buffer is matched in level to the synthesized voice of its lane over
    /// its first 200 ms, about the window over which a drum's loudness is
    /// heard (the kick over 400 ms and trimmed, see `SAMPLED_KICK_TRIM_DB`),
    /// so the mix holds whichever kit plays. Tracks then play a sampled kit, except where the mood asks
    /// for the 808 kit (`MoodParams::kit_808`) or a kit lacks a lane.
    pub fn load_samples(&mut self, mut bank: SampleBank) {
        let window = |lane| if lane == Lane::Kick { 0.4 } else { 0.2 };
        let refs = Lane::ALL.map(|lane| synth::reference_rms(lane, self.sr, window(lane)));
        for b in &mut bank.buffers {
            let Some(lane) = b.lane else { continue };
            // Shorter buffers count their silence after the end.
            let n = ((window(lane) * b.rate) as usize).max(1);
            let m = n.min(b.data.len());
            let rms = (b.data[..m].iter().map(|&s| pcm(s) * pcm(s)).sum::<f32>() / n as f32).sqrt();
            let trim = if lane == Lane::Kick {
                db_to_gain(SAMPLED_KICK_TRIM_DB)
            } else {
                1.0
            };
            b.gain = if rms > 1e-6 {
                refs[lane as usize] / rms * trim
            } else {
                0.0
            };
        }
        level_instruments(&mut bank, 0);
        self.take_beds(&mut bank);
        // Loaded before playback: the first track has them too.
        self.track.instruments_ready = bank.instrument_count();
        self.bank = bank;
    }

    /// Add the melodic instruments of `from` to the loaded samples, keeping
    /// the drum kits and any instruments already there. Tracks that start
    /// afterwards can play them (the one playing keeps its sound); the
    /// music is the same either way. Cheap
    /// when the instruments' levels are stored (`SampleBank::set_level`):
    /// it moves buffers, so the web app can call it on the audio thread
    /// once it has decoded them. `from`'s drum kits are ignored.
    pub fn add_instruments(&mut self, mut from: SampleBank) {
        self.take_beds(&mut from);
        let first = self.bank.instruments.len();
        self.bank.append_instruments(from);
        level_instruments(&mut self.bank, first);
    }

    /// Move a bank's texture beds into the ambience (no allocation).
    fn take_beds(&mut self, bank: &mut SampleBank) {
        for b in bank.beds.drain(..) {
            if let Some(kind) = b.name.strip_prefix("shot:") {
                self.ambience.add_shot(kind, b.rate, b.left, self.sr);
            } else {
                self.ambience
                    .set_bed(&b.name, b.rate, b.left, b.right, b.rms, self.sr);
            }
        }
    }

    /// Whether a recorded bed plays under texture `t` (docs/PLAN2.md I4).
    pub fn has_bed(&self, t: Texture) -> bool {
        self.ambience.has_bed(t)
    }

    /// Play loaded sampled instruments on every track (`Some(true)`), on
    /// none (`Some(false)`), or on the mood's share of tracks (`None`, the
    /// default). For A/B listening: the music is the same either way.
    pub fn force_sampled(&mut self, force: Option<bool>) {
        self.sampled_force = force;
    }

    /// "Resample" the sampled keys part by this many semitones on every
    /// track (`Some(0)` on none), or as the mood rolls it (`None`, the
    /// default). See `MoodParams::resample`; the notes are the same either
    /// way.
    pub fn force_resample(&mut self, semitones: Option<u8>) {
        self.resample_force = semitones;
    }

    /// Play the loaded kit named `name` on every track, or each track's
    /// pick (`None`, the default). For A/B listening: the music is the
    /// same either way. Returns false if no kit has that name.
    pub fn force_kit(&mut self, name: Option<&str>) -> bool {
        self.kit_force = match name {
            None => None,
            Some(n) => match (0..self.bank.kit_count()).find(|&k| self.bank.kit_name(k) == n) {
                Some(k) => Some(k),
                None => return false,
            },
        };
        true
    }

    /// Play the percussion part named `name` on every track (from the
    /// drums' entry, in every section with hats), none (`Some("off")`), or
    /// each track's own (`None`, the default). For A/B listening: the rest
    /// of the music is the same. Returns false if no part has that name.
    pub fn force_percussion(&mut self, name: Option<&str>) -> bool {
        self.perc_force = match name {
            None => None,
            Some("off") => Some(None),
            Some(n) => match PERCUSSION.iter().position(|p| p.name == n) {
                Some(i) => Some(Some(i)),
                None => return false,
            },
        };
        true
    }

    /// The hand-percussion part this track plays ("" for none).
    pub fn percussion(&self) -> &'static str {
        self.perc_part().map_or("", |(i, _)| PERCUSSION[i].name)
    }

    /// The percussion part and whether it waits for the B sections.
    fn perc_part(&self) -> Option<(usize, bool)> {
        match self.perc_force {
            Some(f) => f.map(|i| (i, false)),
            None => self.track.perc.map(|i| (i, self.track.perc_b_only)),
        }
    }

    /// Play the drums with each track's drummer template (`None` or
    /// `Some(true)`, the default) or with the hand-written feel alone
    /// (`Some(false)`). For A/B listening: the notes are the same.
    pub fn force_groove(&mut self, force: Option<bool>) {
        self.groove_force = force;
    }

    fn is_off(&self, flag: u16) -> bool {
        self.off & flag != 0
    }

    /// The id of the drummer's template this track plays with, if any.
    pub fn drummer(&self) -> Option<&'static str> {
        if self.groove_force == Some(false) {
            return None;
        }
        self.track.feel.groove.map(|g| g.id)
    }

    /// Semitones the sampled keys part is "resampled" by on this track, 0
    /// for none (or when the keys aren't sampled).
    pub fn keys_resample(&self) -> u8 {
        if self.sampled(Role::Keys).is_none() {
            return 0;
        }
        self.resample_force.unwrap_or(self.track.resample)
    }

    /// The sampled instrument that plays `role` on this track, if any.
    fn sampled(&self, role: Role) -> Option<usize> {
        if self.track.focus.is_some()
            || self.track.relax.is_some()
            || self.track.energize.is_some()
            || self.sleep_track.is_some()
        {
            return None;
        }
        let (roll, share) = if role == Role::Bass {
            (self.track.bass_roll, self.track.bass_share)
        } else if self.track.inst[role as usize] == RARE_LEAD {
            (self.track.lead_roll, self.track.lead_share)
        } else {
            (self.track.sample_roll, self.track.sampled_share)
        };
        let on = self.sampled_force.unwrap_or(roll < share);
        if !on {
            return None;
        }
        self.bank.instrument_for(
            self.track.inst[role as usize],
            self.track.sample_pick,
            self.track.instruments_ready,
        )
    }

    /// What plays role `role` (keys, lead, counter-melody, pad, bass, as
    /// in `Status::instruments`) on this track: the sampled instrument's
    /// name, or the synthesized instrument's.
    pub fn instrument_name(&self, role: usize) -> &str {
        let Some(&r) = Role::ALL.get(role) else {
            return "";
        };
        if self.sleep_track.is_some() {
            return Self::sleep_instrument(r);
        }
        if self.track.energize.is_some() && matches!(r, Role::Keys | Role::Pad | Role::Counter) {
            return "none";
        }
        if self.track.relax.is_some() && matches!(r, Role::Pad | Role::Counter) {
            return "none";
        }
        if self.track.focus.is_some() && matches!(r, Role::Lead | Role::Counter) {
            return "none";
        }
        match self.sampled(r) {
            Some(i) => &self.bank.instrument(i).name,
            None => self.track.inst[role].name(),
        }
    }

    /// The sampled kit the current track plays, if any.
    fn sample_kit(&self) -> Option<usize> {
        if self.track.focus.is_some()
            || self.track.relax.is_some()
            || self.track.energize.is_some()
            || self.sleep_track.is_some()
        {
            return None;
        }
        let n = self.bank.kit_count();
        if let Some(k) = self.kit_force.filter(|&k| k < n) {
            return Some(k);
        }
        (n > 0 && !self.track.use_808).then(|| self.track.kit_pick as usize % n)
    }

    /// This track's layers and chop (C6), for the render tools: the
    /// texture figure's length and instrument ("" without one), the
    /// ostinato cell's length (0 without one), and the chop effect.
    pub fn texture_layers(&self) -> (&'static str, &'static str, usize, &'static str) {
        if self.sleep_track.is_some() || self.track.relax.is_some() || self.track.energize.is_some()
        {
            return ("", "", 0, "none");
        }
        let (len, inst) = match self.track.figure {
            Some(f) if f.cycle == 20 => ("5 beats", f.inst.name()),
            Some(f) => ("3 bars", f.inst.name()),
            None => ("", ""),
        };
        let cell = self.track.ostinato.map_or(0, |o| o.len);
        let chop = match self.track.chop {
            Chop::None => "none",
            Chop::Stutter => "stutter",
            Chop::Swell => "swell",
            Chop::Slices(_) => "slices 1-3-2-4",
        };
        (len, inst, cell, chop)
    }

    /// The name of the drum kit playing now: a sampled kit or "808".
    pub fn drum_kit(&self) -> &str {
        match self.sample_kit() {
            Some(k) => self.bank.kit_name(k),
            None => "808",
        }
    }

    pub fn mood(&self) -> Mood {
        self.mood
    }

    /// Request a mood change. It takes effect after a one-bar transition.
    pub fn set_mood(&mut self, mood: Mood) {
        if mood != self.mood || self.pending_mood.is_some() {
            self.pending_mood = Some(mood);
        }
    }

    pub fn status(&self) -> Status {
        let focus = self.track.focus;
        let mut instruments = self.track.inst.map(Inst::name);
        if focus.is_some() {
            instruments[Role::Lead as usize] = "none";
            instruments[Role::Counter as usize] = "none";
        }
        let mut status = Status {
            mood: self.mood,
            bpm: self.track.bpm,
            key: KEY_NAMES[self.track.key.rem_euclid(12) as usize],
            progression: self.progression().name,
            harmonic_rhythm: self.track.harmony[0].rate,
            arrangement: focus
                .and_then(|plan| plan.spans().nth(self.track.song.index(self.bar)))
                .map_or_else(|| self.section().part.name(), |(_, label)| label),
            comping: if focus.is_some() {
                "house stabs"
            } else {
                COMPS[self.comp_index()].name
            },
            drums: if focus.is_some() {
                "four-on-the-floor"
            } else if self.params.drums {
                PATTERNS[self.groove()].name
            } else {
                "none"
            },
            voicing: if focus.is_some() {
                "fixed"
            } else {
                self.track.voicing.name()
            },
            bass: if focus.is_some() {
                "offbeat"
            } else {
                match self.bass_lock {
                    Lock::Kick => "with the kick",
                    Lock::Gaps => "in the kick's gaps",
                    Lock::Pattern if self.bass_riff.is_some() && !self.section().is_b() => "riff",
                    Lock::Pattern => bassline::PATTERNS[self.bass_pattern()].name,
                }
            },
            kick_hz: self.track.kit.kick_hz,
            crunch: self.crunch.amount,
            duck_db: if self.params.drums {
                self.duck.depth_db
            } else {
                0.0
            },
            duck_release: self.duck.release,
            reverb_s: self.reverb.rt60,
            hat_swing: self.track.feel.hat_swing,
            snare_ms: self.track.feel.snare_ms,
            bass_ms: self.track.feel.bass_ms,
            sample_kit: self.sample_kit(),
            melody: if focus.is_some() {
                "none"
            } else {
                FORMS[self.track.hook.form].name
            },
            instruments,
            sampled: Role::ALL.map(|r| self.sampled(r)),
            textures: Texture::ALL.map(|t| self.ambience.target(t)),
            user_textures: Texture::ALL.map(|t| self.ambience.user(t)),
            track: self.track_count,
            bar: self.bar,
            section: self.track.song.index(self.bar) as u32,
            loop_bars: self.track.harmony[0].bars(),
            bars: self.track.song.bars,
            playing: self.playing,
            seed: self.seed,
            volume: self.volume_target,
            elapsed_s: self.frames_played as f32 / self.sr,
            track_elapsed_s: self.track_frames as f32 / self.sr,
            sleep_remaining_s: self.sleep.map(|s| s.remaining / self.sr),
            rms: self.meter.sqrt(),
        };
        if self.sleep_track.is_some() {
            self.sleep_status(&mut status);
        }
        if self.track.relax.is_some() {
            self.relax_status(&mut status);
        }
        if self.track.energize.is_some() {
            self.energize_status(&mut status);
        }
        status
    }

    pub fn sample_rate(&self) -> f32 {
        self.sr
    }

    /// Lend the engine a clock (nanoseconds) to time its stages with, or
    /// take it back. For `cargo xtask bench`; the output doesn't change.
    #[cfg(feature = "profile")]
    pub fn set_clock(&mut self, clock: Option<fn() -> u64>) {
        self.prof.set_clock(clock);
    }

    /// The time per stage and per kind of voice since the last reset.
    #[cfg(feature = "profile")]
    pub fn profile(&self) -> &crate::profile::Profile {
        &self.prof
    }

    /// Zero the profile's counts.
    #[cfg(feature = "profile")]
    pub fn reset_profile(&mut self) {
        self.prof.reset();
    }

    /// How many voices are sounding now (at most `MAX_VOICES`; past it the
    /// oldest is stolen). For `cargo xtask soak`.
    pub fn voice_count(&self) -> usize {
        self.voices.len()
    }

    /// The most voices that may sound at once.
    pub const MAX_VOICES: usize = MAX_VOICES;

    /// The voices stolen at the limit since the last call, and how loud
    /// the loudest was; then starts counting afresh. For `cargo xtask soak`:
    /// the oldest voice goes first, usually a tail far below hearing.
    pub fn take_stolen(&mut self) -> Stolen {
        std::mem::take(&mut self.stolen)
    }

    /// A hash of every note started so far: when, on which bus, its pitch,
    /// velocity, gain, pan, delay and length. Two engines with the same
    /// seed and mood that composed the same music have the same hash
    /// (docs/PLAN3.md R2).
    pub fn note_hash(&self) -> u64 {
        self.note_hash
    }

    /// The `note_hash` of `seconds` of `mood` from `seed`, composed at 48
    /// kHz without synthesizing and without recordings: the same on every
    /// target (`tests/determinism.rs`, and the web build's
    /// `lofi_note_hash`). Allocates; not for the audio thread.
    pub fn composed_hash(seed: u64, mood: Mood, seconds: u32) -> u64 {
        let mut e = Engine::new(48_000.0, seed, mood);
        e.advance(u64::from(seconds) * 48_000);
        e.note_hash()
    }

    /// Fill an interleaved stereo buffer (`[L, R, L, R, ...]`).
    /// Real-time safe: no allocation, no locks, no I/O.
    pub fn render(&mut self, out: &mut [f32]) {
        for frame in out.chunks_exact_mut(2) {
            let ([l, r], _) = self.output_frame::<false>();
            frame[0] = l;
            frame[1] = r;
        }
    }

    /// Like [`render`](Self::render), and also write the music and drum
    /// buses into `music` and `drums` (interleaved stereo, the same length
    /// as `out`). `out` is exactly what `render` would have produced.
    ///
    /// The stems are the buses as they are summed, before the master filter,
    /// compressor and limiter: `music` is keys, pad, melody, reverb return
    /// and bass, each after its own saturation; `drums` is the drum bus
    /// after crunch and saturation. They add up to the mix going into the
    /// master stage, not to `out`. Their ratio is what `cargo xtask audit`
    /// reports as the drum-to-music level. Textures are in neither.
    pub fn render_stems(&mut self, out: &mut [f32], music: &mut [f32], drums: &mut [f32]) {
        assert!(
            music.len() == out.len() && drums.len() == out.len(),
            "stem buffers must match the output length"
        );
        let frames = out
            .chunks_exact_mut(2)
            .zip(music.chunks_exact_mut(2))
            .zip(drums.chunks_exact_mut(2));
        for ((o, m), d) in frames {
            let (mix, stems) = self.output_frame::<false>();
            o.copy_from_slice(&mix);
            m.copy_from_slice(&stems.music);
            d.copy_from_slice(&stems.drums);
        }
    }

    /// Audition a soft shaker on mood changes from a beat station into Work.
    #[cfg(feature = "listening")]
    pub fn enable_work_arrival_study(&mut self) {
        self.work_arrival_study = true;
    }

    /// Initialize score tracing before an offline listening render.
    #[cfg(feature = "listening")]
    pub fn start_score_trace(&mut self) {
        self.score = Some(ScoreTrace::new(MAX_VOICES));
    }

    /// Mute the additive vinyl and ambience bed before an offline render.
    #[cfg(feature = "listening")]
    pub fn mute_listening_bed(&mut self) {
        assert_eq!(self.frames_played, 0);
        self.mute_listening_bed = true;
    }

    /// Choose the sparse or original Work hook for offline comparison.
    #[cfg(feature = "listening")]
    pub fn set_listening_sparse_work_hook(&mut self, enabled: bool) {
        assert_eq!(self.frames_played, 0);
        self.sparse_work_hook = Some(enabled);
    }

    /// Select the A4 articulation prototype before an offline render.
    #[cfg(feature = "listening")]
    pub fn set_listening_flute_articulation(&mut self, gain: f32) {
        assert!(self.frames_played == 0 && gain.is_finite() && gain > 0.0);
        self.flute_study = Some(FluteStudy {
            gain,
            previous_gate_end: None,
            attacks: [0; 2],
        });
    }

    /// Fresh and connected attacks played by the A4 prototype.
    #[cfg(feature = "listening")]
    pub fn listening_flute_attacks(&self) -> [usize; 2] {
        self.flute_study
            .as_ref()
            .map_or([0; 2], |study| study.attacks)
    }

    /// Configure an offline comparison once, before rendering.
    #[cfg(feature = "listening")]
    pub fn set_listening_movement(&mut self, movement: Movement) {
        assert!(self.frames_played == 0 && self.movement == Movement::Stock);
        self.movement = movement;
        self.apply_listening_movement();
    }

    /// Include pitch ratios and read-head positions in the score trace.
    #[cfg(feature = "listening")]
    pub fn observe_listening_movement(&mut self) {
        if let Some(score) = &mut self.score {
            score.movement = true;
        }
    }

    #[cfg(feature = "listening")]
    fn apply_listening_movement(&mut self) {
        if !self.movement.enabled(PitchSource::Chorus) {
            self.keys_chorus.depth_ms = 0.0;
            self.pad_chorus.depth_ms = 0.0;
        }
        self.azimuth.fixed_delay = !self.movement.enabled(PitchSource::Azimuth);
        if !self.movement.enabled(PitchSource::Wow) {
            self.wow.wow_depth_ms = 0.0;
            self.wow.drift_depth_ms = 0.0;
            self.wow.flutter_depth_ms = 0.0;
        }
        self.echo.fixed_time = !self.movement.enabled(PitchSource::EchoGlide);
        self.echo.fixed_wobble = !self.movement.enabled(PitchSource::EchoWobble);
    }

    /// Events emitted by the last listening frame, and whether the trace overflowed.
    #[cfg(feature = "listening")]
    pub fn score_events(&self) -> (&[ScoreEvent], bool) {
        self.score
            .as_ref()
            .map_or((&[], false), |score| (&score.events, score.overflowed))
    }

    /// Flush the last activity spans after the final listening frame.
    #[cfg(feature = "listening")]
    pub fn finish_score_trace(&mut self) {
        if let Some(score) = &mut self.score {
            score.events.clear();
            for voice in &mut self.voices {
                if let Some(voice) = &mut voice.score {
                    voice.flush(score);
                }
            }
        }
    }

    /// The name of a recording indexed by an emitted score event.
    #[cfg(feature = "listening")]
    pub fn score_sample_name(&self, index: usize) -> &str {
        &self.bank.instrument(index).name
    }

    /// Advance playback one frame and read passive listening taps.
    #[cfg(feature = "listening")]
    pub fn render_listening_frame(&mut self) -> ListeningFrame {
        self.listening = ListeningFrame::default();
        if let Some(score) = &mut self.score {
            score.events.clear();
        }
        self.listening.mix = self.output_frame::<true>().0;
        if let Some(score) = &mut self.score {
            score.frame += 1;
            score.capturing = false;
        }
        self.listening
    }

    /// Where the beat heard at the output is now: 0 on the beat, rising to
    /// 1 just before the next. Notes sound `LOOKAHEAD_MS` after their step,
    /// and the buses wait for the wow line's centre delay, so the clock is
    /// shifted back by both. For measuring (`cargo xtask audit`'s pump).
    pub fn beat_phase(&self) -> f32 {
        if self.sleep_track.is_some() {
            return 0.0;
        }
        let step_len = self.step_samples();
        // The step that fired last, and how far into it we are.
        let fired = (self.step + STEPS_PER_BAR - 1) % 4;
        let into = 1.0 - self.samples_to_step / step_len;
        let beat = (fired as f64 + into) / 4.0;
        let latency_s = if self.track.focus.is_some()
            || self.track.relax.is_some()
            || self.track.energize.is_some()
        {
            self.limiter.latency() as f64 / f64::from(self.sr)
        } else {
            (LOOKAHEAD_MS + WowFlutter::CENTRE_MS) as f64 * 0.001
        };
        let behind = latency_s * (self.track.bpm * self.perf.tempo) as f64 / 60.0;
        let p = (beat - behind).rem_euclid(1.0) as f32;
        // Rounding to f32 can land on 1.0.
        if p >= 1.0 {
            0.0
        } else {
            p
        }
    }

    /// Advance the conductor and composers by `frames` without
    /// synthesizing anything: every decision (tracks, sections, notes and
    /// the random draws behind them) happens as it would in `render`, so
    /// `status` afterwards is what it would be, but no sound is made and
    /// the textures stand still. Much faster than rendering; for tools
    /// that study what is composed over hours (`cargo xtask variety`).
    /// Not for the audio thread: the voices it starts are dropped.
    pub fn advance(&mut self, mut frames: u64) {
        // (`seek_step` jumps a step at a time to the same place.)
        while frames > 0 {
            if self.sleep_track.is_some() {
                self.switching = None;
                if self.pending_mood.is_some() || self.pending_seed.is_some() || self.skip {
                    self.switch_now();
                } else {
                    self.sleep_boundary();
                }
                if let Some(track) = &mut self.sleep_track {
                    track.clear_voices();
                    let jump = frames.min(track.frames() - self.track_frames);
                    self.frames_played += jump;
                    self.track_frames += jump;
                    frames -= jump;
                    continue;
                }
            }
            self.samples_to_step -= 1.0;
            if self.samples_to_step <= 0.0 {
                self.on_step();
                self.samples_to_step += self.step_samples();
                self.voices.clear();
            }
            self.frames_played += 1;
            self.track_frames += 1;
            frames -= 1;
        }
    }

    /// Compose up to the next step as `advance` would, frame by frame, in
    /// one jump: what `Command::SetTrack` uses to reach its track. Real-time
    /// safe, as `on_step` is; the voices it starts are dropped.
    fn seek_step(&mut self) {
        let k = self.samples_to_step.ceil().max(1.0);
        // `advance` counts the frames before the step, steps, then counts
        // the step's own frame (after `new_track` may have reset it).
        self.samples_to_step -= k;
        self.frames_played += k as u64;
        self.track_frames += k as u64 - 1;
        self.on_step();
        self.samples_to_step += self.step_samples();
        self.voices.clear();
        self.track_frames += 1;
    }

    /// Steps composed per output frame while seeking: about 20 tracks in a
    /// fifth of a second, while each frame stays far under its budget.
    const SEEK_STEPS_PER_FRAME: u32 = 2;

    /// While a `SetTrack` seeks, compose ahead and return true (the frame
    /// is silent). Once it is there the music fades in from the track's
    /// first step.
    fn seeking(&mut self) -> bool {
        let Some(target) = self.seek else {
            return false;
        };
        if self.pending_seed.is_some() {
            // The new seed takes over at the transition bar.
            return false;
        }
        for _ in 0..Self::SEEK_STEPS_PER_FRAME {
            if let Some(track) = &self.sleep_track {
                if self.track_count >= target {
                    self.seek = None;
                    self.transport = 0.0;
                    return true;
                }
                self.frames_played += track.frames().saturating_sub(self.track_frames);
                self.new_track();
                continue;
            }
            // Stop on the step before the track starts, so its first step
            // is played, not composed and dropped: the music comes back a
            // sixteenth later, fading in.
            let starts_next = self.step == 0 && self.bar >= self.track.song.bars;
            if self.track_count >= target || (starts_next && self.track_count + 1 >= target) {
                self.seek = None;
                self.transport = 0.0;
                return true;
            }
            self.seek_step();
        }
        true
    }

    /// The progression of the current section.
    fn progression(&self) -> &'static Progression {
        &PROGRESSIONS[self.harmony().progression]
    }

    /// The section playing now.
    fn section(&self) -> &Section {
        self.track.song.at(self.bar)
    }

    /// The harmony of the section holding `bar`, and that section.
    fn harmony_of(&self, bar: u32) -> (&Harmony, &Section) {
        let sec = self.track.song.at(bar);
        (&self.track.harmony[usize::from(sec.is_b())], sec)
    }

    /// The harmony of the section playing now.
    fn harmony(&self) -> &Harmony {
        self.harmony_of(self.bar).0
    }

    /// The last bar of the track: the transition into the next one.
    fn last_bar(&self) -> u32 {
        self.track.song.bars - 1
    }

    /// Bar of the loop playing now (each section starts the loop afresh).
    fn loop_bar(&self) -> usize {
        let (h, sec) = self.harmony_of(self.bar);
        ((self.bar - sec.start) % h.bars()) as usize
    }

    /// The loop's length (bars) in this bar's section.
    fn loop_len(&self) -> usize {
        self.harmony_of(self.bar).0.bars() as usize
    }

    /// A random stream for the bar's place in the loop: the same on every
    /// pass of a section's loop, another in each section and track, so a
    /// choice drawn from it repeats with the loop (K3).
    fn pass_rng(&self, salt: u64) -> Rng {
        let sec = self.section().start as u64;
        let key = self.seed
            ^ (self.track_count + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93)
            ^ sec.wrapping_mul(0xA24B_AED4_963E_E407)
            ^ (self.loop_bar() as u64).wrapping_mul(0x9FB2_1C65_1E98_DF25)
            ^ salt;
        Rng::new(key)
    }

    /// The approach chord in half bar `h` of the track, if it is the last
    /// half bar of a section that leads into another and the track
    /// reharmonises that way.
    fn approach_at(&self, h: usize) -> Option<theory::Chord> {
        if !self.track.reharm.approach {
            return None;
        }
        let (hm, sec) = self.harmony_of((h / 2) as u32);
        let end = sec.end();
        if h + 1 != end as usize * 2 || end >= self.track.song.bars {
            return None;
        }
        let current = hm.chord(h - sec.start as usize * 2);
        let target = self.harmony_of(end).0.chord(0);
        let a = harmony::approach(target, self.track.reharm.tritone);
        (current != a && current != target).then_some(a)
    }

    /// The chord in half bar `h` of the loop as planned, with the approach
    /// chords but none of the per-pass colour.
    fn planned_chord_at(&self, h: usize) -> theory::Chord {
        if let Some(a) = self.approach_at(h) {
            return a;
        }
        let (hm, sec) = self.harmony_of((h / 2) as u32);
        hm.chord(h - sec.start as usize * 2)
    }

    /// The last-bar event in half bar `h`, if its pass has one there.
    fn event_at(&self, h: usize) -> Option<theory::Chord> {
        if h % 2 == 0 || (h / 2) % 4 != 3 {
            return None;
        }
        *self.track.events.get(h / 8)?
    }

    /// A chord that sounds for one half bar of its own: an approach chord
    /// or a last-bar event.
    fn single_at(&self, h: usize) -> Option<theory::Chord> {
        self.approach_at(h).or_else(|| self.event_at(h))
    }

    /// The chord in half bar `h` of the track.
    fn chord_at(&self, h: usize) -> theory::Chord {
        if let Some(c) = self.single_at(h) {
            return c;
        }
        if let Some((start, len, c)) = self.track.pass_reharm {
            // The same place in every pass of the section's loop.
            let (hm, sec) = self.harmony_of((h / 2) as u32);
            if self.harmony_of((start / 2) as u32).1.start == sec.start {
                let period = hm.bars() as usize * 2;
                let rel = (h + period * MAX_PASSES - start) % period;
                if rel < len {
                    return c;
                }
            }
        }
        self.planned_chord_at(h)
    }

    /// True if a chord starts in half bar `h` of the track.
    fn onset_at(&self, h: usize) -> bool {
        let (hm, sec) = self.harmony_of((h / 2) as u32);
        hm.is_onset(h - sec.start as usize * 2) || self.single_at(h).is_some()
    }

    /// First half bar and length (half bars) of the chord sounding in half
    /// bar `h`. Chords end with their section.
    fn span_at(&self, h: usize) -> (usize, usize) {
        if self.single_at(h).is_some() {
            return (h, 1);
        }
        let (hm, sec) = self.harmony_of((h / 2) as u32);
        let base = sec.start as usize * 2;
        let (start, len) = hm.span(h - base);
        let start = start + base;
        let mut end = (start + len).min(sec.end() as usize * 2);
        if self.single_at(end - 1).is_some() {
            end -= 1;
        }
        (start, end - start)
    }

    /// Samples per sixteenth, at the tempo the band is playing now (the
    /// track's, drifting, slowing at the end).
    fn step_samples(&self) -> f64 {
        self.sr as f64 * 60.0 / (self.track.bpm * self.perf.tempo) as f64 / 4.0
    }

    fn new_track(&mut self) {
        let pulse = self.replay_version == ReplayVersion::V7;
        #[cfg(feature = "listening")]
        let pulse = pulse || self.work_arrival_study;
        self.work_arrival_active = pulse
            && self.pending_seed.is_none()
            && self.pending_mood == Some(Mood::Work)
            && matches!(self.mood, Mood::Focus | Mood::Relax | Mood::Energize);
        if let Some(m) = self.pending_mood.take() {
            self.mood = m;
            self.params = m.params();
        }
        self.skip = false;
        self.track_frames = 0;
        if let Some(seed) = self.pending_seed.take() {
            if let Some(version) = self.pending_replay_version.take() {
                self.replay_version = version;
            }
            // Start over as `Engine::new` does with this seed.
            self.seed = seed;
            self.rng = Rng::new(seed);
            self.kit_rng = Rng::new(seed ^ 0xD8D8_0808);
            self.tone_rng = Rng::new(seed ^ TONE_SEED);
            self.perf = Performance::new(seed);
            self.width_rng = Rng::new(seed ^ WIDTH_SEED);
            self.glue_rng = Rng::new(seed ^ GLUE_SEED);
            self.hook_rng = Rng::new(seed ^ HOOK_SEED);
            self.voice_rng = Rng::new(seed ^ VOICE_SEED);
            self.space_rng = Rng::new(seed ^ SPACE_SEED);
            self.echo_rng = Rng::new(seed ^ ECHO_SEED);
            self.loop_rng = Rng::new(seed ^ LOOP_SEED);
            self.freeze_rng = Rng::new(seed ^ FREEZE_SEED);
            self.bass_rng = Rng::new(seed ^ BASS_SEED);
            self.colour_rng = Rng::new(seed ^ COLOUR_SEED);
            self.layer_rng = Rng::new(seed ^ LAYER_SEED);
            self.tape_rng = Rng::new(seed ^ TAPE_SEED);
            self.wear.reseed(seed ^ TAPE_SEED ^ 0x3A);
            self.voice_seed = seed.wrapping_mul(31);
            self.vinyl.reseed(seed ^ 0xABCD);
            self.ambience.reseed(seed ^ 0x7E87_0001);
            self.track_count = 0;
            self.memory = Memory::default();
            self.track.key = self.rng.below(12) as i32;
        }
        let p = self.params;
        // Progression: one of the mood's, avoiding the last few we played.
        let bit = self.mood.bit();
        let progs = PROGRESSIONS.iter().filter(|q| q.moods & bit != 0).count();
        let mut prog = self.pick_progression(bit);
        for _ in 0..RETRIES {
            if !self.memory.progs.holds(prog, progs) {
                break;
            }
            prog = self.pick_progression(bit);
        }
        self.memory.progs.push(prog);
        // A contrasting progression for the B section, when there is one.
        let mut prog_b = prog;
        for _ in 0..8 {
            prog_b = self.pick_progression(bit);
            if prog_b != prog {
                break;
            }
        }
        let rate = *self.rng.pick(p.harmonic_rhythm);
        let reharm = Reharm {
            tritone: self.rng.chance(p.reharm),
            approach: self.rng.chance(p.reharm),
            slip: p.slip,
            planing: self.colour_rng.chance(p.planing),
        };
        let harmony = [prog, prog_b]
            .map(|q| Harmony::plan(&mut self.rng, q, rate, reharm, &mut self.colour_rng));

        // Key: usually move by a fourth or fifth, sometimes jump.
        let mut key = if self.track_count == 0 || self.rng.chance(0.25) {
            self.rng.below(12) as i32
        } else {
            self.track.key + if self.rng.chance(0.5) { 5 } else { 7 }
        };
        for _ in 0..RETRIES {
            if !self.memory.keys.holds(key.rem_euclid(12), 12) {
                break;
            }
            key = self.rng.below(12) as i32;
        }
        self.memory.keys.push(key.rem_euclid(12));

        // Drums: a groove for the loop; section B may switch to another.
        let grooves = PATTERNS.iter().filter(|q| q.moods & bit != 0).count();
        let mut drums_a = self.pick_groove();
        for _ in 0..RETRIES {
            if !self.memory.grooves.holds(drums_a, grooves) {
                break;
            }
            drums_a = self.pick_groove();
        }
        self.memory.grooves.push(drums_a);
        let drums_b = if self.rng.chance(0.6) {
            self.pick_groove()
        } else {
            drums_a
        };

        // Ensemble: one instrument per role, and a counter-melody voice
        // that differs from the lead.
        let mut keys = *self.rng.pick(p.keys);
        for _ in 0..RETRIES {
            if !self.memory.keys_inst.holds(keys, distinct(p.keys)) {
                break;
            }
            keys = *self.rng.pick(p.keys);
        }
        self.memory.keys_inst.push(keys);
        // The lead: not one of the last two, and not making a (progression,
        // groove, lead) of the last 30 tracks.
        let leads = distinct(p.leads);
        let combos = progs * grooves.max(1) * leads;
        let mut lead = *self.rng.pick(p.leads);
        let held = combos - combos / 4;
        for _ in 0..RETRIES {
            let triple = (prog, drums_a, lead);
            if !self.memory.leads.holds(lead, leads) && !self.memory.triples.holds_n(triple, held) {
                break;
            }
            lead = *self.rng.pick(p.leads);
        }
        // A small mood (sleep) has few combinations to spare: then any lead
        // that makes a new triple, the first in the pool.
        if self.memory.triples.holds_n((prog, drums_a, lead), held) {
            if let Some(&l) = p
                .leads
                .iter()
                .find(|&&l| !self.memory.triples.holds_n((prog, drums_a, l), held))
            {
                lead = l;
            }
        }
        self.memory.leads.push(lead);
        self.memory.triples.push((prog, drums_a, lead));
        let mut counter = *self.rng.pick(p.leads);
        for _ in 0..RETRIES {
            if counter != lead && !self.memory.counters.holds(counter, leads) {
                break;
            }
            counter = *self.rng.pick(p.leads);
        }
        if counter == lead {
            counter = if lead == Inst::EPiano {
                Inst::Nylon
            } else {
                Inst::EPiano
            };
        }
        self.memory.counters.push(counter);
        let inst = [
            keys,
            lead,
            counter,
            *self.rng.pick(p.pads),
            *self.rng.pick(p.basses),
        ];
        let mut inst = inst;
        let mut patch = inst.map(|i| i.patch(&mut self.rng));
        // The synthesized pluck bass is retired: it stays in the moods'
        // lists, so every other pick (and the main stream) stays put, and a
        // track that draws it plays the round or the finger bass instead,
        // both recorded on many tracks. The swap and its patch are hashed.
        let b = Role::Bass as usize;
        if inst[b] == RETIRED_BASS {
            let roll = self.seed ^ (self.track_count + 1).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
            inst[b] = if hash01(roll) < 0.5 {
                Inst::RoundBass
            } else {
                Inst::FingerBass
            };
            patch[b] = inst[b].patch(&mut Rng::new(roll));
        }

        let voicing = *self.rng.pick(p.voicings);
        // Bass line: a pattern for the loop; section B may switch.
        let bass_a = self.pick_bass_pattern();
        let bass_b = if self.rng.chance(0.6) {
            self.pick_bass_pattern()
        } else {
            bass_a
        };
        // Drum sounds and crunch come from their own random stream, so the
        // music of a seed doesn't depend on them.
        let kit = DrumKit::roll(&mut self.kit_rng, key);
        self.crunch.amount = self.kit_rng.range(p.crunch.0, p.crunch.1);
        self.crunch.rate = self.kit_rng.range(18_000.0, 30_000.0);
        self.crunch.bits = self.kit_rng.range(10.0, 12.5);

        let comp_a = self.pick_comp(keys);
        // Section B changes the comping half of the time.
        let comp_b = if self.rng.chance(0.5) {
            self.pick_comp(keys)
        } else {
            comp_a
        };

        let bpm = self.rng.range(p.bpm.0, p.bpm.1).round();
        let swing = self.rng.range(p.swing.0, p.swing.1);
        let lpf_hz = self.rng.range(p.master_lpf_hz.0, p.master_lpf_hz.1);
        let approach = *self.rng.pick(&Approach::ALL);

        // The loop: the hook over its chords, then the form around it.
        let counter = self.rng.chance(p.counter);
        // The second voice: answers in the hook's rests, or a guide-tone
        // line under it (C2, from the voice stream).
        let guide = self.voice_rng.chance(GUIDE_SHARE);
        let tenth = self.voice_rng.chance(TENTH_SHARE);
        let tenth_bar = self.voice_rng.below(8) as u32;
        // The hook is written as before either way, so the main stream (and
        // the rest of the music) doesn't move; a guide-tone line replaces
        // the answers.
        let mut hook = self.write_hook(&harmony[0], key.rem_euclid(12), counter);
        if counter && guide {
            if let Some(lines) = guide_tones(&harmony[0], key.rem_euclid(12), &hook.lines) {
                hook.answers = lines;
                hook.second = Second::Guide;
            }
        }
        hook.tenth_bar = tenth.then_some(tenth_bar);
        let seconds = self.rng.range(TRACK_SECONDS.0, TRACK_SECONDS.1) * p.track_length;
        let target = (seconds * bpm / 240.0) as u32;
        // The form: a template not among the last three (V1, C3).
        let forms = form::forms_for(bit);
        let only = self.is_off(OFF_FORM).then_some(0);
        let mut song = Song::plan_form(
            &mut self.rng,
            &p,
            bit,
            harmony[0].bars(),
            target,
            hook.has_answers(),
            only,
        );
        for _ in 0..RETRIES {
            if !self.memory.forms.holds(song.form, forms) {
                break;
            }
            song = Song::plan_form(
                &mut self.rng,
                &p,
                bit,
                harmony[0].bars(),
                target,
                hook.has_answers(),
                only,
            );
        }
        self.memory.forms.push(song.form);
        if self.replay_version != ReplayVersion::V1 && self.mood == Mood::Work {
            let target = (crate::mood::WORK_LONG_FORM_SECONDS * bpm / 240.0).ceil() as u32;
            song.add_work_reprise(target, harmony[0].bars());
        }
        hook.plan_passes(&song, &mut self.hook_rng);
        if self.is_off(OFF_VARIANTS) {
            hook.plan = [0; MAX_PASSES];
        }
        let keep = [drums_a, drums_b].map(|g| self.roll_groove(g));
        let mut restab = 0u8;
        for bar in 0..MAX_LOOP_BARS {
            if self.rng.chance(0.3) {
                restab |= 1 << bar;
            }
        }

        self.track = Track {
            key: key.rem_euclid(12),
            bpm,
            swing,
            focus: None,
            relax: None,
            energize: None,
            harmony,
            reharm,
            song,
            hook,
            lpf_hz,
            inst,
            patch,
            drums: [drums_a, drums_b],
            keep,
            restab,
            kit,
            comp: [comp_a, comp_b],
            voicing,
            bass: [bass_a, bass_b],
            approach,
            events: [None; MAX_PASSES],
            pass_reharm: None,
            figure: None,
            ostinato: None,
            chop: Chop::None,
            feel: Feel::STRAIGHT,
            use_808: true,
            kit_pick: 0,
            kit_pitch: 1.0,
            sample_roll: 1.0,
            sampled_share: 0.0,
            bass_roll: 1.0,
            bass_share: 0.0,
            lead_roll: 1.0,
            lead_share: 0.0,
            perc: None,
            perc_b_only: false,
            sample_pick: 0,
            instruments_ready: 0,
            resample: 0,
            tone_hz: [8000.0; 4],
            tone_q: [0.707; 4],
            lead_pan: 0.15,
            hat_pan: -0.25,
            side: 1.0,
            double_ms: None,
            tape_drive: 1.0,
            groove_drop_hz: 0.0,
            tape_stop_s: None,
            loops: [LoopVoice::SILENT; LOOP_VOICES.1],
            loop_count: 0,
        };
        // Kept so the main stream doesn't move; the wow comes from the tape
        // stream since M4 (`roll_tape`).
        let _ = self.rng.range(0.3, 0.9);
        let _ = self.rng.range(0.8, 2.2);
        // Keep the main stream's draw so the music of a seed doesn't move;
        // the decay itself comes from the kit stream.
        let _ = self.rng.range(0.78, 0.86);
        self.reverb
            .set_decay(self.kit_rng.range(p.reverb_decay.0, p.reverb_decay.1));
        self.duck.depth_db = self.kit_rng.range(p.duck_db.0, p.duck_db.1);
        self.duck.release = self.kit_rng.range(p.duck_release.0, p.duck_release.1);
        // The feel comes from the kit stream too, so a seed's notes stay put.
        self.track.feel = Feel::roll(&mut self.kit_rng, &p.feel);
        // A drummer's template, hashed so the streams above don't move.
        let pick = hash01(self.seed ^ (self.track_count + 1).wrapping_mul(0x8CB9_2BA7_2F3D_8DD7));
        self.track.feel.groove = groove::pick(p.groove, (pick * 65_536.0) as u32);
        // Sampled kit or 808, which kit, and ±1 semitone of tuning. Always
        // drawn, so loading samples never changes what follows.
        self.track.use_808 = self.kit_rng.chance(p.kit_808);
        self.track.kit_pick = self.kit_rng.below(1 << 16) as u32;
        self.track.kit_pitch = 2f32.powf(self.kit_rng.range(-1.0, 1.0) / 12.0);
        self.track.sample_roll =
            hash01(self.seed ^ (self.track_count + 1).wrapping_mul(0xA24B_AED4_963E_E407));
        self.track.sampled_share = p.sampled_keys;
        self.track.bass_roll =
            hash01(self.seed ^ (self.track_count + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93));
        self.track.bass_share = p.sampled_bass;
        self.track.lead_roll =
            hash01(self.seed ^ (self.track_count + 1).wrapping_mul(0x5851_F42D_4C95_7F2D));
        self.track.lead_share = p.sampled_lead;
        // Hand percussion: a part for the mood, on the mood's share of
        // tracks, from the drums' entry or in the B sections only.
        let roll = hash01(self.seed ^ (self.track_count + 1).wrapping_mul(0xF1BB_CDCB_7A46_4C33));
        let bit = self.mood.bit();
        let parts: usize = PERCUSSION.iter().filter(|q| q.moods & bit != 0).count();
        self.track.perc = (roll < p.percussion && parts > 0).then(|| {
            let k = ((roll / p.percussion) * parts as f32) as usize;
            PERCUSSION
                .iter()
                .enumerate()
                .filter(|(_, q)| q.moods & bit != 0)
                .nth(k.min(parts - 1))
                .map_or(0, |(i, _)| i)
        });
        self.track.perc_b_only =
            hash01(self.seed ^ (self.track_count + 1).wrapping_mul(0x2545_F491_4F6C_DD1D)) < 0.5;
        self.track.instruments_ready = self.bank.instrument_count();
        let roll = hash01(self.seed ^ (self.track_count + 1).wrapping_mul(0x9FB2_1C65_1E98_DF25));
        self.track.resample = if roll < p.resample {
            // 2 to 5 semitones, spread evenly over the roll's lower share.
            2 + (roll / p.resample * 4.0).min(3.0) as u8
        } else {
            0
        };
        self.track.sample_pick =
            (hash01(self.seed ^ (self.track_count + 1).wrapping_mul(0x6C8E_9CF5_7093_2BD5))
                * 65_536.0) as u32;
        // Each part's low-pass, from the tone stream: a cutoff in its
        // instrument's range (scaled by the mood) and a little resonance.
        for (i, role) in TONE_ROLES.into_iter().enumerate() {
            let (lo, hi) = self.track.inst[role as usize]
                .tone_range()
                .unwrap_or((8000.0, 8000.0));
            let hz = self.tone_rng.range(lo, hi) * p.tone;
            let q = self.tone_rng.range(0.7, 1.1);
            self.track.tone_hz[i] = hz;
            self.track.tone_q[i] = q;
            self.tone[i].set(self.sr, hz, q);
        }
        self.perf.roll();
        self.perf.tempo = 1.0;
        self.roll_width();
        self.roll_glue();
        self.roll_tape();
        self.roll_space();
        #[cfg(feature = "listening")]
        self.apply_listening_movement();
        self.roll_loops();
        self.roll_freeze();
        self.roll_bass();
        self.roll_colour();
        self.roll_layers();
        let drum_hz = self.tone_rng.range(p.drum_lpf_hz.0, p.drum_lpf_hz.1);
        self.drum_lpf.set(self.sr, drum_hz, 0.707);
        self.vinyl.level = p.crackle * self.rng.range(0.6, 1.2);
        self.ambience
            .set_place(self.place.unwrap_or(Place::for_mood(self.mood, self.seed)));
        let levels = self.ambience.auto_levels();
        self.ambience.set_auto_enabled(p.auto_textures);
        self.ambience.new_track(p.textures);
        if self.is_off(OFF_TEXTURES) && self.track_count > 0 {
            self.ambience.set_auto_levels(levels);
        }
        self.roll_shower();
        self.sleep_track = None;
        match (self.replay_version, self.mood) {
            (
                ReplayVersion::V3
                | ReplayVersion::V4
                | ReplayVersion::V5
                | ReplayVersion::V6
                | ReplayVersion::V7
                | ReplayVersion::V8,
                Mood::Focus,
            ) => self.configure_focus_track(),
            (
                ReplayVersion::V4 | ReplayVersion::V5 | ReplayVersion::V6 | ReplayVersion::V7,
                Mood::Sleep,
            ) => self.configure_sleep_track(),
            (ReplayVersion::V5 | ReplayVersion::V6 | ReplayVersion::V7, Mood::Relax) => {
                self.configure_relax_track()
            }
            (ReplayVersion::V6 | ReplayVersion::V7, Mood::Energize) => {
                self.configure_energize_track()
            }
            _ => {}
        }
        self.track_count += 1;
        self.bar = 0;
    }

    /// This track's width, from the width stream: always the same number
    /// of draws, so one choice never moves the next.
    fn roll_width(&mut self) {
        let p = self.params;
        let r = &mut self.width_rng;
        let mono = r.chance(MONO_SHARE);
        let rate = CHORUS_HZ[r.below(2)];
        let depth = r.range(CHORUS_DEPTH_MS.0, CHORUS_DEPTH_MS.1);
        let mix = r.range(CHORUS_MIX.0, CHORUS_MIX.1);
        let keys_roll = r.f32();
        let keys_rate = CHORUS_HZ[r.below(2)];
        let trem_sync = r.below(3);
        let trem_free = r.range(TREMOLO_HZ.0, TREMOLO_HZ.1);
        let trem_depth = r.range(TREMOLO_DEPTH.0, TREMOLO_DEPTH.1);
        let lead_pan = r.range(HOOK_PAN.0, HOOK_PAN.1) * if r.chance(0.5) { 1.0 } else { -1.0 };
        let hat_pan = r.range(HAT_PAN.0, HAT_PAN.1) * if r.chance(0.5) { 1.0 } else { -1.0 };
        let az_us = r.range(AZIMUTH_US.0, AZIMUTH_US.1);
        let az_hz = r.range(AZIMUTH_HZ.0, AZIMUTH_HZ.1);
        let double = r.chance(DOUBLE_SHARE);
        let double_ms = r.range(DOUBLE_MS.0, DOUBLE_MS.1);
        let second = self.track.inst[Role::Counter as usize];
        let suits = matches!(
            second,
            Inst::EPiano
                | Inst::Vibes
                | Inst::Nylon
                | Inst::Harp
                | Inst::Bells
                | Inst::Wurli
                | Inst::Marimba
                | Inst::Celesta
                | Inst::Kalimba
        );
        self.track.double_ms =
            (double && suits && !mono && !self.is_off(OFF_COUNTER)).then_some(double_ms);

        self.track.side = if mono { MONO_SIDE } else { 1.0 };
        self.track.lead_pan = if mono { lead_pan * 0.3 } else { lead_pan };
        self.track.hat_pan = if mono { hat_pan * 0.3 } else { hat_pan };
        // The pad always has the chorus (except on a narrow track).
        self.pad_chorus.rate_hz = rate;
        self.pad_chorus.depth_ms = depth;
        self.pad_chorus.mix = if mono { 0.0 } else { mix };
        // The keys: an e-piano may get the tremolo; any keys the chorus.
        let epiano = self.track.inst[Role::Keys as usize] == Inst::EPiano;
        let tremolo = !mono && epiano && keys_roll < p.keys_tremolo;
        let chorus = !mono && !tremolo && keys_roll < p.keys_tremolo + p.keys_chorus;
        self.keys_chorus.rate_hz = keys_rate;
        self.keys_chorus.depth_ms = depth;
        self.keys_chorus.mix = if chorus { mix } else { 0.0 };
        let beat_hz = self.track.bpm / 60.0;
        self.keys_pan.rate_hz = match trem_sync {
            0 => beat_hz * 2.0,
            1 => beat_hz * 3.0,
            _ => trem_free,
        };
        self.keys_pan.depth = if tremolo { trem_depth } else { 0.0 };
        self.azimuth.max_us = if mono { 0.0 } else { az_us };
        self.azimuth.rate_hz = az_hz;
    }

    /// Sleep's loops for this track, from the loops stream (drawn for every
    /// mood, so the stream doesn't depend on the mood): five to seven
    /// voices on distinct loop lengths, each a short phrase from one set,
    /// the key's pentatonic or its ninth chord (major or minor with the
    /// progression's scale), spread across the stereo field.
    fn roll_loops(&mut self) {
        let key = self.track.key;
        let scale = PROGRESSIONS[self.track.harmony[0].progression].scale;
        let minor = scale.contains(&3);
        let r = &mut self.loop_rng;
        let pentatonic = r.chance(0.5);
        let set: [i32; 5] = match (pentatonic, minor) {
            (true, false) => [0, 2, 4, 7, 9],
            (true, true) => [0, 3, 5, 7, 10],
            (false, false) => [0, 4, 7, 11, 14],
            (false, true) => [0, 3, 7, 10, 14],
        };
        // The set's notes in the register, low to high.
        let mut pool = [0i32; 16];
        let mut n = 0;
        for oct in -1..3 {
            for &iv in &set {
                let m = key + 48 + 12 * oct + iv;
                if (LOOP_REGISTER.0..=LOOP_REGISTER.1).contains(&m) && n < pool.len() {
                    pool[n] = m;
                    n += 1;
                }
            }
        }
        pool[..n].sort_unstable();
        let count = LOOP_VOICES.0 + r.below(LOOP_VOICES.1 - LOOP_VOICES.0 + 1);
        // Loop lengths: a shuffle of the primes, the first `count`.
        let mut beats = LOOP_BEATS;
        for i in (1..beats.len()).rev() {
            beats.swap(i, r.below(i + 1));
        }
        let roles = [Role::Keys, Role::Lead, Role::Counter];
        let mut loops = [LoopVoice::SILENT; LOOP_VOICES.1];
        for (i, v) in loops.iter_mut().enumerate() {
            // Always the same draws per voice.
            let k = [1usize, 2, 2, 3, 3, 4][r.below(6)];
            let start = r.below(n);
            let mut steps = [0i32; LOOP_NOTES];
            let mut gaps = [0u32; LOOP_NOTES];
            let mut lens = [0u32; LOOP_NOTES];
            for j in 0..LOOP_NOTES {
                steps[j] = [-1, 1, -2, 2][r.below(4)];
                gaps[j] = 1 + r.below(3) as u32;
                lens[j] = 2 + r.below(5) as u32;
            }
            let offset = r.below(LOOP_BEATS[6] as usize) as u32;
            let vel = r.range(LOOP_VEL.0, LOOP_VEL.1);
            let attack = r.range(LOOP_ATTACK_S.0, LOOP_ATTACK_S.1);
            // Spread evenly across ±0.6 over the voices that play.
            let pan = ((i as f32 + 0.5) / count as f32 - 0.5) * 1.2;
            if i >= count {
                continue;
            }
            let mut idx = start as i32;
            let mut beat = 0;
            let mut notes = [(0u32, 0i32, 1u32); LOOP_NOTES];
            for j in 0..k {
                if j > 0 {
                    idx = (idx + steps[j]).clamp(0, n as i32 - 1);
                    beat += gaps[j];
                }
                notes[j] = (beat, pool[idx as usize], lens[j]);
            }
            *v = LoopVoice {
                beats: beats[i],
                offset: offset % beats[i],
                notes,
                len: k,
                role: roles[i % roles.len()],
                vel,
                attack_s: attack,
                pan,
            };
        }
        self.track.loops = loops;
        self.track.loop_count = count;
    }

    /// This track's space, from the space stream (always the same draws):
    /// the plate's pre-delay and damping, how far its return ducks, the
    /// pad tail, and the tape echo.
    /// This track's harmony colour per pass (C4), from the colour stream
    /// (always the same draws): the last-bar events, and the chord its last
    /// full pass reharmonises. Each is kept only where the hook's notes fit
    /// the new chord, and the reharmonised pass is one that plays the hook
    /// as written, never a variant.
    fn roll_colour(&mut self) {
        let p = self.params;
        let passes = (self.track.song.bars as usize).div_ceil(4).min(MAX_PASSES);
        let mut events = [None; MAX_PASSES];
        // Drawn per pass (always the same draws), decided per section: a
        // section's passes take its first pass's draws, so each pass of
        // its loop ends the same way (K3).
        let mut draws = [(false, false); MAX_PASSES];
        for d in draws.iter_mut() {
            *d = (
                self.colour_rng.chance(p.last_bar),
                self.colour_rng.chance(0.5),
            );
        }
        for (pass, slot) in events.iter_mut().enumerate() {
            if pass >= passes {
                continue;
            }
            let first = (self.track.song.at(pass as u32 * 4).start / 4) as usize;
            let (on, backdoor) = draws[first.min(MAX_PASSES - 1)];
            if !on {
                continue;
            }
            let h = pass * 8 + 7;
            let bar = (h / 2) as u32;
            // The loop's last bar, leading into the tonic within the track.
            let (hm, sec) = self.harmony_of(bar);
            let at_loop_end = (bar - sec.start + 1) % hm.bars() == 0;
            if !at_loop_end || bar + 1 >= self.last_bar() || self.approach_at(h).is_some() {
                continue;
            }
            let next = self.planned_chord_at(h + 1);
            if next.root != 0 || !next.quality.is_major() {
                continue;
            }
            let chord = if backdoor {
                theory::Chord {
                    root: 10,
                    quality: theory::Quality::Dom9,
                }
            } else {
                theory::Chord {
                    root: 5,
                    quality: theory::Quality::Min7,
                }
            };
            if self.planned_chord_at(h) != chord && self.hook_fits(h, 1, chord) {
                *slot = Some(chord);
            }
        }
        self.track.events = events;

        // The last full pass: the last one before the outro, if it plays
        // the hook as written.
        let on = self.colour_rng.chance(p.pass_reharm);
        let first = self.colour_rng.below(8);
        self.track.pass_reharm = None;
        let last = (0..passes).rev().find(|&q| {
            let bar = q as u32 * 4;
            bar + 4 <= self.track.song.bars && self.track.song.at(bar).part != Part::Outro
        });
        let Some(pass) = last.filter(|&q| on && self.track.hook.plan[q] == 0) else {
            return;
        };
        for k in 0..8 {
            let h = pass * 8 + (first + k) % 8;
            let (start, len) = self.span_at(h);
            if start != h || start + len > pass * 8 + 8 || self.single_at(h).is_some() {
                continue;
            }
            let c = self.planned_chord_at(h);
            let next = self.planned_chord_at(start + len);
            // A dominant into its tonic: the tritone substitute. A major IV:
            // the minor iv, borrowed from the parallel minor.
            let sub = if c.quality.is_dominant() && (c.root + 5) % 12 == next.root {
                theory::Chord {
                    root: (c.root + 6) % 12,
                    quality: theory::Quality::Dom9,
                }
            } else if c.root == 5 && c.quality.is_major() {
                theory::Chord {
                    root: 5,
                    quality: theory::Quality::Min7,
                }
            } else {
                continue;
            };
            if self.hook_fits(start, len, sub) {
                // Every pass of the section plays it, none its last-bar
                // event (K3).
                self.track.pass_reharm = Some((start, len, sub));
                let sec = *self.track.song.at(pass as u32 * 4);
                for (q, slot) in events.iter_mut().enumerate() {
                    if self.track.song.at(q as u32 * 4).start == sec.start {
                        *slot = None;
                    }
                }
                self.track.events = events;
                return;
            }
        }
    }

    /// This track's layers and chop (C6), from the layers stream (always
    /// the same draws): the texture figure, the ostinato cell and where the
    /// bass doubles it, and the chop effect.
    fn roll_layers(&mut self) {
        let p = self.params;
        let song = self.track.song;
        let r = &mut self.layer_rng;

        // The figure: 3 bars of 3 or 4 notes, or 5 beats of 2 or 3.
        let figure_on = r.chance(p.figure);
        let five = r.chance(0.4);
        let pick = r.below(FIGURE_INSTS.len());
        let pan = r.range(0.25, 0.55) * if r.chance(0.5) { 1.0 } else { -1.0 };
        let extra = r.chance(0.5);
        let mut draws = [(0u32, 0u8, 0u8); 4];
        for d in draws.iter_mut() {
            *d = (
                r.below(24) as u32,
                r.below(5) as u8,
                2 + 2 * r.below(3) as u8,
            );
        }
        let (cycle, len) = if five {
            (20, 2 + extra as usize)
        } else {
            (48, 3 + extra as usize)
        };
        let mut notes = [(0u8, 0u8, 0u8); 4];
        let mut n = 0;
        for (k, &(at, deg, l)) in draws.iter().take(len).enumerate() {
            // The first note on the figure's downbeat, the rest on 8ths.
            let step = if k == 0 { 0 } else { (at * 2) % cycle };
            if notes[..n].iter().any(|x| x.0 as u32 == step) {
                continue;
            }
            notes[n] = (step as u8, deg, l);
            n += 1;
        }
        notes[..n].sort_by_key(|x| x.0);
        // Ring no further than the next note.
        for k in 0..n {
            let next = if k + 1 < n {
                notes[k + 1].0 as u32
            } else {
                cycle
            };
            notes[k].2 = notes[k].2.min((next - notes[k].0 as u32) as u8);
        }
        let taken = [Role::Keys, Role::Lead, Role::Counter].map(|r| self.track.inst[r as usize]);
        let inst = (0..FIGURE_INSTS.len())
            .map(|k| FIGURE_INSTS[(pick + k) % FIGURE_INSTS.len()])
            .find(|i| !taken.contains(i))
            .unwrap_or(FIGURE_INSTS[pick]);
        let keyed = !self.params.loops && self.params.figure > 0.0;
        self.track.figure = (figure_on && keyed).then_some(Figure {
            inst,
            cycle,
            notes,
            len: n,
            pan,
        });

        // The ostinato: 3 or 5 eighths, its first note on the voicing's
        // bottom or second note.
        let r = &mut self.layer_rng;
        let ostinato_on = r.chance(p.ostinato);
        let len = if r.chance(0.5) { 3 } else { 5 };
        let mut cell = [0u8; 5];
        for c in cell.iter_mut() {
            *c = r.below(4) as u8;
        }
        cell[0] %= 2;
        let bass_on = r.chance(0.5);
        // The bass doubles it through the first groove or hook section at
        // least 8 bars long (a whole section, so every pass of its loop
        // sounds the same, K3).
        let bass = song
            .sections()
            .iter()
            .find(|sec| matches!(sec.part, Part::Groove | Part::Hook) && sec.bars >= 8)
            .map(|sec| (sec.start, sec.end()))
            .filter(|_| bass_on);
        self.track.ostinato = ostinato_on.then_some(Ostinato { cell, len, bass });

        // The chop.
        let r = &mut self.layer_rng;
        let chop_on = r.chance(p.chops);
        let kind = r.below(3);
        let pair = r.below(4) as u32;
        let chop_on = chop_on && self.off & OFF_CHOPS == 0;
        self.track.chop = match kind {
            _ if !chop_on => Chop::None,
            0 => Chop::Stutter,
            1 => Chop::Swell,
            _ => self.slices_at(pair).map_or(Chop::None, Chop::Slices),
        };
    }

    /// Where the B section echoes the hook (C6): the first pair of its
    /// bars, from the `pair`-th on, where the hook's first two bars, sliced
    /// 1-3-2-4, fit the B section's chords note for note.
    fn slices_at(&self, pair: u32) -> Option<u32> {
        let sec = *self
            .track
            .song
            .sections()
            .iter()
            .find(|s| s.part == Part::B && s.bars >= 2)?;
        let pairs = sec.bars / 2;
        (0..pairs)
            .map(|k| sec.start + 2 * ((pair + k) % pairs))
            .find(|&b0| {
                let notes: usize = (0..4).map(|k| self.slice_notes(k).count()).sum();
                notes > 0
                    && (0..4).all(|k| {
                        let h = b0 as usize * 2 + k;
                        let chord = self.chord_at(h);
                        self.slice_notes(SLICE_ORDER[k])
                            .all(|(_, note, _)| self.note_fits(h, note, chord))
                    })
            })
    }

    /// The notes of the hook as written that start in half-bar slice
    /// `slice` (0 to 3) of its first two bars: (step in the slice, note,
    /// length within the slice).
    fn slice_notes(&self, slice: usize) -> impl Iterator<Item = (u32, i32, u8)> + '_ {
        let line = self.track.hook.lines[slice / 2];
        let half = STEPS_PER_BAR / 2;
        let from = (slice as u32 % 2) * half;
        (0..line.notes().len()).filter_map(move |i| {
            let (step, note, len) = line.notes()[i];
            let step = step as u32;
            (from..from + half).contains(&step).then(|| {
                let into = step - from;
                (into, note, (len as u32).min(half - into) as u8)
            })
        })
    }

    /// True if `note` fits `chord` in half bar `h`: in its chord scale and
    /// not a half step above a chord tone.
    fn note_fits(&self, h: usize, note: i32, chord: theory::Chord) -> bool {
        let scale = PROGRESSIONS[self.harmony_of((h / 2) as u32).0.progression].scale;
        let sc = theory::chord_scale(chord, scale);
        let tone = |pc: i32| {
            chord
                .quality
                .intervals()
                .iter()
                .any(|&iv| (chord.root + iv).rem_euclid(12) == pc)
        };
        let pc = (note - self.track.key).rem_euclid(12);
        sc.pcs().contains(&pc) && (tone(pc) || !tone((pc + 11) % 12))
    }

    /// True if the hook's notes sounding in half bars `h..h + len` all fit
    /// `chord`: in its chord scale and not a half step above a chord tone.
    fn hook_fits(&self, h: usize, len: usize, chord: theory::Chord) -> bool {
        let half = STEPS_PER_BAR as usize / 2;
        for slot in h..h + len {
            let bar = (slot / 2) as u32;
            let (hm, sec) = self.harmony_of(bar);
            let loop_bar = ((bar - sec.start) % hm.bars()) as usize;
            let line = self.track.hook.line(slot / 8, loop_bar);
            let from = (slot % 2) * half;
            for &(step, note, steps) in line.notes() {
                let (a, b) = (step as usize, step as usize + steps as usize);
                if b <= from || a >= from + half {
                    continue;
                }
                if !self.note_fits(slot, note, chord) {
                    return false;
                }
            }
        }
        true
    }

    /// This track's bass plan (B2), from the bass stream: locked to the
    /// kick, filling its gaps, or the pattern; and on some of the pattern
    /// tracks a riff for the A sections.
    fn roll_bass(&mut self) {
        let r = &mut self.bass_rng;
        let x = r.f32();
        let riff = r.chance(RIFF_SHARE);
        let figure = bassline::riff(r);
        self.bass_walk = r.below(bassline::WALKS.len());
        self.bass_anticipated = false;
        self.bass_lock = if x < LOCK_KICK {
            Lock::Kick
        } else if x < LOCK_KICK + LOCK_GAPS {
            Lock::Gaps
        } else {
            Lock::Pattern
        };
        let bit = self.mood.bit();
        let riffing = bit & (theory::FOCUS | theory::WORK | theory::ENERGIZE) != 0;
        self.bass_riff = (riff && riffing && self.bass_lock == Lock::Pattern).then_some(figure);
    }

    /// The bass's bar (B2), planned at its first step: the riff, a walking
    /// bar, the kick lock or the pattern, and at a phrase end sometimes a
    /// fill (a run up, an octave drop or a rest before the downbeat).
    fn plan_bass_bar(&mut self) {
        let sec = *self.section();
        let into = self.bar.saturating_sub(sec.start);
        let pattern = &bassline::PATTERNS[self.bass_pattern()];
        let steps = pattern.steps.as_bytes();
        let half = (into as usize % (steps.len() / 16)) * 16;
        let mut bar = [b'.'; 16];
        bar.copy_from_slice(&steps[half..half + 16]);
        let kick_lane = PATTERNS[self.groove()].lanes[0];
        let kick = |s: u32| drums::hit(kick_lane, into, s).is_some_and(|h| h.vel >= 0.5);
        // The bar's choices come from its place in the loop (`pass_rng`),
        // so every pass of a section's loop plays the same bass (K3).
        let pos = self.loop_bar();
        let len = self.loop_len();
        let mut r = self.pass_rng(0xBA55);
        let fill = r.chance(BASS_FILL) && self.off & OFF_FILLS == 0;
        let kind = r.below(3);
        let walk_kind = *r.pick(&WalkUp::ALL);
        let next_walk =
            (self.bass_walk + 1 + r.below(bassline::WALKS.len() - 1)) % bassline::WALKS.len();
        // The riff varies in the last two bars of an 8-bar loop.
        let vary = len >= 8 && pos >= len - 2 && self.off & OFF_BASS_VARY == 0;
        // A ghost note before beat 3 on some bars of the loop (P2).
        self.perf.ghost_bar = r.chance(BASS_GHOST);
        if let (Some(riff), false) = (self.bass_riff, sec.is_b()) {
            let riff = if vary {
                bassline::vary(&riff, &mut r)
            } else {
                riff
            };
            let h = (into as usize % 2) * 16;
            bar.copy_from_slice(&riff[h..h + 16]);
        } else if self.bass_lock != Lock::Pattern {
            bar = bassline::lock(kick, self.bass_lock);
        } else if pattern.name == "walking" {
            let walk = if self.is_off(OFF_BASS_VARY) {
                self.bass_walk
            } else {
                next_walk
            };
            bar = bassline::walking(walk);
        }
        // A phrase end inside a section (section ends have their own).
        let phrase_end = pos % 4 == 3 && self.bar + 1 < sec.end();
        if fill && phrase_end && self.walk.is_none() {
            match kind {
                0 => {
                    let next = self.chord_at((self.bar as usize + 1) * 2);
                    let target = bassline::root(self.track.key, next);
                    let scale = self.progression().scale;
                    self.walk = Some(bassline::walk_up(walk_kind, target, self.track.key, scale));
                }
                1 => {
                    bar[12..].copy_from_slice(b"8.R.");
                }
                _ => {
                    bar[10..].fill(b'.');
                }
            }
        }
        self.bass_bar = bar;
    }

    /// Whether this track has a frozen pad (I2), from its own stream: the
    /// key's root and fifth in two octaves, smeared into a loop that is
    /// built a frame at a time over the next second.
    fn roll_freeze(&mut self) {
        self.freeze_on = self.freeze_rng.chance(self.params.freeze);
        self.freeze.target = 0.0;
        if self.freeze_on {
            let root = 48 + self.track.key.rem_euclid(12);
            let hz = |m: i32| 440.0 * 2f32.powf((m - 69) as f32 / 12.0);
            let notes = [hz(root), hz(root + 7), hz(root + 12), hz(root + 19)];
            self.freeze.start(self.sr, &notes, FREEZE_CUTOFF);
        }
    }

    fn roll_space(&mut self) {
        let sr = self.sr;
        let p = self.params;
        let r = &mut self.space_rng;
        let predelay = r.range(PREDELAY_MS.0, PREDELAY_MS.1);
        let duck = r.range(REVERB_DUCK_DB.0, REVERB_DUCK_DB.1);
        let tail = r.f32();
        let echo = r.chance(ECHO_SHARE);
        let dotted = r.chance(0.5);
        let feedback = r.range(ECHO_FEEDBACK.0, ECHO_FEEDBACK.1);
        let send = r.range(ECHO_SEND.0, ECHO_SEND.1);
        self.reverb.set_predelay(sr, predelay);
        self.reverb.damp = p.reverb_damp;
        self.rev_duck_db = duck;
        self.pad_tail_on = p.pad_tail.is_some();
        if let Some((lo, hi)) = p.pad_tail {
            self.pad_tail.set_decay(sr, lo + (hi - lo) * tail);
        }
        let beat = 60.0 / self.track.bpm;
        self.echo
            .set_time(sr, if dotted { 0.75 * beat } else { beat });
        self.echo_feedback = feedback;
        self.echo_send = if echo { send } else { 0.0 };
        // Its tape (Q6), from a stream of its own.
        let e = &mut self.echo_rng;
        self.echo.wobble_hz = e.range(ECHO_WOBBLE_HZ.0, ECHO_WOBBLE_HZ.1);
        self.echo.wobble_ms = e.range(ECHO_WOBBLE_MS.0, ECHO_WOBBLE_MS.1);
        self.echo_holds = e.chance(ECHO_HOLD_SHARE);
        self.hold_bar = None;
    }

    /// This track's tape and vinyl, from the tape stream (always the same
    /// draws): its age sets the wow, drift, flutter and drive; worn tape
    /// wobbles and drops out; some tracks end in a tape stop, and the
    /// next one may start with a needle drop.
    /// Rain comes only as a passing shower (owner, December 2026): in Focus
    /// and Sleep, on some tracks, from just before the breakdown (or in the
    /// middle of a track without one) for 30–60 s. Its own stream, so the
    /// rest of the track's choices stay the same.
    fn roll_shower(&mut self) {
        let chance = match self.mood {
            Mood::Focus => 0.35,
            Mood::Sleep => 0.4,
            _ => 0.0,
        };
        let mut r = Rng::new(
            self.seed ^ self.track_count.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5241_494E,
        );
        let bar_s = 240.0 / self.track.bpm;
        let len_s = self.track.song.bars as f32 * bar_s;
        let shower = if self.is_off(OFF_TEXTURES) || len_s < 90.0 || !r.chance(chance) {
            None
        } else {
            let duration = r.range(30.0, 60.0);
            let level = r.range(0.5, 0.9);
            let middle = r.range(0.3, 0.6) * len_s;
            let start = self
                .track
                .song
                .sections()
                .iter()
                .find(|s| s.part == Part::Breakdown)
                .map_or(middle, |s| s.start as f32 * bar_s - 6.0);
            let start = start.min(len_s - duration - 10.0).max(15.0);
            Some((start, start + duration, level))
        };
        self.ambience.set_shower(shower);
    }

    fn roll_tape(&mut self) {
        let sr = self.sr;
        let r = &mut self.tape_rng;
        let age = r.f32();
        let wow_hz = r.range(0.5, 1.0);
        let flutter_hz = r.range(6.0, 12.0);
        let lp_hz = if r.chance(0.5) { 10_000.0 } else { 13_000.0 };
        let bump_hz = r.range(60.0, 100.0);
        let bump_db = r.range(1.5, 3.0);
        let emphasis = r.range(4.0, 6.0);
        let groove_drop = r.range(0.0, INNER_GROOVE_HZ);
        let stop_roll = r.f32();
        let stop_s = r.range(0.6, 1.2);
        let needle = r.chance(NEEDLE);
        // Once the vinyl's scratches (count, then two places); still drawn
        // so every later choice of the tape stays the same.
        let _ = (r.below(3), r.f32(), r.f32());
        let wobble_hz = r.range(0.1, 0.3);
        let wobble_db = r.range(0.5, 1.5);
        let pops_hz = r.range(3.0, 8.0);

        let tape_off = self.off & OFF_TAPE != 0;
        let age = if tape_off { 0.0 } else { age };
        let lerp = |(a, b): (f32, f32)| a + (b - a) * age;
        self.wow.wow_hz = wow_hz;
        self.wow.wow_depth_ms = lerp(WOW_MS);
        self.wow.drift_depth_ms = lerp(WOW_DRIFT_MS);
        // The drift's shape from the seed and the track (Q4).
        self.wow.drift_seed =
            self.seed ^ self.track_count.wrapping_mul(0xA076_1D64_78BD_642F) ^ 0x000D_21F7;
        self.wow.flutter_hz = flutter_hz;
        self.wow.flutter_depth_ms = lerp(FLUTTER_MS);
        if tape_off {
            self.wow.wow_depth_ms = 0.0;
            self.wow.drift_depth_ms = 0.0;
            self.wow.flutter_depth_ms = 0.0;
        }
        self.track.tape_drive = lerp(TAPE_DRIVE);
        self.tape.drive = self.track.tape_drive;
        self.tape.set(sr, emphasis, bump_db, bump_hz, lp_hz);
        self.track.groove_drop_hz = groove_drop;
        self.wear.on = age > WORN;
        self.wear.wobble_hz = wobble_hz;
        self.wear.wobble_db = wobble_db;
        self.vinyl.pops_hz = pops_hz;
        let beat_tape = form::FORMS[self.track.song.form].name == "beat tape";
        let share = if beat_tape { TAPE_STOP.0 } else { TAPE_STOP.1 };
        self.track.tape_stop_s = (stop_roll < share).then_some(stop_s);
        // After a tape stop the next track starts on a needle drop, and
        // so do some others.
        if self.tape_stop.is_stopping() || needle {
            self.vinyl.needle();
        }
        if self.tape_stop.is_stopping() {
            self.tape_stop.reset();
        }
    }

    /// This track's glue, crush and bloom, from the glue stream (always the
    /// same draws).
    fn roll_glue(&mut self) {
        let p = self.params;
        let sr = self.sr;
        let r = &mut self.glue_rng;
        let target = r.range(p.glue_db.0, p.glue_db.1);
        let wet = r.range(p.glue_wet.0, p.glue_wet.1);
        let ratio = r.range(GLUE_RATIO.0, GLUE_RATIO.1);
        let attack = r.range(GLUE_ATTACK_S.0, GLUE_ATTACK_S.1);
        let bloom_release = r.range(BLOOM_RELEASE_S.0, BLOOM_RELEASE_S.1);
        let beat_s = 60.0 / self.track.bpm;
        let release = (GLUE_RELEASE_BEATS * beat_s).clamp(GLUE_RELEASE_S.0, GLUE_RELEASE_S.1);
        let g = &mut self.glue;
        g.target_db = target;
        g.wet = wet;
        if p.drums {
            g.ratio = ratio;
            g.set_times(sr, attack, release);
            g.set_colour(sr, GLUE_BUMP_DB, GLUE_CLIP);
        } else {
            g.ratio = LEVELLER.0;
            g.set_times(sr, LEVELLER.1, LEVELLER.2);
            g.set_colour(sr, 0.0, 0.0);
        }
        let c = &mut self.crush;
        c.ratio = CRUSH.0;
        c.target_db = CRUSH.1;
        c.wet = 1.0;
        c.set_times(sr, CRUSH.2, CRUSH.3);
        self.bloom_k = [
            1.0 - (-1.0 / (BLOOM_ATTACK_S * sr)).exp(),
            1.0 - (-1.0 / (bloom_release * sr)).exp(),
        ];
    }

    /// A comping style from the mood's list. Short-lived instruments (muted
    /// guitar) can't hold a chord for a bar, so they get a rhythmic style.
    fn pick_comp(&mut self, keys: Inst) -> usize {
        let list = self.params.comping;
        let mut c = *self.rng.pick(list);
        if !keys.sustains() {
            for _ in 0..8 {
                if !matches!(COMPS[c].comp, Comp::Hold) {
                    break;
                }
                c = *self.rng.pick(list);
            }
            if matches!(COMPS[c].comp, Comp::Hold) {
                c = arrange::FALLBACK_RHYTHM;
            }
        }
        c
    }

    /// About how many notes a bar of the hook has (1 to 4): the mood's
    /// melody density.
    fn motif_notes(&mut self) -> usize {
        let n = self.params.melody_density * 12.8 + self.rng.range(-0.8, 0.8);
        n.round().clamp(1.0, 4.0) as usize
    }

    /// The hook's phrase form. With a counter-melody to talk to, the hook
    /// mostly leaves room for answers; alone, the calmer moods rest more.
    fn pick_form(&mut self, counter: bool) -> usize {
        let answering = if counter {
            0.65
        } else {
            (0.6 - self.params.melody_density).clamp(0.2, 0.5)
        };
        if self.rng.chance(answering) {
            FIRST_ANSWERING_FORM + self.rng.below(FORMS.len() - FIRST_ANSWERING_FORM)
        } else {
            self.rng.below(FIRST_ANSWERING_FORM)
        }
    }

    /// Write the hook over the loop `h`, once: the bars of a phrase form
    /// developed from one motif, realized to fixed pitches over the loop's
    /// chords (an 8-bar loop plays the 4-bar form twice, as a sequence);
    /// the counter's answers in its rests, when the track has a counter;
    /// and a closing variant of the last bar.
    fn write_hook(&mut self, h: &Harmony, key: i32, counter: bool) -> Hook {
        let n = self.motif_notes();
        let mut motif = Motif::generate(&mut self.rng, n);
        for _ in 0..RETRIES {
            // A one-note motif has few rhythms: let it repeat.
            if n < 2 || !self.memory.rhythms.holds(motif.rhythm(), usize::MAX) {
                break;
            }
            motif = Motif::generate(&mut self.rng, n);
        }
        self.memory.rhythms.push(motif.rhythm());
        let form = self.pick_form(counter);
        let bars = FORMS[form].bars;
        let mut calls = [None; 4];
        let mut echoes = [Dev::Repeat; 4];
        for (i, bar) in bars.iter().enumerate() {
            match *bar {
                Bar::Play(dev) => calls[i] = Some(motif.develop(dev, &mut self.rng)),
                Bar::Rest => {
                    // Echo the call: as it was, upside down, or its opening.
                    echoes[i] = *self.rng.pick(&[Dev::Repeat, Dev::Invert, Dev::Fragment]);
                }
            }
        }
        let close = match bars[3] {
            Bar::Play(Dev::Cadence) => Dev::NewTail,
            _ => Dev::Cadence,
        };
        let ending = motif.develop(close, &mut self.rng);
        let scale = PROGRESSIONS[h.progression].scale;
        let home = 69 + self.rng.below(9) as i32;
        let mut hook = Hook {
            form,
            ..Hook::EMPTY
        };
        let mut anchor = home;
        let mut last_call = motif;
        let loop_bars = h.bars() as usize;
        for i in 0..loop_bars {
            if i % 4 == 0 {
                anchor = home;
            }
            let chords = [h.chord(2 * i), h.chord(2 * i + 1)];
            match calls[i % 4] {
                Some(m) => {
                    anchor = melody::anchor(key, chords[0], anchor, 67, 81);
                    hook.lines[i] = melody::realize(&m, key, chords, scale, anchor, 65, 86);
                    last_call = m;
                }
                None if counter => {
                    let m = last_call.develop(echoes[i % 4], &mut self.rng);
                    let a = melody::anchor(key, chords[0], anchor + 7, 76, 86);
                    hook.answers[i] = melody::realize(&m, key, chords, scale, a, 74, 91);
                }
                None => {}
            }
            if i == loop_bars - 1 {
                let a = melody::anchor(key, chords[0], anchor, 67, 81);
                hook.ending = melody::realize(&ending, key, chords, scale, a, 65, 86);
            }
        }
        let top = hook
            .lines
            .iter()
            .filter_map(Line::highest)
            .max()
            .unwrap_or(72);
        hook.octave = if top + 12 <= 91 { 12 } else { -12 };

        // Variants: one operator on one bar of the phrase, realized over the
        // same chords; one that leaps or spreads too far is dropped.
        let ops: &[Dev] = if self.mood == Mood::Sleep {
            &[
                Dev::SeqUp,
                Dev::SeqDown,
                Dev::Expand,
                Dev::Augment,
                Dev::Grace,
            ]
        } else {
            &[
                Dev::SeqUp,
                Dev::SeqDown,
                Dev::Expand,
                Dev::Grace,
                Dev::Displace,
                Dev::Fragment,
            ]
        };
        let mut playing = [0usize; 4];
        let mut count = 0;
        for i in (0..4).filter(|&i| calls[i].is_some()) {
            playing[count] = i;
            count += 1;
        }
        let playing = &playing[..count];
        for _ in 0..4 * VARIANTS {
            if hook.variant_count == VARIANTS || playing.is_empty() {
                break;
            }
            let op = *self.hook_rng.pick(ops);
            let j = *self.hook_rng.pick(playing);
            let n = hook.variant_count;
            if hook.variant_ops[..n].contains(&op) {
                continue;
            }
            let mut varied = calls;
            varied[j] = calls[j].map(|m| m.develop(op, &mut self.hook_rng));
            let lines = hook_lines(h, key, &varied, scale, home);
            let ok = (0..loop_bars).filter(|i| i % 4 == j).all(|i| {
                let changed = lines[i].notes() != hook.lines[i].notes();
                changed && singable(&lines[i]) && near(&lines[i], &hook.lines[i])
            });
            if ok {
                hook.variants[n] = lines;
                hook.variant_ops[n] = op;
                hook.variant_count += 1;
            }
        }
        hook.reveal = self.hook_rng.chance(REVEAL);
        hook.double = if self.hook_rng.chance(DOUBLE) {
            1 + self.hook_rng.below(3) as u8
        } else {
            0
        };
        hook
    }

    /// Decide once which of a groove's hits play (its chance hits, and the
    /// hats the calmer moods thin out), so every pass of the loop has the
    /// same beat.
    fn roll_groove(&mut self, pattern: usize) -> [u32; 6] {
        let thin = (0.45 + 0.55 * self.params.hat_density).min(1.0);
        let mut keep = [0u32; 6];
        for lane in Lane::KIT {
            let text = PATTERNS[pattern].lanes[lane as usize];
            for step in 0..32u32 {
                let Some(h) = drums::hit(text, step / 16, step % 16) else {
                    continue;
                };
                let mut chance = h.chance;
                if matches!(lane, Lane::Hat | Lane::OpenHat | Lane::Shaker) {
                    chance *= thin;
                }
                if chance >= 1.0 || self.rng.chance(chance) {
                    keep[lane as usize] |= 1 << step;
                }
            }
        }
        keep
    }

    /// One frame with the transport, sleep timer and volume applied. While
    /// paused (after the fade) the engine holds still and outputs silence;
    /// with no command given, this is exactly `next_frame`.
    fn output_frame<const LISTEN: bool>(&mut self) -> ([f32; 2], Stems) {
        // The sleep timer counts real time, paused or not.
        let mut sleep_gain = 1.0;
        if let Some(s) = &mut self.sleep {
            s.remaining -= 1.0;
            if s.remaining <= 0.0 {
                self.sleep = None;
                self.playing = false;
                self.transport = 0.0;
            } else if s.remaining < s.fade {
                // A squared ramp: gentle at first, quiet well before the end.
                sleep_gain = (s.remaining / s.fade).powi(2);
            }
        }
        if self.playing {
            self.transport = (self.transport + 1.0 / (PAUSE_FADE_S * self.sr)).min(1.0);
        } else {
            self.transport = (self.transport - 1.0 / (PAUSE_FADE_S * self.sr)).max(0.0);
            if self.transport == 0.0 {
                self.meter *= 0.999;
                return ([0.0; 2], Stems::SILENT);
            }
        }
        self.volume += (self.volume_target - self.volume) / (0.05 * self.sr);
        if self.seeking() {
            self.meter *= 0.999;
            return ([0.0; 2], Stems::SILENT);
        }
        let (mut out, stems) = self.next_frame::<LISTEN>();
        let g = self.transport * sleep_gain * self.volume;
        if g != 1.0 {
            out = out.map(|x| x * g);
        }
        let power = 0.5 * (out[0] * out[0] + out[1] * out[1]);
        self.meter += (power - self.meter) / (0.1 * self.sr);
        self.frames_played += 1;
        self.track_frames += 1;
        (out, stems)
    }

    /// One output frame, and the bus taps for [`render_stems`](Self::render_stems).
    fn next_frame<const LISTEN: bool>(&mut self) -> ([f32; 2], Stems) {
        #[cfg(feature = "profile")]
        let mut t = self.prof.now();
        // Charge the time since the last lap to a stage (`profile`).
        macro_rules! lap {
            ($stage:expr) => {
                #[cfg(feature = "profile")]
                {
                    t = self.prof.lap($stage, t);
                }
            };
        }
        if self.sleep_track.is_some()
            && self.switching.is_none()
            && (self.pending_mood.is_some() || self.pending_seed.is_some() || self.skip)
        {
            if self.frames_played == 0 {
                self.switch_now();
            } else {
                self.begin_switch();
            }
        }
        match self.switching {
            Some(left) if left <= 0.0 => {
                self.switching = None;
                self.switch_gain = 0.0;
                self.switch_now();
            }
            Some(left) => {
                self.switching = Some(left - 1.0);
                // A squared ramp: most of the drop early.
                self.switch_gain = (left / (SWITCH_OUT_S * self.sr)).clamp(0.0, 1.0).powi(2);
            }
            None => self.switch_gain = (self.switch_gain + 1.0 / (SWITCH_IN_S * self.sr)).min(1.0),
        }
        self.sleep_boundary();
        if self.sleep_track.is_some() {
            return self.mix_sleep::<LISTEN>();
        }
        #[cfg(feature = "listening")]
        if LISTEN {
            if let Some(score) = &mut self.score {
                score.capturing = true;
            }
        }
        self.samples_to_step -= 1.0;
        if self.samples_to_step <= 0.0 {
            self.on_step();
            if self.sleep_track.is_some() {
                return self.mix_sleep::<LISTEN>();
            }
            self.samples_to_step += self.step_samples();
            #[cfg(feature = "listening")]
            if LISTEN && self.step == 1 {
                self.listening.bar_start = Some(ListeningBar {
                    bar: self.bar,
                    track_frame: self.track_frames,
                    loop_bar: self.loop_bar(),
                    loop_bars: self.loop_len(),
                });
            }
        }
        #[cfg(feature = "listening")]
        if LISTEN {
            if let Some(score) = &mut self.score {
                if let Some((_, mut chord)) =
                    score.chord.filter(|&(at, _)| at <= self.frames_played)
                {
                    for voice in &mut self.voices {
                        if let Some(voice) = &mut voice.score {
                            voice.flush(score);
                        }
                    }
                    chord.frame = score.frame;
                    score.push(ScoreEvent::Chord(chord));
                    score.chord = None;
                }
            }
        }
        lap!(0);

        // Voices, summed into their buses.
        // Keys, pad, lead and counter (`TONE_ROLES` order), bass, drums.
        let mut parts = [[0.0f32; 2]; 4];
        let mut bass = [0.0f32; 2];
        let mut drums = [0.0f32; 2];
        let mut snare = 0.0f32;
        let focus = self.track.focus;
        #[cfg(feature = "profile")]
        let timing = self.prof.on();
        #[cfg(feature = "profile")]
        {
            self.prof.peak_voices = self.prof.peak_voices.max(self.voices.len());
        }
        #[cfg(feature = "listening")]
        let movement_interval = (self.sr * 0.005).round().max(1.0) as i64;
        for v in &mut self.voices {
            #[cfg(feature = "listening")]
            if LISTEN {
                if let Some(score) = self.score.as_mut().filter(|score| score.movement) {
                    if let Some(pitch) = v.score_pitch(self.sr, score.frame, movement_interval) {
                        score.push(ScoreEvent::Pitch(pitch));
                    }
                }
            }
            let s = match v.kind {
                Kind::Sample { buf, .. } => v.tick_sample(self.sr, &self.bank.buffers[buf].data),
                _ => v.tick(self.sr),
            };
            v.note_level(s);
            #[cfg(feature = "profile")]
            if timing {
                t = self.prof.voice(v, t);
            }
            let [gl, gr] =
                if focus.is_some() || self.track.relax.is_some() || self.track.energize.is_some() {
                    [1.0 - v.pan, 1.0 + v.pan]
                } else {
                    v.pan_gains()
                };
            #[cfg(feature = "listening")]
            if LISTEN {
                if let Some(score) = &mut self.score {
                    let releasing = v.score_releasing();
                    let done = v.is_done();
                    if let Some(voice) = &mut v.score {
                        voice.observe(score.frame, s.abs() * gl.max(gr), releasing);
                        if done {
                            voice.flush(score);
                        }
                    }
                }
            }
            let bus = match v.bus {
                Bus::Keys => &mut parts[0],
                Bus::Pad => &mut parts[1],
                Bus::Lead => &mut parts[2],
                Bus::Counter => &mut parts[3],
                Bus::Bass => &mut bass,
                Bus::Drums => &mut drums,
                Bus::Snare => {
                    snare += s;
                    &mut drums
                }
            };
            bus[0] += s * gl;
            bus[1] += s * gr;
        }
        #[cfg(feature = "listening")]
        if LISTEN {
            let [keys, pad, lead, counter] = parts;
            self.listening.dry = [keys, pad, lead, counter, bass, drums];
        }
        lap!(1);
        self.frame += 1;
        if self.frame % 256 == 0 {
            self.voices.retain(|v| !v.is_done());
            for v in &mut self.voices {
                v.roll_level();
            }
            if self.freeze_on {
                self.freeze.work(1);
            }
            self.update_filter();
        }
        lap!(2);

        if let Some(plan) = focus {
            let result = self.mix_focus::<LISTEN>(plan, parts, bass, drums);
            #[cfg(feature = "profile")]
            self.prof.lap(7, t);
            return result;
        }

        if self.track.relax.is_some() {
            let result = self.mix_relax::<LISTEN>(parts, bass, drums);
            #[cfg(feature = "profile")]
            self.prof.lap(7, t);
            return result;
        }

        if self.track.energize.is_some() {
            let result = self.mix_energize::<LISTEN>(parts[2], bass, drums);
            #[cfg(feature = "profile")]
            self.prof.lap(7, t);
            return result;
        }

        // Each part through its own low-pass: dark keys, bright drums.
        for (part, f) in parts.iter_mut().zip(&mut self.tone) {
            *part = f.process(*part);
        }
        // Width: chorus or tremolo on the keys, and azimuth drift; the
        // chorus on the pad. Their LFOs run from the track's position (Q4).
        let pos = self.track_frames;
        parts[0] = self.keys_chorus.process(self.sr, pos, parts[0]);
        parts[0] = self.keys_pan.process(self.sr, pos, parts[0]);
        parts[0] = self.azimuth.process(self.sr, pos, parts[0]);
        parts[1] = self.pad_chorus.process(self.sr, pos, parts[1]);
        // The frozen pad under the chords (I2).
        let frozen = self.freeze.process(self.sr);
        parts[1] = [parts[1][0] + frozen[0], parts[1][1] + frozen[1]];
        // The pad's long tail (sleep, relax).
        #[cfg(feature = "listening")]
        if LISTEN && self.pad_tail_on {
            self.listening.sends[0] = parts[1];
        }
        let tail = if self.pad_tail_on {
            self.pad_tail.process(parts[1]).map(|x| x * PAD_TAIL_WET)
        } else {
            [0.0; 2]
        };
        let music = [
            parts[0][0] + parts[1][0] + tail[0],
            parts[0][1] + parts[1][1] + tail[1],
        ];
        let lead = [parts[2][0] + parts[3][0], parts[2][1] + parts[3][1]];
        lap!(3);
        // The tape echo on the melody, thrown before a breakdown.
        let (send, fb) = if self.throw {
            (THROW_SEND, THROW_FEEDBACK)
        } else {
            (self.echo_send, self.echo_feedback)
        };
        self.echo.feedback = fb;
        let echo_in = 0.5 * (lead[0] + lead[1]) * send;
        let echo = self.echo.process(self.sr, pos, echo_in);

        // The kick ducks keys, pad and bass, not the melody.
        let duck = self.duck.next(self.sr);

        // Keys and melody: reverb send, light tape, then wow (the keys are
        // what warbles on a worn tape; the drums and bass stay steady).
        let keys = [music[0] * duck + lead[0], music[1] * duck + lead[1]];
        let plate_in = [keys[0] + echo, keys[1] + echo];
        let rev = self.reverb.process(plate_in);
        // The return dips under a loud dry signal (M5).
        let dry = 0.5 * (keys[0].abs() + keys[1].abs());
        let k = if dry > self.rev_env {
            self.rev_k[0]
        } else {
            self.rev_k[1]
        };
        self.rev_env += k * (dry - self.rev_env);
        self.rev_mean += (self.rev_env - self.rev_mean) / (2.0 * self.sr);
        let over = (self.rev_env / (2.0 * self.rev_mean).max(1e-6)).min(1.0);
        let send = self.params.reverb * db_to_gain(-self.rev_duck_db * over);
        // The tape chain (M4) in place of a plain soft clip.
        let keys = self.tape.process([
            keys[0] + rev[0] * send + echo,
            keys[1] + rev[1] * send + echo,
        ]);
        let keys = self.wow.process(self.sr, self.track_frames, keys);
        #[cfg(feature = "listening")]
        if LISTEN {
            if let Some(score) = self.score.as_mut().filter(|score| score.movement) {
                if score.frame % movement_interval as u64 == 0 {
                    score.push(ScoreEvent::Delays(DelayObservation {
                        frame: score.frame,
                        track_frame: self.track_frames,
                        keys_chorus: (self.keys_chorus.mix > 0.0)
                            .then_some(self.keys_chorus.last_delays),
                        pad_chorus: (self.pad_chorus.mix > 0.0)
                            .then_some(self.pad_chorus.last_delays),
                        azimuth: (self.azimuth.max_us > 0.0).then_some(self.azimuth.last_delay),
                        wow: self.wow.last_delay,
                        echo: self.echo.last_delay,
                    }));
                }
            }
        }

        lap!(4);

        // Bass: ducked, a little warmth. Drums: sampler crunch, then tape
        // driven hardest. Both wait for the wow line's delay.
        #[cfg(test)]
        let tap_bass = bass[0] * duck * BASS_GAIN;
        let bass = bass.map(|x| BASS_MAKEUP * drive(x * duck * BASS_GAIN, BASS_DRIVE));
        // Overtones of the bass for small speakers.
        let h = self.bass_harm.process(0.5 * (bass[0] + bass[1]));
        let bass = [bass[0] + h, bass[1] + h];
        // Drums: a one-sided clip, the sampler crunch (the 808 voices only:
        // a kit's recordings are already 12-bit at 26 kHz), then tape.
        let sampled_kit = self.sample_kit().is_some();
        #[cfg(test)]
        let tap_clip = drums[0] * DRUM_TRIM;
        let drums = drums.map(|x| one_sided(x * DRUM_TRIM, DRUM_CLIP));
        let drums = if sampled_kit {
            drums
        } else {
            self.crunch.process(self.sr, drums)
        };
        #[cfg(test)]
        if let Some(t) = &mut self.curve_taps {
            t.push([tap_bass, tap_clip, drums[0] * DRUM_GAIN]);
        }
        let drums = drums.map(|x| DRUM_MAKEUP * drive(x * DRUM_GAIN, DRUM_DRIVE));
        let drums = self.drum_lpf.process(drums);
        // The snare's short room (M5).
        let x = self.room_bp[0].process(snare);
        let x = self.room_bp[1].process(x);
        let room = self.room.process([x, x]);
        // The 808 snare only: a kit's recordings have their own room.
        let wet = if sampled_kit { 0.0 } else { ROOM_WET };
        #[cfg(feature = "listening")]
        if LISTEN {
            self.listening.sends[1..].copy_from_slice(&[[echo_in; 2], plate_in, [x; 2]]);
            self.listening.returns = [
                tail,
                [echo; 2],
                rev.map(|v| v * send),
                room.map(|v| v * wet),
            ];
        }
        let drums = [drums[0] + wet * room[0], drums[1] + wet * room[1]];
        // Parallel crush, blended under the dry drums.
        let crush = self.params.drum_crush;
        let drums = if crush > 0.0 {
            let c = self.crush.process(drums);
            let c = self.crush_restore.process(drums, c);
            [drums[0] + crush * c[0], drums[1] + crush * c[1]]
        } else {
            drums
        };
        // The drums' envelope, for the noise bed's bloom.
        let d = 0.5 * (drums[0].abs() + drums[1].abs());
        let k = if d > self.bloom_env {
            self.bloom_k[0]
        } else {
            self.bloom_k[1]
        };
        self.bloom_env += k * (d - self.bloom_env);
        self.bloom_mean += (self.bloom_env - self.bloom_mean) / (2.0 * self.sr);
        let bass = self.dry_delay[0].process(bass);
        let drums = self.dry_delay[1].process(drums);
        lap!(5);
        let stems = Stems {
            music: [keys[0] + bass[0], keys[1] + bass[1]],
            drums,
        };
        let mut mix = [
            stems.music[0] + stems.drums[0],
            stems.music[1] + stems.drums[1],
        ];
        // Worn tape, then the tape stop (the noise bed below carries on).
        mix = self.wear.process(self.sr, self.track_frames, mix);
        mix = self.tape_stop.process(self.sr, mix);
        mix = self.lpf.process(mix);
        // The fade follows its target over about 50 ms (updates come every
        // 256 samples).
        self.fade += (self.fade_target - self.fade) / (0.05 * self.sr);
        // (In this order, so a gain of 1 changes nothing.)
        mix = mix.map(|x| x * MASTER * self.fade * self.switch_gain);

        lap!(7);
        // Vinyl and textures carry on through a track transition (outside
        // the fade), under a low-pass of their own at the track's ceiling
        // (the master filter's open value), so the noise stops where the
        // music does. A share of the bed blooms with each drum hit.
        let vin = self.vinyl.process(self.sr);
        self.ambience.shower_at(self.track_frames as f32 / self.sr);
        let amb = self.ambience.process(self.sr);
        let rise = (self.bloom_env / self.bloom_mean.max(1e-6)).min(3.0);
        let bloom = 1.0 - self.params.bloom + self.params.bloom * rise;
        let tex = 0.7 * self.tex_gain.one(self.params.texture_db, db_to_gain) * bloom;
        let bed = self
            .tex_lpf
            .process([(vin[0] + amb[0]) * tex, (vin[1] + amb[1]) * tex]);
        #[cfg(feature = "listening")]
        let bed = if self.mute_listening_bed {
            [0.0; 2]
        } else {
            bed
        };
        #[cfg(feature = "listening")]
        if LISTEN {
            self.listening.bed = bed;
        }
        lap!(6);
        // The glue on everything, the noise inside it.
        let [l, r] = self.glue.process([mix[0] + bed[0], mix[1] + bed[1]]);

        // Lows in mono: high-pass the side channel.
        let mid = 0.5 * (l + r);
        let side = self.side_hp[0].process(0.5 * (l - r) * self.track.side);
        let side = self.side_hp[1].process(side);

        // Output level per mood, gliding over ~2 s on a mood change, then a
        // limiter that only catches stray peaks.
        let target = self.level_gain.one(self.params.level_db, db_to_gain);
        self.out_gain += (target - self.out_gain) / (2.0 * self.sr);
        let g = self.out_gain;
        let out = self.limiter.process([(mid + side) * g, (mid - side) * g]);
        #[cfg(feature = "profile")]
        self.prof.lap(7, t);
        (out, stems)
    }

    fn update_filter(&mut self) {
        let sec = *self.section();
        // The inner groove: the ceiling falls and the drive rises over the
        // track.
        let progress = (self.bar as f32 / self.track.song.bars.max(1) as f32).min(1.0);
        // At most 15% of the ceiling, so dark tracks don't go dull.
        let drop = self.track.groove_drop_hz.min(0.15 * self.track.lpf_hz);
        let open = self.track.lpf_hz - drop * progress;
        self.tape.drive = self.track.tape_drive * (1.0 + INNER_GROOVE_DRIVE * progress);
        let closed = (open * 0.3).clamp(700.0_f32.min(open), open);
        let into =
            (self.bar.saturating_sub(sec.start)) as f32 + self.step as f32 / STEPS_PER_BAR as f32;
        // Fades, linear in dB over the section.
        let fade_db = match sec.part {
            Part::Intro => INTRO_DB * (1.0 - into / sec.bars as f32).clamp(0.0, 1.0),
            Part::Outro => OUTRO_DB * (into / sec.bars as f32).clamp(0.0, 1.0),
            _ => 0.0,
        };
        self.fade_target = db_to_gain(fade_db);
        let mut target = match sec.part {
            // The intro is filtered, and opens up over its last bar.
            Part::Intro => {
                let f = (into - (sec.bars - 1) as f32).clamp(0.0, 1.0);
                closed * (open / closed).powf(f)
            }
            // The outro closes over its length.
            Part::Outro => {
                let f = (into / sec.bars as f32).clamp(0.0, 1.0);
                open * (closed / open).powf(f)
            }
            // A filtered section (the bridge) stays half closed and opens
            // over its last bar.
            _ if sec.device == Device::Filtered => {
                let half = (open * closed).sqrt();
                let f = (into - (sec.bars - 1) as f32).clamp(0.0, 1.0);
                half * (open / half).powf(f)
            }
            _ => open,
        };
        if self.mark == Mark::Filter && self.step >= 8 {
            target = target.min(closed);
        }
        if self.bar == self.last_bar() && self.step >= 8 {
            target = target.min(900.0);
        }
        // Smooth in the log domain (~0.3 s time constant at 256-sample updates).
        let k = 1.0 - (-256.0 / (0.3 * self.sr)).exp();
        self.lpf_current =
            (self.lpf_current.ln() + k * (target.ln() - self.lpf_current.ln())).exp();
        self.lpf.set(self.sr, self.lpf_current, 0.8);
        // The noise bed's ceiling glides to the track's over ~2 s.
        let k = 1.0 - (-256.0 / (2.0 * self.sr)).exp();
        let t = self.track.lpf_hz.ln();
        self.tex_lpf_current =
            (self.tex_lpf_current.ln() + k * (t - self.tex_lpf_current.ln())).exp();
        self.tex_lpf.set(self.sr, self.tex_lpf_current, 0.707);
    }

    // ---------------------------------------------------------------- composer

    fn on_step(&mut self) {
        if self.step == 0 {
            self.on_bar();
            if self.sleep_track.is_some() {
                return;
            }
            if self.track.focus.is_none()
                && self.track.relax.is_none()
                && self.track.energize.is_none()
            {
                self.perf.bar();
                self.plan_bass_bar();
            }
        }
        let s = self.step;
        #[cfg(feature = "listening")]
        if s % (STEPS_PER_BAR / 2) == 0 && self.score.as_ref().is_some_and(|score| score.capturing)
        {
            self.trace_chord(s);
        }

        if let Some(seed) = self.track.energize {
            if s == 0 {
                self.play_energize_bar(seed);
            }
            self.finish_step();
            return;
        }

        if let Some((seed, transpose)) = self.track.relax {
            if s == 0 {
                self.play_relax_bar(seed, transpose);
            }
            self.finish_step();
            return;
        }

        if let Some(plan) = self.track.focus {
            self.play_focus_step(plan);
            self.finish_step();
            return;
        }

        if s % 2 == 0 {
            self.perf.step();
        }
        // The tempo: over the outro's last two bars (before the transition
        // bar) a slowing down, held through the transition.
        let bars = self.track.song.bars;
        let into = (self.bar + 3).saturating_sub(bars) as f32 * STEPS_PER_BAR as f32 + s as f32;
        let ritard = if self.bar + 3 >= bars && self.section().part == Part::Outro {
            let f = (into / (2 * STEPS_PER_BAR) as f32).min(1.0);
            1.0 - (1.0 - self.perf.ritard) * f
        } else {
            1.0
        };
        self.perf.tempo = ritard;
        let step_len = self.step_samples();
        // Swing: delay odd 16ths.
        let swing_delay = if s % 2 == 1 {
            ((self.track.swing - 0.5) * 2.0) as f64 * step_len
        } else {
            0.0
        };

        let is_transition_bar = self.bar == self.last_bar();
        let layers = self.layers();
        // The echo throw: the last half bar before a breakdown (M5).
        let sec = *self.section();
        let next = (sec.end() < self.track.song.bars).then(|| self.track.song.at(sec.end()).part);
        self.throw = s >= 8
            && self.bar + 1 == sec.end()
            && next == Some(Part::Breakdown)
            && layers.has(Layers::LEAD);
        // On some tracks the throw is held through the breakdown's first
        // bar, then let go to fade (Q6).
        if self.throw && self.echo_holds {
            self.hold_bar = Some(sec.end());
            // Once a track at most.
            self.echo_holds = false;
        }
        self.echo.hold = self.hold_bar == Some(self.bar);
        // A one-beat drop at the end of a section: the band stops for beat 4.
        let dropped = self.mark == Mark::Drop && s >= 12;

        if !dropped {
            if self.params.drums && !is_transition_bar {
                self.drums(s, layers);
                self.percussion_hits(s, layers);
            }
            if layers.has(Layers::BASS) {
                self.bass(s, layers, is_transition_bar);
            }
            self.chords(s, layers, swing_delay);
        }
        if !is_transition_bar && self.params.loops {
            self.loops(s);
        } else if !is_transition_bar {
            if layers.has(Layers::LEAD) || self.revealing() || self.slicing() {
                self.melody(s, swing_delay);
            }
            if layers.has(Layers::COUNTER) && !self.is_off(OFF_COUNTER) {
                self.counter(s, swing_delay);
            }
            if self.track.figure.is_some() {
                self.figure(s, layers, swing_delay);
            }
            if self.track.chop == Chop::Swell {
                self.swell(s);
            }
        }

        if self.work_arrival_active && sec.part == Part::Intro && !dropped && s % 4 == 2 {
            // Reduce the first bar's pulse, then let the existing kit take over.
            let velocity = if self.bar == sec.start { 0.16 } else { 0.25 };
            let voice_seed = self.voice_seed;
            self.voice_seed ^= 0xD36B_259C ^ u64::from(self.bar * 16 + s);
            self.hit(Bus::Drums, synth::shaker(), 1.0, velocity, 0, 0.1, 0.0);
            self.voice_seed = voice_seed;
        }

        self.finish_step();
    }

    fn finish_step(&mut self) {
        self.step += 1;
        if self.step == STEPS_PER_BAR {
            self.step = 0;
            self.bar += 1;
        }
    }

    #[cfg(feature = "listening")]
    fn trace_chord(&mut self, step: u32) {
        let chord = self.current_chord();
        let loop_bar = self.loop_bar();
        let loop_bars = self.loop_len();
        let section = self.track.song.index(self.bar) as u32;
        let lookahead = (LOOKAHEAD_MS * 0.001 * self.sr).round() as u64;
        if let Some(score) = &mut self.score {
            score.chord = Some((
                self.frames_played + lookahead,
                ScoreChord {
                    grid_frame: score.frame,
                    frame: 0,
                    track: self.track_count,
                    section,
                    bar: self.bar + 1,
                    loop_bar: loop_bar + 1,
                    loop_bars,
                    half: step / (STEPS_PER_BAR / 2) + 1,
                    root_pc: (self.track.key + chord.root).rem_euclid(12),
                    quality: chord.quality,
                },
            ));
        }
    }

    /// Called at the first step of every bar. `self.bar` is the bar about to play.
    fn on_bar(&mut self) {
        if self.bar >= self.track.song.bars {
            self.new_track();
        } else if (self.pending_mood.is_some() || self.skip || self.pending_seed.is_some())
            && self.switching.is_none()
            && self.bar < self.last_bar()
        {
            // Jump to the transition bar so a mood change, skip or new seed
            // happens within a bar.
            self.bar = self.last_bar();
        }
        self.mark = Mark::None;
        self.walk = None;
        if self.track.focus.is_some()
            || self.track.relax.is_some()
            || self.track.energize.is_some()
            || self.sleep_track.is_some()
        {
            return;
        }
        if self.bar == self.last_bar() && !self.tape_stop.is_stopping() {
            if let Some(s) = self.track.tape_stop_s {
                self.tape_stop.stop(self.sr, s);
            }
        }
        let sec = *self.section();
        // The last bar of a section (not of the track) marks the boundary:
        // with a fill, a one-beat drop or a filter dip.
        if self.bar + 1 != sec.end() || self.bar >= self.last_bar() {
            return;
        }
        let next = *self.track.song.at(sec.end());
        let r = self.rng.f32();
        self.mark = if self.params.drums && sec.layers.any(Layers::DRUMS) {
            if r < 0.45 {
                let f = self.rng.below(FILLS.len());
                if self.is_off(OFF_FILLS) {
                    Mark::None
                } else {
                    Mark::Fill(f)
                }
            } else if r < 0.7 {
                Mark::Drop
            } else {
                Mark::Filter
            }
        } else if r < 0.6 {
            Mark::Filter
        } else {
            Mark::None
        };
        if self.mark != Mark::Drop
            && sec.layers.has(Layers::BASS)
            && next.layers.has(Layers::BASS)
            && self.rng.chance(self.params.walk_ups)
        {
            let next_chord = self.chord_at(sec.end() as usize * 2);
            let target = bassline::root(self.track.key, next_chord);
            let kind = *self.rng.pick(&WalkUp::ALL);
            let scale = self.progression().scale;
            self.walk = Some(bassline::walk_up(kind, target, self.track.key, scale));
        }
    }

    /// Layers playing in the current section.
    fn layers(&self) -> Layers {
        let sec = self.section();
        let mut l = sec.layers;
        let into = self.bar.saturating_sub(sec.start);
        match sec.device {
            // The drums come back on the kick alone.
            Device::KickIn if into == 0 => l = Layers(l.0 & !(Layers::SNARE | Layers::HATS)),
            // A pedal bass under the whole breakdown, so its passes sound
            // the same (K3; it held the first half).
            Device::Pedal => l = Layers(l.0 | Layers::BASS),
            _ => {}
        }
        l
    }

    /// Comping style for the current section (section B may differ).
    fn comp_index(&self) -> usize {
        self.track.comp[usize::from(self.section().is_b())]
    }

    /// Half-bar slot of the track at this step.
    fn slot(&self) -> usize {
        (self.bar * 2 + u32::from(self.step >= STEPS_PER_BAR / 2)) as usize
    }

    fn current_chord(&self) -> theory::Chord {
        self.chord_at(self.slot())
    }

    /// True if a chord starts at step `s` of this bar.
    fn chord_starts(&self, s: u32) -> bool {
        s % (STEPS_PER_BAR / 2) == 0 && self.onset_at(self.slot())
    }

    /// A drum pattern tagged for the current mood (0 if none is).
    fn pick_groove(&mut self) -> usize {
        let bit = self.mood.bit();
        let n = PATTERNS.iter().filter(|p| p.moods & bit != 0).count();
        let k = self.rng.below(n);
        PATTERNS
            .iter()
            .enumerate()
            .filter(|(_, p)| p.moods & bit != 0)
            .nth(k)
            .map_or(0, |(i, _)| i)
    }

    /// A bass pattern tagged for the current mood.
    fn pick_bass_pattern(&mut self) -> usize {
        let bit = self.mood.bit();
        let n = bassline::PATTERNS
            .iter()
            .filter(|p| p.moods & bit != 0)
            .count();
        let k = self.rng.below(n);
        bassline::PATTERNS
            .iter()
            .enumerate()
            .filter(|(_, p)| p.moods & bit != 0)
            .nth(k)
            .map_or(0, |(i, _)| i)
    }

    /// The bass pattern of the current section.
    fn bass_pattern(&self) -> usize {
        self.track.bass[usize::from(self.section().is_b())]
    }

    /// The drum pattern of the current section.
    fn groove(&self) -> usize {
        self.track.drums[usize::from(self.section().is_b())]
    }

    /// A progression tagged for the mood `bit`, weighted by how much the
    /// mood leans to its mode (`theory::mode_weight`, C4).
    fn pick_progression(&mut self, bit: u8) -> usize {
        let tagged = || {
            PROGRESSIONS
                .iter()
                .enumerate()
                .filter(|(_, p)| p.moods & bit != 0)
        };
        let total: f32 = tagged().map(|(_, p)| theory::mode_weight(bit, p)).sum();
        let mut x = self.rng.f32() * total;
        let mut last = 0;
        for (i, p) in tagged() {
            x -= theory::mode_weight(bit, p);
            last = i;
            if x < 0.0 {
                return i;
            }
        }
        last
    }

    /// Delay (samples) and velocity of a pitched note: its swing, and
    /// random timing spread over `timing_ms`, centred on the grid. (It used
    /// to be `|jitter|`, so always late.)
    /// Delay (samples) and velocity of a pitched note of `role`: `offset_ms`
    /// off its step plus the band's drift, with random timing spread over
    /// `timing_ms` and centred on the grid.
    fn played(
        &mut self,
        role: Role,
        base_delay: f64,
        offset_ms: f32,
        vel: f32,
        timing_ms: f32,
    ) -> (i64, f32) {
        let r = role as usize;
        let on = if self.is_off(OFF_DRIFT) { 0.0 } else { 1.0 };
        let ms = offset_ms + on * self.perf.drift_ms[r];
        let vel = vel + on * self.perf.drift_vel[r];
        self.perform(base_delay, ms, timing_ms * 0.5, vel, 0.06)
    }

    /// Delay (samples) and velocity of a note `grid` samples after its
    /// step, `offset_ms` off it, with random timing of ± `jitter_ms` and
    /// velocity of ± `vel_var`. Always two draws from the main stream, so
    /// changing the feel never changes what is composed after it.
    fn perform(
        &mut self,
        grid: f64,
        offset_ms: f32,
        jitter_ms: f32,
        vel: f32,
        vel_var: f32,
    ) -> (i64, f32) {
        let jitter = self.perf.rng.bipolar() * jitter_ms;
        let ms = LOOKAHEAD_MS + offset_ms + jitter;
        let d = (grid as f32 + ms * 0.001 * self.sr).max(0.0) as i64;
        let v = (vel + self.perf.rng.bipolar() * vel_var).clamp(0.05, 1.0);
        (d, v)
    }

    /// Delay and velocity of a bass note: on the kick's straight grid, the
    /// track's few ms behind it.
    fn bass_time(&mut self, vel: f32) -> (i64, f32) {
        let r = Role::Bass as usize;
        let on = if self.is_off(OFF_DRIFT) { 0.0 } else { 1.0 };
        let lag = self.track.feel.bass_ms + on * self.perf.drift_ms[r];
        let vel = vel + on * self.perf.drift_vel[r];
        self.perform(0.0, lag, DRUM_JITTER_MS, vel, 0.06)
    }

    /// Play a note on the track's instrument for `role`.
    fn play(&mut self, role: Role, note: f32, vel: f32, delay: i64, gate_s: f32, pan: f32) {
        #[cfg(test)]
        self.play_log
            .push((role, self.bar, self.step, note.round() as i32, vel));
        #[cfg(test)]
        if role == Role::Bass {
            self.bass_log
                .push((self.bar, self.step, note.round() as i32));
        }
        let patch = self.track.patch[role as usize];
        let kind = if role == Role::Pad {
            // Pad oscillators run free from phases set per note and loop
            // bar: stacked notes don't phase-lock, and every pass of the
            // loop sounds the same.
            let seed =
                (note.to_bits() as u64) << 20 ^ (self.loop_bar() as u64) << 8 ^ self.track_count;
            Kind::from_patch(&patch, &mut Rng::new(seed))
        } else {
            // Drawn even when a sample plays the note, so the random
            // stream is the same either way; from the performance stream
            // (C1), so the composition doesn't depend on how many notes
            // play.
            Kind::from_patch(&patch, &mut self.perf.rng)
        };
        let bus = match role {
            Role::Keys => Bus::Keys,
            Role::Pad => Bus::Pad,
            Role::Lead => Bus::Lead,
            Role::Counter => Bus::Counter,
            Role::Bass => Bus::Bass,
        };
        let up = if role == Role::Keys {
            self.keys_resample() as f32
        } else {
            0.0
        };
        let sampled = self.sampled(role).and_then(|i| {
            let (buf, shift) = self.bank.pick_note_from(i, note + up, note, vel)?;
            // A little drift per note, from the voice counter: no random
            // stream is touched.
            let drift = (hash01(self.voice_seed ^ 0x5A17) * 2.0 - 1.0) * SAMPLE_DRIFT_CENTS / 100.0;
            #[cfg(feature = "listening")]
            let drift = if self.movement.enabled(PitchSource::SampleDrift) {
                drift
            } else {
                0.0
            };

            let b = &self.bank.buffers[buf];
            let release = self.bank.instrument(i).release_s;
            let kind = Kind::recorded_note(buf, b.rate, self.sr, shift + drift, release);
            Some((kind, b.gain))
        });
        let (kind, gain) = sampled.unwrap_or((kind, patch.gain));
        // Vibrato on sustained lead voices (the flute has its own).
        let vibrato = matches!(role, Role::Lead | Role::Counter)
            && matches!(kind, Kind::Organ { .. })
            && gate_s > VIB_MIN_S;
        self.spawn(kind, bus, gain, note, vel, delay, gate_s, pan);
        #[cfg(feature = "listening")]
        if self.score.as_ref().is_some_and(|score| score.capturing) {
            if let Some((instrument, (zone, _))) = self.sampled(role).and_then(|instrument| {
                self.bank
                    .probe_note(instrument, note + up, vel)
                    .map(|p| (instrument, p))
            }) {
                let selected = &self.bank.zones(instrument)[zone];
                if let Some(score) = &mut self.score {
                    score.push(ScoreEvent::Sample(ScoreSample {
                        id: score.next_id - 1,
                        instrument,
                        zone,
                        buffer: selected.buffer,
                        root: selected.root,
                        source_key: note + up,
                        shift: note - selected.root,
                        nominal_step: Kind::recorded_step(
                            self.bank.buffers[selected.buffer].rate,
                            self.sr,
                            note - selected.root,
                        ),
                    }));
                }
            }
        }

        // Every note a little off, and a little brighter or darker (P2).
        let on = if self.is_off(OFF_DETUNE) { 0.0 } else { 1.0 };
        let detune = on * DETUNE_CENTS * self.perf.detune.sample().clamp(-1.0, 1.0);
        #[cfg(feature = "listening")]
        let detune = match self.movement {
            Movement::CoherentDetune => DETUNE_CENTS,
            m if m.enabled(PitchSource::Detune) => detune,
            _ => 0.0,
        };
        let bright = 1.0 + on * CUTOFF_VAR * self.perf.cutoff.sample().clamp(-1.0, 1.0);
        if let Some(v) = self.voices.last_mut() {
            v.set_detune(detune);
        }
        if vibrato {
            let a = &mut self.perf.art;
            let (cents, hz, after) = (
                a.range(VIB_CENTS.0, VIB_CENTS.1),
                a.range(VIB_HZ.0, VIB_HZ.1),
                a.range(VIB_DELAY_S.0, VIB_DELAY_S.1),
            );
            #[cfg(feature = "listening")]
            let cents = if self.movement.enabled(PitchSource::Vibrato) {
                cents
            } else {
                0.0
            };
            if let Some(v) = self.voices.last_mut() {
                v.set_vibrato(cents, hz, after);
            }
        }
        // Its own brightness: from the velocity, closing as it rings
        // (pads hold theirs).
        if let Some(i) = TONE_ROLES.iter().position(|&r| r == role) {
            let hz = self.track.tone_hz[i]
                * TONE_OVER
                * 2f32.powf(TONE_VEL_OCTAVES * (vel - 1.0))
                * bright;
            let close = if role == Role::Pad { 0.0 } else { TONE_CLOSE };
            if let Some(v) = self.voices.last_mut() {
                v.set_tone(hz, close);
            }
        }
    }

    /// Play a drum hit on `bus` (the drums, or the snare's).
    #[allow(clippy::too_many_arguments)]
    fn hit(
        &mut self,
        bus: Bus,
        kind: Kind,
        gain: f32,
        vel: f32,
        delay: i64,
        gate_s: f32,
        pan: f32,
    ) {
        self.spawn(kind, bus, gain, 0.0, vel, delay, gate_s, pan);
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn(
        &mut self,
        kind: Kind,
        bus: Bus,
        gain: f32,
        note: f32,
        vel: f32,
        delay: i64,
        gate_s: f32,
        pan: f32,
    ) {
        if self.voices.len() >= MAX_VOICES {
            // Steal the oldest voice rather than allocate on the audio thread.
            let level = self.voices[0].level();
            self.stolen.count += 1;
            self.stolen.loudest = self.stolen.loudest.max(level);
            #[cfg(feature = "listening")]
            if let (Some(score), Some(voice)) = (&mut self.score, &mut self.voices[0].score) {
                voice.flush(score);
            }
            self.voices.remove(0);
        }
        self.voice_seed = self.voice_seed.wrapping_add(0x9E37_79B9);
        let gate = (gate_s * self.sr) as i64;
        #[cfg(feature = "listening")]
        let (kind, gain) = match (&kind, bus, &mut self.flute_study) {
            (Kind::Flute { p, .. }, Bus::Lead, Some(study)) => {
                use crate::synth::FluteArticulation;
                let onset = self.frames_played + delay.max(0) as u64;
                let gap = (FluteArticulation::CONNECT_S * self.sr) as u64;
                let connected = study
                    .previous_gate_end
                    .is_some_and(|(track, end)| track == self.track_count && onset <= end + gap);
                study.previous_gate_end = Some((self.track_count, onset + gate.max(0) as u64));
                study.attacks[usize::from(connected)] += 1;
                (
                    Kind::ArticulatedFlute(FluteArticulation::new(
                        self.sr,
                        note,
                        connected,
                        p.vib_hz,
                        p.vib_depth,
                    )),
                    gain * study.gain,
                )
            }
            _ => (kind, gain),
        };
        // What was decided, to a resolution far finer than anyone hears
        // (a cent, a thousandth), so rounding between targets doesn't count.
        let q = |x: f32, k: f32| (x * k).round() as i64 as u64;
        for word in [
            self.track_count,
            self.frames_played,
            self.voice_seed,
            bus as u64,
            q(note, 100.0),
            q(vel, 1000.0),
            q(gain, 1000.0),
            q(pan, 1000.0),
            delay as u64,
            gate as u64,
        ] {
            for b in word.to_le_bytes() {
                self.note_hash = (self.note_hash ^ u64::from(b)).wrapping_mul(FNV_PRIME);
            }
        }
        let rests = self.params.alternate_hook_rests;
        #[cfg(feature = "listening")]
        let rests = if self.mood == Mood::Work {
            self.sparse_work_hook.unwrap_or(rests)
        } else {
            rests
        };
        let muted = rests && bus == Bus::Lead && {
            let section = self.section();
            matches!(section.part, Part::Hook | Part::Return)
                && (self.bar - section.start) as usize / self.loop_len() % 2 == 1
        };
        // The silent voice has the same lifetime and seed as its old
        // counterpart. Earlier voices and effect tails keep playing.
        self.voices.push(Voice::new(
            kind,
            bus,
            midi_to_hz(note),
            vel,
            delay,
            gate,
            pan,
            if muted { 0.0 } else { gain },
            self.voice_seed,
        ));
        #[cfg(feature = "listening")]
        if !matches!(bus, Bus::Drums | Bus::Snare) {
            let voice = self.voices.last_mut().expect("just spawned");
            if self.movement == Movement::CoherentDetune {
                voice.set_detune(DETUNE_CENTS);
            }
            if let Some(score) = self.score.as_mut().filter(|score| score.capturing) {
                let id = score.next_id;
                score.next_id += 1;
                voice.score = Some(ScoreVoice::new(id));
                score.push(ScoreEvent::Note(ScoreNote {
                    id,
                    frame: score.frame,
                    track: self.track_count,
                    bar: self.bar + 1,
                    step: self.step,
                    bus,
                    midi: note,
                    velocity: vel,
                    delay,
                    gate,
                    muted,
                }));
            }
        }
    }

    fn drums(&mut self, s: u32, layers: Layers) {
        let mut feel = self.track.feel;
        if self.groove_force == Some(false) {
            feel.groove = None;
        }
        let step_len = self.step_samples();
        let pattern = &PATTERNS[self.groove()];
        let b = usize::from(self.section().is_b());
        // Bars count from the section's start, so the two-bar groove lines
        // up with the loop.
        let bar = self.bar - self.section().start;
        let pos = (bar % 2) * 16 + s;
        for lane in Lane::KIT {
            let layer = match lane {
                Lane::Kick => Layers::KICK,
                Lane::Snare | Lane::Rim => Layers::SNARE,
                _ => Layers::HATS,
            };
            if !layers.has(layer) {
                continue;
            }
            let fill = match self.mark {
                Mark::Fill(f) if lane == Lane::Snare && s >= 8 => Some(FILLS[f]),
                _ => None,
            };
            let h = if let Some(text) = fill {
                // Fills keep their chance hits: they mark a moment.
                let Some(h) = drums::hit(text, bar, s) else {
                    continue;
                };
                if h.chance < 1.0 && !self.rng.chance(h.chance) {
                    continue;
                }
                h
            } else {
                let Some(h) = drums::hit(pattern.lanes[lane as usize], bar, s) else {
                    continue;
                };
                if self.track.keep[b][lane as usize] >> pos & 1 == 0 {
                    continue;
                }
                h
            };
            // (sound, level, gate in s, pan)
            let (kind, level, gate, pan) = match lane {
                Lane::Kick => (synth::kick(&self.track.kit), 0.95, 0.5, 0.0),
                Lane::Snare => (synth::snare(&self.track.kit), 0.55, 0.3, 0.05),
                Lane::Rim => (synth::rim(), 0.5, 0.1, 0.12),
                Lane::Hat => (synth::hat(&self.track.kit), 0.32, 0.1, self.track.hat_pan),
                Lane::OpenHat => (
                    synth::open_hat(&self.track.kit),
                    0.3,
                    1.0,
                    self.track.hat_pan * 0.8,
                ),
                Lane::Shaker => (synth::shaker(), 0.3, 0.1, -self.track.hat_pan),
                Lane::Tambourine | Lane::Conga | Lane::Tumba => continue,
            };
            // The track's feel: fixed timing per instrument, and the
            // pattern's velocity shaped by the lane's accents.
            let (swing, offset_ms) = feel.timing(lane, s);
            let vel = h.vel.min(feel.velocity(lane, s));
            let grid = swing as f64 * step_len;
            let (d, v) = self.perform(grid, offset_ms, DRUM_JITTER_MS, level * vel, 0.04);
            #[cfg(test)]
            self.hit_log.push((lane, self.bar, s, d, v / level));
            if lane == Lane::Hat {
                // A closed hat chokes a ringing open hat.
                for voice in &mut self.voices {
                    if matches!(
                        voice.kind,
                        Kind::Hat { open: true, .. } | Kind::Sample { open: true, .. }
                    ) {
                        voice.choke(d);
                    }
                }
            }
            // A sampled kit plays the lane if it has it.
            let sampled = self.sample_kit().and_then(|k| {
                let buf = self.bank.pick(k, lane, vel)?;
                let b = &self.bank.buffers[buf];
                let step = b.rate as f64 / self.sr as f64 * self.track.kit_pitch as f64;
                let open = lane == Lane::OpenHat;
                // A recording plays out to its own end: its decay is
                // part of the drum. Only a closed hat chokes an open one.
                let len_s = b.data.len() as f32 / (b.rate * self.track.kit_pitch);
                Some((
                    Kind::Sample {
                        buf,
                        pos: 0.0,
                        step,
                        open,
                        release: DRUM_SAMPLE_RELEASE_S,
                    },
                    b.gain,
                    len_s,
                ))
            });
            let is_sampled = sampled.is_some();
            let (kind, gain, gate) = sampled.unwrap_or((kind, 1.0, gate));
            // Snare and rim also go to the room.
            let bus = if matches!(lane, Lane::Snare | Lane::Rim) {
                Bus::Snare
            } else {
                Bus::Drums
            };
            self.hit(bus, kind, gain, v, d, gate, pan);
            if matches!(lane, Lane::Hat | Lane::OpenHat) && !is_sampled {
                // Synthesized hats: darker when soft (a kit's recordings
                // have soft and hard layers of their own).
                let (soft, hard) = HAT_TONE_HZ;
                let hz = soft * (hard / soft).powf(vel.clamp(0.0, 1.0));
                if let Some(voice) = self.voices.last_mut() {
                    voice.set_tone(hz, 0.0);
                }
            }
            if lane == Lane::Kick {
                // Duck when the kick sounds, not on the grid.
                self.duck.trigger_in(d.max(0) as u32);
            }
        }
    }

    /// The track's hand-percussion part on 16th `s`, where the hats play
    /// (and in B sections only, if it waits for them). Its timing jitter
    /// is hashed from the hit, so it takes nothing from the random streams
    /// and every other part plays as without it.
    fn percussion_hits(&mut self, s: u32, layers: Layers) {
        let Some((part, b_only)) = self.perc_part() else {
            return;
        };
        if self.is_off(OFF_PERC) {
            return;
        }
        if !layers.has(Layers::HATS)
            || (b_only && (!self.section().is_b() || self.is_off(OFF_PERC_B)))
        {
            return;
        }
        let mut feel = self.track.feel;
        if self.groove_force == Some(false) {
            feel.groove = None;
        }
        let step_len = self.step_samples();
        let bar = self.bar - self.section().start;
        for (j, lane) in Lane::PERC.into_iter().enumerate() {
            let Some(h) = drums::hit(PERCUSSION[part].lanes[j], bar, s) else {
                continue;
            };
            // (sound, level, gate in s, pan): the tambourine on the
            // shaker's side, the congas spread across the middle.
            let pan = self.track.hat_pan;
            let (kind, level, gate, pan) = match lane {
                Lane::Tambourine => (synth::tambourine(), 0.24, 0.1, -pan * 0.9),
                Lane::Conga => (synth::conga(synth::CONGA), 0.36, 0.3, pan * 0.8),
                _ => (synth::conga(synth::TUMBA), 0.4, 0.3, -pan * 0.5),
            };
            let (swing, offset_ms) = feel.timing(lane, s);
            let vel = h.vel.min(feel.velocity(lane, s));
            let key = self.seed
                ^ (self.track_count + 1).wrapping_mul(0x94D0_49BB_1331_11EB)
                ^ ((self.bar as u64) << 16 | (s as u64) << 4 | j as u64);
            let jitter = (hash01(key) * 2.0 - 1.0) * DRUM_JITTER_MS;
            let vary = (hash01(key ^ 0xA076_1D64_78BD_642F) * 2.0 - 1.0) * 0.04;
            let ms = LOOKAHEAD_MS + offset_ms + jitter;
            let d = ((swing as f64 * step_len) as f32 + ms * 0.001 * self.sr).max(0.0) as i64;
            let v = (level * vel + vary).clamp(0.05, 1.0);
            #[cfg(test)]
            self.hit_log.push((lane, self.bar, s, d, v / level));
            // The recording if any kit brought one, whichever kit plays.
            let sampled = self.bank.kit_with(lane).and_then(|k| {
                let buf = self.bank.pick(k, lane, vel)?;
                let b = &self.bank.buffers[buf];
                let step = b.rate as f64 / self.sr as f64 * self.track.kit_pitch as f64;
                let len_s = b.data.len() as f32 / (b.rate * self.track.kit_pitch);
                Some((
                    Kind::Sample {
                        buf,
                        pos: 0.0,
                        step,
                        open: false,
                        release: DRUM_SAMPLE_RELEASE_S,
                    },
                    b.gain,
                    len_s,
                ))
            });
            let (kind, gain, gate) = sampled.unwrap_or((kind, 1.0, gate));
            self.hit(Bus::Drums, kind, gain, v, d, gate, pan);
        }
    }

    fn bass(&mut self, s: u32, layers: Layers, transition: bool) {
        let key = self.track.key;
        let chord = self.current_chord();
        let beat = 60.0 / self.track.bpm;
        let step_s = beat / 4.0;
        let chord_start = self.chord_starts(s);
        // Under sleep's loops: a sine an octave under the root, held for the
        // chord and faded in (C5).
        if self.params.loops {
            if chord_start {
                let (_, slots) = self.span_at(self.slot());
                let len = (slots as f32 * 8.0 * step_s).min(32.0 * step_s);
                let mut n = bassline::root(key, chord);
                while n > SUB_RANGE.1 {
                    n -= 12;
                }
                while n < SUB_RANGE.0 {
                    n += 12;
                }
                let (d, v) = self.bass_time(SUB_VEL);
                self.play(Role::Bass, n as f32, v, d, len, 0.0);
                if let Some(voice) = self.voices.last_mut() {
                    voice.set_attack(self.sr, SUB_ATTACK_S);
                }
            }
            return;
        }
        // The ostinato's bass doubling: four bars on the cell, an octave
        // or two under the keys (C6).
        if let Some(o) = self.track.ostinato {
            let doubling = o.bass.is_some_and(|(a, b)| (a..b).contains(&self.bar));
            if doubling && !transition && self.ostinato_plays() {
                if s % 2 == 0 {
                    let style = self.keys_style(layers);
                    let voicing = voicing::voice(
                        key,
                        chord,
                        style,
                        &self.keys_voicing,
                        style.keys_register(),
                    );
                    let pos = self.ostinato_pos(o, s);
                    let mut n = ostinato_note(o, pos, &voicing);
                    while n > OSTINATO_BASS.1 {
                        n -= 12;
                    }
                    while n < OSTINATO_BASS.0 {
                        n += 12;
                    }
                    let (d, v) = self.bass_time(if pos == 0 { 0.66 } else { 0.56 });
                    self.play(Role::Bass, n as f32, v, d, step_s * 1.8, 0.0);
                }
                return;
            }
        }
        // One bar in eight the bass follows the hook's long notes a tenth
        // below (C2).
        if !transition
            && layers.has(Layers::LEAD)
            && self
                .track
                .hook
                .tenth_bar
                .is_some_and(|t| t as usize % self.loop_len() == self.loop_bar())
        {
            let line = *self
                .track
                .hook
                .line((self.bar / 4) as usize, self.loop_bar());
            let long: Option<i32> = line
                .notes()
                .iter()
                .find(|n| n.0 as u32 == s && n.2 >= 4)
                .map(|n| n.1);
            if let Some(n) = long {
                let scale = PROGRESSIONS[self.track.harmony[0].progression].scale;
                let sc = theory::chord_scale(chord, scale);
                let mut t =
                    theory::scale_walk(theory::snap_to_scale(n, key, sc.pcs()), key, sc.pcs(), -9);
                while t > 50 {
                    t -= 12;
                }
                while t < 28 {
                    t += 12;
                }
                let (d, v) = self.bass_time(0.62);
                let len = line
                    .notes()
                    .iter()
                    .find(|x| x.0 as u32 == s)
                    .map_or(4, |x| x.2);
                self.play(Role::Bass, t as f32, v, d, step_s * len as f32 * 0.95, 0.0);
                return;
            }
            if line.notes().iter().any(|x| x.2 >= 4) && s != 0 {
                // The tenths take the bar; the root still opens it.
                return;
            }
        }
        // A pedal: the tonic held through each bar.
        if self.section().device == Device::Pedal {
            if s == 0 {
                let (d, v) = self.bass_time(0.6);
                let root = bassline::root(key, theory::Chord { root: 0, ..chord }) as f32;
                self.play(Role::Bass, root, v, d, beat * 3.9, 0.0);
            }
            return;
        }
        if transition {
            if chord_start {
                let (d, v) = self.bass_time(0.75);
                let root = bassline::root(key, chord) as f32;
                self.play(Role::Bass, root, v, d, beat * 3.5, 0.0);
            }
            return;
        }
        // A walk-up into the next section takes over its steps.
        if let Some(walk) = self.walk {
            if let Some(&(_, n)) = walk.iter().find(|&&(st, _)| st == s) {
                let (d, v) = self.bass_time(0.58);
                self.play(Role::Bass, n as f32, v, d, step_s * 1.8, 0.0);
                return;
            }
        }
        let grooving = layers.has(Layers::KICK);
        if chord_start && std::mem::take(&mut self.bass_anticipated) && grooving {
            // The root came early and is still ringing.
            return;
        }
        if chord_start {
            // Without the beat, roots ring for the chord (up to a bar).
            let len = if grooving {
                self.bass_room(s) as f32 * step_s * 0.92
            } else {
                let (_, slots) = self.span_at(self.slot());
                (slots as f32 * 8.0 * step_s).min(16.0 * step_s) * 0.95
            };
            // Long notes sustain more low end: play them softer so the mix
            // keeps its balance.
            let vel = if len > 6.0 * step_s { 0.6 } else { 0.75 };
            let (d, v) = self.bass_time(vel);
            let root = bassline::root(key, chord) as f32;
            self.play(Role::Bass, root, v, d, len, 0.0);
            self.bass_slide();
            return;
        }
        // No pattern notes during a walk-up, nor without the beat.
        if !grooving || (self.walk.is_some() && s >= 10) {
            return;
        }
        let sym = self.bass_bar[s as usize];
        // The next root, if the chord changes within a beat.
        let next_slot = self.slot() + 1;
        let pos = self.bar as usize * 16 + s as usize;
        let to_change = next_slot * 8 - pos;
        let next = (self.onset_at(next_slot) && to_change <= 4)
            .then(|| bassline::root(key, self.chord_at(next_slot)));
        // An anticipation only when the change is an 8th or less away.
        if sym == b'>' && next.is_some() && to_change <= 2 {
            let (d, v) = self.bass_time(0.62);
            let n = next.unwrap_or_default() as f32;
            self.play(Role::Bass, n, v, d, (to_change as f32 + 3.0) * step_s, 0.0);
            self.bass_anticipated = true;
            return;
        }
        let walked = (sym == b'w').then(|| {
            let scale = self.progression().scale;
            let pcs = theory::chord_scale(chord, scale);
            let r = bassline::root(key, chord);
            theory::scale_walk(r, key, pcs.pcs(), 1)
        });
        let touched = match walked {
            Some(n) => Some((n, Touch::Normal)),
            None => bassline::note(sym, key, chord, next, self.track.approach),
        };
        let Some((note, touch)) = touched else {
            // A ghost note on the 16th before beat 3, on some bars (P2).
            if s == 7 && self.perf.ghost_bar && self.walk.is_none() {
                let (d, v) = self.bass_time(BASS_GHOST_VEL);
                let root = bassline::root(key, chord) as f32;
                self.play(Role::Bass, root, v, d, BASS_GHOST_S, 0.0);
            }
            return;
        };
        let (vel, len) = match touch {
            Touch::Ghost => (0.3, 1.0),
            Touch::Dead => (DEAD_VEL, DEAD_STEPS),
            Touch::Pop => (POP_VEL, POP_STEPS),
            Touch::Normal => {
                let room = self.bass_room(s) as f32;
                // Before a rest, half the room; else most of it. With the
                // kick, short and punchy like the kick (B2).
                let len = room * if room > 4.0 { 0.5 } else { self.perf.bass_len };
                let len = if self.bass_lock == Lock::Kick {
                    len.min(KICK_BASS_STEPS)
                } else {
                    len
                };
                (if room > 6.0 { 0.5 } else { 0.6 }, len)
            }
        };
        let (d, v) = self.bass_time(vel);
        self.play(Role::Bass, note as f32, v, d, len * step_s, 0.0);
        if touch == Touch::Normal {
            self.bass_slide();
        }
    }

    /// About one bass note in eight slides up from a semitone below (P2);
    /// called right after the note is played.
    fn bass_slide(&mut self) {
        let a = &mut self.perf.art;
        let slide = a.chance(BASS_SLIDE);
        let ms = a.range(BASS_SLIDE_MS.0, BASS_SLIDE_MS.1);
        #[cfg(feature = "listening")]
        let slide = slide && self.movement.enabled(PitchSource::BassSlide);
        if slide {
            if let Some(v) = self.voices.last_mut() {
                v.set_bend(-100.0, ms * 0.001);
            }
        }
    }

    /// Steps until the bass's next note in this bar (pattern, chord change
    /// or walk-up), so each note rings into the next one.
    fn bass_room(&self, s: u32) -> u32 {
        let pattern = &self.bass_bar;
        let half = STEPS_PER_BAR / 2;
        let mut t = s + 1;
        while t < STEPS_PER_BAR {
            let walk = self.walk.is_some_and(|w| w.iter().any(|&(st, _)| st == t));
            let change = t == half && self.onset_at(self.bar as usize * 2 + 1);
            if pattern[t as usize] != b'.' || walk || change {
                break;
            }
            t += 1;
        }
        t - s
    }

    /// The voicing of `chord` for the keys (`part` 0) or the pad (1) in
    /// this half bar of the loop: the section's first pass voices it
    /// (`voice`), later passes play that again (K3).
    fn voiced(
        &mut self,
        part: usize,
        chord: theory::Chord,
        voice: impl FnOnce(theory::Chord) -> Voicing,
    ) -> Voicing {
        let sec = self.section().start;
        if self.voiced_sec != sec {
            self.voiced = [[None; 2]; 2 * MAX_LOOP_BARS];
            self.voiced_sec = sec;
        }
        let half = u32::from(self.step >= STEPS_PER_BAR / 2) as usize;
        let slot = (self.loop_bar() * 2 + half).min(2 * MAX_LOOP_BARS - 1);
        match self.voiced[slot][part] {
            Some((c, v)) if c == chord => v,
            _ => {
                let v = voice(chord);
                self.voiced[slot][part] = Some((chord, v));
                v
            }
        }
    }

    fn chords(&mut self, s: u32, layers: Layers, swing: f64) {
        let chord_start = self.chord_starts(s);
        let chord = self.current_chord();
        let bar_s = 4.0 * 60.0 / self.track.bpm;
        let step_s = bar_s / STEPS_PER_BAR as f32;
        // Where the current chord started, and how long it lasts.
        let (start, len) = self.span_at(self.slot());
        let chord_s = len as f32 * bar_s / 2.0;

        self.freeze.target = if self.freeze_on && layers.has(Layers::PAD) {
            FREEZE_LEVEL * self.params.pad
        } else {
            0.0
        };
        if chord_start && layers.has(Layers::PAD) && self.params.pad > 0.0 {
            let pad_gate = chord_s;
            let (key, prev) = (self.track.key, self.pad_voicing);
            let voicing = self.voiced(1, chord, |c| {
                voicing::voice(key, c, Style::Spread, &prev, PAD_REGISTER)
            });
            self.pad_voicing = voicing;
            for &n in voicing.notes() {
                let vel = 0.1 * self.params.pad;
                self.play(Role::Pad, n as f32, vel, 0, pad_gate, 0.0);
            }
        }
        // Sleep's loops take the keys' place (C5).
        if !layers.has(Layers::KEYS) || self.params.loops {
            return;
        }

        let style = self.keys_style(layers);
        let register = style.keys_register();
        let (key, prev) = (self.track.key, self.keys_voicing);
        let voicing = self.voiced(0, chord, |c| voicing::voice(key, c, style, &prev, register));
        self.keys_voicing = voicing;
        if let Some(o) = self.track.ostinato.filter(|_| self.ostinato_plays()) {
            self.ostinato(o, s, voicing, chord_start, chord_s, swing);
            return;
        }
        match COMPS[self.comp_index()].comp {
            Comp::Hold => {
                if chord_start {
                    // The pedal comes up just after the next chord.
                    let gate = chord_s + self.perf.pedal_lag_s;
                    self.strum(voicing, Pick::All, 0.32, gate, swing);
                } else if s == 10
                    && layers.has(Layers::KICK)
                    && self.track.restab >> self.loop_bar() & 1 == 1
                {
                    self.strum(voicing, Pick::All, 0.22, bar_s * 0.35, swing);
                }
            }
            Comp::Rhythm(hits) => {
                for hit in hits.iter().filter(|h| h.step == s) {
                    // Stabs (shorter than a beat) last a share of the gap
                    // to the next hit, at most a beat.
                    let len = if hit.len < 4.0 {
                        let next = hits
                            .iter()
                            .map(|h| (h.step + STEPS_PER_BAR - s - 1) % STEPS_PER_BAR + 1)
                            .min()
                            .unwrap_or(STEPS_PER_BAR);
                        (next as f32 * self.perf.stab).min(4.0)
                    } else {
                        hit.len
                    };
                    self.strum(voicing, hit.pick, hit.vel, len * step_s, swing);
                }
                // A chord that changes mid-bar where the pattern has no hit
                // still gets voiced, softly.
                if chord_start && s != 0 && !hits.iter().any(|h| h.step == s) {
                    self.strum(voicing, Pick::All, 0.24, 4.0 * step_s, swing);
                }
            }
            Comp::Arp { every, updown } => {
                if s % every != 0 {
                    return;
                }
                let notes = voicing.notes();
                // Restart the pattern on every chord change.
                let into =
                    (self.slot() - start) as u32 * STEPS_PER_BAR / 2 + s % (STEPS_PER_BAR / 2);
                let pos = into / every;
                let i = arrange::arp_index(pos, notes.len(), updown);
                let accent = if s % 8 == 0 { 0.27 } else { 0.22 };
                let (d, v) = self.played(Role::Keys, swing, 0.0, accent, 4.0);
                let pan = keys_pan(notes[i], i, notes.len());
                let gate = every as f32 * step_s * 1.8;
                self.play(Role::Keys, notes[i] as f32, v, d, gate, pan);
            }
        }
    }

    /// Play some notes of a voicing as a pianist voices a chord: the top
    /// note loudest and a little ahead, the lowest a little louder, the
    /// inner voices spread; rolled low to high, slowly at a phrase start or
    /// after a rest and tightly elsewhere. A guitar alternates down- and
    /// up-strokes (up: high to low, softer, without the lowest string).
    fn strum(&mut self, voicing: Voicing, pick: Pick, vel: f32, gate: f32, swing: f64) {
        let notes = match pick {
            Pick::All => voicing.notes(),
            Pick::Bottom => &voicing.notes()[..1],
            Pick::Upper => &voicing.notes()[1..],
        };
        // Drawn from the main stream as before, so the music stays put; it
        // now sets where in its range the roll falls.
        let roll = (self.rng.range(4.0, 14.0) - 4.0) / 10.0;
        let rest =
            (self.frame.saturating_sub(self.perf.last_chord)) as f64 > 8.0 * self.step_samples();
        self.perf.last_chord = self.frame;
        let phrase_start = (self.step == 0 && self.loop_bar() % 4 == 0) || rest;
        let roll_ms = ROLL_MS.0 + roll * (ROLL_MS.1 - ROLL_MS.0);
        let roll_ms = if phrase_start {
            roll_ms
        } else {
            roll_ms * ROLL_TIGHT
        };
        let guitar = matches!(self.track.inst[Role::Keys as usize], Inst::MutedGuitar);
        // Down on the 8ths of the beat, up on the 8ths between, as a
        // strumming hand moves, so each pass strums the same (K3).
        let up = guitar && (self.step / 2) % 2 == 1 && notes.len() > 2;
        let (vel, first) = if up {
            (vel * UPSTROKE_VEL, 1)
        } else {
            (vel, 0)
        };
        let top = notes.len() - 1;
        let several = notes.len() > 1;
        let anticipate = self.step == 0 && several && self.perf.rng.chance(ANTICIPATE);
        let early_bass = self.perf.rng.range(ANTICIPATE_MS.0, ANTICIPATE_MS.1);
        for k in 0..notes.len() - first {
            // Which note of the voicing, and its place in the roll: a slow
            // roll climbs to the top note; otherwise the top note leads and
            // the rest follow it.
            let i = if up { top - k } else { k + first };
            let place = if phrase_start || !several || up {
                k
            } else if i == top {
                0
            } else {
                k + 1
            };
            let (mul, ms) = if several && i == top {
                (self.perf.top_vel, -self.perf.top_early_ms)
            } else if several && i == 0 {
                (BOTTOM_VEL, if anticipate { -early_bass } else { 0.0 })
            } else {
                (1.0, self.perf.rng.bipolar() * self.perf.inner_ms)
            };
            let strum = (place as f32 * roll_ms * 0.001 * self.sr) as f64;
            let (d, v) = self.played(Role::Keys, swing + strum, ms, vel * mul, 3.0);
            let pan = keys_pan(notes[i], i, notes.len());
            #[cfg(test)]
            self.chord_log.push((notes[i], d, v));
            self.play(Role::Keys, notes[i] as f32, v, d, gate, pan);
            if let Some(ms) = self.track.double_ms {
                self.double(notes[i], v, d, gate, -pan, ms);
            }
        }
    }

    /// The comping's voicing style: the track's, but rootless voicings need
    /// the bass to play the root, and while a guide-tone line plays with
    /// the hook the comping thins to shells (at most two melodic voices in
    /// front, C2).
    fn keys_style(&self, layers: Layers) -> Style {
        let two_voices = layers.has(Layers::LEAD | Layers::COUNTER);
        match self.track.voicing {
            _ if two_voices && self.track.hook.second == Second::Guide => Style::Shell,
            Style::Rootless if !layers.has(Layers::BASS) => Style::Drop2,
            s => s,
        }
    }

    /// The doubled keys part (`DOUBLE_SHARE`): `note` on the
    /// counter-melody's instrument, synthesized, `ms` after `delay`, on the
    /// keys bus. Its voice state comes from a hash, not a random stream, so
    /// doubling changes nothing else.
    fn double(&mut self, note: i32, vel: f32, delay: i64, gate: f32, pan: f32, ms: f32) {
        let patch = self.track.patch[Role::Counter as usize];
        let seed = (note as u64) << 32 ^ self.frame ^ 0xD0B1_E000;
        let kind = Kind::from_patch(&patch, &mut Rng::new(seed));
        let d = delay + (ms * 0.001 * self.sr) as i64;
        let v = vel * DOUBLE_VEL;
        self.spawn(kind, Bus::Keys, patch.gain, note as f32, v, d, gate, pan);
        let i = TONE_ROLES
            .iter()
            .position(|&r| r == Role::Keys)
            .unwrap_or(0);
        let hz = self.track.tone_hz[i] * TONE_OVER * 2f32.powf(TONE_VEL_OCTAVES * (v - 1.0));
        if let Some(voice) = self.voices.last_mut() {
            voice.set_tone(hz, TONE_CLOSE);
        }
    }

    /// How a note of the hook or its answers is shaped by its phrase
    /// (`ARCH` and the constants after it): a velocity and an offset (ms)
    /// to add. `line` holds the note at step `s`; `slot` is 0 for the lead
    /// and 1 for the counter.
    fn phrase(&mut self, line: &Line, s: u32, note: i32, slot: usize) -> (f32, f32) {
        let bar = self.loop_bar();
        let p = ((bar % 4) as f32 * STEPS_PER_BAR as f32 + s as f32) / (4 * STEPS_PER_BAR) as f32;
        let arch = (1.0 - ((p - ARCH_PEAK) / ARCH_PEAK).powi(2)).max(0.0);
        let mut vel = 2.0 * ARCH * arch - ARCH;
        let mut ms = 0.0;
        vel += ((note - 74) as f32 * HEIGHT_VEL).clamp(-0.06, 0.06);
        let chord = self.current_chord();
        let iv = (note - self.track.key - chord.root).rem_euclid(12);
        if !chord
            .quality
            .intervals()
            .iter()
            .any(|&c| c.rem_euclid(12) == iv)
        {
            vel += OUTSIDE_VEL;
        }
        // The phrase's last note: the last of its line, before a rest or at
        // the end of the four bars.
        let lines = if slot == 0 {
            &self.track.hook.lines
        } else {
            &self.track.hook.answers
        };
        let loop_bars = self.track.harmony[0].bars() as usize;
        let next_empty = lines[(bar + 1) % loop_bars.max(1)].is_empty();
        let last = line.notes().last().is_some_and(|n| n.0 as u32 == s);
        if last && (next_empty || bar % 4 == 3) {
            vel -= LAST_NOTE_VEL;
            ms += self.perf.rng.range(LAST_NOTE_MS.0, LAST_NOTE_MS.1);
        }
        let prev = self.perf.last[slot];
        if prev != 0 && (note - prev).abs() > 5 {
            ms += self.perf.rng.range(BREATH_MS.0, BREATH_MS.1);
        }
        self.perf.last[slot] = note;
        if self.is_off(OFF_PHRASE) {
            return (0.0, 0.0);
        }
        (vel, ms)
    }

    /// True in the two bars of the B section that echo the hook in slices.
    fn slicing(&self) -> bool {
        self.slice_bar().is_some()
    }

    /// The bar of the sliced pair (`b0` or `b0 + 1`) this bar plays, if it
    /// sits where the pair does in any pass of the B section's loop, so
    /// every pass echoes the hook the same way (K3).
    fn slice_bar(&self) -> Option<(u32, u32)> {
        let Chop::Slices(b0) = self.track.chop else {
            return None;
        };
        let sec = self.track.song.at(b0);
        if !(sec.start..sec.end()).contains(&self.bar) {
            return None;
        }
        let lb = self.track.harmony[1].bars().max(1);
        let rel = (self.bar + lb * MAX_PASSES as u32 - b0) % lb;
        (rel < 2).then_some((b0, b0 + rel))
    }

    /// True if the ostinato takes the keys' place here: in the sections
    /// with the band (not the intro, breakdown or outro).
    fn ostinato_plays(&self) -> bool {
        matches!(
            self.section().part,
            Part::Groove | Part::Hook | Part::B | Part::Return
        )
    }

    /// Which note of the ostinato's cell plays at step `s` (an 8th): the
    /// cell restarts with every pass of the loop (K3).
    fn ostinato_pos(&self, o: Ostinato, s: u32) -> usize {
        let into = self.loop_bar() as u32;
        ((into * STEPS_PER_BAR + s) / 2) as usize % o.len
    }

    /// How far the ostinato has built (C6): 0 in the first section it
    /// plays, 1 (doubled an octave up) in the second, 2 (the voicing's
    /// bottom note held under each chord too) from the third. Counted in
    /// sections, so a section's passes sound the same (K3).
    fn ostinato_stage(&self) -> u32 {
        let start = self.section().start;
        self.track
            .song
            .sections()
            .iter()
            .filter(|sec| {
                sec.start < start
                    && matches!(sec.part, Part::Groove | Part::Hook | Part::B | Part::Return)
            })
            .count() as u32
    }

    /// The piano ostinato (C6), in place of the comping: the cell on the
    /// 8ths through the chord's voicing, its first note accented; from its
    /// second section doubled an octave up, from the third with the
    /// voicing's bottom note held under each chord (`ostinato_stage`).
    fn ostinato(
        &mut self,
        o: Ostinato,
        s: u32,
        voicing: Voicing,
        chord_start: bool,
        chord_s: f32,
        swing: f64,
    ) {
        let block = self.ostinato_stage();
        let step_s = 15.0 / self.track.bpm;
        if chord_start && block >= 2 {
            let low = voicing.notes()[0];
            let (d, v) = self.played(Role::Keys, swing, 0.0, 0.2, 3.0);
            self.play(Role::Keys, low as f32, v, d, chord_s, 0.0);
        }
        if s % 2 != 0 {
            return;
        }
        let pos = self.ostinato_pos(o, s);
        let note = ostinato_note(o, pos, &voicing);
        let vel = if pos == 0 {
            OSTINATO_VEL.1
        } else {
            OSTINATO_VEL.0
        };
        let (d, v) = self.played(Role::Keys, swing, 0.0, vel, 4.0);
        let n = voicing.notes().len();
        let i = (o.cell[pos] as usize).min(n - 1);
        let pan = keys_pan(note, i, n);
        #[cfg(test)]
        self.chord_log.push((note, d, v));
        self.play(Role::Keys, note as f32, v, d, step_s * 1.8, pan);
        if block >= 1 {
            self.play(
                Role::Keys,
                (note + 12) as f32,
                v * 0.55,
                d,
                step_s * 1.8,
                -pan,
            );
        }
    }

    /// The texture figure (C6): its notes cycling from the start of each
    /// section, chord tones high up, on its bell or pluck, very soft, on
    /// the counter's bus. Its voice state comes from a hash, so it changes
    /// no random stream.
    fn figure(&mut self, s: u32, layers: Layers, swing: f64) {
        let Some(f) = self.track.figure else {
            return;
        };
        let sec = *self.section();
        if matches!(sec.part, Part::Intro | Part::Outro) || !layers.has(Layers::KEYS) {
            return;
        }
        let at = ((self.bar - sec.start) * STEPS_PER_BAR + s) % f.cycle;
        let Some(&(_, deg, len)) = f.notes[..f.len].iter().find(|n| n.0 as u32 == at) else {
            return;
        };
        let note = self.figure_pitch(self.current_chord(), deg);
        let patch = f.inst.preset();
        let seed = (note as u64) << 32 ^ self.frame ^ 0xF16_0E00;
        let kind = Kind::from_patch(&patch, &mut Rng::new(seed));
        let step_s = 15.0 / self.track.bpm;
        let d = (swing * MELODY_SWING) as i64;
        let vel = FIGURE_VEL * if at == 0 { 1.15 } else { 1.0 };
        let pan = f.pan * self.track.side.clamp(0.3, 1.0);
        #[cfg(test)]
        self.note_log.push((Role::Pad, self.bar, s, note));
        self.spawn(
            kind,
            Bus::Counter,
            patch.gain,
            note as f32,
            vel,
            d,
            step_s * len as f32,
            pan,
        );
        let i = TONE_ROLES
            .iter()
            .position(|&r| r == Role::Counter)
            .unwrap_or(0);
        let hz = self.track.tone_hz[i] * TONE_OVER;
        if let Some(voice) = self.voices.last_mut() {
            voice.set_tone(hz, TONE_CLOSE);
        }
    }

    /// The figure's note for chord-tone degree `deg` (0 the root, up
    /// through the chord's tones and on an octave higher), in its register.
    fn figure_pitch(&self, chord: theory::Chord, deg: u8) -> i32 {
        let iv = chord.quality.intervals();
        let n = iv.len();
        let mut note =
            self.track.key + chord.root + iv[deg as usize % n] + 12 * (deg as usize / n) as i32;
        while note < FIGURE_REGISTER.0 {
            note += 12;
        }
        while note > FIGURE_REGISTER.1 {
            note -= 12;
        }
        note
    }

    /// The reverse swell (C6): over the half bar before a hook section, its
    /// first note fading in to the downbeat.
    fn swell(&mut self, s: u32) {
        if s != STEPS_PER_BAR / 2 {
            return;
        }
        let next = self.bar + 1;
        if next >= self.track.song.bars {
            return;
        }
        let nsec = *self.track.song.at(next);
        if nsec.part != Part::Hook || nsec.start != next || !nsec.layers.has(Layers::LEAD) {
            return;
        }
        let hook = &self.track.hook;
        let shift = if nsec.hook_octave { hook.octave } else { 0 };
        let Some((note, _)) = hook.line((next / 4) as usize, 0).at(0) else {
            return;
        };
        let gate = 8.0 * 15.0 / self.track.bpm;
        let pan = self.track.lead_pan;
        self.play(Role::Lead, (note + shift) as f32, SWELL_VEL, 0, gate, pan);
        if let Some(voice) = self.voices.last_mut() {
            voice.set_attack(self.sr, gate);
        }
    }

    /// Bar `bar` of the B section's sliced pair from `b0`: its two half
    /// bars play slices `SLICE_ORDER[k]` of the hook's first two bars.
    fn sliced_line(&self, b0: u32, bar: u32) -> Line {
        let mut notes = [(0u8, 0i32, 0u8); 16];
        let mut n = 0;
        for half in 0..2 {
            let k = ((bar - b0) * 2 + half) as usize;
            for (into, note, len) in self.slice_notes(SLICE_ORDER[k]) {
                if n < notes.len() {
                    notes[n] = ((half * STEPS_PER_BAR / 2 + into) as u8, note, len);
                    n += 1;
                }
            }
        }
        Line::from_notes(&notes[..n])
    }

    /// The counter-melody: its answers in the hook's rests, as written.
    fn counter(&mut self, s: u32, swing: f64) {
        // The return's closing bar is the hook's.
        let sec = *self.section();
        if sec.part == Part::Return && self.bar + 1 == sec.end() && sec.layers.has(Layers::LEAD) {
            return;
        }
        let Some((note, len)) = self.track.hook.answers[self.loop_bar()].at(s) else {
            return;
        };
        let step_s = 15.0 / self.track.bpm;
        let line = self.track.hook.answers[self.loop_bar()];
        let (vel, ms) = self.phrase(&line, s, note, 1);
        let swing = swing * MELODY_SWING;
        let level = if self.track.hook.second == Second::Guide {
            GUIDE_VEL
        } else {
            1.0
        };
        let (d, v) = self.played(Role::Counter, swing, ms, (0.26 + vel * 0.7) * level, 5.0);
        #[cfg(test)]
        self.note_log.push((Role::Counter, self.bar, s, note));
        let pan = -self.track.lead_pan;
        self.play(Role::Counter, note as f32, v, d, step_s * len as f32, pan);
    }

    /// True in a keys-only intro that reveals the hook.
    fn revealing(&self) -> bool {
        let sec = self.section();
        sec.part == Part::Intro && self.track.hook.reveal && !sec.layers.has(Layers::LEAD)
    }

    /// The hook: the version planned for this 4-bar pass (as written, or a
    /// variant). The return ends on its closing variant, and some sections
    /// play it an octave away. A revealing intro adds one note every two
    /// bars, strongest first; a breakdown with the hook takes them away
    /// the same way.
    fn melody(&mut self, s: u32, swing: f64) {
        let sec = *self.section();
        let hook = &self.track.hook;
        let line = match self.track.chop {
            _ if self.slice_bar().is_some() => {
                let (b0, b) = self.slice_bar().unwrap_or_default();
                self.sliced_line(b0, b)
            }
            _ if sec.part == Part::Return && self.bar + 1 == sec.end() => hook.ending,
            _ => *hook.line((self.bar / 4) as usize, self.loop_bar()),
        };
        let shift = if sec.hook_octave { hook.octave } else { 0 };
        let Some((note, len)) = line.at(s) else {
            return;
        };
        let into = (self.bar - sec.start) as usize / 2;
        // A breakdown keeps the hook's stronger half all through, so each
        // pass of its loop sounds the same (K3).
        let allowed = match sec.part {
            Part::Intro if self.revealing() => into + 1,
            Part::Breakdown => line.notes().len().div_ceil(2).max(1),
            _ => usize::MAX,
        };
        if metric_rank(&line, s as u8) >= allowed {
            return;
        }
        let note = note + shift;
        let step_s = 15.0 / self.track.bpm;
        // Legato by the track's overlap, with a small accent on the beat.
        let gate = step_s * len as f32 + self.perf.legato_s;
        let accent = if s % 4 == 0 { 0.04 } else { 0.0 };
        let (vel, mut ms) = self.phrase(&line, s, note - shift, 0);
        // Leaning back: on the beat late, off the beat with the hats.
        ms += if s % 4 == 0 {
            if self.is_off(OFF_PHRASE) {
                0.0
            } else {
                self.perf.lay_back_ms
            }
        } else {
            self.track.feel.timing(Lane::Hat, s).1
        };
        let swing = swing * MELODY_SWING;
        let (d, v) = self.played(Role::Lead, swing, ms, 0.38 + accent + vel, 5.0);
        #[cfg(test)]
        self.note_log.push((Role::Lead, self.bar, s, note));
        let pan = self.track.lead_pan;
        // The stutter (C6): the longest note of a hook section's last bar
        // opens with three 16th repeats.
        let longest = line.notes().iter().map(|n| n.2).max().unwrap_or(0);
        let first_longest = line.notes().iter().find(|n| n.2 == longest).map(|n| n.0);
        if self.track.chop == Chop::Stutter
            && sec.part == Part::Hook
            && self.bar + 1 == sec.end()
            && len >= 4
            && first_longest == Some(s as u8)
        {
            let st = self.step_samples();
            for (k, m) in STUTTER_VEL.iter().enumerate() {
                let dk = d + (k as f64 * st) as i64;
                self.play(Role::Lead, note as f32, v * m, dk, step_s * 0.6, pan);
            }
            let d3 = d + (3.0 * st) as i64;
            self.play(Role::Lead, note as f32, v, d3, gate - 3.0 * step_s, pan);
            return;
        }
        // Long notes: rarely a grace note a step above just before, else
        // sometimes a scoop up into the note.
        // From the note's place in the loop, so each pass ornaments the
        // hook the same way (K3); the stream still draws as before.
        let (grace, scoop) = if len >= 4 {
            let a = &mut self.perf.art;
            let _ = (a.f32(), a.f32(), a.f32(), a.f32());
            let mut a = self.pass_rng(0x6ACE ^ u64::from(s) << 8);
            let roll = a.f32();
            let ms = a.range(GRACE_MS.0, GRACE_MS.1);
            let cents = a.range(SCOOP_CENTS.0, SCOOP_CENTS.1);
            let over = a.range(SCOOP_MS.0, SCOOP_MS.1) * 0.001;
            (
                (roll < GRACE).then_some(ms),
                (GRACE..GRACE + SCOOP)
                    .contains(&roll)
                    .then_some((cents, over)),
            )
        } else {
            (None, None)
        };
        if let Some(ms) = grace {
            let chord = self.current_chord();
            let scale = PROGRESSIONS[self.track.harmony[0].progression].scale;
            let sc = theory::chord_scale(chord, scale);
            let key = self.track.key;
            let up =
                theory::scale_walk(theory::snap_to_scale(note, key, sc.pcs()), key, sc.pcs(), 1);
            let early = (ms * 0.001 * self.sr) as i64;
            let gd = (d - early).max(0);
            self.play(
                Role::Lead,
                up as f32,
                v * GRACE_VEL,
                gd,
                ms * 0.001 + 0.01,
                pan,
            );
        }
        self.play(Role::Lead, note as f32, v, d, gate, pan);
        #[cfg(feature = "listening")]
        let scoop = scoop.filter(|_| self.movement.enabled(PitchSource::Scoop));
        if let (Some((cents, over)), Some(voice)) = (scoop, self.voices.last_mut()) {
            voice.set_bend(-cents, over);
        }
        if sec.part == Part::Return && self.track.hook.double != 0 && !self.is_off(OFF_COUNTER) {
            self.double_hook(note, v, d, gate, sec.layers);
        }
    }

    /// Sleep's loops (C5): on each beat, every active voice whose phrase
    /// has a note there plays it, faded in. Voices enter one by one through
    /// the intro, half drop out in a breakdown, and they leave through the
    /// outro.
    fn loops(&mut self, s: u32) {
        if s % 4 != 0 {
            return;
        }
        let sec = *self.section();
        let into = (self.bar - sec.start) as usize;
        let n = self.track.loop_count;
        let active = match sec.part {
            Part::Intro => (2 + into / 2).min(n),
            Part::Breakdown => n.div_ceil(2),
            Part::Outro => n.saturating_sub(into / 2).max(1),
            _ => n,
        };
        let beat = self.bar * 4 + s / 4;
        let beat_s = 60.0 / self.track.bpm;
        for i in 0..active {
            let v = self.track.loops[i];
            if let Some((note, len)) = v.at(beat) {
                let (d, vel) = self.played(v.role, 0.0, 0.0, v.vel, 10.0);
                // Low notes drawn to the centre, so the lows stay mono.
                let pan = v.pan * ((note - 55) as f32 / 12.0).clamp(0.0, 1.0);
                self.play(v.role, note as f32, vel, d, len as f32 * beat_s, pan);
                if let Some(voice) = self.voices.last_mut() {
                    voice.set_attack(self.sr, v.attack_s);
                }
                #[cfg(test)]
                self.note_log.push((v.role, self.bar, s, note));
            }
        }
    }

    /// The return's doubling of the hook note `note`: a third or a sixth
    /// below on the lead, or an octave above on the counter-melody's
    /// instrument when the counter isn't playing.
    fn double_hook(&mut self, note: i32, vel: f32, delay: i64, gate: f32, layers: Layers) {
        let pan = self.track.lead_pan;
        let chord = self.current_chord();
        let scale = PROGRESSIONS[self.track.harmony[0].progression].scale;
        let sc = theory::chord_scale(chord, scale);
        let key = self.track.key;
        let below = |steps| {
            theory::scale_walk(
                theory::snap_to_scale(note, key, sc.pcs()),
                key,
                sc.pcs(),
                steps,
            )
        };
        match self.track.hook.double {
            1 | 2 => {
                let n = below(if self.track.hook.double == 1 { -2 } else { -5 });
                let v = (vel - DOUBLE_BELOW_VEL).max(0.05);
                self.play(Role::Lead, n as f32, v, delay, gate, pan);
            }
            _ if !layers.has(Layers::COUNTER) && note + 12 <= 96 => {
                let v = (vel - DOUBLE_ABOVE_VEL).max(0.05);
                self.play(Role::Counter, (note + 12) as f32, v, delay, gate, -pan);
            }
            _ => {}
        }
    }
}

/// Where note `i` of an `n`-note chord sits: spread low to high by
/// `KEYS_SPREAD`, and drawn toward the centre below G3 (about 200 Hz;
/// centred from G2, about 100 Hz, down), so the lows stay mono.
/// The ostinato's note at `pos` of its cell, in `voicing`.
fn ostinato_note(o: Ostinato, pos: usize, voicing: &Voicing) -> i32 {
    let notes = voicing.notes();
    notes[(o.cell[pos] as usize).min(notes.len() - 1)]
}

fn keys_pan(note: i32, i: usize, n: usize) -> f32 {
    let spread = (i as f32 / n as f32 - 0.5) * KEYS_SPREAD;
    spread * ((note - 43) as f32 / 12.0).clamp(0.0, 1.0)
}

/// The hook's lines for the phrase's bar motifs `calls` (`None` rests),
/// realized over the loop `h` as `write_hook` does: each bar from the
/// anchor of the bar before it, back home every four bars.
fn hook_lines(
    h: &Harmony,
    key: i32,
    calls: &[Option<Motif>; 4],
    scale: &[i32],
    home: i32,
) -> [Line; MAX_LOOP_BARS] {
    let mut lines = [Line::EMPTY; MAX_LOOP_BARS];
    let mut anchor = home;
    for (i, line) in lines.iter_mut().enumerate().take(h.bars() as usize) {
        if i % 4 == 0 {
            anchor = home;
        }
        if let Some(m) = calls[i % 4] {
            let chords = [h.chord(2 * i), h.chord(2 * i + 1)];
            anchor = melody::anchor(key, chords[0], anchor, 67, 81);
            *line = melody::realize(&m, key, chords, scale, anchor, 65, 86);
        }
    }
    lines
}

/// A guide-tone line under the hook `lines` over the loop `h` (C2): on
/// each chord its 3rd or 7th nearest the last note, held for the chord (a
/// half or a whole bar). A note is kept only if it passes the counterpoint
/// filter against the hook: consonant with it on beats 1 and 3 (a 3rd, 6th,
/// 5th or octave), below it (no crossing), and no parallel fifths or
/// octaves; where the hook starts on the chord, the guide tone enters on
/// the first 8th where it doesn't, so few onsets land together. `None` if a chord has no tone
/// that fits.
fn guide_tones(
    h: &Harmony,
    key: i32,
    lines: &[Line; MAX_LOOP_BARS],
) -> Option<[Line; MAX_LOOP_BARS]> {
    let mut out = [Line::EMPTY; MAX_LOOP_BARS];
    let mut last = 69;
    let mut prev: Option<(i32, i32)> = None;
    for (i, slot) in out.iter_mut().enumerate().take(h.bars() as usize) {
        let hook = &lines[i];
        let mut notes = [(0u8, 0i32, 0u8); 2];
        let mut count = 0;
        for half in 0..2 {
            let chord = h.chord(2 * i + half);
            if half == 1 && chord == h.chord(2 * i) {
                // The same chord: the first note holds the whole bar.
                if count == 1 {
                    notes[0].2 += 8;
                }
                continue;
            }
            let start = half as u8 * 8;
            let len = if half == 0 && chord == h.chord(2 * i + 1) {
                16
            } else {
                8
            };
            // The first 8th of the chord where the hook doesn't start a
            // note, up to a dotted quarter in.
            let onset = (0..4)
                .map(|k| start + 2 * k)
                .find(|&o| hook.at(o as u32).is_none())
                .unwrap_or(start);
            let ivs = chord.quality.intervals();
            let mut cands = [0i32; 4];
            let mut n = 0;
            for &iv in ivs.iter().skip(1).step_by(2).take(2) {
                // The 3rd and (if any) the 7th.
                let pc = (key + chord.root + iv).rem_euclid(12);
                let base = GUIDE_RANGE.0 + (pc - GUIDE_RANGE.0).rem_euclid(12);
                for c in [base, base + 12] {
                    if c <= GUIDE_RANGE.1 && n < 4 {
                        cands[n] = c;
                        n += 1;
                    }
                }
            }
            let cands = &mut cands[..n];
            cands.sort_by_key(|&c| (c - last).abs());
            let span = onset as u32..(start + len) as u32;
            let pick = cands.iter().copied().find(|&g| {
                let consonant = [0u32, 8].iter().filter(|b| span.contains(b)).all(|&b| {
                    hook.sounding(b).map_or(true, |hn| {
                        matches!((hn - g).rem_euclid(12), 0 | 3 | 4 | 7 | 8 | 9)
                    })
                });
                let below = span
                    .clone()
                    .all(|st| hook.sounding(st).map_or(true, |hn| g < hn));
                let parallel = match (prev, hook.sounding(onset as u32)) {
                    (Some((pg, ph)), Some(hn)) => {
                        let (a, b) = ((ph - pg).rem_euclid(12), (hn - g).rem_euclid(12));
                        matches!((a, b), (7, 7) | (0, 0)) && pg != g && ph != hn
                    }
                    _ => false,
                };
                consonant && below && !parallel
            })?;
            notes[count] = (onset, pick, start + len - onset);
            count += 1;
            prev = hook.sounding(onset as u32).map(|hn| (pick, hn));
            last = pick;
        }
        *slot = Line::from_notes(&notes[..count]);
    }
    Some(out)
}

/// A bar of hook the rules allow (docs/RESEARCH2.md section 3): within a
/// ninth, and no leap over a sixth.
fn singable(line: &Line) -> bool {
    let notes = line.notes();
    let hi = notes.iter().map(|n| n.1).max().unwrap_or(0);
    let lo = notes.iter().map(|n| n.1).min().unwrap_or(0);
    hi - lo <= 14 && notes.windows(2).all(|w| (w[1].1 - w[0].1).abs() <= 9)
}

/// True if the variant `v` of the bar `orig` keeps its notes (graces left
/// out) within a fourth of the ones they stand for, in order: no octave
/// jumps from `realize` fitting the bar into range.
fn near(v: &Line, orig: &Line) -> bool {
    let main = |l: &Line| -> [i32; MAX_NOTES_PER_BAR] {
        let mut out = [i32::MIN; MAX_NOTES_PER_BAR];
        for (o, n) in out.iter_mut().zip(l.notes().iter().filter(|n| n.2 > 1)) {
            *o = n.1;
        }
        out
    };
    main(v)
        .iter()
        .zip(main(orig).iter())
        .filter(|(a, b)| **a != i32::MIN && **b != i32::MIN)
        .all(|(a, b)| (a - b).abs() <= 5)
}

const MAX_NOTES_PER_BAR: usize = melody::MAX_NOTES;

/// How strong a 16th step of the bar is: the downbeat, then beat 3, the
/// other beats, the 8ths, the 16ths.
fn metric_weight(step: u8) -> u8 {
    match step {
        0 => 4,
        8 => 3,
        s if s % 4 == 0 => 2,
        s if s % 2 == 0 => 1,
        _ => 0,
    }
}

/// The rank of the note at `step` in `line` by metric weight (0 the
/// strongest; longer first on a tie, then earlier).
fn metric_rank(line: &Line, step: u8) -> usize {
    let key = |n: &(u8, i32, u8)| (metric_weight(n.0), n.2, std::cmp::Reverse(n.0));
    let Some(me) = line.notes().iter().find(|n| n.0 == step) else {
        return usize::MAX;
    };
    line.notes().iter().filter(|n| key(n) > key(me)).count()
}

/// Most redraws when a choice repeats one the memory holds.
const RETRIES: usize = 8;

/// The last few values of one kind of choice (docs/PLAN2.md V1), newest
/// first: a fixed-size ring, nothing allocated.
#[derive(Clone, Copy, Debug)]
struct Ring<T: Copy + PartialEq, const N: usize> {
    items: [Option<T>; N],
}

impl<T: Copy + PartialEq, const N: usize> Default for Ring<T, N> {
    fn default() -> Self {
        Self { items: [None; N] }
    }
}

impl<T: Copy + PartialEq, const N: usize> Ring<T, N> {
    fn push(&mut self, v: T) {
        self.items.rotate_right(1);
        self.items[0] = Some(v);
    }

    /// Whether `v` is among the newest entries, out of a pool of `pool`
    /// choices: at most half the pool is held, so there is always room to
    /// draw something else.
    fn holds(&self, v: T, pool: usize) -> bool {
        let n = N.min(pool / 2);
        self.items[..n].contains(&Some(v))
    }

    /// Whether `v` is among the newest `n` entries.
    fn holds_n(&self, v: T, n: usize) -> bool {
        self.items[..N.min(n)].contains(&Some(v))
    }
}

/// The no-repeat memory: progression over 8 tracks, hook rhythm 6, groove
/// 4, form 3, lead instrument 2, key 2, keys and counter instruments 1; and no
/// (progression, groove, lead) of the last 30 tracks.
#[derive(Clone, Copy, Debug, Default)]
struct Memory {
    progs: Ring<usize, 8>,
    rhythms: Ring<u16, 6>,
    grooves: Ring<usize, 4>,
    leads: Ring<Inst, 2>,
    keys: Ring<i32, 2>,
    keys_inst: Ring<Inst, 1>,
    forms: Ring<usize, 3>,
    counters: Ring<Inst, 1>,
    triples: Ring<(usize, usize, Inst), 30>,
}

/// How many different instruments a pool holds.
fn distinct(pool: &[Inst]) -> usize {
    pool.iter()
        .enumerate()
        .filter(|(i, x)| !pool[..*i].contains(x))
        .count()
}

fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// A number in 0..1 from a hash of `x` (splitmix64): stable choices that
/// take nothing from the random streams.
fn hash01(x: u64) -> f32 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// Level-match the melodic instruments of `bank` from index `first` on:
/// one gain per velocity layer, so the zones of a layer keep their levels
/// against each other, set so that notes at the layer's middle velocity
/// match the synthesized instrument (`sampler::instrument_level`). The
/// layers then change the timbre, and the velocity the level, as on the
/// synth. (`add_zone` keeps each buffer to one layer.)
fn level_instruments(bank: &mut SampleBank, first: usize) {
    for i in first..bank.instrument_count() {
        for layer in 0..bank.layer_velocities(i).len() as u8 {
            let gain = bank
                .level(i, layer)
                .unwrap_or_else(|| crate::sampler::instrument_level(bank, i, layer));
            let mut bufs: Vec<usize> = bank
                .zones(i)
                .iter()
                .filter(|z| z.layer == layer)
                .map(|z| z.buffer)
                .collect();
            bufs.sort_unstable();
            bufs.dedup();
            for b in bufs {
                bank.buffers[b].gain *= gain;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::to_pcm;
    use crate::theory::Quality;

    #[test]
    fn renders_finite_audio_for_every_mood() {
        for mood in Mood::ALL {
            let mut e = Engine::new(44100.0, 7, mood);
            let mut buf = vec![0.0f32; 44100 * 2 * 10];
            e.render(&mut buf);
            assert!(buf.iter().all(|x| x.is_finite()));
            let peak = buf.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.01, "{mood:?} is silent");
            assert!(peak <= 1.0);
        }
    }

    /// The first track's passes of the loop within each section, each
    /// against the section's first pass, per role: (mood, seed, role,
    /// section, pass, the notes (bar in the loop, step, pitch) only in the
    /// first pass, those only in this one). Notes are compared by step
    /// and pitch, not velocity (the owner's decision: the velocity varies
    /// per pass). A section's edges may differ (K3): the first beat of its
    /// first pass, which follows another section, and the last bar of its
    /// last pass, with a fill, a walk-up or the closing line.
    #[allow(clippy::type_complexity)]
    fn loop_repeats(
        mood: Mood,
        seed: u64,
        off: &[&str],
    ) -> Vec<(
        Role,
        &'static str,
        u32,
        Vec<(u32, u32, i32)>,
        Vec<(u32, u32, i32)>,
    )> {
        let mut e = Engine::new_without(8_000.0, seed, mood, off).unwrap();
        let mut buf = vec![0.0; 256];
        while e.status().track == 1 {
            e.render(&mut buf);
        }
        let log = std::mem::take(&mut e.play_log);
        // `e` has moved on; the first track's plan again.
        let first = Engine::new_without(8_000.0, seed, mood, off).unwrap();
        let t = &first.track;
        let mut out = Vec::new();
        for sec in t.song.sections() {
            let lb = t.harmony[usize::from(sec.is_b())].bars();
            let passes = sec.bars / lb;
            for role in [Role::Keys, Role::Lead, Role::Counter, Role::Pad, Role::Bass] {
                let notes = |p: u32| -> Vec<(u32, u32, i32)> {
                    let a = sec.start + p * lb;
                    let mut v: Vec<_> = log
                        .iter()
                        .filter(|n| n.0 == role && n.1 >= a && n.1 < a + lb)
                        .map(|n| (n.1 - a, n.2, n.3))
                        .filter(|n| !(n.0 == 0 && n.1 < 4) && n.0 != lb - 1)
                        .collect();
                    v.sort_unstable();
                    v
                };
                let p0 = notes(0);
                for p in 1..passes {
                    let pk = notes(p);
                    if pk != p0 {
                        let only0 = p0.iter().filter(|x| !pk.contains(x)).copied().collect();
                        let only1 = pk.iter().filter(|x| !p0.contains(x)).copied().collect();
                        out.push((role, sec.part.name(), p, only0, only1));
                    }
                }
            }
        }
        out
    }

    /// Within a section every pass of the loop plays the same notes (K3).
    /// Not sleep: its phrase loops (C5) run free of the harmony's loop.
    #[test]
    fn the_loop_repeats_within_a_section() {
        for mood in Mood::ALL.into_iter().filter(|m| !m.params().loops) {
            for seed in 1..=4 {
                let d = loop_repeats(mood, seed, &[]);
                assert!(
                    d.is_empty(),
                    "{mood:?} seed {seed}: {:?}",
                    &d[..d.len().min(3)]
                );
            }
        }
    }

    /// What differs, for more seeds: `LOOP_OFF=variants,... cargo test -p
    /// endless-lofi-core --lib loop_repeat_report -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn loop_repeat_report() {
        let off = std::env::var("LOOP_OFF").unwrap_or_default();
        let off: Vec<&str> = off.split(',').filter(|v| !v.is_empty()).collect();
        for mood in Mood::ALL {
            for seed in 1..=8 {
                for (role, part, p, a, b) in loop_repeats(mood, seed, &off) {
                    println!("{mood:?} seed {seed} {role:?} {part} pass {p}: first only {a:?}; this only {b:?}");
                }
            }
        }
    }

    /// Q1: what oversampling would buy each bus curve on real music. Each
    /// stage's input is recorded during a render, then run through the
    /// curve at 1x, 2x and 8x (the reference); aliases fold into the top
    /// of the band, where this music has little of its own, so the report
    /// is the energy at 16-22 kHz against the reference's (dB).
    /// `cargo test -p endless-lofi-core --release --lib oversampling_report -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn oversampling_report() {
        use crate::fx::Oversample;
        let sr = 48_000.0;
        let n = 4_096;
        let fft = crate::fft::Fft::new(n);
        let top = |x: &[f32]| -> f64 {
            let (mut band, mut all) = (0.0f64, 0.0f64);
            for block in x.chunks_exact(n).skip(2) {
                let mut re: Vec<f32> = block
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        v * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())
                    })
                    .collect();
                let mut im = vec![0.0; n];
                fft.run(&mut re, &mut im, false);
                for k in 1..n / 2 {
                    let p = f64::from(re[k] * re[k] + im[k] * im[k]);
                    let f = k as f32 * sr / n as f32;
                    all += p;
                    if (16_000.0..22_000.0).contains(&f) {
                        band += p;
                    }
                }
            }
            band / all.max(1e-30)
        };
        type Curve = fn(f32) -> f32;
        let curves: [(&str, Curve); 3] = [
            ("bass drive", |x| drive(x, BASS_DRIVE)),
            ("drums' one-sided clip", |x| one_sided(x, DRUM_CLIP)),
            ("drums' drive", |x| drive(x, DRUM_DRIVE)),
        ];
        for mood in Mood::ALL {
            let mut e = Engine::new(sr, 1, mood);
            e.curve_taps = Some(Vec::new());
            e.tape.tap = Some(Vec::new());
            e.glue.tap = Some(Vec::new());
            let mut buf = vec![0.0; 512];
            for _ in 0..(60.0 * sr) as usize / 256 {
                e.render(&mut buf);
            }
            let taps = e.curve_taps.take().unwrap();
            // Tape and glue: their curves with the settings they ran at.
            let tape = e.tape.tap.take().unwrap();
            let glue = e.glue.tap.take().unwrap();
            let runs: [(&str, Vec<[f32; 3]>); 2] = [
                ("tape", tape),
                (
                    "glue clip",
                    glue.iter().map(|g| [g[0], g[1], 0.0]).collect(),
                ),
            ];
            for (name, xs) in runs {
                if xs.is_empty() {
                    continue;
                }
                let curve = |t: [f32; 3], y: f32| {
                    if name == "tape" {
                        let (d, b) = (t[1], t[2]);
                        (d * (y + b)).tanh() / d - (d * b).tanh() / d
                    } else {
                        drive(y, t[1])
                    }
                };
                let one: Vec<f32> = xs.iter().map(|&t| curve(t, t[0])).collect();
                let mut os = Oversample::default();
                let two: Vec<f32> = xs.iter().map(|&t| os.run(t[0], |y| curve(t, y))).collect();
                let (mut a, mut b, mut c) = (
                    Oversample::default(),
                    Oversample::default(),
                    Oversample::default(),
                );
                let eight: Vec<f32> = xs
                    .iter()
                    .map(|&t| a.run(t[0], |v| b.run(v, |v| c.run(v, |y| curve(t, y)))))
                    .collect();
                let db = |v: f64| 10.0 * v.max(1e-30).log10();
                let (t1, t2, t8) = (top(&one), top(&two), top(&eight));
                let peak = xs.iter().fold(0.0f32, |m, v| m.max(v[0].abs()));
                println!(
                    "{mood:?} {name}: input peak {peak:.2}; 16-22 kHz {:.1} dB at 1x, {:.1} at 2x, {:.1} at 8x (excess {:.1} dB at 1x)",
                    db(t1), db(t2), db(t8), db(t1) - db(t8)
                );
            }
            for (i, (name, f)) in curves.iter().enumerate() {
                let x: Vec<f32> = taps.iter().map(|t| t[i]).collect();
                let one: Vec<f32> = x.iter().map(|&v| f(v)).collect();
                let mut os = Oversample::default();
                let two: Vec<f32> = x.iter().map(|&v| os.run(v, f)).collect();
                let (mut a, mut b, mut c) = (
                    Oversample::default(),
                    Oversample::default(),
                    Oversample::default(),
                );
                let eight: Vec<f32> = x
                    .iter()
                    .map(|&v| a.run(v, |v| b.run(v, |v| c.run(v, f))))
                    .collect();
                let db = |v: f64| 10.0 * v.max(1e-30).log10();
                let (t1, t2, t8) = (top(&one), top(&two), top(&eight));
                let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                println!(
                    "{mood:?} {name}: input peak {peak:.2}; 16-22 kHz {:.1} dB at 1x, {:.1} at 2x, {:.1} at 8x (excess {:.1} dB at 1x)",
                    db(t1), db(t2), db(t8), db(t1) - db(t8)
                );
            }
        }
    }

    #[test]
    fn variations_switch_off_by_name() {
        assert!(Engine::new_without(44100.0, 7, Mood::Work, &["nope"]).is_err());
        let render = |e: &mut Engine| {
            let mut buf = vec![0.0f32; 44100 * 2 * 4];
            e.render(&mut buf);
            buf
        };
        let plain = render(&mut Engine::new(44100.0, 7, Mood::Work));
        let none = render(&mut Engine::new_without(44100.0, 7, Mood::Work, &[]).unwrap());
        assert_eq!(plain, none);
        let all = render(&mut Engine::new_without(44100.0, 7, Mood::Work, &VARIATIONS).unwrap());
        assert!(all.iter().all(|x| x.is_finite()));
        assert_ne!(plain, all);
    }

    #[test]
    fn advancing_composes_what_rendering_would() {
        let sr = 4_000.0;
        for mood in [Mood::Focus, Mood::Sleep] {
            let mut played = Engine::new(sr, 3, mood);
            let mut composed = Engine::new(sr, 3, mood);
            let mut buf = vec![0.0f32; 2 * 1000];
            // Compare every block through the start of track three.
            for _ in 0..4000 {
                played.render(&mut buf);
                composed.advance(1000);
                let (p, c) = (played.status(), composed.status());
                assert_eq!(
                    (p.track, p.bar, p.section, p.key, p.bpm, p.progression),
                    (c.track, c.bar, c.section, c.key, c.bpm, c.progression)
                );
                assert_eq!(
                    (p.instruments, p.melody, p.drums),
                    (c.instruments, c.melody, c.drums)
                );
                assert_eq!(played.beat_phase(), composed.beat_phase());
                if p.track >= 3 {
                    break;
                }
            }
            assert!(played.status().track >= 3);
            // The random stream is in the same place.
            assert_eq!(played.rng.f32(), composed.rng.f32());
        }
    }

    #[test]
    fn a_saved_track_is_reached_as_if_played() {
        for (mood, late, version, sr) in [
            (Mood::Focus, false, ReplayVersion::V2, 4_000.0),
            (Mood::Focus, false, ReplayVersion::CURRENT, 8_000.0),
            (Mood::Sleep, true, ReplayVersion::CURRENT, 4_000.0),
            (Mood::Work, false, ReplayVersion::V1, 4_000.0),
            (Mood::Work, false, ReplayVersion::V2, 4_000.0),
        ] {
            // Played: one frame at a time, to the start of track 4.
            let mut played = Engine::new_versioned(sr, 3, mood, version);
            while played.status().track < 4 {
                played.advance(1);
            }
            // Saved: another seed playing, then `SetTrack` to seed 3's
            // fourth track, which it reaches in well under a second.
            let mut saved = Engine::new_versioned(sr, 77, mood, version);
            // Sent as the music starts, or 30 s into it.
            let mut buf = vec![0.0f32; 2 * if late { 120_000 } else { 100 }];
            saved.render(&mut buf);
            buf.truncate(2);
            if mood == Mood::Work {
                saved.apply(Command::SetReplay {
                    seed: 3,
                    track: 4,
                    version,
                });
            } else {
                saved.apply(Command::SetTrack { seed: 3, track: 4 });
            }
            let mut silent_frames = 0;
            while saved.seek.is_some() || saved.pending_seed.is_some() {
                let waiting = saved.pending_seed.is_some();
                saved.render(&mut buf);
                if !waiting {
                    silent_frames += 1;
                    assert_eq!(buf[..2], [0.0, 0.0]);
                }
            }
            // Seeking is budgeted per frame, even at this low test rate.
            assert!(silent_frames < sr as u32, "{silent_frames}");
            // It stops a step before the track, so its first step plays.
            assert_eq!(saved.status().track, 3);
            while saved.status().track < 4 {
                saved.render(&mut buf);
            }
            let (p, c) = (played.status(), saved.status());
            assert_eq!(
                (p.track, p.bar, p.key, p.bpm, p.progression),
                (c.track, c.bar, c.key, c.bpm, c.progression)
            );
            assert_eq!(
                (p.instruments, p.melody, p.drums),
                (c.instruments, c.melody, c.drums)
            );
            assert_eq!(played.rng.f32(), saved.rng.f32());
            assert_eq!(saved.replay_version(), version);
            // And the music comes back.
            let mut out = vec![0.0f32; 2 * 4_000];
            saved.render(&mut out);
            assert!(out.iter().any(|x| x.abs() > 0.01));
        }
    }

    #[test]
    fn seeking_a_step_at_a_time_is_advancing_a_frame_at_a_time() {
        let sr = 4_000.0;
        let mut a = Engine::new(sr, 5, Mood::Work);
        let mut b = Engine::new(sr, 5, Mood::Work);
        for _ in 0..3_000 {
            a.seek_step();
        }
        b.advance(a.frames_played);
        assert_eq!(
            (
                a.frames_played,
                a.track_frames,
                a.samples_to_step,
                a.step,
                a.bar
            ),
            (
                b.frames_played,
                b.track_frames,
                b.samples_to_step,
                b.step,
                b.bar
            )
        );
        assert_eq!(a.status().track, b.status().track);
    }

    #[test]
    fn the_beat_phase_wraps_once_per_beat() {
        let mut e = Engine::new(8_000.0, 1, Mood::Work);
        let mut buf = [0.0f32; 2];
        let (mut wraps, mut last) = (0, e.beat_phase());
        let frames = 8_000 * 30;
        for _ in 0..frames {
            e.render(&mut buf);
            let p = e.beat_phase();
            assert!((0.0..1.0).contains(&p));
            if p < last - 0.5 {
                wraps += 1;
            }
            last = p;
        }
        // 30 s of the first track at its tempo.
        let beats = 30.0 * e.status().bpm / 60.0;
        assert!((wraps as f32 - beats).abs() <= 1.0, "{wraps} vs {beats}");
    }

    #[test]
    fn the_place_follows_the_mood_unless_one_is_chosen() {
        let mut e = Engine::new(44_100.0, 3, Mood::Relax);
        assert_eq!(e.place(), Place::Beach);
        e.apply(Command::SetPlace(Some(Place::Rooftop)));
        assert_eq!(e.place(), Place::Rooftop);
        // A chosen place stays across tracks; `None` hands it back.
        e.apply(Command::Skip);
        let mut buf = [0.0f32; 512];
        for _ in 0..2000 {
            e.render(&mut buf);
        }
        assert_eq!(e.place(), Place::Rooftop);
        e.apply(Command::SetPlace(None));
        assert_eq!(e.place(), Place::Beach);
    }

    #[test]
    fn rain_comes_as_a_brief_shower_in_focus_and_sleep() {
        for mood in Mood::ALL {
            let (mut showers, mut tracks) = (0, 0);
            for seed in 0..30 {
                let mut e = Engine::new(8_000.0, seed, mood);
                for _ in 0..3 {
                    tracks += 1;
                    let len = e.track.song.bars as f32 * 240.0 / e.track.bpm;
                    if let Some((start, end, level)) = e.ambience.shower() {
                        showers += 1;
                        assert!(matches!(mood, Mood::Focus | Mood::Sleep), "{mood:?}");
                        assert!(
                            start >= 15.0 && end <= len - 10.0 + 1e-3,
                            "{start}-{end} of {len}"
                        );
                        assert!((30.0..=60.0).contains(&(end - start)), "{start}-{end}");
                        assert!((0.5..=0.9).contains(&level), "{level}");
                    }
                    // Nothing before the shower: the track opens dry.
                    assert_eq!(e.status().textures[Texture::Rain as usize], 0.0);
                    e.new_track();
                }
            }
            if matches!(mood, Mood::Focus | Mood::Sleep) {
                assert!(
                    showers > tracks / 6 && showers < tracks * 2 / 3,
                    "{mood:?}: {showers} of {tracks}"
                );
            } else {
                assert_eq!(showers, 0, "{mood:?}");
            }
        }
    }

    #[test]
    fn texture_overrides_stick_and_hand_back_to_the_mood() {
        // A low sample rate keeps this quick; the control logic is the same.
        let sr = 4_000.0;
        let mut a = Engine::new(sr, 9, Mood::Relax);
        let mut b = Engine::new(sr, 9, Mood::Relax);
        a.set_texture(Texture::Rain, Some(0.0));
        a.set_texture(Texture::Room, Some(1.4));
        let mut buf = vec![0.0f32; 4096];
        // Play through a few tracks: the pinned levels hold.
        let mut tracks = a.status().track;
        while a.status().track < tracks + 2 {
            a.render(&mut buf);
            b.render(&mut buf);
            let st = a.status();
            assert_eq!(st.textures[Texture::Rain as usize], 0.0);
            assert_eq!(st.textures[Texture::Room as usize], 1.4);
        }
        // Handing back to the mood: the same picks as an engine that was
        // never touched.
        a.set_texture(Texture::Rain, None);
        a.set_texture(Texture::Room, None);
        assert_eq!(a.texture(Texture::Rain), None);
        tracks = a.status().track;
        while a.status().track < tracks + 2 {
            a.render(&mut buf);
            b.render(&mut buf);
        }
        assert_eq!(a.status().textures, b.status().textures);
        // Out-of-range levels are clamped.
        a.set_texture(Texture::TapeHiss, Some(9.0));
        assert_eq!(a.texture(Texture::TapeHiss), Some(Ambience::MAX_LEVEL));
    }

    #[cfg(feature = "listening")]
    #[test]
    fn work_bed_is_silent_until_a_listener_enables_a_texture() {
        let mut engine = Engine::new_versioned(8_000.0, 1, Mood::Work, ReplayVersion::V2);
        engine.ambience.set_auto_levels([1.0; 3]);
        assert_eq!(engine.status().textures, [0.0; 3]);
        for _ in 0..400 {
            assert_eq!(engine.render_listening_frame().bed, [0.0; 2]);
        }

        engine.set_texture(Texture::TapeHiss, Some(1.0));
        assert_eq!(engine.status().textures, [0.0, 1.0, 0.0]);
        assert!((0..400).any(|_| engine.render_listening_frame().bed != [0.0; 2]));
        engine.set_texture(Texture::TapeHiss, None);
        assert_eq!(engine.status().textures, [0.0; 3]);

        engine.set_mood(Mood::Focus);
        engine.new_track();
        assert_eq!(engine.status().textures, engine.ambience.auto_levels());
    }

    #[test]
    fn same_seed_same_music() {
        let mut a = Engine::new(44100.0, 42, Mood::Focus);
        let mut b = Engine::new(44100.0, 42, Mood::Focus);
        let mut ba = vec![0.0; 8192];
        let mut bb = vec![0.0; 8192];
        a.render(&mut ba);
        b.render(&mut bb);
        assert_eq!(ba, bb);
    }

    #[cfg(feature = "listening")]
    #[test]
    fn work_hook_rests_keep_the_score_and_backing() {
        let rate = 8_000;
        let mut sparse = Engine::new(rate as f32, 1, Mood::Work);
        let mut stock = Engine::new(rate as f32, 1, Mood::Work);
        stock.set_listening_sparse_work_hook(false);
        let mut lead_changed = false;
        for _ in 0..rate * 40 {
            let a = sparse.render_listening_frame();
            let b = stock.render_listening_frame();
            for bus in [Bus::Keys, Bus::Pad, Bus::Bass, Bus::Counter, Bus::Drums] {
                assert_eq!(a.dry[bus as usize], b.dry[bus as usize]);
            }
            lead_changed |= a.dry[Bus::Lead as usize] != b.dry[Bus::Lead as usize];
        }
        assert!(lead_changed);
        assert_eq!(sparse.note_hash(), stock.note_hash());
    }

    #[test]
    fn stems_leave_the_output_unchanged() {
        // Long enough for the keys to enter; a low rate keeps it quick.
        let sr = 11_025.0;
        let mut a = Engine::new(sr, 3, Mood::Focus);
        let mut b = Engine::new(sr, 3, Mood::Focus);
        let n = 11_025 * 2 * 30;
        let mut plain = vec![0.0; n];
        let (mut out, mut music, mut drums) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
        a.render(&mut plain);
        b.render_stems(&mut out, &mut music, &mut drums);
        assert_eq!(plain, out);
        let energy = |x: &[f32]| x.iter().map(|s| s * s).sum::<f32>();
        assert!(energy(&music) > 0.0, "music stem is silent");
        assert!(energy(&drums) > 0.0, "drum stem is silent");

        // Sleep has no drums.
        let mut s = Engine::new(sr, 3, Mood::Sleep);
        s.render_stems(&mut out, &mut music, &mut drums);
        assert_eq!(energy(&drums), 0.0);
    }

    #[cfg(feature = "listening")]
    #[test]
    fn listening_taps_follow_the_render_clock_through_pause() {
        let sr = 8_000;
        let mut normal = Engine::new(sr as f32, 1, Mood::Work);
        let mut tapped = Engine::new(sr as f32, 1, Mood::Work);
        tapped.start_score_trace();
        tapped.observe_listening_movement();
        let mut first_bars = Vec::new();
        let mut last_note = None;
        let mut saw_chord = false;
        let mut saw_release = false;
        let mut saw_pitch = false;
        let mut saw_delays = false;
        let mut heard_keys = false;
        let mut heard_drums = false;
        let mut heard_plate = false;
        for frame in 0..sr * 12 {
            let command = match frame {
                1_000 => Some(Command::Pause),
                5_000 => Some(Command::Play),
                _ => None,
            };
            if let Some(command) = command {
                normal.apply(command);
                tapped.apply(command);
            }
            let tap = tapped.render_listening_frame();
            let mut plain = [0.0; 2];
            normal.render(&mut plain);
            assert_eq!(tap.mix.map(f32::to_bits), plain.map(f32::to_bits));
            let (events, overflowed) = tapped.score_events();
            assert!(!overflowed);
            for &event in events {
                match event {
                    ScoreEvent::Chord(c) => {
                        assert_eq!(c.frame, frame as u64);
                        assert!(c.frame > c.grid_frame);
                        saw_chord = true;
                    }
                    ScoreEvent::Note(note) => {
                        assert!(last_note.map_or(true, |id| note.id == id + 1));
                        assert_eq!(note.frame, frame as u64);
                        last_note = Some(note.id);
                    }
                    ScoreEvent::Activity {
                        id,
                        release,
                        activity,
                    } => {
                        assert!(Some(id) <= last_note);
                        assert!(activity.first < activity.end && activity.end <= frame as u64 + 1);
                        saw_release |= release;
                    }
                    ScoreEvent::Sample(_) => unreachable!("synthetic bank"),
                    ScoreEvent::Pitch(pitch) => {
                        assert_eq!(pitch.frame, frame as u64);
                        assert!(pitch.ratio.is_finite() && pitch.ratio > 0.0);
                        saw_pitch = true;
                    }
                    ScoreEvent::Delays(delays) => {
                        assert_eq!(delays.frame, frame as u64);
                        assert!(delays.wow > 0.0);
                        saw_delays = true;
                    }
                }
            }
            if let Some(marker) = tap.bar_start {
                assert_eq!(marker.bar as usize, first_bars.len());
                first_bars.push((frame, marker.track_frame));
            }
            if frame == 4_999 {
                assert_eq!(tap.dry, [[0.0; 2]; 6]);
                assert_eq!(tap.returns, [[0.0; 2]; 4]);
            }
            heard_keys |= tap.dry[0] != [0.0; 2];
            heard_drums |= tap.dry[5] != [0.0; 2];
            heard_plate |= tap.returns[2] != [0.0; 2];
        }
        assert_eq!(first_bars[0], (0, 0));
        assert!(first_bars[1].0 > first_bars[1].1 as usize);
        assert!(heard_keys && heard_drums && heard_plate);
        assert!(saw_chord && saw_release && last_note.is_some());
        assert!(saw_pitch && saw_delays);
        assert_eq!(normal.note_hash(), tapped.note_hash());
    }

    #[cfg(feature = "listening")]
    #[test]
    fn listening_movement_isolates_organ_vibrato() {
        let measure = |mode| {
            let sr = 8_000.0;
            let mut engine = Engine::new(sr, 1, Mood::Work);
            engine.set_listening_movement(mode);
            engine.start_score_trace();
            engine.score.as_mut().unwrap().capturing = true;
            engine.track.patch[Role::Lead as usize] = Inst::Organ.patch(&mut Rng::new(1));
            engine.play(Role::Lead, 69.0, 0.5, 0, 1.5, 0.0);
            let voice = engine.voices.last_mut().unwrap();
            let mut largest = 0.0f32;
            for frame in 0..12_000 {
                if let Some(p) = voice.score_pitch(sr, frame, 40) {
                    if frame == 0 {
                        assert_eq!(p.ratio, 1.0);
                    }
                    largest = largest.max((p.ratio - 1.0).abs());
                }
                voice.tick(sr);
            }
            (engine.note_hash(), largest)
        };
        let (straight, off) = measure(Movement::Straight);
        let (vibrato, on) = measure(Movement::Only(PitchSource::Vibrato));
        assert_eq!(straight, vibrato);
        assert_eq!(off, 0.0);
        assert!(on > 0.001);
    }

    /// The drum hits of the first track of `mood` from `seed`.
    fn first_track_hits(mood: Mood, seed: u64) -> (Engine, Vec<LoggedHit>) {
        first_track_hits_with(mood, seed, None)
    }

    /// The first track's drum hits, with `force_groove(groove)`.
    fn first_track_hits_with(
        mood: Mood,
        seed: u64,
        groove: Option<bool>,
    ) -> (Engine, Vec<LoggedHit>) {
        let mut e = Engine::new_versioned(22_050.0, seed, mood, ReplayVersion::V2);
        e.force_groove(groove);
        let mut buf = vec![0.0; 128];
        loop {
            let before = e.hit_log.len();
            e.render(&mut buf);
            if e.status().track != 1 {
                e.hit_log.truncate(before);
                let log = std::mem::take(&mut e.hit_log);
                return (e, log);
            }
        }
    }

    #[test]
    fn a_track_keeps_its_snare_offset() {
        for (mood, seed) in [
            (Mood::Focus, 1),
            (Mood::Work, 5),
            (Mood::Relax, 9),
            (Mood::Energize, 2),
        ] {
            // The feel the first track rolled.
            let feel = Engine::new_versioned(22_050.0, seed, mood, ReplayVersion::V2)
                .track
                .feel;
            let (_, hits) = first_track_hits(mood, seed);
            let ms = |d: i64| d as f32 / 22.05 - LOOKAHEAD_MS;
            assert!(feel.groove.is_some(), "{mood:?}: no drummer's template");
            let snares: Vec<(f32, f32)> = hits
                .iter()
                .filter(|h| matches!(h.0, Lane::Snare | Lane::Rim) && h.2 % 2 == 0)
                .map(|h| (ms(h.3), feel.timing(h.0, h.2).1))
                .collect();
            assert!(snares.len() > 10, "{mood:?}: {} snares", snares.len());
            for (off, want) in &snares {
                // The track's offset plus the template's push on that
                // step, give or take the ±2 ms jitter.
                assert!(
                    (off - want).abs() <= DRUM_JITTER_MS + 0.1,
                    "{mood:?}: {off} vs {want}"
                );
                assert!((want - feel.snare_ms).abs() <= 15.0);
            }
            // Kicks on even steps sit on the grid, give or take a push.
            for h in hits.iter().filter(|h| h.0 == Lane::Kick && h.2 % 2 == 0) {
                let want = feel.timing(Lane::Kick, h.2).1;
                assert!((ms(h.3) - want).abs() <= DRUM_JITTER_MS + 0.1);
            }
        }
    }

    #[test]
    fn hat_velocities_follow_the_beat() {
        // The hand-written rule, without a drummer's template.
        let (_, hits) = first_track_hits_with(Mood::Work, 3, Some(false));
        let mean = |f: &dyn Fn(u32) -> bool| {
            let v: Vec<f32> = hits
                .iter()
                .filter(|h| h.0 == Lane::Hat && f(h.2))
                .map(|h| h.4)
                .collect();
            assert!(!v.is_empty());
            v.iter().sum::<f32>() / v.len() as f32
        };
        let on_beat = mean(&|s| s % 4 == 0);
        let off_beat = mean(&|s| s % 4 == 2);
        assert!(on_beat - off_beat > 0.2, "on {on_beat}, off {off_beat}");
        assert!((0.3..=0.65).contains(&off_beat), "{off_beat}");
    }

    #[test]
    fn hats_follow_the_drummers_template() {
        for mood in [Mood::Focus, Mood::Work, Mood::Energize] {
            // The first seed whose first track has closed hats.
            let (seed, hits) = (1..20)
                .map(|seed| (seed, first_track_hits(mood, seed).1))
                .find(|(_, hits)| hits.iter().filter(|h| h.0 == Lane::Hat).count() > 20)
                .expect("a track with hats");
            // The feel that track rolled (the engine has moved on).
            let first = Engine::new_versioned(22_050.0, seed, mood, ReplayVersion::V2);
            assert!(first.drummer().is_some());
            let feel = first.track.feel;
            let hats: Vec<&LoggedHit> = hits.iter().filter(|h| h.0 == Lane::Hat).collect();
            for h in &hats {
                // Never above the template's level for its step, give or
                // take the humanising (±0.04 of the hats' level, 0.32).
                let ceiling = feel.velocity(Lane::Hat, h.2) + 0.04 / 0.32 + 1e-3;
                assert!(h.4 <= ceiling, "{mood:?}: {h:?}");
            }
            // Not one level throughout: the drummer's accents come through.
            let (lo, hi) = hats
                .iter()
                .fold((f32::MAX, 0.0f32), |(lo, hi), h| (lo.min(h.4), hi.max(h.4)));
            assert!(hi - lo > 0.2, "{mood:?}: {lo}..{hi}");
        }
    }

    #[test]
    fn the_template_changes_the_feel_not_the_notes() {
        let (_, with) = first_track_hits_with(Mood::Focus, 6, None);
        let (_, without) = first_track_hits_with(Mood::Focus, 6, Some(false));
        let steps = |hits: &[LoggedHit]| -> Vec<(Lane, u32, u32)> {
            hits.iter().map(|h| (h.0, h.1, h.2)).collect()
        };
        assert_eq!(steps(&with), steps(&without));
        assert_ne!(
            with.iter().map(|h| h.3).collect::<Vec<_>>(),
            without.iter().map(|h| h.3).collect::<Vec<_>>()
        );
    }

    #[test]
    fn pitched_timing_is_centred_on_the_grid() {
        let mut e = Engine::new(44_100.0, 4, Mood::Focus);
        let n = 4000;
        let mean_ms = (0..n)
            .map(|_| e.played(Role::Keys, 0.0, 0.0, 0.5, 10.0).0 as f32 / 44.1 - LOOKAHEAD_MS)
            .sum::<f32>()
            / n as f32;
        assert!(mean_ms.abs() < 0.5, "{mean_ms}");
    }

    /// The hook develops (C1): across a track at least three versions play,
    /// each variant keeps the hook's rhythm or its contour, the return and
    /// the B section play it as written, and at most one pass in four
    /// changes its rhythm.
    #[test]
    fn the_hook_develops_and_comes_back() {
        let contour = |l: &Line| -> Vec<i32> {
            let n: Vec<i32> = l.notes().iter().filter(|n| n.2 > 1).map(|n| n.1).collect();
            n.windows(2).map(|w| (w[1] - w[0]).signum()).collect()
        };
        // Onsets from the first, so a displaced rhythm is still the rhythm.
        let onsets = |l: &Line| -> Vec<u8> {
            let first = l.notes().first().map_or(0, |n| n.0);
            l.notes().iter().map(|n| n.0 - first).collect()
        };
        let (mut long, mut developed) = (0, 0);
        for mood in Mood::ALL {
            for seed in 1..30 {
                let e = Engine::new_versioned(11_025.0, seed, mood, ReplayVersion::V2);
                let hook = &e.track.hook;
                let song = &e.track.song;
                let passes = (song.bars as usize).div_ceil(4).min(MAX_PASSES);
                for v in 0..hook.variant_count {
                    for (a, b) in hook.lines.iter().zip(&hook.variants[v]) {
                        let (ca, cb) = (contour(a), contour(b));
                        let n = ca.len().min(cb.len());
                        let (oa, mut ob) = (onsets(a), onsets(b));
                        if hook.variant_ops[v] == Dev::Augment {
                            // The same rhythm at half speed.
                            ob.iter_mut().for_each(|o| *o /= 2);
                        }
                        let m = oa.len().min(ob.len());
                        assert!(
                            oa[..m] == ob[..m] || ca[..n] == cb[..n],
                            "{seed} {mood:?} {:?}: {:?} -> {:?}",
                            hook.variant_ops[v],
                            a.notes(),
                            b.notes()
                        );
                    }
                }
                assert_eq!(hook.plan[0], 0);
                for (p, &v) in hook.plan.iter().enumerate().take(passes) {
                    if matches!(song.at(p as u32 * 4).part, Part::Return | Part::B) {
                        assert_eq!(v, 0, "{seed} {mood:?} pass {p}");
                    }
                }
                // A section plays one version (K3): count each section's
                // run of passes once, from its first pass.
                let changes: Vec<usize> = (0..passes)
                    .filter(|&p| {
                        let v = hook.plan[p] as usize;
                        let first = song.at(p as u32 * 4).start as usize / 4 == p;
                        first && v > 0 && !hook.variant_ops[v - 1].keeps_rhythm()
                    })
                    .collect();
                for p in 0..passes {
                    let first = song.at(p as u32 * 4).start as usize / 4;
                    assert_eq!(hook.plan[p], hook.plan[first], "{seed} {mood:?} pass {p}");
                }
                assert!(changes.windows(2).all(|w| w[1] >= w[0] + 4), "{changes:?}");
                if passes >= 8 {
                    long += 1;
                    let mut seen: Vec<u8> = hook.plan[..passes].to_vec();
                    seen.sort_unstable();
                    seen.dedup();
                    if seen.len() >= 3 {
                        developed += 1;
                    }
                }
            }
        }
        assert!(
            developed * 10 >= long * 8,
            "{developed} of {long} tracks develop"
        );
    }

    /// Sleep's loops (C5): five to seven voices on loop lengths that share
    /// no factor, phrases of one to four notes in the register, levels
    /// close together; and every note sleep plays above the bass and pad
    /// is one of them.
    #[test]
    fn sleep_plays_loops_of_unequal_length() {
        fn gcd(a: u32, b: u32) -> u32 {
            if b == 0 {
                a
            } else {
                gcd(b, a % b)
            }
        }
        for seed in 1..20 {
            let e = Engine::new(8_000.0, seed, Mood::Sleep);
            let t = &e.track;
            assert!((LOOP_VOICES.0..=LOOP_VOICES.1).contains(&t.loop_count));
            let voices = &t.loops[..t.loop_count];
            for (i, a) in voices.iter().enumerate() {
                assert!((1..=LOOP_NOTES).contains(&a.len));
                assert!((LOOP_VEL.0..=LOOP_VEL.1).contains(&a.vel));
                for &(beat, note, len) in a.notes() {
                    assert!(beat < a.beats && len >= 2);
                    assert!(
                        (LOOP_REGISTER.0..=LOOP_REGISTER.1).contains(&note),
                        "{note}"
                    );
                }
                for b in &voices[i + 1..] {
                    assert_eq!(gcd(a.beats, b.beats), 1, "{} {}", a.beats, b.beats);
                }
            }
            if seed > 5 {
                continue;
            }
            let e = first_track(Mood::Sleep, seed);
            let loop_notes: Vec<i32> = voices
                .iter()
                .flat_map(|v| v.notes().iter().map(|n| n.1))
                .collect();
            assert!(!e.note_log.is_empty());
            for &(_, _, s, note) in &e.note_log {
                assert_eq!(s % 4, 0);
                assert!(loop_notes.contains(&note), "{seed}: {note}");
            }
        }
    }

    /// The bass plan (B2): a kick-locked bass plays only with the kick (or
    /// on chord changes, walk-ups, fills and ghosts); a gap-filling one
    /// never lands next to a kick; riffs repeat; walking bars change.
    #[test]
    fn harmony_colour_resolves_and_fits_the_hook() {
        let (mut events, mut reharms, mut slips) = (0, 0, 0);
        for seed in 1..80 {
            let e = Engine::new_versioned(8_000.0, seed, Mood::Focus, ReplayVersion::V2);
            let t = &e.track;
            for (pass, ev) in t.events.iter().enumerate() {
                let Some(c) = *ev else { continue };
                events += 1;
                let h = pass * 8 + 7;
                // bVII9 or iv, in the last half bar of a loop, into I.
                assert!(
                    (c.root, c.quality) == (10, Quality::Dom9)
                        || (c.root, c.quality) == (5, Quality::Min7),
                    "{c:?}"
                );
                assert_eq!(e.chord_at(h), c);
                assert!(e.onset_at(h) && e.span_at(h) == (h, 1));
                let next = e.chord_at(h + 1);
                assert!(next.root == 0 && next.quality.is_major(), "{next:?}");
                assert!(e.hook_fits(h, 1, c));
            }
            if let Some((start, len, c)) = t.pass_reharm {
                reharms += 1;
                let pass = start / 8;
                assert_eq!(t.hook.plan[pass], 0, "{seed}: not on a hook variant");
                assert_ne!(t.song.at(start as u32 / 2).part, Part::Outro);
                assert!(t.events[pass].is_none());
                assert_eq!(e.chord_at(start), c);
                assert_ne!(e.planned_chord_at(start), c);
                assert!(e.hook_fits(start, len, c));
                // No later pass but the outro.
                let later = (pass as u32 + 1) * 4;
                assert!(later >= t.song.bars || t.song.at(later).part == Part::Outro);
            }
            // Side-slips: a half-bar chord a half step off the next one.
            let h = &t.harmony[0];
            for slot in 0..h.slots {
                let next = h.chord((slot + 1) % h.slots);
                let c = h.chord(slot);
                let d = (c.root - next.root).rem_euclid(12);
                if h.is_onset(slot)
                    && h.span(slot).1 == 1
                    && (d == 1 || d == 11)
                    && c.quality == next.quality
                {
                    slips += 1;
                }
            }
        }
        assert!(
            events > 5 && reharms > 5 && slips > 5,
            "{events} {reharms} {slips}"
        );
        // Sleep stays plain.
        for seed in 1..20 {
            let e = Engine::new_versioned(8_000.0, seed, Mood::Sleep, ReplayVersion::V2);
            assert!(e.track.events.iter().all(Option::is_none));
            assert!(e.track.pass_reharm.is_none());
        }
    }

    #[test]
    fn layers_roll_per_mood_and_stay_in_shape() {
        let count = |mood: Mood| {
            let (mut fig, mut ost, mut chop) = (0, 0, 0);
            for seed in 1..120 {
                let e = Engine::new(8_000.0, seed, mood);
                let t = &e.track;
                if let Some(f) = t.figure {
                    fig += 1;
                    assert!(f.cycle == 20 || f.cycle == 48);
                    assert!(f.len >= 1 && f.notes[0].0 == 0);
                    let steps: Vec<u8> = f.notes[..f.len].iter().map(|n| n.0).collect();
                    assert!(steps.windows(2).all(|w| w[0] < w[1]), "{steps:?}");
                    for &(step, deg, len) in &f.notes[..f.len] {
                        assert!(len >= 1 && (step as u32 + len as u32) <= f.cycle);
                        let c = e.chord_at(0);
                        let n = e.figure_pitch(c, deg);
                        assert!((FIGURE_REGISTER.0..=FIGURE_REGISTER.1).contains(&n));
                        let iv = (n - t.key - c.root).rem_euclid(12);
                        assert!(c
                            .quality
                            .intervals()
                            .iter()
                            .any(|&x| x.rem_euclid(12) == iv));
                    }
                }
                if let Some(o) = t.ostinato {
                    ost += 1;
                    assert!(o.len == 3 || o.len == 5);
                    assert!(o.cell[0] < 2);
                    if let Some((b0, b1)) = o.bass {
                        let sec = t.song.at(b0);
                        assert!(matches!(sec.part, Part::Groove | Part::Hook));
                        assert_eq!((b0, b1), (sec.start, sec.end()));
                    }
                }
                if let Chop::Slices(b0) = t.chop {
                    let sec = t.song.at(b0);
                    assert_eq!(sec.part, Part::B);
                    assert!(b0 + 2 <= sec.end());
                    // Slices 1 and 4 stay; 2 and 3 trade places.
                    let first = e.sliced_line(b0, b0);
                    let a: Vec<_> = e.slice_notes(0).map(|n| n.1).collect();
                    let c: Vec<_> = e.slice_notes(2).map(|n| n.1).collect();
                    let got: Vec<_> = first.notes().iter().map(|n| n.1).collect();
                    assert_eq!(got, [a, c].concat());
                }
                if t.chop != Chop::None {
                    chop += 1;
                }
            }
            (fig, ost, chop)
        };
        let (fig, ost, chop) = count(Mood::Work);
        assert!(fig > 5 && ost > 15 && chop > 3, "work {fig} {ost} {chop}");
        let (fig, ost, _) = count(Mood::Relax);
        assert!(fig > 15 && ost == 0, "relax {fig} {ost}");
        assert_eq!(count(Mood::Sleep), (0, 0, 0));
    }

    #[test]
    fn the_bass_doubles_the_ostinato() {
        let seed = (1..200)
            .find(|&s| {
                let e = Engine::new(8_000.0, s, Mood::Energize);
                e.track
                    .ostinato
                    .is_some_and(|o| o.bass.is_some_and(|b| b.0 < 20))
            })
            .unwrap();
        let mut e = Engine::new(8_000.0, seed, Mood::Energize);
        let (b0, b1) = e.track.ostinato.unwrap().bass.unwrap();
        let bars = b1 + 1;
        let spb = (8_000.0 * 60.0 / e.track.bpm * 4.0) as usize;
        let mut buf = vec![0.0f32; spb * 2 * bars as usize + 4096];
        e.render(&mut buf);
        let window: Vec<_> = e
            .bass_log
            .iter()
            .filter(|n| (b0..b1).contains(&n.0))
            .collect();
        assert!(window.len() as u32 >= 4 * (b1 - b0), "{}", window.len());
        for &&(_, step, note) in &window {
            assert_eq!(step % 2, 0);
            assert!(
                (OSTINATO_BASS.0..=OSTINATO_BASS.1).contains(&note),
                "{note}"
            );
        }
    }

    #[test]
    fn bass_lines_follow_their_plan() {
        let mut seen = [false; 3];
        for seed in 1..60 {
            let e = Engine::new_versioned(8_000.0, seed, Mood::Work, ReplayVersion::V2);
            let lock = e.bass_lock;
            let k = match lock {
                Lock::Kick => 0,
                Lock::Gaps => 1,
                Lock::Pattern if e.bass_riff.is_some() => 2,
                Lock::Pattern => continue,
            };
            if seen[k] {
                continue;
            }
            seen[k] = true;
            // The first track's riff: `first_track_hits` returns the
            // engine once the second track has begun.
            let first_riff = e.bass_riff;
            let (e, hits) = first_track_hits(Mood::Work, seed);
            let kicks: Vec<(u32, u32)> = hits
                .iter()
                .filter(|h| h.0 == Lane::Kick)
                .map(|h| (h.1, h.2))
                .collect();
            let bass: Vec<(u32, u32)> = e.bass_log.iter().map(|n| (n.0, n.1)).collect();
            assert!(bass.len() > 50, "{seed}: {}", bass.len());
            // Off the chord changes and the walk and fill steps (10..16)
            // and the ghost (7).
            let free = |&&(_, st): &&(u32, u32)| st % 8 != 0 && st < 10 && st != 7;
            match lock {
                Lock::Kick => {
                    let off = bass
                        .iter()
                        .filter(free)
                        .filter(|b| !kicks.contains(b))
                        .count();
                    assert!(off * 10 <= bass.len(), "{seed}: {off} of {}", bass.len());
                }
                Lock::Gaps => {
                    let near = bass
                        .iter()
                        .filter(free)
                        .filter(|&&(b, st)| {
                            kicks.contains(&(b, st)) || kicks.contains(&(b, st + 1))
                        })
                        .count();
                    assert!(near * 10 <= bass.len(), "{seed}: {near} of {}", bass.len());
                }
                Lock::Pattern => {
                    let riff = first_riff.expect("a riff");
                    assert!(riff.iter().filter(|&&c| c != b'.').count() >= 7);
                }
            }
        }
        assert!(seen.iter().all(|&s| s), "{seen:?}");
    }

    /// A guide-tone line (C2) passes the counterpoint filter against the
    /// hook: consonant with it on beats 1 and 3, always under it, chord
    /// tones only, few onsets together; and the comping thins to shells
    /// while it plays with the hook.
    #[test]
    fn a_guide_tone_line_sits_under_the_hook() {
        let mut tracks = 0;
        let (mut onsets, mut together) = (0, 0);
        for mood in [Mood::Focus, Mood::Work, Mood::Relax, Mood::Energize] {
            for seed in 1..60 {
                let e = Engine::new_versioned(8_000.0, seed, mood, ReplayVersion::V2);
                let hook = &e.track.hook;
                if hook.second != Second::Guide {
                    continue;
                }
                tracks += 1;
                let h = &e.track.harmony[0];
                for i in 0..h.bars() as usize {
                    let (g, l) = (&hook.answers[i], &hook.lines[i]);
                    assert!(!g.is_empty(), "{seed} {mood:?} bar {i}");
                    for &(st, n, len) in g.notes() {
                        onsets += 1;
                        if l.at(st as u32).is_some() {
                            together += 1;
                        }
                        let chord = h.chord(2 * i + usize::from(st >= 8));
                        let pc = (n - e.track.key - chord.root).rem_euclid(12);
                        assert!(chord.quality.intervals().iter().any(|iv| iv % 12 == pc));
                        for t in st as u32..(st + len) as u32 {
                            if let Some(hn) = l.sounding(t) {
                                assert!(n < hn, "{seed} {mood:?}: {n} over {hn}");
                                if t % 8 == 0 {
                                    let iv = (hn - n).rem_euclid(12);
                                    assert!(matches!(iv, 0 | 3 | 4 | 7 | 8 | 9), "{iv}");
                                }
                            }
                        }
                    }
                }
                let both = Layers(Layers::KEYS | Layers::BASS | Layers::LEAD | Layers::COUNTER);
                assert_eq!(e.keys_style(both), Style::Shell);
            }
        }
        assert!(tracks >= 10, "{tracks}");
        assert!(
            together * 4 <= onsets,
            "{together} of {onsets} onsets with the hook"
        );
    }

    #[test]
    fn a_chords_top_note_is_its_loudest_and_earliest() {
        // Velocity keeps a little randomness, and how much shows depends on
        // the seed (74% to 91% over seeds 1 to 8), so pool three.
        let (mut chords, mut led) = (0, 0);
        for seed in 2..5 {
            let mut e = Engine::new_versioned(44_100.0, seed, Mood::Focus, ReplayVersion::V2);
            let mut buf = vec![0.0f32; 2 * 4096];
            for _ in 0..200 {
                e.render(&mut buf);
            }
            // Voice many chords off the downbeat (no anticipated bass).
            for _ in 0..200 {
                e.chord_log.clear();
                e.step = 6;
                let v = e.keys_voicing;
                if v.notes().len() < 3 {
                    e.render(&mut buf);
                    continue;
                }
                // Right after another chord: not a phrase start, so not rolled.
                e.perf.last_chord = e.frame;
                e.strum(v, Pick::All, 0.3, 0.5, 0.0);
                let log = &e.chord_log;
                let top = log.iter().max_by_key(|n| n.0).unwrap();
                if log
                    .iter()
                    .all(|n| n.0 == top.0 || (n.2 < top.2 && n.1 > top.1))
                {
                    led += 1;
                }
                chords += 1;
                e.render(&mut buf);
            }
        }
        assert!(
            chords > 150 && led as f32 > 0.85 * chords as f32,
            "{led} of {chords}"
        );
    }

    #[test]
    fn the_band_drifts_together_and_stays_on_the_grid() {
        let mut p = Performance::new(5);
        p.roll();
        let (keys, lead) = (Role::Keys as usize, Role::Lead as usize);
        let mut pairs = Vec::new();
        // A track is about 300 eighth notes.
        for _ in 0..300 {
            p.step();
            pairs.push((p.drift_ms[keys], p.drift_ms[lead]));
        }
        let n = pairs.len() as f32;
        let (ma, mb) = (
            pairs.iter().map(|x| x.0).sum::<f32>() / n,
            pairs.iter().map(|x| x.1).sum::<f32>() / n,
        );
        let cov = pairs.iter().map(|x| (x.0 - ma) * (x.1 - mb)).sum::<f32>();
        let va = pairs.iter().map(|x| (x.0 - ma).powi(2)).sum::<f32>();
        let vb = pairs.iter().map(|x| (x.1 - mb).powi(2)).sum::<f32>();
        let corr = cov / (va * vb).sqrt();
        assert!(corr > 0.4, "{corr}");
        // Centred: the mean over a track is small next to the deviation.
        assert!(ma.abs() < 0.5 * p.deviation_ms, "{ma}");
        let sd = (va / n).sqrt();
        assert!(
            (0.3 * p.deviation_ms..2.0 * p.deviation_ms).contains(&sd),
            "{sd}"
        );
    }

    /// A small kit of decaying noise bursts, one per lane and layer.
    fn test_bank() -> SampleBank {
        let mut b = SampleBank::new();
        let k = b.add_kit("test kit");
        let mut rng = Rng::new(1);
        for lane in [Lane::Kick, Lane::Snare, Lane::Hat, Lane::OpenHat] {
            for layer in 0..2 {
                for _ in 0..2 {
                    let data = (0..2000)
                        .map(|i| rng.bipolar() * (-(i as f32) / 400.0).exp())
                        .collect::<Vec<f32>>();
                    b.add(k, lane, layer, 8000.0, to_pcm(&data));
                }
            }
        }
        b
    }

    #[test]
    fn a_loaded_kit_plays_and_the_music_stays_the_same() {
        let sr = 11_025.0;
        let mut plain = Engine::new_versioned(sr, 6, Mood::Focus, ReplayVersion::V2);
        let mut sampled = Engine::new_versioned(sr, 6, Mood::Focus, ReplayVersion::V2);
        sampled.load_samples(test_bank());
        assert_eq!(plain.drum_kit(), "808");
        assert_eq!(sampled.drum_kit(), "test kit");
        let mut a = vec![0.0; 11_025 * 2];
        let mut b = vec![0.0; 11_025 * 2];
        let mut heard_sample = false;
        for _ in 0..40 {
            plain.render(&mut a);
            sampled.render(&mut b);
            heard_sample |= sampled
                .voices
                .iter()
                .any(|v| matches!(v.kind, Kind::Sample { .. }));
            assert!(b.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        }
        assert!(heard_sample, "no sampled voice ever played");
        assert_ne!(a, b, "the samples changed nothing");
        // Same composition: same tracks, chords and drum hits.
        let (sa, sb) = (plain.status(), sampled.status());
        assert_eq!(
            (sa.track, sa.bar, sa.progression),
            (sb.track, sb.bar, sb.progression)
        );
        assert_eq!(plain.hit_log.len(), sampled.hit_log.len());
        // The rim has no samples in this kit: it falls back to the 808 rim.
        assert!(!sampled.bank.has(0, Lane::Rim));
    }

    /// A test e-piano: decaying sines a fifth apart, two layers.
    fn test_keys(b: &mut SampleBank, sr: f32) {
        let i = b.add_instrument("test keys", Inst::EPiano, &[0.0, 0.5], 0.08);
        for (layer, amp) in [(0u8, 0.3f32), (1, 0.8)] {
            for root in [48u8, 55, 62, 69, 76] {
                let hz = crate::theory::midi_to_hz(root as f32);
                let data = (0..(sr as usize))
                    .map(|n| {
                        let t = n as f32 / sr;
                        amp * (core::f32::consts::TAU * hz * t).sin() * (-t * 3.0).exp()
                    })
                    .collect::<Vec<f32>>();
                let buf = b.add_note_sample(sr, to_pcm(&data));
                b.add_zone(
                    i,
                    root.saturating_sub(3),
                    root + 3,
                    layer,
                    buf,
                    root as f32,
                    0.0,
                );
            }
        }
    }

    #[test]
    fn a_sampled_e_piano_plays_and_the_music_stays_the_same() {
        let sr = 11_025.0;
        // A seed whose first track has the e-piano on keys.
        let seed = (1..200)
            .find(|&s| {
                Engine::new_versioned(sr, s, Mood::Focus, ReplayVersion::V2)
                    .track
                    .inst[Role::Keys as usize]
                    == Inst::EPiano
            })
            .expect("some seed plays the e-piano");
        let mut plain = Engine::new_versioned(sr, seed, Mood::Focus, ReplayVersion::V2);
        let mut sampled = Engine::new_versioned(sr, seed, Mood::Focus, ReplayVersion::V2);
        let mut bank = SampleBank::new();
        test_keys(&mut bank, 8000.0);
        sampled.load_samples(bank);
        sampled.force_sampled(Some(true));
        assert_eq!(sampled.instrument_name(Role::Keys as usize), "test keys");
        assert_eq!(sampled.status().sampled[Role::Keys as usize], Some(0));
        assert_eq!(plain.instrument_name(Role::Keys as usize), "e-piano");
        let mut a = vec![0.0; 11_025 * 2];
        let mut b = vec![0.0; 11_025 * 2];
        let mut heard = false;
        for _ in 0..30 {
            plain.render(&mut a);
            sampled.render(&mut b);
            heard |= sampled
                .voices
                .iter()
                .any(|v| matches!(v.kind, Kind::Sample { open: false, .. }) && v.bus == Bus::Keys);
            assert!(b.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        }
        assert!(heard, "no sampled note ever played");
        assert_ne!(a, b);
        // The random streams, and so the composition, did not move.
        assert_eq!(format!("{:?}", plain.rng), format!("{:?}", sampled.rng));
        assert_eq!(
            format!("{:?}", plain.kit_rng),
            format!("{:?}", sampled.kit_rng)
        );
        let (sa, sb) = (plain.status(), sampled.status());
        assert_eq!(
            (sa.track, sa.bar, sa.progression),
            (sb.track, sb.bar, sb.progression)
        );
        // Forced off, nothing is sampled.
        sampled.force_sampled(Some(false));
        assert_eq!(sampled.instrument_name(Role::Keys as usize), "e-piano");
    }

    #[test]
    fn resampled_keys_play_higher_recordings_slower() {
        let sr = 11_025.0;
        let seed = (1..200)
            .find(|&s| {
                Engine::new_versioned(sr, s, Mood::Focus, ReplayVersion::V2)
                    .track
                    .inst[Role::Keys as usize]
                    == Inst::EPiano
            })
            .expect("some seed plays the e-piano");
        let mut engines = [0u8, 4].map(|up| {
            let mut e = Engine::new_versioned(sr, seed, Mood::Focus, ReplayVersion::V2);
            let mut bank = SampleBank::new();
            test_keys(&mut bank, 8000.0);
            e.load_samples(bank);
            e.force_sampled(Some(true));
            e.force_resample(Some(up));
            e
        });
        assert_eq!(engines[0].keys_resample(), 0);
        assert_eq!(engines[1].keys_resample(), 4);
        // How each engine's keys notes play their recordings: the share
        // played slower than recorded. Test zones span ±3 keys, so the plain
        // ones are about half slower, the resampled ones (from 4 keys up)
        // all but those above the top zone.
        let mut out = vec![0.0; 2 * 512];
        let mut slower = [0u32; 2];
        let mut count = [0u32; 2];
        for _ in 0..600 {
            for (k, e) in engines.iter_mut().enumerate() {
                e.render(&mut out);
                assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
                for v in &e.voices {
                    if let Kind::Sample {
                        buf,
                        step,
                        pos: 0.0,
                        ..
                    } = v.kind
                    {
                        if v.bus == Bus::Keys {
                            let natural = e.bank.buffers[buf].rate as f64 / sr as f64;
                            slower[k] += (step < natural * 0.995) as u32;
                            count[k] += 1;
                        }
                    }
                }
            }
        }
        assert!(count[0] > 20 && count[1] > 20, "{count:?}");
        let share = |k: usize| slower[k] as f32 / count[k] as f32;
        assert!(share(1) > 0.9, "{}", share(1));
        assert!(share(0) < 0.8, "{}", share(0));
        // The music is the same.
        let [plain, resampled] = &engines;
        assert_eq!(format!("{:?}", plain.rng), format!("{:?}", resampled.rng));
        // The mood's share rolls it on some tracks, not all.
        let rolled: Vec<u8> = (1..200)
            .map(|s| {
                Engine::new_versioned(sr, s, Mood::Sleep, ReplayVersion::V2)
                    .track
                    .resample
            })
            .collect();
        assert!(rolled.iter().all(|&u| u == 0 || (2..=5).contains(&u)));
        let share = rolled.iter().filter(|&&u| u > 0).count() as f32 / rolled.len() as f32;
        assert!((0.3..0.7).contains(&share), "{share}");
        assert!((2..=5).all(|u| rolled.contains(&u)));
    }

    /// The rare lead (the flute's stand-in, a tenor sax) plays on about one
    /// track in ten or fewer, for the lead or the counter-melody, and never
    /// on sleep.
    #[test]
    fn the_rare_lead_is_rare() {
        let sax = || {
            let mut bank = SampleBank::new();
            let i = bank.add_instrument("test sax", RARE_LEAD, &[0.0], 0.05);
            let buf = bank.add_note_sample(8000.0, to_pcm(&[0.3; 800]));
            bank.add_zone(i, 0, 127, 0, buf, 72.0, 0.0);
            bank
        };
        for mood in Mood::ALL {
            let n = 300;
            let plays = (1..=n)
                .filter(|&seed| {
                    let mut e = Engine::new_versioned(11_025.0, seed, mood, ReplayVersion::V2);
                    e.load_samples(sax());
                    [Role::Lead, Role::Counter]
                        .iter()
                        .any(|&r| e.instrument_name(r as usize) == "test sax")
                })
                .count();
            let share = plays as f32 / n as f32;
            if mood == Mood::Sleep {
                assert_eq!(plays, 0, "the sax on sleep");
            } else {
                assert!(plays > 0 && share <= 0.11, "{mood:?}: {share:.3}");
            }
        }
    }

    /// Hand percussion plays on about the mood's share of tracks (never
    /// on sleep), and takes nothing from the rest: with it forced off,
    /// every other hit lands where it did.
    #[test]
    fn percussion_is_a_layer_on_some_tracks() {
        for mood in Mood::ALL {
            let n = 200;
            let plays = (1..=n)
                .filter(|&seed| {
                    !Engine::new_versioned(11_025.0, seed, mood, ReplayVersion::V2)
                        .percussion()
                        .is_empty()
                })
                .count();
            let share = plays as f32 / n as f32;
            let want = mood.params().percussion;
            assert!(
                (share - want).abs() < 0.1,
                "{mood:?}: {share:.2} for {want}"
            );
        }
        let seed = (1..200)
            .find(|&s| {
                let e = Engine::new_versioned(22_050.0, s, Mood::Work, ReplayVersion::V2);
                !e.percussion().is_empty() && !e.track.perc_b_only
            })
            .expect("some work track has percussion from the start");
        let (_, with) = first_track_hits(Mood::Work, seed);
        let mut e = Engine::new_versioned(22_050.0, seed, Mood::Work, ReplayVersion::V2);
        assert!(e.force_percussion(Some("off")));
        assert!(!e.force_percussion(Some("no such part")));
        assert_eq!(e.percussion(), "");
        let mut buf = vec![0.0; 128];
        loop {
            let before = e.hit_log.len();
            e.render(&mut buf);
            if e.status().track != 1 {
                e.hit_log.truncate(before);
                break;
            }
        }
        let perc = |h: &&LoggedHit| Lane::PERC.contains(&h.0);
        let without: Vec<_> = e.hit_log.iter().filter(|h| !perc(h)).collect();
        let kit: Vec<_> = with.iter().filter(|h| !perc(h)).collect();
        assert!(with.iter().any(|h| perc(&h)), "no percussion hit");
        assert_eq!(kit.len(), without.len());
        assert!(kit.iter().zip(&without).all(|(a, b)| a == b));
    }

    /// No track plays the retired pluck bass, though the moods list it:
    /// its tracks get the round or the finger bass.
    #[test]
    fn the_pluck_bass_is_retired() {
        let mut swapped = 0;
        for mood in Mood::ALL {
            for seed in 1..=150 {
                let e = Engine::new(11_025.0, seed, mood);
                let bass = e.track.inst[Role::Bass as usize];
                assert_ne!(bass, RETIRED_BASS, "{mood:?} seed {seed}");
                swapped += usize::from(matches!(bass, Inst::RoundBass | Inst::FingerBass));
            }
        }
        assert!(swapped > 0);
        assert!(Mood::ALL
            .iter()
            .any(|m| m.params().basses.contains(&RETIRED_BASS)));
    }

    #[test]
    fn a_sampled_bass_plays_and_the_music_stays_the_same() {
        let sr = 11_025.0;
        let seed = (1..200)
            .find(|&s| {
                Engine::new_versioned(sr, s, Mood::Focus, ReplayVersion::V2)
                    .track
                    .inst[Role::Bass as usize]
                    == Inst::RoundBass
            })
            .expect("some seed plays the round bass");
        let mut plain = Engine::new_versioned(sr, seed, Mood::Focus, ReplayVersion::V2);
        let mut sampled = Engine::new_versioned(sr, seed, Mood::Focus, ReplayVersion::V2);
        let mut bank = SampleBank::new();
        let i = bank.add_instrument("test bass", Inst::RoundBass, &[0.0], 0.05);
        for root in [28u8, 40, 52] {
            let hz = crate::theory::midi_to_hz(root as f32);
            let data = (0..8000)
                .map(|n| {
                    let t = n as f32 / 8000.0;
                    0.6 * (core::f32::consts::TAU * hz * t).sin() * (-t * 2.0).exp()
                })
                .collect::<Vec<f32>>();
            let buf = bank.add_note_sample(8000.0, to_pcm(&data));
            bank.add_zone(
                i,
                root.saturating_sub(6),
                root + 5,
                0,
                buf,
                root as f32,
                0.0,
            );
        }
        sampled.load_samples(bank);
        sampled.force_sampled(Some(true));
        assert_eq!(sampled.instrument_name(Role::Bass as usize), "test bass");
        let mut a = vec![0.0; 11_025 * 2];
        let mut b = vec![0.0; 11_025 * 2];
        let mut heard = false;
        // Until the bass enters (intros may leave it out), within the track.
        while !heard && plain.status().track == 1 {
            plain.render(&mut a);
            sampled.render(&mut b);
            heard |= sampled
                .voices
                .iter()
                .any(|v| matches!(v.kind, Kind::Sample { .. }) && v.bus == Bus::Bass);
            assert!(b.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        }
        assert!(heard, "no sampled bass note ever played");
        assert_eq!(format!("{:?}", plain.rng), format!("{:?}", sampled.rng));
        assert_eq!(
            format!("{:?}", plain.kit_rng),
            format!("{:?}", sampled.kit_rng)
        );
        // Matched around E2, not middle C, over a second.
        let z = *sampled
            .bank
            .zones(0)
            .iter()
            .find(|z| z.root == 40.0)
            .unwrap();
        let buf = &sampled.bank.buffers[z.buffer];
        let n = (1.0 * buf.rate) as usize;
        let rms = (buf.data[..n].iter().map(|&s| pcm(s) * pcm(s)).sum::<f32>() / n as f32).sqrt()
            * buf.gain
            * 0.5;
        let want = synth::note_rms(Inst::RoundBass, 40.0, 0.5, sr, 1.0);
        assert!((20.0 * (rms / want).log10()).abs() < 0.5, "{rms} vs {want}");
    }

    #[test]
    fn instruments_added_later_play_as_if_loaded_at_once() {
        let sr = 11_025.0;
        // A track whose only e-piano is the keys (the sampled stand-in
        // could replace a lead or counter e-piano from the first note),
        // whose keys wait past the first second, and whose next track has
        // an e-piano.
        let seed = (1..200)
            .find(|&s| {
                let mut e = Engine::new_versioned(sr, s, Mood::Focus, ReplayVersion::V2);
                let inst = e.track.inst;
                if inst[Role::Keys as usize] != Inst::EPiano
                    || inst.iter().filter(|&&i| i == Inst::EPiano).count() != 1
                {
                    return false;
                }
                e.render(&mut vec![0.0; 2 * 11_025]);
                if !e.chord_log.is_empty() {
                    return false;
                }
                // And whose next track has an e-piano (in another role: the
                // keys never repeat), so the added samples have something
                // to play.
                e.apply(crate::Command::Skip);
                while e.status().track < 2 {
                    e.render(&mut vec![0.0; 2 * 512]);
                }
                e.track.inst.contains(&Inst::EPiano)
            })
            .unwrap();
        // At once: drums and keys together.
        let mut at_once = Engine::new_versioned(sr, seed, Mood::Focus, ReplayVersion::V2);
        let mut all = test_bank();
        test_keys(&mut all, 8000.0);
        at_once.load_samples(all);
        // Later: drums first, keys added after a second of music.
        let mut later = Engine::new_versioned(sr, seed, Mood::Focus, ReplayVersion::V2);
        later.load_samples(test_bank());
        let mut keys = SampleBank::new();
        test_keys(&mut keys, 8000.0);
        // Their levels stored in advance, as the web app's are.
        for layer in 0..2 {
            let gain = crate::sampler::instrument_level(&keys, 0, layer);
            keys.set_level(0, layer, gain);
        }
        let mut a = vec![0.0; 2 * 11_025];
        let mut b = vec![0.0; 2 * 11_025];
        at_once.render(&mut a);
        later.render(&mut b);
        assert_eq!(
            a, b,
            "the first second, before any e-piano note, is the same"
        );
        later.add_instruments(keys);
        assert_eq!(later.drum_kit(), "test kit", "the drums stay");
        // Same gains, same buffers.
        let gains = |e: &Engine| {
            let mut g: Vec<u32> = e.bank.buffers.iter().map(|b| b.gain.to_bits()).collect();
            g.sort_unstable();
            g
        };
        assert_eq!(gains(&at_once), gains(&later));
        at_once.force_sampled(Some(true));
        later.force_sampled(Some(true));
        // The track playing keeps its sound: the e-piano stays synthesized.
        assert_eq!(at_once.instrument_name(Role::Keys as usize), "test keys");
        assert_eq!(later.instrument_name(Role::Keys as usize), "e-piano");
        // From the next track on, the two play alike.
        for e in [&mut at_once, &mut later] {
            e.apply(crate::Command::Skip);
            while e.status().track < 2 {
                e.render(&mut vec![0.0; 2 * 512]);
            }
        }
        let (sa, sb) = (at_once.status(), later.status());
        assert_eq!((sa.track, sa.bar), (sb.track, sb.bar));
        assert_eq!(
            later.instrument_name(Role::Keys as usize),
            at_once.instrument_name(Role::Keys as usize)
        );
        let mut heard = false;
        // Through the whole track: the e-piano's role may enter late.
        while !heard && later.status().track < 3 {
            at_once.render(&mut a);
            later.render(&mut b);
            heard |= later
                .voices
                .iter()
                .any(|v| matches!(v.kind, Kind::Sample { open: false, .. }));
        }
        assert!(heard, "the added instrument plays on the next track");
    }

    #[test]
    fn a_sampled_instrument_is_level_matched() {
        let mut bank = SampleBank::new();
        test_keys(&mut bank, 8000.0);
        let mut e = Engine::new(44_100.0, 1, Mood::Focus);
        e.load_samples(bank);
        // Each layer at its middle velocity (layers from 0 and 0.5): the
        // zone near middle C within a decibel of the synth over 300 ms (the
        // median zone is exact; the others keep their own levels). The
        // loud recordings are 8.5 dB louder than the soft ones, but both
        // layers end up where the synth is at their velocity.
        for (layer, vel) in [(0u8, 0.25f32), (1, 0.75)] {
            let z = *e
                .bank
                .zones(0)
                .iter()
                .find(|z| z.layer == layer && z.root == 62.0)
                .unwrap();
            let b = &e.bank.buffers[z.buffer];
            let n = (0.3 * b.rate) as usize;
            let rms = (b.data[..n].iter().map(|&s| pcm(s) * pcm(s)).sum::<f32>() / n as f32).sqrt()
                * b.gain
                * vel;
            let want = synth::note_rms(Inst::EPiano, 62.0, vel, 44_100.0, 0.3);
            assert!(
                (20.0 * (rms / want).log10()).abs() < 1.0,
                "layer {layer}: {rms} vs {want}"
            );
        }
    }

    #[test]
    fn sampled_voices_are_level_matched() {
        let mut e = Engine::new(44_100.0, 1, Mood::Focus);
        e.load_samples(test_bank());
        for b in &e.bank.buffers {
            let lane = b.lane.unwrap();
            let window = if lane == Lane::Kick { 0.4 } else { 0.2 };
            let n = (window * b.rate) as usize;
            let m = n.min(b.data.len());
            let rms = (b.data[..m].iter().map(|&s| pcm(s) * pcm(s)).sum::<f32>() / n as f32).sqrt();
            let want = synth::reference_rms(lane, 44_100.0, window)
                * if lane == Lane::Kick {
                    db_to_gain(SAMPLED_KICK_TRIM_DB)
                } else {
                    1.0
                };
            assert!((20.0 * (rms * b.gain / want).log10()).abs() < 0.01);
        }
    }

    /// Play the first track of `mood` from `seed` through and return the
    /// engine (its logs hold the track).
    fn first_track(mood: Mood, seed: u64) -> Engine {
        let mut e = Engine::new(8_000.0, seed, mood);
        let mut buf = vec![0.0; 256];
        loop {
            let before = e.note_log.len();
            e.render(&mut buf);
            if e.status().track != 1 {
                // Leave out what the next track logged (its bars count from
                // 0 again).
                e.note_log.truncate(before);
                return e;
            }
        }
    }

    /// The lead notes of `bar` as (step, note).
    fn lead_bar(e: &Engine, role: Role, bar: u32) -> Vec<(u32, i32)> {
        e.note_log
            .iter()
            .filter(|n| n.0 == role && n.1 == bar)
            .map(|n| (n.2, n.3))
            .collect()
    }

    /// Every bar of the hook and return sections plays the version of the
    /// hook planned for its pass (C1), and the return plays it as written.
    #[test]
    fn the_hook_plays_its_planned_versions() {
        let mut checked = 0;
        for mood in [Mood::Focus, Mood::Work, Mood::Energize, Mood::Relax] {
            for seed in 1..4 {
                let first = Engine::new(8_000.0, seed, mood);
                let song = first.track.song;
                let hook = first.track.hook;
                let loop_bars = first.track.harmony[0].bars();
                let e = first_track(mood, seed);
                for sec in song.sections() {
                    if !matches!(sec.part, Part::Hook | Part::Return) {
                        continue;
                    }
                    let shift = if sec.hook_octave { hook.octave } else { 0 };
                    for b in sec.start..sec.end() {
                        if sec.part == Part::Return && b + 1 == sec.end() {
                            continue;
                        }
                        let lb = ((b - sec.start) % loop_bars) as usize;
                        let line = if sec.part == Part::Return {
                            hook.lines[lb]
                        } else {
                            *hook.line((b / 4) as usize, lb)
                        };
                        let want: Vec<(u32, i32)> = line
                            .notes()
                            .iter()
                            .map(|n| (n.0 as u32, n.1 + shift))
                            .collect();
                        assert_eq!(
                            lead_bar(&e, Role::Lead, b),
                            want,
                            "{mood:?} seed {seed}: bar {b} of {sec:?}"
                        );
                        checked += 1;
                    }
                    let notes: usize = (sec.start..sec.end())
                        .map(|b| lead_bar(&e, Role::Lead, b).len())
                        .sum();
                    assert!(notes > 0, "{mood:?} seed {seed}: silent {sec:?}");
                }
            }
        }
        assert!(checked > 50, "{checked}");
    }

    /// A keys-only intro that reveals the hook plays one of its notes in
    /// the first two bars, two in the next two, the strongest first.
    #[test]
    fn a_revealing_intro_adds_a_note_every_two_bars() {
        let mut seen = 0;
        for seed in 1..60 {
            let first = Engine::new_versioned(8_000.0, seed, Mood::Focus, ReplayVersion::V2);
            let (song, hook) = (first.track.song, first.track.hook);
            let intro = song.sections()[0];
            if intro.part != Part::Intro || intro.layers.has(Layers::LEAD) || !hook.reveal {
                continue;
            }
            // Only the intro of the first track (the next track's bars
            // count from 0 again).
            let mut e = Engine::new_versioned(8_000.0, seed, Mood::Focus, ReplayVersion::V2);
            let mut buf = vec![0.0; 256];
            while e.bar < intro.end().min(4) && e.status().track == 1 {
                e.render(&mut buf);
            }
            for b in intro.start..intro.end().min(4) {
                let played = lead_bar(&e, Role::Lead, b);
                let line = *hook.line(0, b as usize % first.track.harmony[0].bars() as usize);
                let allowed = (b - intro.start) as usize / 2 + 1;
                assert!(
                    played.len() <= allowed.min(line.notes().len()),
                    "{seed} bar {b}: {played:?}"
                );
                for (step, _) in &played {
                    assert!(metric_rank(&line, *step as u8) < allowed);
                }
            }
            seen += 1;
        }
        assert!(seen >= 3, "{seen}");
    }

    #[test]
    fn the_counter_answers_only_in_the_hooks_rests() {
        let mut answered = 0;
        for seed in 1..12 {
            let e = first_track(Mood::Work, seed);
            let leads: Vec<u32> = e
                .note_log
                .iter()
                .filter(|n| n.0 == Role::Lead)
                .map(|n| n.1)
                .collect();
            for n in e.note_log.iter().filter(|n| n.0 == Role::Counter) {
                assert!(
                    !leads.contains(&n.1),
                    "seed {seed}: counter over the hook in bar {}",
                    n.1
                );
                answered += 1;
            }
        }
        assert!(answered > 0);
    }

    #[test]
    fn the_groove_loops_and_the_breakdown_drops_it() {
        for (mood, seed) in [(Mood::Focus, 2), (Mood::Work, 4), (Mood::Energize, 6)] {
            let song = Engine::new_versioned(22_050.0, seed, mood, ReplayVersion::V2)
                .track
                .song;
            let (_, hits) = first_track_hits(mood, seed);
            let bar_hits = |bar: u32| -> Vec<(Lane, u32)> {
                hits.iter()
                    .filter(|h| h.1 == bar)
                    .map(|h| (h.0, h.2))
                    .collect()
            };
            for sec in song.sections() {
                let drums = (sec.start..sec.end()).any(|b| !bar_hits(b).is_empty());
                match sec.part {
                    Part::Breakdown | Part::Intro | Part::Outro => {
                        assert!(!drums, "{mood:?}: drums in the {:?}", sec.part)
                    }
                    Part::Groove | Part::Hook | Part::Return => {
                        assert!(drums, "{mood:?}: no drums in the {:?}", sec.part);
                        // Every two bars the same hits, the section's last
                        // bar (fills, drops) aside.
                        for b in sec.start + 2..sec.end() - 1 {
                            assert_eq!(bar_hits(b), bar_hits(b - 2), "{mood:?} bar {b}");
                        }
                    }
                    Part::B => {}
                }
            }
        }
    }

    /// A section with the kick-in device (C3) brings the drums back on the
    /// kick alone for its first bar, then the full kit.
    #[test]
    fn drums_can_come_back_on_the_kick_alone() {
        let mut seen = 0;
        for seed in 1..40 {
            let first = Engine::new_versioned(8_000.0, seed, Mood::Work, ReplayVersion::V2);
            let Some(sec) = first
                .track
                .song
                .sections()
                .iter()
                .find(|s| s.device == Device::KickIn)
                .copied()
            else {
                continue;
            };
            let (_, hits) = first_track_hits(Mood::Work, seed);
            let bar = |b: u32| hits.iter().filter(move |h| h.1 == b).map(|h| h.0);
            assert!(bar(sec.start).all(|l| l == Lane::Kick), "seed {seed}");
            assert!(bar(sec.start).count() > 0, "seed {seed}");
            assert!(bar(sec.start + 1).any(|l| l != Lane::Kick), "seed {seed}");
            seen += 1;
            if seen == 3 {
                break;
            }
        }
        assert!(seen >= 2, "{seen}");
    }

    #[test]
    fn tracks_stay_in_their_planned_duration_range() {
        for mood in Mood::ALL {
            // Version 1 has shorter forms, with Work scaled up by K3.
            let k = mood.params().track_length;
            for seed in 0..20 {
                let e = Engine::new_versioned(8_000.0, seed, mood, ReplayVersion::V1);
                let secs = e.track.song.bars as f32 * 240.0 / e.track.bpm;
                // A beat tape is about half as long (C3).
                let range = if form::FORMS[e.track.song.form].name == "beat tape" {
                    45.0 * k..=110.0 * k
                } else {
                    100.0 * k..=200.0 * k
                };
                assert!(
                    range.contains(&secs),
                    "{mood:?} seed {seed}: {secs} s, {} {:?}",
                    form::FORMS[e.track.song.form].name,
                    e.track
                        .song
                        .sections()
                        .iter()
                        .map(|s| (s.part.name(), s.bars))
                        .collect::<Vec<_>>()
                );
                if mood == Mood::Work {
                    let long = Engine::new_versioned(8_000.0, seed, mood, ReplayVersion::V2);
                    let secs = long.track.song.bars as f32 * 240.0 / long.track.bpm;
                    assert!(
                        (300.0..=360.0).contains(&secs),
                        "Work V2 seed {seed}: {secs} s"
                    );
                }
            }
        }
    }

    /// Render `seconds` and return the peak level.
    fn peak(e: &mut Engine, seconds: f32) -> f32 {
        let mut buf = vec![0.0; (seconds * e.sr) as usize * 2];
        e.render(&mut buf);
        buf.iter().fold(0.0, |m, x| m.max(x.abs()))
    }

    #[test]
    fn pause_fades_out_holds_still_and_play_resumes() {
        let mut e = Engine::new(8_000.0, 2, Mood::Work);
        assert!(peak(&mut e, 20.0) > 0.01);
        e.apply(Command::Pause);
        peak(&mut e, PAUSE_FADE_S + 0.01);
        let st = e.status();
        assert!(!st.playing);
        // Silent, and nothing moves on.
        assert_eq!(peak(&mut e, 5.0), 0.0);
        let held = e.status();
        assert_eq!(
            (held.bar, held.track, held.elapsed_s),
            (st.bar, st.track, st.elapsed_s)
        );
        assert!(held.rms < 0.01);
        e.apply(Command::Play);
        assert!(peak(&mut e, 4.0) > 0.01);
        assert!(e.status().playing && e.status().elapsed_s > st.elapsed_s);
    }

    #[test]
    fn v7_adds_a_pulse_to_work_mood_arrivals() {
        let render = |version, mood, commands: &[Command]| {
            let mut engine = Engine::new_versioned(8000.0, 17, mood, version);
            let mut intro = [0.0; 16_000];
            engine.render(&mut intro);
            for &command in commands {
                engine.apply(command);
            }
            let mut mix = vec![0.0; 4 * intro.len()];
            engine.render(&mut mix);
            mix
        };
        let switch = Command::SetMood(Mood::Work);
        let before = render(ReplayVersion::V6, Mood::Relax, &[switch]);
        let after = render(ReplayVersion::V7, Mood::Relax, &[switch]);
        assert!(after
            .iter()
            .all(|sample| sample.is_finite() && sample.abs() <= 1.0));
        assert_ne!(before, after);
        assert_eq!(
            render(ReplayVersion::V6, Mood::Work, &[Command::Skip]),
            render(ReplayVersion::V7, Mood::Work, &[Command::Skip])
        );
        let restore = |version| {
            render(
                version,
                Mood::Relax,
                &[
                    switch,
                    Command::SetReplay {
                        seed: 1,
                        track: 1,
                        version,
                    },
                ],
            )
        };
        assert_eq!(restore(ReplayVersion::V6), restore(ReplayVersion::V7));
    }

    #[test]
    fn skip_moves_on_to_the_next_track() {
        let mut e = Engine::new(8_000.0, 3, Mood::Focus);
        peak(&mut e, 5.0);
        e.apply(Command::Skip);
        // A quick fade, then the next track from its start.
        peak(&mut e, SWITCH_OUT_S - 0.05);
        assert_eq!(e.status().track, 1, "not before the fade is out");
        peak(&mut e, 0.1);
        assert_eq!(e.status().track, 2);
        assert!(e.status().track_elapsed_s < 0.1);
        // And it only skips once.
        peak(&mut e, 20.0);
        assert_eq!(e.status().track, 2);
    }

    #[test]
    fn a_mood_change_fades_out_and_starts_the_new_mood() {
        let sr = 8_000.0;
        let mut e = Engine::new(sr, 5, Mood::Focus);
        // The noise beds off, to hear the music alone.
        for t in Texture::ALL {
            e.set_texture(t, Some(0.0));
        }
        peak(&mut e, 20.0);
        let before = peak(&mut e, 1.0);
        e.apply(Command::SetMood(Mood::Energize));
        peak(&mut e, SWITCH_OUT_S * 0.75);
        // The fade's last stretch: well down.
        let tail = peak(&mut e, SWITCH_OUT_S * 0.2);
        assert!(tail < before * 0.25, "{tail} vs {before}");
        peak(&mut e, 0.1);
        let st = e.status();
        assert_eq!((st.mood, st.track), (Mood::Energize, 2));
        // The new track comes in: sound within its first seconds.
        assert!(peak(&mut e, 3.0) > 0.01);
    }

    #[test]
    fn a_switch_asked_while_paused_happens_on_play() {
        let mut e = Engine::new(8_000.0, 3, Mood::Relax);
        peak(&mut e, 5.0);
        e.apply(Command::Pause);
        peak(&mut e, 2.0);
        e.apply(Command::Skip);
        peak(&mut e, 1.0);
        assert_eq!(e.status().track, 1);
        e.apply(Command::Play);
        peak(&mut e, 0.05);
        assert_eq!(e.status().track, 2);
    }

    #[test]
    fn a_new_seed_plays_what_a_fresh_engine_would() {
        let sr = 8_000.0;
        let mut e = Engine::new(sr, 11, Mood::Relax);
        peak(&mut e, 10.0);
        e.apply(Command::SetSeed(42));
        while e.status().seed != 42 {
            peak(&mut e, 0.5);
        }
        let mut fresh = Engine::new(sr, 42, Mood::Relax);
        let summary = |st: Status| (st.track, st.key, st.bpm, st.progression, st.bars, st.melody);
        for _ in 0..2 {
            assert_eq!(summary(e.status()), summary(fresh.status()));
            let t = fresh.status().track;
            while fresh.status().track == t {
                peak(&mut fresh, 1.0);
            }
            while e.status().track == t {
                peak(&mut e, 1.0);
            }
        }
    }

    #[test]
    fn the_sleep_timer_fades_out_then_pauses() {
        let mut e = Engine::new(8_000.0, 4, Mood::Focus);
        peak(&mut e, 15.0);
        e.apply(Command::SleepTimer {
            seconds: 6.0,
            fade_seconds: 4.0,
        });
        let rem = e.status().sleep_remaining_s.unwrap();
        assert!((rem - 6.0).abs() < 0.01);
        let before = peak(&mut e, 2.0);
        assert!(before > 0.01);
        let late = {
            peak(&mut e, 3.0);
            peak(&mut e, 0.9)
        };
        assert!(late < before * 0.1, "{late} vs {before}");
        peak(&mut e, 0.2);
        let st = e.status();
        assert!(!st.playing && st.sleep_remaining_s.is_none());
        assert_eq!(peak(&mut e, 2.0), 0.0);
        // Cancelling: a timer set to 0 clears it.
        e.apply(Command::Play);
        e.apply(Command::SleepTimer {
            seconds: 30.0,
            fade_seconds: 10.0,
        });
        e.apply(Command::SleepTimer {
            seconds: 0.0,
            fade_seconds: 0.0,
        });
        assert!(e.status().sleep_remaining_s.is_none());
    }

    #[test]
    fn volume_scales_the_output_and_defaults_change_nothing() {
        let sr = 8_000.0;
        let mut a = Engine::new(sr, 5, Mood::Energize);
        let mut b = Engine::new(sr, 5, Mood::Energize);
        let mut c = Engine::new(sr, 5, Mood::Energize);
        b.apply(Command::SetVolume(0.5));
        // Commands that change nothing leave the output bit for bit alone.
        c.apply(Command::Play);
        c.apply(Command::SetVolume(1.0));
        let n = (sr as usize) * 2 * 10;
        let (mut oa, mut ob, mut oc) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
        a.render(&mut oa);
        b.render(&mut ob);
        c.render(&mut oc);
        assert_eq!(oa, oc);
        // After the ~50 ms glide (time constant), half.
        for (x, y) in oa.iter().zip(&ob).skip(16_000) {
            assert!((y - 0.5 * x).abs() < 1e-4, "{x} {y}");
        }
        assert_eq!(b.status().volume, 0.5);
        assert!(a.status().rms > b.status().rms && b.status().rms > 0.0);
        b.apply(Command::SetVolume(f32::NAN));
        assert_eq!(b.status().volume, 1.0);
    }

    #[test]
    fn mood_change_takes_effect_quickly() {
        let mut e = Engine::new(44100.0, 1, Mood::Focus);
        let mut buf = vec![0.0; 4096];
        e.render(&mut buf);
        e.set_mood(Mood::Sleep);
        // Within ~3 bars at the slowest tempo.
        for _ in 0..(44100 * 12 / 2048) {
            e.render(&mut buf);
        }
        assert_eq!(e.mood(), Mood::Sleep);
    }
}
