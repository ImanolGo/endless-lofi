//! Passive diagnostics for the offline listening renderer.

use crate::movement::{DelayObservation, PitchObservation};
use crate::synth::Bus;
use crate::theory::Quality;

/// Peak threshold on a panned voice, before bus processing.
pub const ACTIVITY_FLOOR: f32 = 0.001;

#[derive(Clone, Copy, Debug)]
pub struct ScoreChord {
    pub grid_frame: u64,
    pub frame: u64,
    pub track: u64,
    pub section: u32,
    pub bar: u32,
    pub loop_bar: usize,
    pub loop_bars: usize,
    pub half: u32,
    pub root_pc: i32,
    pub quality: Quality,
}

#[derive(Clone, Copy, Debug)]
pub struct ScoreNote {
    pub id: u64,
    pub frame: u64,
    pub track: u64,
    pub bar: u32,
    pub step: u32,
    pub bus: Bus,
    pub midi: f32,
    pub velocity: f32,
    pub delay: i64,
    pub gate: i64,
    pub muted: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ScoreSample {
    pub id: u64,
    pub instrument: usize,
    pub zone: usize,
    pub buffer: usize,
    pub root: f32,
    pub source_key: f32,
    pub shift: f32,
    pub nominal_step: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ScoreActivity {
    pub first: u64,
    /// Exclusive end. There may be quieter frames within this span.
    pub end: u64,
    pub frames_above_floor: u32,
    pub peak: f32,
}

impl ScoreActivity {
    fn observe(&mut self, frame: u64, peak: f32) {
        if peak < ACTIVITY_FLOOR {
            return;
        }
        if self.frames_above_floor == 0 {
            self.first = frame;
        }
        self.end = frame + 1;
        self.frames_above_floor += 1;
        self.peak = self.peak.max(peak);
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ScoreEvent {
    Chord(ScoreChord),
    Note(ScoreNote),
    Sample(ScoreSample),
    Pitch(PitchObservation),
    Delays(DelayObservation),
    Activity {
        id: u64,
        release: bool,
        activity: ScoreActivity,
    },
}

#[derive(Clone)]
pub(crate) struct ScoreVoice {
    pub id: u64,
    held: ScoreActivity,
    release: ScoreActivity,
}

impl ScoreVoice {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            held: ScoreActivity::default(),
            release: ScoreActivity::default(),
        }
    }

    pub fn observe(&mut self, frame: u64, peak: f32, releasing: bool) {
        let span = if releasing {
            &mut self.release
        } else {
            &mut self.held
        };
        span.observe(frame, peak);
    }

    pub fn flush(&mut self, trace: &mut ScoreTrace) {
        for (release, activity) in [(false, &mut self.held), (true, &mut self.release)] {
            if activity.frames_above_floor != 0 {
                trace.push(ScoreEvent::Activity {
                    id: self.id,
                    release,
                    activity: std::mem::take(activity),
                });
            }
        }
    }
}

pub(crate) struct ScoreTrace {
    pub frame: u64,
    pub next_id: u64,
    pub capturing: bool,
    pub movement: bool,
    pub chord: Option<(u64, ScoreChord)>,
    pub events: Vec<ScoreEvent>,
    pub overflowed: bool,
}

impl ScoreTrace {
    pub fn new(max_voices: usize) -> Self {
        Self {
            frame: 0,
            next_id: 0,
            capturing: false,
            movement: false,
            chord: None,
            events: Vec::with_capacity(max_voices * 6 + 1),
            overflowed: false,
        }
    }

    pub fn push(&mut self, event: ScoreEvent) {
        if self.events.len() < self.events.capacity() {
            self.events.push(event);
        } else {
            self.overflowed = true;
        }
    }
}
