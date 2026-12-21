//! Schedule the approved C5 form on the conductor's bar clock.

use super::{Engine, Feel, Harmony, Inst, Kind, Reharm, Rng, Role, Song, Status, Stems};
use crate::energize::{self, BASS, BPM, FORM_BARS, PHRYGIAN_DOMINANT};
use crate::synth::{kick, shaker, snare, Bus, DrumKit};

const BEAT_S: f64 = 60.0 / BPM;
const LEVEL: f32 = 1.65;

impl Engine {
    pub(super) fn configure_energize_track(&mut self) {
        let seed = self.seed ^ self.track_count.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.track.energize = Some(seed);
        self.track.bpm = BPM as f32;
        self.track.key = 2;
        self.track.feel = Feel::STRAIGHT;
        self.track.feel.snare_ms = (12.0 * BEAT_S) as f32;
        self.track.song = Song::energize();
        self.track.harmony = [Harmony::empty(); 2];
        self.track.reharm = Reharm::default();
        self.track.pass_reharm = None;
        self.track.events.fill(None);
        self.track.perc = None;
        self.track.inst[Role::Lead as usize] = Inst::MutedGuitar;
        self.track.inst[Role::Bass as usize] = Inst::FingerBass;
        self.track.kit = DrumKit {
            kick_click: 0.1,
            ..Default::default()
        };
        self.ambience.set_auto_enabled(false);
        self.voices.clear();
    }

    pub(super) fn play_energize_bar(&mut self, seed: u64) {
        let bar = self.bar as usize;
        let kit = &self.track.kit;
        let shaker_gain = 0.024 * energize::shaker_level(bar);
        for (kind, offset, gain) in [
            (kick(kit), 0.0, 0.28),
            (snare(kit), 1.012, 0.12),
            (kick(kit), 2.0, 0.23),
            (snare(kit), 3.012, 0.12),
            (shaker(), 0.75, shaker_gain),
            (shaker(), 2.75, shaker_gain),
        ] {
            self.hit(
                Bus::Drums,
                kind,
                gain,
                0.72,
                (offset * BEAT_S * f64::from(self.sr)).round() as i64,
                1.0,
                0.0,
            );
        }
        for (offset, midi, gate) in BASS {
            self.energize_note(
                Bus::Bass,
                offset,
                midi,
                gate,
                0.21,
                950.0,
                seed.wrapping_add(bar as u64),
            );
        }
        if energize::guitar_active(bar) {
            for (i, (offset, midi, gate, gain)) in
                energize::guitar_phrase(bar, PHRYGIAN_DOMINANT, false)
                    .into_iter()
                    .enumerate()
            {
                let (gain, cutoff) = energize::guitar_attack(bar, i, gain, true);
                self.energize_note(
                    Bus::Lead,
                    offset,
                    midi,
                    gate,
                    gain,
                    cutoff,
                    seed.wrapping_add((bar * 4 + i) as u64),
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn energize_note(
        &mut self,
        bus: Bus,
        offset: f64,
        midi: f32,
        gate: f64,
        gain: f32,
        cutoff: f32,
        seed: u64,
    ) {
        let (inst, pan) = if bus == Bus::Bass {
            (Inst::FingerBass, 0.0)
        } else {
            (Inst::MutedGuitar, -0.16)
        };
        let patch = inst.preset();
        let kind = Kind::from_patch(&patch, &mut Rng::new(seed));
        self.spawn(
            kind,
            bus,
            gain * patch.gain,
            midi,
            0.65,
            (offset * BEAT_S * f64::from(self.sr)).round() as i64,
            (gate * BEAT_S) as f32,
            pan,
        );
        if let Some(voice) = self.voices.last_mut() {
            voice.set_tone(cutoff, 0.0);
        }
    }

    pub(super) fn mix_energize<const LISTEN: bool>(
        &mut self,
        lead: [f32; 2],
        bass: [f32; 2],
        drums: [f32; 2],
    ) -> ([f32; 2], Stems) {
        let music = std::array::from_fn(|i| lead[i] + bass[i]);
        let beats = self.track_frames as f64 / (f64::from(self.sr) * BEAT_S);
        let fade = ((beats / 4.0).clamp(0.0, 1.0)
            * ((FORM_BARS as f64 * 4.0 - beats) / 16.0).clamp(0.0, 1.0)) as f32;
        let bed = self.ambience.process(self.sr).map(|x| x * 0.35);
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
        let mix = std::array::from_fn(|i| {
            (music[i] + drums[i]) * LEVEL * fade * self.switch_gain + bed[i]
        });
        (self.limiter.process(mix), Stems { music, drums })
    }

    pub(super) fn energize_status(&self, status: &mut Status) {
        status.progression = "D Phrygian dominant pedal";
        status.comping = "none";
        status.drums = "kick, snare and shaker";
        status.voicing = "single-note riff";
        status.bass = "interlocking D and A";
        status.melody = "3+3+2 guitar and reply";
        for role in [Role::Keys, Role::Counter, Role::Pad] {
            status.instruments[role as usize] = "none";
        }
        status.crunch = 0.0;
        status.duck_db = 0.0;
        status.duck_release = 0.0;
        status.reverb_s = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use crate::{Command, Engine, Mood, ReplayVersion};

    #[test]
    fn v6_audio_matches_v5_outside_energize() {
        for mood in Mood::ALL {
            if mood == Mood::Energize {
                continue;
            }
            let mut base = Engine::new_versioned(8000.0, 17, mood, ReplayVersion::V5);
            let mut candidate = Engine::new_versioned(8000.0, 17, mood, ReplayVersion::V6);
            let mut before = [0.0; 4096];
            let mut after = [0.0; 4096];
            base.render(&mut before);
            candidate.render(&mut after);
            assert_eq!(before, after, "{mood:?}");
        }
    }

    #[test]
    fn v6_energize_plays_the_saved_form() {
        let mut engine = Engine::new_versioned(8000.0, 17, Mood::Energize, ReplayVersion::V5);
        engine.apply(Command::SetReplay {
            seed: 17,
            track: 2,
            version: ReplayVersion::V6,
        });
        let mut music = vec![0.0; 16_000];
        let mut drums = vec![0.0; 16_000];
        let mut mix = vec![0.0; 16_000];
        engine.render_stems(&mut mix, &mut music, &mut drums);
        assert_eq!(engine.replay_version(), ReplayVersion::V6);
        assert_eq!(engine.status().track, 2);
        assert_eq!(engine.status().progression, "D Phrygian dominant pedal");
        assert_eq!(engine.status().bars, 128);
        assert_eq!(engine.status().bpm, 112.0);
        assert!(mix
            .iter()
            .all(|sample| sample.is_finite() && sample.abs() <= 1.0));
        assert!(music.iter().any(|sample| sample.abs() > 0.01));
        assert!(drums.iter().any(|sample| sample.abs() > 0.01));
    }
}
