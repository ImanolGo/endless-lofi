//! The engine: conductor (track/section planning, arrangement), composers
//! (chords, bass, melody, counter-melody, drums), performer (swing, humanize)
//! and renderer (voices + FX).
//!
//! Everything here is deliberately simple and rule-based. It is the baseline
//! that any ML model must beat (see docs/ROADMAP.md, Phase 3).

use crate::arrange::{self, Comp, Layers, Pick, COMPS, PHRASES, TEMPLATES};
use crate::bassline::{self, Approach, WalkUp, WALK_NOTES};
use crate::drums::{self, Feel, Lane, FILLS, PATTERNS};
use crate::fx::{
    drive, Ambience, Biquad, Compressor, Crunch, Delay, Ducker, Limiter, Lowpass, Reverb, Texture,
    Vinyl, WowFlutter,
};
use crate::harmony::{Harmony, Reharm};
use crate::melody::{self, Bar, Dev, Line, Motif, FIRST_ANSWERING_FORM, FORMS};
use crate::mood::{Mood, MoodParams};
use crate::rng::Rng;
use crate::sampler::SampleBank;
use crate::synth::{self, Bus, DrumKit, Inst, Kind, Patch, Voice};
use crate::theory::{self, midi_to_hz, Progression, PROGRESSIONS};
use crate::voicing::{self, Style, Voicing, PAD_REGISTER};

const STEPS_PER_BAR: u32 = 16;
const BARS_PER_SECTION: u32 = 8;
const SECTIONS_PER_TRACK: u32 = 4;
const TRACK_BARS: u32 = BARS_PER_SECTION * SECTIONS_PER_TRACK;
const MAX_VOICES: usize = 96;
/// Every note is scheduled this far behind its step, so a part can also sit
/// ahead of the grid (an early snare, jitter in both directions). It shifts
/// the whole music by the same amount, so nothing is heard of it.
const LOOKAHEAD_MS: f32 = 30.0;
/// Random timing of drums and bass on top of their feel (± ms).
const DRUM_JITTER_MS: f32 = 2.0;

// Mix (docs/PLAN.md S1). Bus levels put the drums about level with the
// music (`cargo xtask audit` reports the ratio); `MoodParams::level_db` then
// sets the loudness.
/// Drum bus gain into its saturator, and the saturator's drive. Drums are
/// driven hardest: they bend from about 0.3 of full scale at the voices,
/// the bass from about 0.85, the keys barely.
const DRUM_GAIN: f32 = 2.5;
const DRUM_DRIVE: f32 = 1.3;
/// Bass bus: a little warmth.
const BASS_GAIN: f32 = 0.85;
const BASS_DRIVE: f32 = 1.4;
/// Keys, pads and melody: barely bent.
const MUSIC_DRIVE: f32 = 1.0;
/// Level into the master stage.
const MASTER: f32 = 0.8;
/// Slow 2:1 bus compressor for glue (30 ms attack, 200 ms release): about
/// 2 dB of gain reduction on average, up to 4–5 dB on dense bars.
const COMP_THRESHOLD_DB: f32 = -20.0;
/// Below this the side channel is cut: bass and kick sit in the middle.
const MONO_BELOW_HZ: f32 = 150.0;
/// Sampled kicks are matched to the 808 kick over 400 ms, then raised by
/// this much. A recorded kick has a sharper attack and less body than the
/// 808's sine at the same energy, so the drum bus bends it harder: +3 dB
/// brings the drum bus back within about 2.5 dB of the 808 mix (and the
/// punch back over 6.5 dB); +6 dB only gained 1 dB more, as clipping.
const SAMPLED_KICK_TRIM_DB: f32 = 3.0;
/// Peak limiter ceiling: −1.5 dBFS sample peak keeps true peak under −1 dBTP.
const LIMIT_DB: f32 = -1.5;

/// How busy each bar of an 8-bar solo is: it builds, peaks, and settles.
const SOLO_HEAT: [f32; 8] = [0.2, 0.35, 0.45, 0.6, 0.7, 0.9, 0.8, 0.4];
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

/// Snapshot of what the engine is playing, for UIs.
#[derive(Clone, Debug)]
pub struct Status {
    pub mood: Mood,
    pub bpm: f32,
    pub key: &'static str,
    pub progression: &'static str,
    /// How long each written chord lasts (1 = as written, 2 = twice as long).
    pub harmonic_rhythm: u32,
    /// Arrangement template of the current track.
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
    /// Phrase form of the melody right now, or "solo".
    pub melody: &'static str,
    /// Instruments of the current track: keys, lead, counter-melody, pad, bass.
    pub instruments: [&'static str; ROLES],
    /// Target level of each background texture (0 = off), in
    /// `fx::Texture::ALL` order: rain, tape hiss, room tone.
    pub textures: [f32; 3],
    pub track: u64,
    pub bar: u32,
    pub section: u32,
}

struct Track {
    key: i32,
    bpm: f32,
    swing: f32,
    /// Chords for every half bar of the track.
    harmony: Harmony,
    lpf_hz: f32,
    /// Instrument per `Role`, and this track's varied patch of each.
    inst: [Inst; ROLES],
    patch: [Patch; ROLES],
    /// Indices into `drums::PATTERNS`: for most sections, and for section B.
    drums: [usize; 2],
    /// The drum sounds.
    kit: DrumKit,
    /// Index into `arrange::TEMPLATES`.
    template: usize,
    /// Active layers for each 4-bar phrase.
    plan: [Layers; PHRASES],
    /// Indices into `arrange::COMPS`: for most sections, and for section B.
    comp: [usize; 2],
    /// How the keys voice chords.
    voicing: Style,
    /// Indices into `bassline::PATTERNS`: for most sections, and section B.
    bass: [usize; 2],
    /// How the bass leads into chord changes.
    approach: Approach,
    /// Section where the lead takes a solo, if any.
    solo: Option<u32>,
    /// Per-instrument timing and velocity shape of drums and bass.
    feel: Feel,
    /// Drums: the 808 voices, or a sampled kit. `kit_pick` chooses among
    /// whatever kits are loaded (it is drawn before any are), and
    /// `kit_pitch` tunes the whole kit (as a playback-rate ratio).
    use_808: bool,
    kit_pick: u32,
    kit_pitch: f32,
}

/// The buses of one frame before the master stage (see [`Engine::render_stems`]).
#[derive(Clone, Copy)]
struct Stems {
    music: [f32; 2],
    drums: [f32; 2],
}

/// A drum hit as the tests see it: lane, bar, step, delay, velocity.
#[cfg(test)]
type LoggedHit = (Lane, u32, u32, i64, f32);

pub struct Engine {
    sr: f32,
    rng: Rng,
    mood: Mood,
    params: MoodParams,
    pending_mood: Option<Mood>,
    track: Track,
    track_count: u64,
    recent_progs: [usize; 4],

    bar: u32,
    step: u32,
    samples_to_step: f64,

    /// The track's motif, and a contrasting one for section B.
    motif: [Motif; 2],
    /// Index into `melody::FORMS` for the current phrase.
    form: usize,
    /// Chord tone the lead's current bar is anchored on.
    lead_anchor: i32,
    /// The motif as the lead last played it, for the counter to answer.
    last_call: Motif,
    /// A bass walk-up into the next section, in this bar.
    walk: Option<[(u32, i32); WALK_NOTES]>,
    /// The last chord voicings of the keys and the pad, to lead from.
    keys_voicing: Voicing,
    pad_voicing: Voicing,
    /// Index into `drums::FILLS` when this bar ends a section with a fill.
    fill: Option<usize>,
    /// This bar's notes for the lead, and for the counter when it answers.
    lead_line: Line,
    answer_line: Line,
    counter_prev: i32,
    counter_dir: i32,
    counter_rhythm: [bool; 8],

    voices: Vec<Voice>,
    voice_seed: u64,
    /// Sampled drum kits, handed over by `load_samples`.
    bank: SampleBank,

    duck: Ducker,
    lpf: Lowpass,
    /// Delays drums and bass by the wow line's centre delay, so the keys
    /// (which go through it) stay in time with them.
    dry_delay: [Delay; 2],
    /// Two high-passes on the side channel: lows are mono.
    side_hp: [Biquad; 2],
    comp: Compressor,
    limiter: Limiter,
    lpf_current: f32,
    wow: WowFlutter,
    reverb: Reverb,
    vinyl: Vinyl,
    ambience: Ambience,
    kit_rng: Rng,
    /// Output gain, gliding toward the mood's `level_db`.
    out_gain: f32,
    crunch: Crunch,
    frame: u64,
    /// Every drum hit as (lane, bar, step, delay, velocity), for tests.
    #[cfg(test)]
    hit_log: Vec<LoggedHit>,
}

impl Engine {
    pub fn new(sample_rate: f32, seed: u64, mood: Mood) -> Self {
        let params = mood.params();
        let mut e = Self {
            sr: sample_rate,
            rng: Rng::new(seed),
            mood,
            params,
            pending_mood: None,
            track: Track {
                key: 0,
                bpm: 80.0,
                swing: 0.56,
                harmony: Harmony::empty(),
                lpf_hz: 8000.0,
                inst: [Inst::EPiano; ROLES],
                patch: [Inst::EPiano.preset(); ROLES],
                drums: [0; 2],
                kit: DrumKit::default(),
                template: 0,
                plan: [Layers::default(); PHRASES],
                comp: [0; 2],
                voicing: Style::Close,
                bass: [0; 2],
                approach: Approach::Below,
                solo: None,
                feel: Feel::STRAIGHT,
                use_808: true,
                kit_pick: 0,
                kit_pitch: 1.0,
            },
            track_count: 0,
            recent_progs: [usize::MAX; 4],
            bar: 0,
            step: 0,
            samples_to_step: 0.0,
            motif: [Motif::EMPTY; 2],
            form: 0,
            lead_anchor: 74,
            last_call: Motif::EMPTY,
            walk: None,
            keys_voicing: Voicing::EMPTY,
            pad_voicing: Voicing::EMPTY,
            fill: None,
            lead_line: Line::EMPTY,
            answer_line: Line::EMPTY,
            counter_prev: 79,
            counter_dir: 1,
            counter_rhythm: [false; 8],
            voices: Vec::with_capacity(MAX_VOICES),
            bank: SampleBank::new(),
            voice_seed: seed.wrapping_mul(31),
            duck: Ducker::new(),
            lpf: Lowpass::new(sample_rate, 8000.0),
            dry_delay: [(); 2]
                .map(|_| Delay::new((WowFlutter::CENTRE_MS * 0.001 * sample_rate) as usize)),
            side_hp: [Biquad::highpass(sample_rate, MONO_BELOW_HZ, 0.707); 2],
            comp: Compressor::new(sample_rate, COMP_THRESHOLD_DB, 2.0, 0.03, 0.2),
            limiter: Limiter::new(sample_rate, LIMIT_DB),
            lpf_current: 1500.0,
            wow: WowFlutter::new(sample_rate),
            reverb: Reverb::new(sample_rate),
            vinyl: Vinyl::new(seed ^ 0xABCD),
            ambience: Ambience::new(seed ^ 0x7E87_0001),
            kit_rng: Rng::new(seed ^ 0xD8D8_0808),
            out_gain: db_to_gain(params.level_db),
            crunch: Crunch::new(),
            frame: 0,
            #[cfg(test)]
            hit_log: Vec::new(),
        };
        e.track.key = e.rng.below(12) as i32;
        e.new_track();
        e
    }

    /// Set a background texture's level: `Some(level)` pins it (0 = off,
    /// up to `Ambience::MAX_LEVEL`; the mood picks 0.6–1.1), `None` hands it
    /// back to the mood. The level fades over about 4 s. The music is the
    /// same either way, and so are the mood's later texture choices.
    pub fn set_texture(&mut self, texture: Texture, level: Option<f32>) {
        self.ambience.set_user(texture, level);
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
            // Shorter buffers count their silence after the end.
            let n = ((window(b.lane) * b.rate) as usize).max(1);
            let m = n.min(b.data.len());
            let rms = (b.data[..m].iter().map(|s| s * s).sum::<f32>() / n as f32).sqrt();
            let trim = if b.lane == Lane::Kick {
                db_to_gain(SAMPLED_KICK_TRIM_DB)
            } else {
                1.0
            };
            b.gain = if rms > 1e-6 {
                refs[b.lane as usize] / rms * trim
            } else {
                0.0
            };
        }
        self.bank = bank;
    }

    /// The sampled kit the current track plays, if any.
    fn sample_kit(&self) -> Option<usize> {
        let n = self.bank.kit_count();
        (n > 0 && !self.track.use_808).then(|| self.track.kit_pick as usize % n)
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
        Status {
            mood: self.mood,
            bpm: self.track.bpm,
            key: KEY_NAMES[self.track.key.rem_euclid(12) as usize],
            progression: self.progression().name,
            harmonic_rhythm: self.track.harmony.rate,
            arrangement: TEMPLATES[self.track.template].name,
            comping: COMPS[self.comp_index()].name,
            drums: if self.params.drums {
                PATTERNS[self.groove()].name
            } else {
                "none"
            },
            voicing: self.track.voicing.name(),
            bass: bassline::PATTERNS[self.bass_pattern()].name,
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
            melody: if self.in_solo() {
                "solo"
            } else {
                FORMS[self.form].name
            },
            instruments: self.track.inst.map(Inst::name),
            textures: Texture::ALL.map(|t| self.ambience.target(t)),
            track: self.track_count,
            bar: self.bar,
            section: self.bar / BARS_PER_SECTION,
        }
    }

    pub fn sample_rate(&self) -> f32 {
        self.sr
    }

    /// Fill an interleaved stereo buffer (`[L, R, L, R, ...]`).
    /// Real-time safe: no allocation, no locks, no I/O.
    pub fn render(&mut self, out: &mut [f32]) {
        for frame in out.chunks_exact_mut(2) {
            let ([l, r], _) = self.next_frame();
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
            let (mix, stems) = self.next_frame();
            o.copy_from_slice(&mix);
            m.copy_from_slice(&stems.music);
            d.copy_from_slice(&stems.drums);
        }
    }

    /// The progression of the current section.
    fn progression(&self) -> &'static Progression {
        let section = (self.bar / BARS_PER_SECTION) as usize;
        &PROGRESSIONS[self.track.harmony.progression(section)]
    }

    fn step_samples(&self) -> f64 {
        self.sr as f64 * 60.0 / self.track.bpm as f64 / 4.0
    }

    fn new_track(&mut self) {
        if let Some(m) = self.pending_mood.take() {
            self.mood = m;
            self.params = m.params();
        }
        let p = self.params;
        // Progression: one of the mood's, avoiding the last few we played.
        let bit = self.mood.bit();
        let mut prog = self.pick_progression(bit);
        for _ in 0..8 {
            if !self.recent_progs.contains(&prog) {
                break;
            }
            prog = self.pick_progression(bit);
        }
        self.recent_progs.rotate_right(1);
        self.recent_progs[0] = prog;
        // Section B switches to a contrasting progression half of the time.
        let mut prog_b = prog;
        if self.rng.chance(0.5) {
            for _ in 0..8 {
                prog_b = self.pick_progression(bit);
                if prog_b != prog {
                    break;
                }
            }
        }
        let rate = *self.rng.pick(p.harmonic_rhythm);
        let reharm = Reharm {
            tritone: self.rng.chance(p.reharm),
            approach: self.rng.chance(p.reharm),
        };
        let harmony = Harmony::plan(&mut self.rng, prog, prog_b, rate, reharm);

        // Key: usually move by a fourth or fifth, sometimes jump.
        let key = if self.track_count == 0 || self.rng.chance(0.25) {
            self.rng.below(12) as i32
        } else {
            self.track.key + if self.rng.chance(0.5) { 5 } else { 7 }
        };

        let (template, mut plan) = arrange::plan(&mut self.rng, &p);
        let solo = if self.rng.chance(p.solo) {
            let section = 2 + self.rng.below(2);
            arrange::add_solo(&mut plan, section);
            Some(section as u32)
        } else {
            None
        };

        // Ensemble: one instrument per role, and a counter-melody voice
        // that differs from the lead.
        let keys = *self.rng.pick(p.keys);
        let lead = *self.rng.pick(p.leads);
        let mut counter = *self.rng.pick(p.leads);
        for _ in 0..8 {
            if counter != lead {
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
        let inst = [
            keys,
            lead,
            counter,
            *self.rng.pick(p.pads),
            *self.rng.pick(p.basses),
        ];
        let patch = inst.map(|i| i.patch(&mut self.rng));

        // Drums: a groove for the track; section B may switch to another.
        let drums_a = self.pick_groove();
        let drums_b = if self.rng.chance(0.4) {
            self.pick_groove()
        } else {
            drums_a
        };

        let voicing = *self.rng.pick(p.voicings);
        // Bass line: a pattern for the track; section B may switch.
        let bass_a = self.pick_bass_pattern();
        let bass_b = if self.rng.chance(0.4) {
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

        self.track = Track {
            key: key.rem_euclid(12),
            bpm: self.rng.range(p.bpm.0, p.bpm.1).round(),
            swing: self.rng.range(p.swing.0, p.swing.1),
            harmony,
            lpf_hz: self.rng.range(p.master_lpf_hz.0, p.master_lpf_hz.1),
            inst,
            patch,
            drums: [drums_a, drums_b],
            kit,
            template,
            plan,
            comp: [comp_a, comp_b],
            voicing,
            bass: [bass_a, bass_b],
            approach: *self.rng.pick(&Approach::ALL),
            solo,
            feel: Feel::STRAIGHT,
            use_808: true,
            kit_pick: 0,
            kit_pitch: 1.0,
        };
        self.wow.wow_hz = self.rng.range(0.3, 0.9);
        self.wow.wow_depth_ms = self.rng.range(0.8, 2.2);
        // Keep the main stream's draw so the music of a seed doesn't move;
        // the decay itself comes from the kit stream.
        let _ = self.rng.range(0.78, 0.86);
        self.reverb
            .set_decay(self.kit_rng.range(p.reverb_decay.0, p.reverb_decay.1));
        self.duck.depth_db = self.kit_rng.range(p.duck_db.0, p.duck_db.1);
        self.duck.release = self.kit_rng.range(p.duck_release.0, p.duck_release.1);
        // The feel comes from the kit stream too, so a seed's notes stay put.
        self.track.feel = Feel::roll(&mut self.kit_rng, &p.feel);
        // Sampled kit or 808, which kit, and ±1 semitone of tuning. Always
        // drawn, so loading samples never changes what follows.
        self.track.use_808 = self.kit_rng.chance(p.kit_808);
        self.track.kit_pick = self.kit_rng.below(1 << 16) as u32;
        self.track.kit_pitch = 2f32.powf(self.kit_rng.range(-1.0, 1.0) / 12.0);
        self.vinyl.level = p.crackle * self.rng.range(0.6, 1.2);
        self.ambience.new_track(p.textures);
        let n = self.motif_notes(1.0);
        self.motif[0] = Motif::generate(&mut self.rng, n);
        self.track_count += 1;
        self.bar = 0;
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

    /// About how many notes a motif has: the mood's melody density, scaled.
    fn motif_notes(&mut self, scale: f32) -> usize {
        let n = self.params.melody_density * 12.8 * scale + self.rng.range(-0.8, 0.8);
        n.round().clamp(1.0, 7.0) as usize
    }

    fn new_section(&mut self) {
        if self.bar / BARS_PER_SECTION == 2 {
            // Section B gets its own, sparser motif.
            let n = self.motif_notes(0.7);
            self.motif[1] = Motif::generate(&mut self.rng, n);
        }
        for slot in 0..8 {
            let p = if slot % 2 == 0 { 0.55 } else { 0.35 };
            self.counter_rhythm[slot] = self.rng.chance(p);
        }
    }

    fn in_solo(&self) -> bool {
        self.track.solo == Some(self.bar / BARS_PER_SECTION)
    }

    /// A phrase form. With a counter-melody to talk to, the lead mostly
    /// leaves room for answers; alone, the calmer moods rest more often.
    fn pick_form(&mut self, layers: Layers) -> usize {
        let answering = if layers.has(Layers::LEAD | Layers::COUNTER) {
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

    /// Write this bar's lead line, and the counter's answer if the lead
    /// rests while the counter plays.
    fn compose_bar(&mut self) {
        self.lead_line = Line::EMPTY;
        self.answer_line = Line::EMPTY;
        if self.bar >= TRACK_BARS - 1 {
            return;
        }
        let layers = self.layers();
        let in_phrase = self.bar % arrange::BARS_PER_PHRASE;
        let section = self.bar / BARS_PER_SECTION;
        let solo = self.in_solo();
        if in_phrase == 0 {
            self.form = self.pick_form(layers);
            // Each phrase starts from a new place in the register.
            self.lead_anchor = 69 + self.rng.below(9) as i32;
        }
        if !layers.has(Layers::LEAD) {
            return;
        }
        let key = self.track.key;
        let first = self.bar as usize * 2;
        let chords = [first, first + 1].map(|slot| self.track.harmony.chord(slot));
        let chord = chords[0];
        let scale = self.progression().scale;
        let motif = self.motif[usize::from(section == 2)];

        if solo {
            let i = (self.bar % BARS_PER_SECTION) as usize;
            let heat = SOLO_HEAT[i];
            let m = if i == BARS_PER_SECTION as usize - 1 {
                motif.develop(Dev::Cadence, &mut self.rng)
            } else {
                Motif::solo(&motif, &mut self.rng, heat)
            };
            let target = 66 + (heat * 14.0) as i32;
            let a = melody::anchor(key, chord, target, 64, 84);
            self.lead_line = melody::realize(&m, key, chords, scale, a, 62, 89);
            return;
        }
        match FORMS[self.form].bars[in_phrase as usize] {
            Bar::Play(dev) => {
                let m = motif.develop(dev, &mut self.rng);
                let a = melody::anchor(key, chord, self.lead_anchor, 67, 81);
                self.lead_anchor = a;
                self.lead_line = melody::realize(&m, key, chords, scale, a, 65, 86);
                self.last_call = m;
            }
            Bar::Rest if layers.has(Layers::COUNTER) => {
                // Echo the call in the counter's register: as it was,
                // upside down, or just its opening.
                let dev = *self.rng.pick(&[Dev::Repeat, Dev::Invert, Dev::Fragment]);
                let m = self.last_call.develop(dev, &mut self.rng);
                let a = melody::anchor(key, chord, self.lead_anchor + 7, 76, 86);
                self.answer_line = melody::realize(&m, key, chords, scale, a, 74, 91);
            }
            Bar::Rest => {}
        }
    }

    /// One output frame, and the bus taps for [`render_stems`](Self::render_stems).
    fn next_frame(&mut self) -> ([f32; 2], Stems) {
        self.samples_to_step -= 1.0;
        if self.samples_to_step <= 0.0 {
            self.on_step();
            self.samples_to_step += self.step_samples();
        }

        // Voices, summed into their buses.
        let mut music = [0.0f32; 2];
        let mut lead = [0.0f32; 2];
        let mut bass = [0.0f32; 2];
        let mut drums = [0.0f32; 2];
        for v in &mut self.voices {
            let s = match v.kind {
                Kind::Sample { buf, .. } => v.tick_sample(self.sr, &self.bank.buffers[buf].data),
                _ => v.tick(self.sr),
            };
            let gl = (0.5 * (1.0 - v.pan)).sqrt();
            let gr = (0.5 * (1.0 + v.pan)).sqrt();
            let bus = match v.bus {
                Bus::Music => &mut music,
                Bus::Lead => &mut lead,
                Bus::Bass => &mut bass,
                Bus::Drums => &mut drums,
            };
            bus[0] += s * gl;
            bus[1] += s * gr;
        }
        self.frame += 1;
        if self.frame % 256 == 0 {
            self.voices.retain(|v| !v.is_done());
            self.update_filter();
        }

        // The kick ducks keys, pad and bass, not the melody.
        let duck = self.duck.next(self.sr);

        // Keys and melody: reverb send, light tape, then wow (the keys are
        // what warbles on a worn tape; the drums and bass stay steady).
        let keys = [music[0] * duck + lead[0], music[1] * duck + lead[1]];
        let rev = self.reverb.process(keys);
        let send = self.params.reverb;
        let keys = [
            drive(keys[0] + rev[0] * send, MUSIC_DRIVE),
            drive(keys[1] + rev[1] * send, MUSIC_DRIVE),
        ];
        let keys = self.wow.process(self.sr, keys);

        // Bass: ducked, a little warmth. Drums: sampler crunch, then tape
        // driven hardest. Both wait for the wow line's delay.
        let bass = bass.map(|x| drive(x * duck * BASS_GAIN, BASS_DRIVE));
        let drums = self
            .crunch
            .process(self.sr, drums)
            .map(|x| drive(x * DRUM_GAIN, DRUM_DRIVE));
        let bass = self.dry_delay[0].process(bass);
        let drums = self.dry_delay[1].process(drums);
        let stems = Stems {
            music: [keys[0] + bass[0], keys[1] + bass[1]],
            drums,
        };
        let mut mix = [
            stems.music[0] + stems.drums[0],
            stems.music[1] + stems.drums[1],
        ];
        mix = self.lpf.process(mix);
        mix = self.comp.process(mix.map(|x| x * MASTER));

        // Vinyl and textures sit after the master filter and the compressor,
        // so they carry on through a track transition and don't pump.
        let vin = self.vinyl.process(self.sr);
        let amb = self.ambience.process(self.sr);
        let tex = 0.7;
        let l = mix[0] + (vin[0] + amb[0]) * tex;
        let r = mix[1] + (vin[1] + amb[1]) * tex;

        // Lows in mono: high-pass the side channel.
        let mid = 0.5 * (l + r);
        let side = self.side_hp[0].process(0.5 * (l - r));
        let side = self.side_hp[1].process(side);

        // Output level per mood, gliding over ~2 s on a mood change, then a
        // limiter that only catches stray peaks.
        let target = db_to_gain(self.params.level_db);
        self.out_gain += (target - self.out_gain) / (2.0 * self.sr);
        let g = self.out_gain;
        let out = self.limiter.process([(mid + side) * g, (mid - side) * g]);
        (out, stems)
    }

    fn update_filter(&mut self) {
        let in_transition = self.bar == TRACK_BARS - 1 && self.step >= 8;
        let target = if in_transition {
            900.0
        } else {
            self.track.lpf_hz
        };
        // Smooth in the log domain (~0.3 s time constant at 256-sample updates).
        let k = 1.0 - (-256.0 / (0.3 * self.sr)).exp();
        self.lpf_current =
            (self.lpf_current.ln() + k * (target.ln() - self.lpf_current.ln())).exp();
        self.lpf.set(self.sr, self.lpf_current, 0.8);
    }

    // ---------------------------------------------------------------- composer

    fn on_step(&mut self) {
        if self.step == 0 {
            self.on_bar();
        }
        let s = self.step;
        let step_len = self.step_samples();
        // Swing: delay odd 16ths.
        let swing_delay = if s % 2 == 1 {
            ((self.track.swing - 0.5) * 2.0) as f64 * step_len
        } else {
            0.0
        };

        let is_transition_bar = self.bar == TRACK_BARS - 1;
        let layers = self.layers();

        if self.params.drums && !is_transition_bar {
            self.drums(s, layers);
        }
        if layers.has(Layers::BASS) {
            self.bass(s, layers, is_transition_bar);
        }
        self.chords(s, layers, swing_delay);
        if !is_transition_bar {
            if layers.has(Layers::LEAD) {
                self.melody(s, swing_delay);
            }
            if layers.has(Layers::COUNTER) {
                self.counter(s, layers, swing_delay);
            }
        }

        self.step += 1;
        if self.step == STEPS_PER_BAR {
            self.step = 0;
            self.bar += 1;
        }
    }

    /// Called at the first step of every bar. `self.bar` is the bar about to play.
    fn on_bar(&mut self) {
        if self.bar >= TRACK_BARS {
            self.new_track();
        } else if self.pending_mood.is_some() && self.bar < TRACK_BARS - 1 {
            // Jump to the transition bar so a mood change happens within a bar.
            self.bar = TRACK_BARS - 1;
        }
        if self.bar % BARS_PER_SECTION == 0 {
            self.new_section();
        }
        // Half of the sections end with a snare fill (not the last bar,
        // where the drums drop out).
        let ends_section = self.bar % BARS_PER_SECTION == BARS_PER_SECTION - 1;
        self.fill = if ends_section && self.bar < TRACK_BARS - 1 && self.rng.chance(0.5) {
            Some(self.rng.below(FILLS.len()))
        } else {
            None
        };
        self.walk = None;
        if ends_section
            && self.bar < TRACK_BARS - 1
            && self.layers().has(Layers::BASS)
            && self.rng.chance(self.params.walk_ups)
        {
            let next = self.track.harmony.chord(((self.bar + 1) * 2) as usize);
            let target = bassline::root(self.track.key, next);
            let kind = *self.rng.pick(&WalkUp::ALL);
            let scale = self.progression().scale;
            self.walk = Some(bassline::walk_up(kind, target, self.track.key, scale));
        }
        self.compose_bar();
    }

    /// Layers playing in the current 4-bar phrase.
    fn layers(&self) -> Layers {
        let phrase = (self.bar / arrange::BARS_PER_PHRASE) as usize;
        self.track.plan[phrase.min(PHRASES - 1)]
    }

    /// Comping style for the current section (section B may differ).
    fn comp_index(&self) -> usize {
        let section_b = self.bar / BARS_PER_SECTION == 2;
        self.track.comp[usize::from(section_b)]
    }

    /// Half-bar slot of the track at this step.
    fn slot(&self) -> usize {
        (self.bar * 2 + u32::from(self.step >= STEPS_PER_BAR / 2)) as usize
    }

    fn current_chord(&self) -> theory::Chord {
        self.track.harmony.chord(self.slot())
    }

    /// True if a chord starts at step `s` of this bar.
    fn chord_starts(&self, s: u32) -> bool {
        s % (STEPS_PER_BAR / 2) == 0 && self.track.harmony.is_onset(self.slot())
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
        let section_b = self.bar / BARS_PER_SECTION == 2;
        self.track.bass[usize::from(section_b)]
    }

    /// The drum pattern of the current section.
    fn groove(&self) -> usize {
        let section_b = self.bar / BARS_PER_SECTION == 2;
        self.track.drums[usize::from(section_b)]
    }

    /// A progression tagged for the mood `bit`, chosen uniformly.
    fn pick_progression(&mut self, bit: u8) -> usize {
        let n = PROGRESSIONS.iter().filter(|p| p.moods & bit != 0).count();
        let k = self.rng.below(n);
        PROGRESSIONS
            .iter()
            .enumerate()
            .filter(|(_, p)| p.moods & bit != 0)
            .nth(k)
            .map_or(0, |(i, _)| i)
    }

    /// Delay (samples) and velocity of a pitched note: its swing, and
    /// random timing spread over `timing_ms`, centred on the grid. (It used
    /// to be `|jitter|`, so always late.)
    fn humanize(&mut self, base_delay: f64, vel: f32, timing_ms: f32) -> (i64, f32) {
        self.perform(base_delay, 0.0, timing_ms * 0.5, vel, 0.06)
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
        let jitter = self.rng.bipolar() * jitter_ms;
        let ms = LOOKAHEAD_MS + offset_ms + jitter;
        let d = (grid as f32 + ms * 0.001 * self.sr).max(0.0) as i64;
        let v = (vel + self.rng.bipolar() * vel_var).clamp(0.05, 1.0);
        (d, v)
    }

    /// Delay and velocity of a bass note: on the kick's straight grid, the
    /// track's few ms behind it.
    fn bass_time(&mut self, vel: f32) -> (i64, f32) {
        let lag = self.track.feel.bass_ms;
        self.perform(0.0, lag, DRUM_JITTER_MS, vel, 0.06)
    }

    /// Play a note on the track's instrument for `role`.
    fn play(&mut self, role: Role, note: f32, vel: f32, delay: i64, gate_s: f32, pan: f32) {
        let patch = self.track.patch[role as usize];
        let kind = Kind::from_patch(&patch, &mut self.rng);
        let bus = match role {
            Role::Keys | Role::Pad => Bus::Music,
            Role::Lead | Role::Counter => Bus::Lead,
            Role::Bass => Bus::Bass,
        };
        self.spawn(kind, bus, patch.gain, note, vel, delay, gate_s, pan);
    }

    /// Play a drum hit.
    fn hit(&mut self, kind: Kind, gain: f32, vel: f32, delay: i64, gate_s: f32, pan: f32) {
        self.spawn(kind, Bus::Drums, gain, 0.0, vel, delay, gate_s, pan);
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
            self.voices.remove(0);
        }
        self.voice_seed = self.voice_seed.wrapping_add(0x9E37_79B9);
        let gate = (gate_s * self.sr) as i64;
        self.voices.push(Voice::new(
            kind,
            bus,
            midi_to_hz(note),
            vel,
            delay,
            gate,
            pan,
            gain,
            self.voice_seed,
        ));
    }

    fn drums(&mut self, s: u32, layers: Layers) {
        let feel = self.track.feel;
        let step_len = self.step_samples();
        let pattern = &PATTERNS[self.groove()];
        // Calmer moods thin out the hats and shaker.
        let thin = (0.45 + 0.55 * self.params.hat_density).min(1.0);
        for lane in Lane::ALL {
            let layer = match lane {
                Lane::Kick => Layers::KICK,
                Lane::Snare | Lane::Rim => Layers::SNARE,
                Lane::Hat | Lane::OpenHat | Lane::Shaker => Layers::HATS,
            };
            if !layers.has(layer) {
                continue;
            }
            let text = match self.fill {
                Some(f) if lane == Lane::Snare && s >= 8 => FILLS[f],
                _ => pattern.lanes[lane as usize],
            };
            let Some(h) = drums::hit(text, self.bar, s) else {
                continue;
            };
            let mut chance = h.chance;
            if matches!(lane, Lane::Hat | Lane::OpenHat | Lane::Shaker) {
                chance *= thin;
            }
            if chance < 1.0 && !self.rng.chance(chance) {
                continue;
            }
            // (sound, level, gate in s, pan)
            let (kind, level, gate, pan) = match lane {
                Lane::Kick => (synth::kick(&self.track.kit), 0.95, 0.5, 0.0),
                Lane::Snare => (synth::snare(&self.track.kit), 0.55, 0.3, 0.05),
                Lane::Rim => (synth::rim(), 0.5, 0.1, 0.12),
                Lane::Hat => (synth::hat(&self.track.kit), 0.32, 0.1, -0.25),
                Lane::OpenHat => (synth::open_hat(&self.track.kit), 0.3, 1.0, -0.2),
                Lane::Shaker => (synth::shaker(), 0.3, 0.1, 0.3),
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
                Some((
                    Kind::Sample {
                        buf,
                        pos: 0.0,
                        step,
                        open,
                    },
                    b.gain,
                ))
            });
            let (kind, gain) = sampled.unwrap_or((kind, 1.0));
            self.hit(kind, gain, v, d, gate, pan);
            if lane == Lane::Kick {
                // Duck when the kick sounds, not on the grid.
                self.duck.trigger_in(d.max(0) as u32);
            }
        }
    }

    fn bass(&mut self, s: u32, layers: Layers, transition: bool) {
        let key = self.track.key;
        let chord = self.current_chord();
        let beat = 60.0 / self.track.bpm;
        let step_s = beat / 4.0;
        let chord_start = self.chord_starts(s);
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
        if chord_start {
            // Without the beat, roots ring for the chord (up to a bar).
            let len = if grooving {
                self.bass_room(s) as f32 * step_s * 0.92
            } else {
                let (_, slots) = self.track.harmony.span(self.slot());
                (slots as f32 * 8.0 * step_s).min(16.0 * step_s) * 0.95
            };
            // Long notes sustain more low end: play them softer so the mix
            // keeps its balance.
            let vel = if len > 6.0 * step_s { 0.6 } else { 0.75 };
            let (d, v) = self.bass_time(vel);
            let root = bassline::root(key, chord) as f32;
            self.play(Role::Bass, root, v, d, len, 0.0);
            return;
        }
        // No pattern notes during a walk-up, nor without the beat.
        if !grooving || (self.walk.is_some() && s >= 10) {
            return;
        }
        let pattern = bassline::PATTERNS[self.bass_pattern()].steps.as_bytes();
        // The next root, if the chord changes within a beat.
        let next_slot = self.slot() + 1;
        let pos = self.bar as usize * 16 + s as usize;
        let next = (self.track.harmony.is_onset(next_slot) && next_slot * 8 - pos <= 4)
            .then(|| bassline::root(key, self.track.harmony.chord(next_slot)));
        let Some((note, ghost)) =
            bassline::note(pattern[s as usize], key, chord, next, self.track.approach)
        else {
            return;
        };
        let (vel, len) = if ghost {
            (0.3, 1.0)
        } else {
            let len = self.bass_room(s) as f32 * 0.92;
            (if len > 6.0 { 0.5 } else { 0.6 }, len)
        };
        let (d, v) = self.bass_time(vel);
        self.play(Role::Bass, note as f32, v, d, len * step_s, 0.0);
    }

    /// Steps until the bass's next note in this bar (pattern, chord change
    /// or walk-up), so each note rings into the next one.
    fn bass_room(&self, s: u32) -> u32 {
        let pattern = bassline::PATTERNS[self.bass_pattern()].steps.as_bytes();
        let half = STEPS_PER_BAR / 2;
        let mut t = s + 1;
        while t < STEPS_PER_BAR {
            let walk = self.walk.is_some_and(|w| w.iter().any(|&(st, _)| st == t));
            let change = t == half && self.track.harmony.is_onset(self.bar as usize * 2 + 1);
            if pattern[t as usize] != b'.' || walk || change {
                break;
            }
            t += 1;
        }
        t - s
    }

    fn chords(&mut self, s: u32, layers: Layers, swing: f64) {
        let chord_start = self.chord_starts(s);
        let chord = self.current_chord();
        let bar_s = 4.0 * 60.0 / self.track.bpm;
        let step_s = bar_s / STEPS_PER_BAR as f32;
        // Where the current chord started, and how long it lasts.
        let (start, len) = self.track.harmony.span(self.slot());
        let chord_s = len as f32 * bar_s / 2.0;

        if chord_start && layers.has(Layers::PAD) && self.params.pad > 0.0 {
            let pad_gate = chord_s;
            let voicing = voicing::voice(
                self.track.key,
                chord,
                Style::Spread,
                &self.pad_voicing,
                PAD_REGISTER,
            );
            self.pad_voicing = voicing;
            for &n in voicing.notes() {
                let vel = 0.1 * self.params.pad;
                self.play(Role::Pad, n as f32, vel, 0, pad_gate, 0.0);
            }
        }
        if !layers.has(Layers::KEYS) {
            return;
        }

        // Rootless voicings need the bass to play the root.
        let style = match self.track.voicing {
            Style::Rootless if !layers.has(Layers::BASS) => Style::Drop2,
            s => s,
        };
        let register = style.keys_register();
        let voicing = voicing::voice(self.track.key, chord, style, &self.keys_voicing, register);
        self.keys_voicing = voicing;
        match COMPS[self.comp_index()].comp {
            Comp::Hold => {
                if chord_start {
                    let gate = chord_s * 0.92;
                    self.strum(voicing, Pick::All, 0.32, gate, swing);
                } else if s == 10 && layers.has(Layers::KICK) && self.rng.chance(0.3) {
                    self.strum(voicing, Pick::All, 0.22, bar_s * 0.35, swing);
                }
            }
            Comp::Rhythm(hits) => {
                for hit in hits.iter().filter(|h| h.step == s) {
                    self.strum(voicing, hit.pick, hit.vel, hit.len * step_s, swing);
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
                let (d, v) = self.humanize(swing, accent, 4.0);
                let pan = (i as f32 / notes.len() as f32 - 0.5) * 0.6;
                let gate = every as f32 * step_s * 1.8;
                self.play(Role::Keys, notes[i] as f32, v, d, gate, pan);
            }
        }
    }

    /// Play some notes of a voicing as a quick strum, low to high.
    fn strum(&mut self, voicing: Voicing, pick: Pick, vel: f32, gate: f32, swing: f64) {
        let notes = match pick {
            Pick::All => voicing.notes(),
            Pick::Bottom => &voicing.notes()[..1],
            Pick::Upper => &voicing.notes()[1..],
        };
        let strum_ms = self.rng.range(4.0, 14.0);
        for (i, &n) in notes.iter().enumerate() {
            let strum = (i as f32 * strum_ms * 0.001 * self.sr) as f64;
            let (d, v) = self.humanize(swing + strum, vel, 3.0);
            let pan = (i as f32 / notes.len() as f32 - 0.5) * 0.5;
            self.play(Role::Keys, n as f32, v, d, gate, pan);
        }
    }

    /// A quieter, higher line on the other melodic voice. When the lead
    /// plays, it only answers in the lead's rests (call and response).
    fn counter(&mut self, s: u32, layers: Layers, swing: f64) {
        let step_s = 15.0 / self.track.bpm;
        if !self.answer_line.is_empty() {
            // Answering the lead's call.
            if let Some((note, len)) = self.answer_line.at(s) {
                self.counter_prev = note;
                let (d, v) = self.humanize(swing, 0.26, 10.0);
                self.play(Role::Counter, note as f32, v, d, step_s * len as f32, -0.3);
            }
            return;
        }
        let in_phrase = (self.bar % arrange::BARS_PER_PHRASE) as usize;
        if layers.has(Layers::LEAD)
            && !self.in_solo()
            && self.form >= FIRST_ANSWERING_FORM
            && matches!(FORMS[self.form].bars[in_phrase], Bar::Play(_))
        {
            // Listening while the lead makes its call.
            return;
        }
        let slot = (s / 2) as usize;
        if s % 2 != 0 || !self.counter_rhythm[slot] {
            return;
        }
        if self.lead_line.at(s).is_some() || self.lead_line.at(s + 1).is_some() {
            return;
        }
        let key = self.track.key;
        let chord = self.current_chord();
        let (lo, hi) = (74, 91);
        let note = match theory::next_chord_tone(
            key,
            chord,
            self.counter_prev,
            self.counter_dir,
            lo,
            hi,
        ) {
            Some(n) => n,
            None => {
                // Reached the edge of the range: turn around.
                self.counter_dir = -self.counter_dir;
                theory::next_chord_tone(key, chord, self.counter_prev, self.counter_dir, lo, hi)
                    .unwrap_or(self.counter_prev)
            }
        };
        // Now and then turn around early, so the line doesn't just run scales.
        if self.rng.chance(0.2) {
            self.counter_dir = -self.counter_dir;
        }
        self.counter_prev = note;

        let gate = step_s * *self.rng.pick(&[2.0, 3.0, 4.0]);
        let (d, v) = self.humanize(swing, 0.24, 10.0);
        self.play(Role::Counter, note as f32, v, d, gate, -0.3);
    }

    fn melody(&mut self, s: u32, swing: f64) {
        let Some((note, len)) = self.lead_line.at(s) else {
            return;
        };
        let step_s = 15.0 / self.track.bpm;
        // Slightly legato, with a small accent on the beat; solos lean in.
        let gate = step_s * (len as f32 + 0.3);
        let base = if self.in_solo() { 0.42 } else { 0.38 };
        let accent = if s % 4 == 0 { 0.04 } else { 0.0 };
        let (d, v) = self.humanize(swing, base + accent, 10.0);
        self.play(Role::Lead, note as f32, v, d, gate, 0.15);
    }
}

fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// The drum hits of the first track of `mood` from `seed`.
    fn first_track_hits(mood: Mood, seed: u64) -> (Engine, Vec<LoggedHit>) {
        let mut e = Engine::new(22_050.0, seed, mood);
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
            let feel = Engine::new(22_050.0, seed, mood).track.feel;
            let (_, hits) = first_track_hits(mood, seed);
            let ms = |d: i64| d as f32 / 22.05 - LOOKAHEAD_MS;
            let snares: Vec<f32> = hits
                .iter()
                .filter(|h| matches!(h.0, Lane::Snare | Lane::Rim) && h.2 % 2 == 0)
                .map(|h| ms(h.3))
                .collect();
            assert!(snares.len() > 10, "{mood:?}: {} snares", snares.len());
            for off in &snares {
                // The track's offset, give or take the ±2 ms jitter.
                assert!(
                    (off - feel.snare_ms).abs() <= DRUM_JITTER_MS + 0.1,
                    "{mood:?}: {off} vs {}",
                    feel.snare_ms
                );
            }
            // Kicks on even steps sit on the grid.
            for h in hits.iter().filter(|h| h.0 == Lane::Kick && h.2 % 2 == 0) {
                assert!(ms(h.3).abs() <= DRUM_JITTER_MS + 0.1);
            }
        }
    }

    #[test]
    fn hat_velocities_follow_the_beat() {
        let (_, hits) = first_track_hits(Mood::Work, 3);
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
    fn pitched_timing_is_centred_on_the_grid() {
        let mut e = Engine::new(44_100.0, 4, Mood::Focus);
        let n = 4000;
        let mean_ms = (0..n)
            .map(|_| e.humanize(0.0, 0.5, 10.0).0 as f32 / 44.1 - LOOKAHEAD_MS)
            .sum::<f32>()
            / n as f32;
        assert!(mean_ms.abs() < 0.5, "{mean_ms}");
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
                        .collect();
                    b.add(k, lane, layer, 8000.0, data);
                }
            }
        }
        b
    }

    #[test]
    fn a_loaded_kit_plays_and_the_music_stays_the_same() {
        let sr = 11_025.0;
        let mut plain = Engine::new(sr, 6, Mood::Focus);
        let mut sampled = Engine::new(sr, 6, Mood::Focus);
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

    #[test]
    fn sampled_voices_are_level_matched() {
        let mut e = Engine::new(44_100.0, 1, Mood::Focus);
        e.load_samples(test_bank());
        for b in &e.bank.buffers {
            let window = if b.lane == Lane::Kick { 0.4 } else { 0.2 };
            let n = (window * b.rate) as usize;
            let m = n.min(b.data.len());
            let rms = (b.data[..m].iter().map(|s| s * s).sum::<f32>() / n as f32).sqrt();
            let want = synth::reference_rms(b.lane, 44_100.0, window)
                * if b.lane == Lane::Kick {
                    db_to_gain(SAMPLED_KICK_TRIM_DB)
                } else {
                    1.0
                };
            assert!((20.0 * (rms * b.gain / want).log10()).abs() < 0.01);
        }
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
