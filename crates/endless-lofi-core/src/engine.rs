//! The engine: conductor (track/section planning, arrangement), composers
//! (chords, bass, melody, counter-melody, drums), performer (swing, humanize)
//! and renderer (voices + FX).
//!
//! Everything here is deliberately simple and rule-based. It is the baseline
//! that any ML model must beat (see docs/ROADMAP.md, Phase 3).

use crate::arrange::{self, Comp, Layers, Pick, COMPS, PHRASES, TEMPLATES};
use crate::fx::{saturate, Ambience, Lowpass, Reverb, Texture, Vinyl, WowFlutter};
use crate::mood::{Mood, MoodParams};
use crate::rng::Rng;
use crate::synth::{self, Bus, Inst, Kind, Patch, Voice};
use crate::theory::{self, midi_to_hz, Progression, Voicing, PROGRESSIONS};

const STEPS_PER_BAR: u32 = 16;
const BARS_PER_SECTION: u32 = 8;
const SECTIONS_PER_TRACK: u32 = 4;
const TRACK_BARS: u32 = BARS_PER_SECTION * SECTIONS_PER_TRACK;
const MAX_VOICES: usize = 96;

const KICK_PATTERNS: &[&[u32]] = &[
    &[0, 10],
    &[0, 7, 10],
    &[0, 3, 10],
    &[0, 8, 11],
    &[0, 6, 10, 13],
];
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
    /// Arrangement template of the current track.
    pub arrangement: &'static str,
    /// How the keys are comping right now.
    pub comping: &'static str,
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
    prog: usize,
    lpf_hz: f32,
    /// Instrument per `Role`, and this track's varied patch of each.
    inst: [Inst; ROLES],
    patch: [Patch; ROLES],
    kick_pattern: usize,
    /// Index into `arrange::TEMPLATES`.
    template: usize,
    /// Active layers for each 4-bar phrase.
    plan: [Layers; PHRASES],
    /// Indices into `arrange::COMPS`: for most sections, and for section B.
    comp: [usize; 2],
}

pub struct Engine {
    sr: f32,
    rng: Rng,
    mood: Mood,
    params: MoodParams,
    pending_mood: Option<Mood>,
    track: Track,
    track_count: u64,
    recent_progs: [usize; 3],

    bar: u32,
    step: u32,
    samples_to_step: f64,

    melody_prev: i32,
    melody_rhythm: [bool; 8],
    counter_prev: i32,
    counter_dir: i32,
    counter_rhythm: [bool; 8],

    voices: Vec<Voice>,
    voice_seed: u64,

    duck: f32,
    lpf: Lowpass,
    lpf_current: f32,
    wow: WowFlutter,
    reverb: Reverb,
    vinyl: Vinyl,
    ambience: Ambience,
    frame: u64,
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
                prog: 0,
                lpf_hz: 8000.0,
                inst: [Inst::EPiano; ROLES],
                patch: [Inst::EPiano.preset(); ROLES],
                kick_pattern: 0,
                template: 0,
                plan: [Layers::default(); PHRASES],
                comp: [0; 2],
            },
            track_count: 0,
            recent_progs: [usize::MAX; 3],
            bar: 0,
            step: 0,
            samples_to_step: 0.0,
            melody_prev: 72,
            melody_rhythm: [false; 8],
            counter_prev: 79,
            counter_dir: 1,
            counter_rhythm: [false; 8],
            voices: Vec::with_capacity(MAX_VOICES),
            voice_seed: seed.wrapping_mul(31),
            duck: 0.0,
            lpf: Lowpass::new(sample_rate, 8000.0),
            lpf_current: 1500.0,
            wow: WowFlutter::new(sample_rate),
            reverb: Reverb::new(sample_rate),
            vinyl: Vinyl::new(seed ^ 0xABCD),
            ambience: Ambience::new(seed ^ 0x7E87_0001),
            frame: 0,
        };
        e.track.key = e.rng.below(12) as i32;
        e.new_track();
        e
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
            arrangement: TEMPLATES[self.track.template].name,
            comping: COMPS[self.comp_index()].name,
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
            let [l, r] = self.next_frame();
            frame[0] = l;
            frame[1] = r;
        }
    }

    fn progression(&self) -> &'static Progression {
        &PROGRESSIONS[self.track.prog]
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
        // Progression: avoid the last few we played.
        let mut prog = *self.rng.pick(p.progressions);
        for _ in 0..8 {
            if !self.recent_progs.contains(&prog) {
                break;
            }
            prog = *self.rng.pick(p.progressions);
        }
        self.recent_progs.rotate_right(1);
        self.recent_progs[0] = prog;

        // Key: usually move by a fourth or fifth, sometimes jump.
        let key = if self.track_count == 0 || self.rng.chance(0.25) {
            self.rng.below(12) as i32
        } else {
            self.track.key + if self.rng.chance(0.5) { 5 } else { 7 }
        };

        let (template, plan) = arrange::plan(&mut self.rng, &p);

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
            prog,
            lpf_hz: self.rng.range(p.master_lpf_hz.0, p.master_lpf_hz.1),
            inst,
            patch,
            kick_pattern: self.rng.below(KICK_PATTERNS.len()),
            template,
            plan,
            comp: [comp_a, comp_b],
        };
        self.wow.wow_hz = self.rng.range(0.3, 0.9);
        self.wow.wow_depth_ms = self.rng.range(0.8, 2.2);
        self.reverb.feedback = self.rng.range(0.78, 0.86);
        self.vinyl.level = p.crackle * self.rng.range(0.6, 1.2);
        self.ambience.new_track(p.textures);
        self.track_count += 1;
        self.bar = 0;
        self.new_section_rhythm();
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

    fn new_section_rhythm(&mut self) {
        let density = self.params.melody_density
            * match self.bar / BARS_PER_SECTION {
                2 => 0.5,
                3 => 1.25,
                _ => 1.0,
            };
        for slot in 0..8 {
            // Favor downbeats a little.
            let bias = if slot % 2 == 0 { 1.2 } else { 0.8 };
            self.melody_rhythm[slot] = self.rng.chance((density * bias * 1.6).min(0.9));
        }
        for slot in 0..8 {
            let p = if slot % 2 == 0 { 0.55 } else { 0.35 };
            self.counter_rhythm[slot] = self.rng.chance(p);
        }
    }

    fn next_frame(&mut self) -> [f32; 2] {
        self.samples_to_step -= 1.0;
        if self.samples_to_step <= 0.0 {
            self.on_step();
            self.samples_to_step += self.step_samples();
        }

        // Voices.
        let mut music = [0.0f32; 2];
        let mut drums = [0.0f32; 2];
        for v in &mut self.voices {
            let s = v.tick(self.sr);
            let gl = (0.5 * (1.0 - v.pan)).sqrt();
            let gr = (0.5 * (1.0 + v.pan)).sqrt();
            let bus = if v.bus == Bus::Music {
                &mut music
            } else {
                &mut drums
            };
            bus[0] += s * gl;
            bus[1] += s * gr;
        }
        self.frame += 1;
        if self.frame % 256 == 0 {
            self.voices.retain(|v| !v.is_done());
            self.update_filter();
        }

        // Sidechain ducking (triggered directly by kick events).
        self.duck *= (-1.0 / (0.12 * self.sr)).exp();
        let duck_gain = 1.0 - 0.35 * self.duck;
        music[0] *= duck_gain;
        music[1] *= duck_gain;

        // Reverb send on the music bus.
        let rev = self.reverb.process(music);
        let send = self.params.reverb;
        let mut mix = [
            music[0] + rev[0] * send + drums[0] * 0.9,
            music[1] + rev[1] * send + drums[1] * 0.9,
        ];

        // Tape: saturation -> wow/flutter -> master low-pass.
        mix = [saturate(mix[0] * 0.6, 1.8), saturate(mix[1] * 0.6, 1.8)];
        mix = self.wow.process(self.sr, mix);
        mix = self.lpf.process(mix);

        // Vinyl and textures sit after the master filter, so they carry on
        // through the filter sweep of a track transition.
        let vin = self.vinyl.process(self.sr);
        let amb = self.ambience.process(self.sr);
        let master = 0.7;
        [
            ((mix[0] + vin[0] + amb[0]) * master).tanh(),
            ((mix[1] + vin[1] + amb[1]) * master).tanh(),
        ]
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
            self.drums(s, layers, swing_delay);
        }
        if layers.has(Layers::BASS) {
            self.bass(s, layers, swing_delay, is_transition_bar);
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
            return;
        }
        if self.pending_mood.is_some() && self.bar < TRACK_BARS - 1 {
            // Jump to the transition bar so a mood change happens within a bar.
            self.bar = TRACK_BARS - 1;
            return;
        }
        if self.bar % BARS_PER_SECTION == 0 {
            self.new_section_rhythm();
        } else if self.bar % 4 == 3 {
            // Small variation at the end of each 4-bar phrase.
            let i = self.rng.below(8);
            self.melody_rhythm[i] = !self.melody_rhythm[i];
        }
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

    fn current_chord(&self) -> theory::Chord {
        let prog = self.progression();
        let idx = (self.bar / self.params.bars_per_chord) as usize % prog.chords.len();
        prog.chords[idx]
    }

    /// Humanized delay (samples) and velocity.
    fn humanize(&mut self, base_delay: f64, vel: f32, timing_ms: f32) -> (i64, f32) {
        let jitter = self.rng.bipolar() * timing_ms * 0.001 * self.sr;
        let d = (base_delay as f32 + jitter.abs()).max(0.0) as i64;
        let v = (vel + self.rng.bipolar() * 0.06).clamp(0.05, 1.0);
        (d, v)
    }

    /// Play a note on the track's instrument for `role`.
    fn play(&mut self, role: Role, note: f32, vel: f32, delay: i64, gate_s: f32, pan: f32) {
        let patch = self.track.patch[role as usize];
        let kind = Kind::from_patch(&patch, &mut self.rng);
        self.spawn(kind, Bus::Music, patch.gain, note, vel, delay, gate_s, pan);
    }

    /// Play a drum hit.
    fn hit(&mut self, kind: Kind, vel: f32, delay: i64, gate_s: f32, pan: f32) {
        self.spawn(kind, Bus::Drums, 1.0, 0.0, vel, delay, gate_s, pan);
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

    fn drums(&mut self, s: u32, layers: Layers, swing: f64) {
        let p = self.params;
        if layers.has(Layers::KICK) && KICK_PATTERNS[self.track.kick_pattern].contains(&s) {
            let (d, v) = self.humanize(swing, if s == 0 { 0.95 } else { 0.8 }, 4.0);
            self.hit(synth::kick(), v, d, 0.5, 0.0);
            self.duck = 1.0;
        }
        if layers.has(Layers::SNARE) {
            self.snare(s, swing);
        }
        if layers.has(Layers::HATS) {
            self.hats(s, p.hat_density, swing);
        }
    }

    fn snare(&mut self, s: u32, swing: f64) {
        if s == 4 || s == 12 {
            let (d, v) = self.humanize(swing, 0.55, 8.0);
            self.hit(synth::snare(), v, d, 0.3, 0.05);
        } else if (s == 7 || s == 15) && self.rng.chance(0.15) {
            let (d, v) = self.humanize(swing, 0.15, 8.0);
            self.hit(synth::snare(), v, d, 0.3, 0.05);
        }
        // Fill at the end of each section.
        if self.bar % BARS_PER_SECTION == BARS_PER_SECTION - 1 && s == 14 && self.rng.chance(0.5) {
            let (d, v) = self.humanize(swing, 0.4, 6.0);
            self.hit(synth::snare(), v, d, 0.3, 0.05);
        }
    }

    fn hats(&mut self, s: u32, density: f32, swing: f64) {
        let hat_p = if s % 2 == 0 { density } else { density * 0.25 };
        if self.rng.chance(hat_p) {
            let accent = if s % 4 == 0 { 0.32 } else { 0.2 };
            let (d, v) = self.humanize(swing, accent, 6.0);
            self.hit(synth::hat(), v, d, 0.1, -0.25);
        }
    }

    fn bass(&mut self, s: u32, layers: Layers, swing: f64, transition: bool) {
        let chord = self.current_chord();
        let root = theory::bass_note(self.track.key, chord) as f32;
        let beat = 60.0 / self.track.bpm;
        let bar_start = self.bar % self.params.bars_per_chord == 0;
        if s == 0 && bar_start {
            let (d, v) = self.humanize(swing, 0.75, 5.0);
            let gate = if transition { beat * 3.5 } else { beat * 1.6 };
            self.play(Role::Bass, root, v, d, gate, 0.0);
        } else if s == 10 && !transition && layers.has(Layers::KICK) && self.rng.chance(0.55) {
            let note = if self.rng.chance(0.6) {
                root
            } else {
                root + 7.0
            };
            let (d, v) = self.humanize(swing, 0.6, 5.0);
            self.play(Role::Bass, note, v, d, beat * 1.2, 0.0);
        }
    }

    fn chords(&mut self, s: u32, layers: Layers, swing: f64) {
        let bpc = self.params.bars_per_chord;
        let chord_start = s == 0 && self.bar % bpc == 0;
        let chord = self.current_chord();
        let bar_s = 4.0 * 60.0 / self.track.bpm;
        let step_s = bar_s / STEPS_PER_BAR as f32;

        if chord_start && layers.has(Layers::PAD) && self.params.pad > 0.0 {
            let pad_gate = bar_s * bpc as f32;
            let voicing = theory::voice(self.track.key, chord, 55);
            for &n in voicing.notes() {
                let vel = 0.1 * self.params.pad;
                self.play(Role::Pad, n as f32, vel, 0, pad_gate, 0.0);
            }
        }
        if !layers.has(Layers::KEYS) {
            return;
        }

        let voicing = theory::voice(self.track.key, chord, 62);
        match COMPS[self.comp_index()].comp {
            Comp::Hold => {
                if chord_start {
                    let gate = bar_s * bpc as f32 * 0.92;
                    self.strum(voicing, Pick::All, 0.32, gate, swing);
                } else if s == 10 && layers.has(Layers::KICK) && self.rng.chance(0.3) {
                    self.strum(voicing, Pick::All, 0.22, bar_s * 0.35, swing);
                }
            }
            Comp::Rhythm(hits) => {
                for hit in hits.iter().filter(|h| h.step == s) {
                    self.strum(voicing, hit.pick, hit.vel, hit.len * step_s, swing);
                }
            }
            Comp::Arp { every, updown } => {
                if s % every != 0 {
                    return;
                }
                let notes = voicing.notes();
                // Restart the pattern on every chord change.
                let pos = ((self.bar % bpc) * STEPS_PER_BAR + s) / every;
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
        let slot = (s / 2) as usize;
        if s % 2 != 0 || !self.counter_rhythm[slot] {
            return;
        }
        if layers.has(Layers::LEAD) && self.melody_rhythm[slot] {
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

        let step_s = 15.0 / self.track.bpm;
        let gate = step_s * *self.rng.pick(&[2.0, 3.0, 4.0]);
        let (d, v) = self.humanize(swing, 0.24, 10.0);
        self.play(Role::Counter, note as f32, v, d, gate, -0.3);
    }

    fn melody(&mut self, s: u32, swing: f64) {
        if s % 2 != 0 || !self.melody_rhythm[(s / 2) as usize] {
            return;
        }
        let key = self.track.key;
        let chord = self.current_chord();
        let scale = self.progression().scale;
        let prev = self.melody_prev;

        let note = if self.rng.chance(0.55) {
            // Nearest chord tone (in the melody register) to the previous note.
            let mut best = prev;
            let mut best_d = i32::MAX;
            for &iv in chord.quality.intervals() {
                let pc = (key + chord.root + iv).rem_euclid(12);
                for oct in [60, 72, 84] {
                    let n = oct + pc;
                    let d = (n - prev).abs() + if n == prev { 3 } else { 0 };
                    if (65..=86).contains(&n) && d < best_d {
                        best = n;
                        best_d = d;
                    }
                }
            }
            best
        } else {
            let step = *self.rng.pick(&[-2, -1, 1, 2, 3, -3]);
            theory::snap_to_scale(prev + step, key, scale)
        };
        let note = if note > 86 {
            note - 12
        } else if note < 65 {
            note + 12
        } else {
            note
        };
        self.melody_prev = note;

        let step_s = 15.0 / self.track.bpm;
        let gate = step_s * *self.rng.pick(&[1.5, 2.0, 3.0, 4.0]);
        let (d, v) = self.humanize(swing, 0.38, 10.0);
        self.play(Role::Lead, note as f32, v, d, gate, 0.15);
    }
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
