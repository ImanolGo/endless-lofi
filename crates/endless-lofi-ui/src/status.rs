//! The engine's status as the worklet posts it: the JSON that
//! `endless_lofi_wasm::write_status` writes.

use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Status {
    pub mood: String,
    /// A string, since a `u64` does not fit a JavaScript number.
    pub seed: String,
    pub track: u64,
    pub playing: bool,
    pub bpm: f32,
    pub key: String,
    pub section: String,
    pub progression: String,
    pub drums: String,
    pub kit: String,
    pub instruments: Instruments,
    pub volume: f32,
    pub elapsed: f32,
    pub track_elapsed: f32,
    pub rms: f32,
    /// Seconds until the sleep timer pauses playback.
    pub sleep: Option<f32>,
    /// Where each texture is heading (rain, tape hiss, room tone).
    pub textures: [f32; 3],
    /// The user's setting per texture; `None` while the mood decides.
    pub user: [Option<f32>; 3],
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Instruments {
    pub keys: String,
    pub lead: String,
    pub counter: String,
    pub pad: String,
    pub bass: String,
}

impl Status {
    pub fn parse(json: &str) -> Option<Status> {
        serde_json::from_str(json).ok()
    }

    /// A short title: the mood and track, such as `Relax · track 3`.
    pub fn title(&self) -> String {
        let mut c = self.mood.chars();
        let mood: String = c
            .next()
            .map(|f| f.to_uppercase().chain(c).collect())
            .unwrap_or_default();
        format!("{mood} · track {}", self.track)
    }

    /// The now-playing line: `details()` and the section.
    pub fn now_playing(&self) -> String {
        format!("{} · {}", self.details(), self.section)
    }

    /// The cassette label's line, which is also what a share says: key,
    /// tempo and seed.
    pub fn label(&self) -> String {
        if self.mood == "sleep" && self.bpm == 0.0 {
            return format!("{} · free time · seed {}", self.key, self.seed);
        }
        format!("{} · {:.0} bpm · seed {}", self.key, self.bpm, self.seed)
    }

    /// What is on the tape: the instruments, the drums and the section.
    pub fn contents(&self) -> String {
        let i = &self.instruments;
        if self.mood == "sleep" && self.bpm == 0.0 {
            return format!("{} · {}", i.pad, self.section);
        }
        let drums = if self.drums == "none" {
            String::new()
        } else {
            format!(" · {} drums", self.kit)
        };
        format!(
            "{}, {}, {}{drums} · {}",
            i.keys, i.lead, i.bass, self.section
        )
    }

    /// What stays the same for the whole track: key, tempo, instruments,
    /// and the drum kit when the mood has drums.
    pub fn details(&self) -> String {
        let i = &self.instruments;
        if self.mood == "sleep" && self.bpm == 0.0 {
            return format!("{} · free time · {}", self.key, i.pad);
        }
        let drums = if self.drums == "none" {
            String::new()
        } else {
            format!(" · {} drums", self.kit)
        };
        format!(
            "{} · {:.0} bpm · {}, {}, {}{drums}",
            self.key, self.bpm, i.keys, i.lead, i.bass
        )
    }
}

/// `m:ss`.
pub fn clock(seconds: f32) -> String {
    let s = seconds.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use endless_lofi_core::{Engine, Mood};

    #[test]
    fn reads_what_the_engine_writes() {
        let mut engine = Engine::new(8000.0, 42, Mood::Work);
        engine.render(&mut vec![0.0; 2 * 8000]);
        let mut json = String::new();
        endless_lofi_wasm::write_status(
            &mut json,
            &engine.status(),
            engine.drum_kit(),
            std::array::from_fn(|i| engine.instrument_name(i)),
            [Some(0.5), None, None],
        )
        .unwrap();
        let st = Status::parse(&json).expect(&json);
        assert_eq!(st.mood, "work");
        assert_eq!(st.seed, "42");
        assert_eq!(st.track, 1);
        assert!(st.playing);
        assert_eq!(st.user, [Some(0.5), None, None]);
        assert_eq!(st.sleep, None);
        assert!(
            st.now_playing().contains(" drums · "),
            "{}",
            st.now_playing()
        );
        // The cassette label: key, tempo and seed; then what is on it.
        assert_eq!(
            st.label(),
            format!("{} · {:.0} bpm · seed 42", st.key, st.bpm)
        );
        assert!(st.contents().ends_with(&format!(" · {}", st.section)));
        assert!(
            st.now_playing().ends_with(&st.contents()),
            "{}",
            st.now_playing()
        );
    }

    #[test]
    fn sleep_names_no_drum_kit() {
        let mut engine = Engine::new(8000.0, 42, Mood::Sleep);
        engine.render(&mut vec![0.0; 2 * 8000]);
        let mut json = String::new();
        let names = std::array::from_fn(|i| engine.instrument_name(i));
        endless_lofi_wasm::write_status(
            &mut json,
            &engine.status(),
            engine.drum_kit(),
            names,
            [None; 3],
        )
        .unwrap();
        let st = Status::parse(&json).unwrap();
        assert!(!st.now_playing().contains("drums"), "{}", st.now_playing());
    }

    #[test]
    fn clock_reads_minutes() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(605.4), "10:05");
        assert_eq!(clock(-3.0), "0:00");
    }
}
