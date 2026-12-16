//! What drives a scene: the mood, the track, the clock, the arrangement and
//! the music's level, turned into `Params`. Each knob heads for a target
//! and eases there, so the lamp warms up at dusk and the plant lifts
//! slowly in the morning. A debug panel can pin any knob, the view or the
//! hour (`Overrides`).

use endless_lofi_core::Mood;

use super::{clamp01, hash, seed32, smooth, Knob, Params, Place, Sun, View, KNOBS};

/// What the app knows that a scene shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inputs {
    pub mood: Mood,
    pub seed: u64,
    /// The track number, so each track varies its weather a little.
    pub track: u64,
    pub place: Place,
    /// Local time in hours, if the platform has a clock.
    pub hour: Option<f32>,
    pub moon: u8,
    /// Whether the arrangement is in a breakdown or outro.
    pub quiet_section: bool,
    /// The output's RMS (about 0.03 to 0.12 while music plays).
    pub rms: f32,
    pub bpm: f32,
    /// The music is playing.
    pub music: bool,
    /// Seconds into the track: a fresh cup each track.
    pub track_elapsed: f32,
    /// Just after a section change.
    pub perk: bool,
}

/// Values pinned by the debug panel; `None` follows the inputs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Overrides {
    pub knobs: [Option<f32>; KNOBS],
    pub view: Option<View>,
    pub hour: Option<f32>,
}

/// Seconds a cup takes to go cold.
const COOLING_S: f32 = 240.0;

/// Per knob, how fast it eases to its target (fraction per second); 0
/// follows at once.
const EASE: [f32; KNOBS] = [0.8, 0.35, 0.0, 0.5, 0.45, 0.5, 0.4, 0.8, 0.0, 0.0, 0.0];

/// The knobs as they ease, and a clock for the meter's beat.
#[derive(Clone, Copy, Debug, Default)]
pub struct Auto {
    knobs: Option<[f32; KNOBS]>,
    energy: f32,
    station: Option<f32>,
    time: f32,
}

impl Auto {
    /// The scene `dt` seconds after the last call.
    pub fn step(&mut self, i: &Inputs, o: &Overrides, dt: f32) -> Params {
        // A host with no clock gives NaN: take it as a frame at 60 a
        // second, so nothing turns NaN and stays so.
        let dt = if dt.is_finite() {
            dt.clamp(0.0, 0.5)
        } else {
            1.0 / 60.0
        };
        self.time += dt;
        let mut p = settled(i, o);
        let eased = self.knobs.get_or_insert(p.knobs);
        for (k, (e, &target)) in eased.iter_mut().zip(p.knobs.iter()).enumerate() {
            *e = if o.knobs[k].is_some() || EASE[k] == 0.0 {
                target
            } else {
                *e + (target - *e) * (dt * EASE[k]).min(1.0)
            };
        }
        p.knobs = *eased;
        // The meter: the music's level, with a kick on each beat.
        let beat = (self.time * i.bpm / 60.0).fract();
        let target = if i.music {
            clamp01((i.rms - 0.015) / 0.07) * (0.7 + 0.3 * (-beat * 5.0).exp())
        } else {
            0.0
        };
        self.energy += (target - self.energy) * (dt * 8.0).min(1.0);
        p.energy = self.energy;
        // The tuner glides to the new mood's station, about as long as
        // the music takes to change.
        let s = self.station.get_or_insert(p.station);
        *s += (p.station - *s) * (dt * 7.0).min(1.0);
        p.station = *s;
        p
    }
}

/// The scene the inputs head for, without easing (a still, a thumbnail).
pub fn settled(i: &Inputs, o: &Overrides) -> Params {
    let s = seed32(i.seed);
    let views = i.place.views();
    let view = o
        .view
        .unwrap_or(views[(hash(&[s, 77]) * views.len() as f32) as usize % views.len()]);
    let hour = o.hour.unwrap_or_else(|| match (i.hour, i.mood) {
        // Sleep is night whatever the clock says.
        (Some(h), Mood::Sleep) if (5.0..20.0).contains(&h) => 23.5,
        (Some(h), _) => h,
        (None, m) => default_hour(m),
    });
    let sun = Sun::at(hour);
    // Each track its own weather, around the mood's.
    let tr = |k: i32| hash(&[s, i.track as i32, k]) - 0.5;
    let (clouds0, wind0, fog0, critters0) = mood_weather(i.mood);
    let rain = o.knobs[Knob::Rain as usize].unwrap_or_else(|| shower(i, s));
    let clouds = clamp01(clouds0 + tr(1) * 0.3 + rain * 0.6);
    let wind = clamp01(wind0 + tr(2) * 0.3 + rain * 0.3);
    let fog = clamp01(fog0 * (0.5 + 0.5 * sun.night) * (1.0 + tr(3) * 1.4));
    let critters = clamp01(critters0 * (1.0 - rain * 0.8));
    let lamp = clamp01(smooth(0.2, 0.6, sun.night) + rain * clouds * 0.6);
    let plant = clamp01(sun.day * (1.0 - clouds * 0.35));
    let steam = (1.0 - i.track_elapsed / COOLING_S).clamp(0.04, 1.0);
    let density = 0.45 + 0.5 * hash(&[s, 78]);
    let height = 0.45 + 0.5 * hash(&[s, 79]);
    let speed = (i.bpm / 120.0).clamp(0.3, 1.0);
    let mut knobs = [0.0; KNOBS];
    for (k, v) in [
        (Knob::Lamp, lamp),
        (Knob::Plant, plant),
        (Knob::Steam, steam),
        (Knob::Clouds, clouds),
        (Knob::Rain, rain),
        (Knob::Wind, wind),
        (Knob::Fog, fog),
        (Knob::Critters, critters),
        (Knob::Density, density),
        (Knob::Height, height),
        (Knob::Speed, speed),
    ] {
        knobs[k as usize] = o.knobs[k as usize].unwrap_or(v);
    }
    Params {
        place: i.place,
        view,
        seed: i.seed,
        hour,
        moon: i.moon,
        knobs,
        energy: 0.0,
        music: i.music,
        station: station(i.mood),
        bpm: i.bpm,
        perk: i.perk,
    }
}

/// A mood's station on the radio's tuner, from calm to lively.
pub fn station(m: Mood) -> f32 {
    match m {
        Mood::Sleep => 0.0,
        Mood::Relax => 0.25,
        Mood::Focus => 0.5,
        Mood::Work => 0.75,
        Mood::Energize => 1.0,
    }
}

/// The hour a mood shows where there is no clock.
fn default_hour(m: Mood) -> f32 {
    match m {
        Mood::Focus => 20.0,
        Mood::Work => 14.0,
        Mood::Energize => 18.6,
        Mood::Relax => 18.3,
        Mood::Sleep => 23.5,
    }
}

/// A mood's clouds, wind, mist and critters.
fn mood_weather(m: Mood) -> (f32, f32, f32, f32) {
    match m {
        Mood::Focus => (0.35, 0.25, 0.25, 0.35),
        Mood::Work => (0.45, 0.3, 0.0, 0.5),
        Mood::Energize => (0.2, 0.5, 0.0, 0.9),
        Mood::Relax => (0.3, 0.35, 0.2, 0.6),
        Mood::Sleep => (0.15, 0.15, 0.5, 0.45),
    }
}

/// Some tracks get a passing shower during a sparse part of the arrangement.
/// Leave a dry opening and let the rain ease away when the music fills out.
fn shower(i: &Inputs, seed: i32) -> f32 {
    let chance = match (i.place, i.mood) {
        (Place::Bedroom | Place::Train, Mood::Focus) => 0.45,
        (Place::Bedroom | Place::Train, Mood::Work | Mood::Relax) => 0.28,
        (Place::Bedroom | Place::Train, Mood::Sleep) => 0.18,
        _ => return 0.0,
    };
    let track = seed32(i.track);
    if !i.quiet_section || hash(&[seed, track, 112]) >= chance {
        return 0.0;
    }
    let strength = 0.22 + 0.23 * hash(&[seed, track, 113]);
    strength * smooth(20.0, 35.0, i.track_elapsed)
}
