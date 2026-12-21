//! Schedule the C4 arrangement on the conductor's bar clock.

use super::{Engine, Feel, Harmony, Inst, Kind, Reharm, Rng, Role, Song, Status, Stems};
use crate::relax::{self, BASS_ROOTS, BPM, CHORDS, FORM_BARS, PHRASE};
use crate::synth::{kick, shaker, Bus, DrumKit};

const BEAT_S: f32 = 60.0 / BPM as f32;
// Calibrated to the Relax playback target with headroom for the lead.
const LEVEL: f32 = 2.23;

impl Engine {
    pub(super) fn configure_relax_track(&mut self) {
        let seed = self.seed ^ self.track_count.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let transpose = relax::transpose(seed);
        self.track.relax = Some((seed, transpose));
        self.track.bpm = BPM as f32;
        self.track.key = (transpose as i32).rem_euclid(12);
        self.track.feel = Feel::STRAIGHT;
        self.track.song = Song::relax();
        self.track.harmony = [Harmony::relax(); 2];
        self.track.reharm = Reharm::default();
        self.track.pass_reharm = None;
        self.track.events.fill(None);
        self.track.perc = None;
        self.track.inst[Role::Keys as usize] = Inst::Wurli;
        self.track.inst[Role::Lead as usize] = Inst::Wurli;
        self.track.inst[Role::Bass as usize] = Inst::LadderBass;
        self.track.kit = DrumKit {
            kick_click: 0.06,
            ..Default::default()
        };
        self.reverb.clear();
        self.reverb.set_decay(2.4);
        self.reverb.set_predelay(self.sr, 20.0);
        self.reverb.damp = 0.35;
        self.ambience.set_auto_enabled(false);
        self.voices.clear();
    }

    pub(super) fn play_relax_bar(&mut self, seed: u64, transpose: f32) {
        let bar = self.bar as usize;
        let salt = seed.wrapping_add(bar as u64 * 32);
        for (i, midi) in CHORDS[bar % 4].into_iter().enumerate() {
            self.relax_note(
                Bus::Keys,
                midi + transpose,
                i as f32 * 0.035,
                4.12,
                0.045,
                (i as f32 - 1.5) * 0.12,
                1600.0,
                salt.wrapping_add(i as u64),
            );
        }
        for offset in [0.12, 2.55] {
            self.relax_note(
                Bus::Bass,
                BASS_ROOTS[bar % 4] + transpose,
                offset,
                1.2,
                0.18,
                0.0,
                550.0,
                salt.wrapping_add(5),
            );
        }
        let kit = &self.track.kit;
        let shaker_level = relax::shaker_level(bar, true);
        for (kind, offset, gain, pan) in [
            (kick(kit), 0.0, 0.17, 0.0),
            (kick(kit), 2.0, 0.11, 0.0),
            (shaker(), 1.52, 0.025 * shaker_level, -0.18),
            (shaker(), 3.03, 0.033 * shaker_level, 0.15),
        ] {
            self.hit(
                Bus::Drums,
                kind,
                gain,
                0.7,
                (offset * BEAT_S * self.sr).round() as i64,
                1.0,
                pan,
            );
        }
        if relax::lead_active(bar / 4) {
            for (i, (beat, midi, gate)) in PHRASE.into_iter().enumerate() {
                let salt = seed.wrapping_add((bar / 4 * 16 + i) as u64);
                for (offset, gain, pan, cutoff) in
                    [(0.0, 0.11, -0.10, 1900.0), (8.35, 0.035, 0.56, 1150.0)]
                {
                    let at = (beat + offset) as f32;
                    if at as usize / 4 == bar % 4 {
                        self.relax_note(
                            Bus::Lead,
                            midi + transpose,
                            at % 4.0,
                            gate as f32,
                            gain,
                            pan,
                            cutoff,
                            salt,
                        );
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn relax_note(
        &mut self,
        bus: Bus,
        midi: f32,
        offset: f32,
        gate: f32,
        gain: f32,
        pan: f32,
        cutoff: f32,
        seed: u64,
    ) {
        let inst = if bus == Bus::Bass {
            Inst::LadderBass
        } else {
            Inst::Wurli
        };
        let patch = inst.preset();
        let kind = Kind::from_patch(&patch, &mut Rng::new(seed));
        self.spawn(
            kind,
            bus,
            gain * patch.gain,
            midi,
            0.65,
            (offset * BEAT_S * self.sr).round() as i64,
            gate * BEAT_S,
            pan,
        );
        if let Some(voice) = self.voices.last_mut() {
            voice.set_tone(cutoff, 0.0);
        }
    }

    pub(super) fn mix_relax<const LISTEN: bool>(
        &mut self,
        parts: [[f32; 2]; 4],
        bass: [f32; 2],
        drums: [f32; 2],
    ) -> ([f32; 2], Stems) {
        let [keys, _, lead, _] = parts;
        let wet = self.reverb.process(lead).map(|x| 0.18 * x);
        let music = std::array::from_fn(|i| keys[i] + bass[i] + lead[i] + wet[i]);
        let elapsed = self.track_frames as f32 / self.sr;
        let remain = FORM_BARS as f32 * 4.0 * BEAT_S - elapsed;
        let fade = (elapsed / (4.0 * BEAT_S)).clamp(0.0, 1.0) * (remain / 12.0).clamp(0.0, 1.0);
        let bed = self.ambience.process(self.sr).map(|x| x * 0.35);
        #[cfg(feature = "listening")]
        let bed = if self.mute_listening_bed {
            [0.0; 2]
        } else {
            bed
        };
        #[cfg(feature = "listening")]
        if LISTEN {
            self.listening.sends[2] = lead;
            self.listening.returns[2] = wet;
            self.listening.bed = bed;
        }
        let mix = std::array::from_fn(|i| {
            (music[i] + drums[i]) * LEVEL * fade * self.switch_gain + bed[i]
        });
        (self.limiter.process(mix), Stems { music, drums })
    }

    pub(super) fn relax_status(&self, status: &mut Status) {
        status.progression = "Imaj7–vi7–IVmaj7–Vadd9";
        status.comping = "rolled electric keys";
        status.drums = "soft kick and shaker";
        status.voicing = "overlapping common tones";
        status.bass = "rounded bass";
        status.melody = "spaced phrase and reply";
        status.instruments[Role::Counter as usize] = "none";
        status.instruments[Role::Pad as usize] = "none";
        status.kick_hz = self.track.kit.kick_hz;
        status.crunch = 0.0;
        status.duck_db = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use crate::{Command, Engine, Mood, ReplayVersion};

    #[test]
    fn relax_opt_in_preserves_earlier_replays() {
        for mood in Mood::ALL {
            if mood == Mood::Relax {
                continue;
            }
            let mut before = Engine::new_versioned(8000.0, 17, mood, ReplayVersion::V4);
            let mut after = Engine::new_versioned(8000.0, 17, mood, ReplayVersion::V5);
            let mut a = [0.0; 4096];
            let mut b = [0.0; 4096];
            before.render(&mut a);
            after.render(&mut b);
            assert_eq!(a, b, "{mood:?}");
        }
    }

    #[test]
    fn relax_saved_track_matches_the_next_arrangement() {
        let mut next = Engine::new_versioned(8000.0, 17, Mood::Relax, ReplayVersion::V5);
        // Advance close to the boundary, then render the next downbeat
        // so its voices survive the composition-only advance.
        next.advance(383 * 8000);
        for _ in 0..8002 {
            if next.status().track == 2 {
                break;
            }
            next.render(&mut [0.0; 2]);
        }
        let mut saved = Engine::new_versioned(8000.0, 17, Mood::Relax, ReplayVersion::V4);
        saved.apply(Command::SetReplay {
            seed: 17,
            track: 2,
            version: ReplayVersion::V5,
        });
        for _ in 0..4096 {
            if saved.status().track == 2 {
                break;
            }
            saved.render(&mut [0.0; 2]);
        }
        assert_eq!(saved.status().track, 2);
        assert_eq!(next.status().track, 2);
        assert_eq!(saved.status().key, next.status().key);
        assert_eq!(saved.status().progression, next.status().progression);
        assert_eq!(saved.status().bars, 128);
        assert_eq!(saved.status().bpm, 80.0);
        let mut a = vec![0.0; 32_000];
        let mut b = vec![0.0; 32_000];
        next.render(&mut a);
        saved.render(&mut b);
        // The common pause/seek ramp has settled by the second second.
        assert!(a[16_000..].iter().any(|sample| sample.abs() > 0.01));
        assert!(a[16_000..].iter().zip(&b[16_000..]).all(|(a, b)| a == b));
    }
}
