//! Play the approved beatless score on the track's sample clock.

use super::{Engine, Role, Status, Stems, KEY_NAMES};
use crate::sleep::{SleepScore, SleepTrack, WIND_DOWN_S};

// The frozen study seeds needed a median +8.1 dB to reach −20 LUFS.
const LEVEL: f32 = 2.54;
const PLATE_DECAY_S: f32 = 4.5;

impl Engine {
    pub(super) fn configure_sleep_track(&mut self) {
        let seed = self.seed ^ self.track_count.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let score = SleepScore::new(seed);
        self.track.key = (i32::from(score.transpose) + 2).rem_euclid(12);
        self.sleep_track = Some(SleepTrack::new(self.sr, seed, &score, true));
        self.reverb.clear();
        self.reverb.set_decay(PLATE_DECAY_S);
        self.reverb.set_predelay(self.sr, 20.0);
        self.reverb.damp = 0.35;
        self.ambience.set_auto_enabled(false);
        self.voices.clear();
        self.step = 0;
        self.samples_to_step = 0.0;
    }

    /// Keep a normal transport fade in charge of a requested change at the
    /// very end. Natural boundaries otherwise start on the next sample.
    pub(super) fn sleep_boundary(&mut self) {
        if self.switching.is_none()
            && self
                .sleep_track
                .as_ref()
                .is_some_and(|track| self.track_frames >= track.frames())
        {
            self.new_track();
        }
    }

    pub(super) fn mix_sleep<const LISTEN: bool>(&mut self) -> ([f32; 2], Stems) {
        let Some(track) = &mut self.sleep_track else {
            return ([0.0; 2], Stems::SILENT);
        };
        let music = track.render(self.track_frames, &mut self.reverb);
        let music = track.narrow_bass(music);
        let bed = self.ambience.process(self.sr).map(|x| x * 0.35);
        #[cfg(feature = "listening")]
        let bed = if self.mute_listening_bed {
            [0.0; 2]
        } else {
            bed
        };
        #[cfg(feature = "listening")]
        if LISTEN {
            self.listening.dry[1] = music;
            self.listening.bed = bed;
        }
        let mix = std::array::from_fn(|i| music[i] * LEVEL * self.switch_gain + bed[i]);
        (
            self.limiter.process(mix),
            Stems {
                music,
                drums: [0.0; 2],
            },
        )
    }

    pub(super) fn sleep_instrument(role: Role) -> &'static str {
        if role == Role::Pad {
            "Juno and warm pads"
        } else {
            "none"
        }
    }

    pub(super) fn sleep_status(&self, status: &mut Status) {
        status.key = KEY_NAMES[self.track.key as usize];
        status.bpm = 0.0;
        status.progression = "common-tone drone";
        status.harmonic_rhythm = 0;
        let t = status.track_elapsed_s;
        (status.section, status.arrangement) = if t >= WIND_DOWN_S.1 {
            (2, "dissolve")
        } else if t >= WIND_DOWN_S.0 {
            (1, "wind-down")
        } else {
            (0, "swells")
        };
        status.comping = "overlapping swells";
        status.voicing = "free time";
        status.instruments = Role::ALL.map(Self::sleep_instrument);
        status.melody = "none";
        status.bass = "none";
        status.kick_hz = 0.0;
        status.crunch = 0.0;
        status.duck_db = 0.0;
        status.duck_release = 0.0;
        status.bar = 0;
        status.bars = 0;
        status.loop_bars = 0;
    }
}

#[cfg(test)]
mod tests {
    use crate::sleep::DURATION_S;
    use crate::{Command, Engine, Mood, ReplayVersion};

    const RATE: usize = 8_000;
    const SEED: u64 = 2093803890;

    fn start(version: ReplayVersion, mood: Mood) -> Engine {
        Engine::new_versioned(RATE as f32, SEED, mood, version)
    }

    #[test]
    fn v4_only_changes_sleep() {
        for mood in Mood::ALL {
            if mood == Mood::Sleep {
                continue;
            }
            let mut v3 = start(ReplayVersion::V3, mood);
            let mut v4 = start(ReplayVersion::V4, mood);
            let mut before = [0.0; 4096];
            let mut after = [0.0; 4096];
            v3.render(&mut before);
            v4.render(&mut after);
            assert_eq!(before, after, "{mood:?}");
        }
        let stock = start(ReplayVersion::CURRENT, Mood::Sleep);
        assert!(stock.status().bpm > 0.0);
        let form = start(ReplayVersion::V4, Mood::Sleep);
        assert_eq!(form.status().bpm, 0.0);
        assert_eq!(form.status().drums, "none");
    }

    #[test]
    fn free_time_render_and_advance_reach_the_same_boundary() {
        let mut playing = start(ReplayVersion::V4, Mood::Sleep);
        let mut silent = start(ReplayVersion::V4, Mood::Sleep);
        let frames = DURATION_S as usize * RATE;
        let mut block = [0.0; 1024];
        let mut warm = false;
        for offset in (0..frames).step_by(block.len() / 2) {
            let n = (frames - offset).min(block.len() / 2);
            let audio = &mut block[..n * 2];
            playing.render(audio);
            assert!(audio.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
            warm |= audio.iter().any(|x| x.abs() > 0.01);
        }
        assert!(warm);
        assert_eq!(playing.status().track, 1);
        assert_eq!(playing.status().track_elapsed_s, DURATION_S as f32);
        silent.advance(frames as u64);
        playing.render(&mut block);
        silent.advance((block.len() / 2) as u64);
        assert_eq!(playing.status().track, 2);
        assert_eq!(silent.status().track, 2);
        assert_eq!(playing.status().key, silent.status().key);
        assert_eq!(
            playing.status().track_elapsed_s,
            silent.status().track_elapsed_s
        );
        assert!(block.iter().all(|x| x.abs() < 0.001));
    }

    #[test]
    fn saved_track_replays_the_same_form_as_skip() {
        let mut skipped = start(ReplayVersion::V4, Mood::Sleep);
        skipped.apply(Command::Skip);
        let mut saved = start(ReplayVersion::V2, Mood::Sleep);
        saved.apply(Command::SetReplay {
            seed: SEED,
            track: 2,
            version: ReplayVersion::V4,
        });
        let mut frame = [0.0; 2];
        for _ in 0..3 {
            saved.render(&mut frame);
        }
        assert_eq!(saved.replay_version(), ReplayVersion::V4);
        assert_eq!(saved.status().track, 2);
        skipped.render(&mut frame);
        assert_eq!(skipped.status().track, 2);
        while skipped.status().track_elapsed_s < saved.status().track_elapsed_s {
            skipped.render(&mut frame);
        }
        let mut reference = vec![0.0; RATE * 8];
        let mut replay = vec![0.0; reference.len()];
        skipped.render(&mut reference);
        saved.render(&mut replay);
        // Saved tracks use the shared short transport fade at startup.
        assert_eq!(&reference[RATE * 2..], &replay[RATE * 2..]);
    }

    #[test]
    fn pause_holds_the_free_time_clock_and_mood_change_ends_the_form() {
        let mut engine = start(ReplayVersion::V4, Mood::Sleep);
        let mut block = vec![0.0; RATE * 4];
        engine.render(&mut block);
        engine.apply(Command::Pause);
        engine.render(&mut block);
        let paused = engine.status().track_elapsed_s;
        engine.render(&mut block);
        assert_eq!(engine.status().track_elapsed_s, paused);
        assert!(block.iter().all(|x| *x == 0.0));
        engine.apply(Command::SetMood(Mood::Focus));
        engine.apply(Command::Play);
        engine.render(&mut block);
        assert_eq!(engine.mood(), Mood::Focus);
        assert_eq!(engine.status().drums, "four-on-the-floor");
    }
}
