//! The palette: the mood's seven colours (four sky bands, wall, frame,
//! lamp), darkened by the night, greyed by clouds and rain, warmed at
//! dusk, spread over 64 inks; each ink again in three steps of lamplight
//! (indices + 64, + 128, + 192).

use endless_lofi_core::Mood;

use super::{clamp01, Knob, Params, Sun};
use crate::pixels::{Palette, Rgb, COLOURS};

/// Inks: indices into the palette. The sky is 1..=7, top to horizon.
pub mod ink {
    pub const SKY: u8 = 1;
    pub const STAR: u8 = 8;
    /// The sun, and anything lamp-white (moths, meter peaks).
    pub const SUN: u8 = 9;
    pub const MOON: u8 = 10;
    pub const CLOUD: u8 = 11;
    pub const CLOUD_D: u8 = 12;
    /// The farthest layer, then the middle one, then near silhouettes.
    pub const FAR: u8 = 13;
    pub const MID: u8 = 14;
    pub const NEAR: u8 = 15;
    pub const STREET: u8 = 16;
    /// Lit windows, fireflies.
    pub const LIT: u8 = 17;
    pub const WIN_DARK: u8 = 18;
    /// A red light: a tower's beacon, the meter's top.
    pub const HOT: u8 = 19;
    pub const SEA: u8 = 20;
    pub const SEA_D: u8 = 21;
    pub const GLINT: u8 = 22;
    pub const FOAM: u8 = 23;
    pub const SAND: u8 = 24;
    pub const SAND_D: u8 = 25;
    pub const FIELD: u8 = 26;
    pub const FIELD_D: u8 = 27;
    pub const WALL: u8 = 28;
    pub const WALL_D: u8 = 29;
    pub const WALL_L: u8 = 30;
    pub const FRAME: u8 = 31;
    pub const FRAME_D: u8 = 32;
    pub const FRAME_L: u8 = 33;
    pub const CLOTH: u8 = 34;
    pub const CLOTH_D: u8 = 35;
    pub const METAL: u8 = 36;
    pub const METAL_D: u8 = 37;
    pub const CONCRETE: u8 = 38;
    pub const CONCRETE_D: u8 = 39;
    pub const WOOD: u8 = 40;
    pub const WOOD_D: u8 = 41;
    pub const WOOD_L: u8 = 42;
    pub const MOSS: u8 = 43;
    pub const GREEN: u8 = 44;
    pub const GREEN_L: u8 = 45;
    pub const POT: u8 = 46;
    pub const POT_D: u8 = 47;
    pub const MUG: u8 = 48;
    pub const MUG_D: u8 = 49;
    pub const COFFEE: u8 = 50;
    pub const RADIO: u8 = 51;
    pub const RADIO_D: u8 = 52;
    pub const RADIO_L: u8 = 53;
    pub const SCREEN: u8 = 54;
    pub const SCREEN_LIT: u8 = 55;
    pub const METER: u8 = 56;
    /// The bulb: grey when off, lamp-white when on.
    pub const BULB: u8 = 57;
    /// A lantern's glass or a shade's lit rim.
    pub const GLASS: u8 = 58;
    pub const STEAM: u8 = 59;
    pub const RAIN: u8 = 60;
    pub const FOG: u8 = 61;
    pub const FOG_L: u8 = 62;
    pub const TRUNK: u8 = 63;
    /// Inks per light step.
    pub const INKS: usize = 64;
}

/// The mood's sky (four bands), wall, window frame and lamp colours.
pub fn colours(mood: Mood) -> [Rgb; 7] {
    match mood {
        Mood::Focus => [
            0x2b3a67, 0x3f5a8c, 0x6b7fae, 0xd9a07a, 0x232a3d, 0x3a4360, 0xf2c77a,
        ],
        Mood::Work => [
            0x6fa6d6, 0x93c0e3, 0xc4dcec, 0xf1e4c4, 0x3a3631, 0x5c554c, 0xfff0c8,
        ],
        Mood::Energize => [
            0x4f2a6e, 0xa43e7e, 0xe0607a, 0xf8a35b, 0x2e1d33, 0x4d3058, 0xffd27a,
        ],
        Mood::Relax => [
            0x22423f, 0x3f6f63, 0x7fa58a, 0xd3be8b, 0x1f2b28, 0x34473f, 0xf0d08a,
        ],
        Mood::Sleep => [
            0x070a22, 0x0f1638, 0x19224d, 0x27325e, 0x121528, 0x232845, 0xc9a86a,
        ],
    }
    .map(Rgb::hex)
}

const BLACK: Rgb = Rgb(6, 7, 14);
const WHITE: Rgb = Rgb(255, 255, 255);
const NIGHT: Rgb = Rgb(9, 11, 28);
const WARM: Rgb = Rgb(246, 150, 96);

/// How far the lamp tints what it lights, per light step, at full.
const GLOW_STEP: f32 = 0.11;

/// The palette for the mood's `c` colours (`colours`) and the scene `p`.
pub fn palette(c: [Rgb; 7], p: &Params) -> Palette {
    use ink::*;
    let [s0, s1, s2, s3, wall, frame, lamp] = c;
    let sun = Sun::at(p.hour);
    let n = sun.night;
    let grey = clamp01(p.k(Knob::Clouds) * 0.3 + p.k(Knob::Rain) * 0.5);
    let b = p.k(Knob::Lamp);
    let g = |c: Rgb| {
        let l = (c.0 as f32 * 0.3 + c.1 as f32 * 0.59 + c.2 as f32 * 0.11).min(240.0);
        c.mix(Rgb(l as u8, l as u8, (l * 1.06) as u8), 0.65)
    };
    let dk = |c: Rgb, k: f32| c.mix(NIGHT, k);
    let mut sky = [s0, s1, s2, s3];
    for (i, s) in sky.iter_mut().enumerate() {
        *s = dk(s.mix(g(*s), grey), n * (0.82 - i as f32 * 0.07));
    }
    sky[3] = sky[3].mix(WARM, sun.dusk * 0.45 * (1.0 - grey));
    sky[2] = sky[2].mix(WARM, sun.dusk * 0.18 * (1.0 - grey));

    let mut inks = [wall; ink::INKS];
    let mut put = |i: u8, c: Rgb| inks[i as usize] = c;
    for k in 0..7 {
        let (a, f) = (k / 2, if k % 2 == 1 { 0.5 } else { 0.0 });
        let c = if a >= 3 {
            sky[3]
        } else {
            sky[a].mix(sky[a + 1], f)
        };
        put(SKY + k as u8, c);
    }
    let sunlit = lamp.mix(WHITE, 0.65);
    put(STAR, Rgb(226, 228, 255));
    put(SUN, sunlit);
    put(MOON, Rgb(242, 236, 212));
    put(
        CLOUD,
        dk(s2.mix(WHITE, 0.6).mix(g(s2), grey * 0.7), n * 0.72),
    );
    put(
        CLOUD_D,
        dk(s1.mix(s2, 0.5).mix(g(s1), grey * 0.7), n * 0.72),
    );
    put(
        FAR,
        dk(
            s3.mix(s2, 0.5).mix(g(s3.mix(wall, 0.4)), 0.35 + grey * 0.3),
            n * 0.42,
        ),
    );
    put(MID, dk(s1.mix(s2, 0.3).mix(wall, 0.55), n * 0.5));
    put(NEAR, dk(s0.mix(wall, 0.5).mix(BLACK, 0.3), n * 0.32));
    put(STREET, dk(s1.mix(s2, 0.3).mix(wall, 0.75), n * 0.5));
    put(LIT, lamp.mix(s3, 0.25));
    put(
        WIN_DARK,
        dk(s1.mix(s0, 0.5).mix(wall, 0.55), 0.15 + n * 0.6),
    );
    put(HOT, Rgb(244, 96, 74));
    put(SEA, dk(s2.mix(s1, 0.45), n * 0.66));
    put(SEA_D, dk(s1.mix(s0, 0.45), n * 0.72));
    put(GLINT, dk(s3.mix(WHITE, 0.55), n * 0.35));
    put(FOAM, dk(s3.mix(WHITE, 0.7), n * 0.5));
    let sand = s3.mix(lamp, 0.3);
    put(SAND, dk(sand, n * 0.62));
    put(SAND_D, dk(sand.mix(BLACK, 0.18), n * 0.62));
    put(
        FIELD,
        dk(s1.mix(Rgb(110, 150, 90), 0.35).mix(wall, 0.35), n * 0.65),
    );
    put(
        FIELD_D,
        dk(s1.mix(Rgb(80, 120, 70), 0.35).mix(wall, 0.5), n * 0.65),
    );
    put(WALL, dk(wall, n * 0.62));
    put(WALL_D, dk(wall.mix(BLACK, 0.28), n * 0.62));
    put(WALL_L, dk(wall.mix(WHITE, 0.1), n * 0.62));
    put(FRAME, dk(frame, n * 0.5));
    put(FRAME_D, dk(frame.mix(BLACK, 0.38), n * 0.5));
    put(FRAME_L, dk(frame.mix(WHITE, 0.2), n * 0.5));
    put(CLOTH, dk(s3.mix(frame, 0.35), n * 0.55));
    put(CLOTH_D, dk(s3.mix(frame, 0.6), n * 0.58));
    put(METAL, dk(frame.mix(Rgb(196, 200, 210), 0.5), n * 0.45));
    put(METAL_D, dk(frame.mix(Rgb(120, 124, 134), 0.5), n * 0.45));
    put(CONCRETE, dk(frame.mix(Rgb(150, 150, 156), 0.45), n * 0.52));
    put(CONCRETE_D, dk(frame.mix(Rgb(96, 96, 104), 0.45), n * 0.52));
    put(WOOD, dk(Rgb(128, 88, 58).mix(frame, 0.35), n * 0.5));
    put(WOOD_D, dk(Rgb(86, 58, 40).mix(frame, 0.35), n * 0.5));
    put(WOOD_L, dk(Rgb(168, 124, 86).mix(frame, 0.3), n * 0.5));
    put(MOSS, dk(Rgb(104, 140, 72).mix(wall, 0.25), n * 0.58));
    put(GREEN, dk(Rgb(82, 142, 80).mix(wall, 0.22), n * 0.58));
    put(GREEN_L, dk(Rgb(138, 192, 108).mix(wall, 0.18), n * 0.58));
    put(POT, dk(Rgb(186, 104, 70).mix(frame, 0.3), n * 0.52));
    put(POT_D, dk(Rgb(140, 74, 52).mix(frame, 0.35), n * 0.52));
    put(MUG, dk(s3.mix(WHITE, 0.45), n * 0.48));
    put(MUG_D, dk(s3.mix(frame, 0.55), n * 0.5));
    put(COFFEE, Rgb(40, 26, 20));
    let radio = frame.mix(lamp, 0.32);
    put(RADIO, dk(radio, n * 0.48));
    put(RADIO_D, dk(frame.mix(BLACK, 0.15), n * 0.5));
    put(RADIO_L, dk(radio.mix(WHITE, 0.25), n * 0.48));
    let screen = dk(s0.mix(BLACK, 0.6), 0.2);
    put(SCREEN, screen);
    put(
        SCREEN_LIT,
        screen.mix(lamp, if p.music { 0.35 } else { 0.09 }),
    );
    put(METER, lamp.mix(Rgb(150, 232, 150), 0.45));
    let bulb_off = dk(frame.mix(WHITE, 0.35), n * 0.4);
    put(BULB, bulb_off.mix(sunlit, b));
    put(
        GLASS,
        dk(frame.mix(BLACK, 0.38), n * 0.5).mix(lamp, 0.2 + 0.8 * b),
    );
    put(STEAM, dk(s2.mix(wall, 0.3), n * 0.45).mix(WHITE, 0.55));
    put(RAIN, dk(s2.mix(WHITE, 0.45), n * 0.38));
    put(FOG, dk(s3.mix(s2, 0.5).mix(WHITE, 0.3), n * 0.6));
    put(FOG_L, dk(s3.mix(WHITE, 0.5), n * 0.55));
    put(TRUNK, dk(s0.mix(wall, 0.5).mix(BLACK, 0.48), n * 0.32));

    let mut out = Palette([wall; COLOURS]);
    for step in 0..4 {
        let k = b * GLOW_STEP * step as f32;
        for (i, &c) in inks.iter().enumerate() {
            out.0[step * ink::INKS + i] = c.mix(lamp, k);
        }
    }
    out
}

/// `a` a fraction `t` of the way to `b`, colour by colour (a mood's fade).
pub fn blend(a: &Palette, b: &Palette, t: f32) -> Palette {
    let mut out = *b;
    for (o, (x, y)) in out.0.iter_mut().zip(a.0.iter().zip(b.0.iter())) {
        *o = x.mix(*y, t);
    }
    out
}
