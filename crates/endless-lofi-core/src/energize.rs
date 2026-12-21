//! Shared score for the C5 D-pedal study and its playback form.

pub const BPM: f64 = 112.0;
pub const FORM_BARS: usize = 128;
pub const DORIAN: [f32; 4] = [62.0, 65.0, 64.0, 71.0];
pub const PHRYGIAN_DOMINANT: [f32; 4] = [62.0, 66.0, 63.0, 70.0];
/// Bass events as beat offset, MIDI pitch and duration in beats.
pub const BASS: [(f64, f32, f64); 3] = [(0.51, 38.0, 0.74), (2.03, 45.0, 0.72), (3.53, 38.0, 0.38)];

pub fn guitar_active(bar: usize) -> bool {
    (4..124).contains(&bar)
        && (!(32..48).contains(&bar) || bar % 2 != 0)
        && (!(64..80).contains(&bar) || bar % 4 == 3)
}

pub fn shaker_level(bar: usize) -> f32 {
    if (32..48).contains(&bar) {
        0.4
    } else {
        1.0
    }
}

/// Guitar events as beat offset, MIDI pitch, duration and gain.
pub fn guitar_phrase(
    bar: usize,
    [tonic, third, passing, colour]: [f32; 4],
    lower_reply: bool,
) -> [(f64, f32, f64, f32); 3] {
    if bar % 4 == 3 {
        let passing = passing - if lower_reply { 0.5 } else { 0.0 };
        [
            (0.0, colour, 0.36, 0.13),
            (1.5, passing, 0.22, 0.10),
            (3.0, tonic, 0.34, 0.12),
        ]
    } else {
        [
            (0.0, tonic, 0.38, 0.15),
            (1.5, third, 0.32, 0.12),
            (3.0, tonic, 0.30, 0.14),
        ]
    }
}

/// Softer attack on the first high note of each four-bar reply.
pub fn guitar_attack(bar: usize, note: usize, gain: f32, long: bool) -> (f32, f32) {
    if long && bar % 4 == 3 && note == 0 {
        (gain * 0.82, 2100.0)
    } else {
        (gain, 2600.0)
    }
}
