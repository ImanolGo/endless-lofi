//! Play the approved Focus arrangement on the conductor's step clock.

use super::{Engine, Feel, Harmony, Inst, Kind, Reharm, ReplayVersion, Rng, Role, Song, Stems};
use crate::focus::{self, FocusPlan};
use crate::synth::{self, Bus, DrumKit};

const PLATE_WET: f32 = 0.13;
const LEVEL: f32 = 0.88;

impl Engine {
    pub(super) fn focus_join_enabled(&self) -> bool {
        #[cfg(feature = "listening")]
        if self.focus_join_study {
            return true;
        }
        self.replay_version == ReplayVersion::V9
    }

    pub(super) fn configure_focus_track(&mut self) {
        let seed = self.seed ^ self.track_count.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let plan = FocusPlan::new(seed, true);
        self.track.focus = Some(plan);
        self.track.bpm = f32::from(plan.bpm);
        self.track.key = i32::from(plan.transpose).rem_euclid(12);
        self.track.swing = 0.5;
        self.track.feel = Feel::STRAIGHT;
        self.track.feel.snare_ms = 0.022 * 60_000.0 / f32::from(plan.bpm);
        self.track.song = Song::focus();
        self.track.harmony = [Harmony::focus(); 2];
        self.track.reharm = Reharm::default();
        self.track.pass_reharm = None;
        self.track.events.fill(None);
        self.track.inst[Role::Keys as usize] = Inst::Wurli;
        self.track.inst[Role::Pad as usize] = Inst::JunoPad;
        self.track.inst[Role::Bass as usize] = Inst::LadderBass;
        self.track.kit = DrumKit {
            kick_hz: 55.0,
            kick_decay: 0.23,
            kick_click: 0.12,
            ..DrumKit::default()
        };
        self.track.tape_stop_s = None;
        self.track.figure = None;
        self.track.ostinato = None;
        self.track.perc = None;
        self.crunch.amount = 0.0;
        self.duck.depth_db = 0.0;
        self.reverb.set_decay(1.6);
        self.reverb.set_predelay(self.sr, 20.0);
        self.reverb.damp = 0.35;
        self.ambience.set_auto_enabled(false);
    }

    pub(super) fn play_focus_step(&mut self, plan: FocusPlan) {
        let beat_s = 60.0 / f32::from(plan.bpm);
        let bar = self.bar as usize;
        let s = self.step;
        let kit = &self.track.kit;
        let hit = match s % 4 {
            0 => Some((synth::kick(kit), 0.44, 0.0)),
            2 => Some((synth::hat(kit), 0.115, 0.0)),
            3 => Some((synth::shaker(), 0.035, 0.01 * beat_s)),
            _ => None,
        };
        if let Some((kind, gain, delay_s)) = hit {
            self.hit(
                Bus::Drums,
                kind,
                gain,
                1.0,
                (self.sr * delay_s) as i64,
                1.0,
                0.0,
            );
        }
        if s % 8 == 4 {
            let snare = synth::snare(&self.track.kit);
            self.hit(
                Bus::Drums,
                snare,
                0.045,
                1.0,
                (self.sr * beat_s * 0.022) as i64,
                1.0,
                0.0,
            );
        }
        let transpose = f32::from(plan.transpose);
        if s % 4 == 2 {
            let beat = bar * 4 + (s / 4) as usize;
            let reply = plan.octave_reply(beat);
            self.focus_note(
                Bus::Bass,
                focus::bass_root(bar) + transpose + if reply { 12.0 } else { 0.0 },
                0.0,
                beat_s * focus::BASS_GATE_BEATS as f32,
                if reply { 0.17 } else { 0.23 },
                0.0,
                760.0,
                (beat + 1) as u64,
            );
        }

        let reply = if bar % 2 == 0 { 10 } else { 13 };
        if s == 3 || s == reply || (s == 0 && bar % 2 == 0) {
            for (voice, midi) in focus::chord_notes(bar).into_iter().enumerate() {
                let pan = (voice as f32 - 1.5) * 0.15;
                let seed = (bar * 16 + voice + 1) as u64;
                if s == 0 {
                    self.focus_note(
                        Bus::Pad,
                        midi + transpose,
                        0.07 * beat_s,
                        7.7 * beat_s,
                        0.065,
                        pan,
                        1350.0,
                        seed,
                    );
                } else {
                    let gain = if s == 3 { 0.135 } else { 0.082 };
                    self.focus_note(
                        Bus::Keys,
                        midi + transpose,
                        voice as f32 * 0.011 * beat_s,
                        0.36 * beat_s,
                        gain,
                        pan,
                        plan.keys_cutoff(bar),
                        seed,
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn focus_note(
        &mut self,
        bus: Bus,
        midi: f32,
        delay_s: f32,
        gate_s: f32,
        gain: f32,
        pan: f32,
        cutoff: f32,
        seed: u64,
    ) {
        let inst = match bus {
            Bus::Keys => Inst::Wurli,
            Bus::Pad => Inst::JunoPad,
            _ => Inst::LadderBass,
        };
        let patch = inst.preset();
        let kind = Kind::from_patch(&patch, &mut Rng::new(seed));
        self.spawn(
            kind,
            bus,
            gain * patch.gain,
            midi,
            0.65,
            (self.sr * delay_s) as i64,
            gate_s,
            pan,
        );
        if let Some(voice) = self.voices.last_mut() {
            voice.set_tone(cutoff, 0.0);
        }
    }

    pub(super) fn mix_focus<const LISTEN: bool>(
        &mut self,
        plan: FocusPlan,
        parts: [[f32; 2]; 4],
        bass: [f32; 2],
        drums: [f32; 2],
        kick: f32,
    ) -> ([f32; 2], Stems) {
        let [keys, pad, _, _] = parts;
        let chords = [keys[0] + pad[0], keys[1] + pad[1]];
        let wet = self.reverb.process(chords).map(|x| PLATE_WET * x);
        let music = [chords[0] + wet[0] + bass[0], chords[1] + wet[1] + bass[1]];
        let elapsed_beats =
            self.track_frames as f64 * f64::from(plan.bpm) / (60.0 * f64::from(self.sr));
        // The outro reaches silence. Bring in the next downbeat gently so
        // its kick doesn't jump straight to full level across that gap.
        let entrance = (elapsed_beats / 4.0).clamp(0.0, 1.0) as f32;
        let exit = (((focus::BARS * 4) as f64 - elapsed_beats) / (focus::FADE_BARS * 4) as f64)
            .clamp(0.0, 1.0) as f32;
        let bed = self.ambience.process(self.sr).map(|x| x * 0.35);
        #[cfg(feature = "listening")]
        let bed = if self.mute_listening_bed {
            [0.0; 2]
        } else {
            bed
        };
        #[cfg(feature = "listening")]
        if LISTEN {
            self.listening.sends[2] = chords;
            self.listening.returns[2] = wet;
            self.listening.bed = bed;
        }
        let mix = std::array::from_fn(|i| {
            ((music[i] + drums[i]) * 1.1).tanh() * entrance * exit * self.switch_gain * LEVEL
                + bed[i]
        });
        let mix = if kick != 0.0 && self.switching.is_none() {
            // Keep an existing quarter-note kick through the outro fade.
            // On a natural arrival the ordinary entrance takes over once
            // it reaches the same level. Chords and other drums still fade.
            let floor = 0.24;
            let lift = if exit < floor {
                floor - exit
            } else if self.focus_join_arrival {
                (floor - entrance).max(0.0)
            } else {
                0.0
            };
            if lift > 0.0 {
                let pulse = (kick * 1.1).tanh() * lift * self.switch_gain * LEVEL;
                mix.map(|sample| sample + pulse)
            } else {
                mix
            }
        } else {
            mix
        };
        (self.limiter.process(mix), Stems { music, drums })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command, Mood};

    #[test]
    fn focus_v3_uses_the_approved_score_and_replays_saved_tracks() {
        let rate = 8_000.0;
        let seed = 1_704_262_489;
        let mut playing = Engine::new_versioned(rate, seed, Mood::Focus, ReplayVersion::V3);
        assert_eq!(playing.status().bpm, 109.0);
        assert_eq!(playing.status().bars, 192);
        let mut mix = vec![0.0; 48_000];
        playing.render(&mut mix);
        assert!(mix.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        assert!(mix[..2000].iter().all(|x| x.abs() < 0.05));
        assert!(mix[40_000..].iter().any(|x| x.abs() > 0.10));
        while playing.status().track == 1 {
            playing.advance(64);
        }
        let mut saved = Engine::new_versioned(rate, 4, Mood::Focus, ReplayVersion::V2);
        saved.apply(Command::SetReplay {
            seed,
            track: 2,
            version: ReplayVersion::V3,
        });
        while saved.status().track < 2 {
            saved.render(&mut mix[..2]);
        }
        assert_eq!(saved.replay_version(), ReplayVersion::V3);
        assert_eq!(playing.track.focus, saved.track.focus);
        assert_eq!(playing.status().key, saved.status().key);
        assert_eq!(saved.status().bars, 192);
        saved.apply(Command::SetMood(Mood::Work));
        saved.render(&mut mix);
        assert_eq!(saved.status().mood, Mood::Work);
        assert!(saved.track.focus.is_none());
    }

    #[test]
    fn focus_v3_preserves_v2_audio_for_the_other_stations() {
        for mood in Mood::ALL.into_iter().filter(|&m| m != Mood::Focus) {
            let mut v2 = Engine::new_versioned(8_000.0, 9, mood, ReplayVersion::V2);
            let mut v3 = Engine::new_versioned(8_000.0, 9, mood, ReplayVersion::V3);
            let mut expected = [0.0; 4096];
            let mut actual = [0.0; 4096];
            v2.render(&mut expected);
            v3.render(&mut actual);
            assert_eq!(v2.status().bars, v3.status().bars, "{mood:?}");
            assert_eq!(expected, actual, "{mood:?}");
        }
    }
}
