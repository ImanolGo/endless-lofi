//! The sky and the weather: bands by the clock, stars, the sun and the
//! moon in its phase, clouds that drift with the wind, birds and
//! fireflies, rain, and mist.

use super::draw::{bayer, disc, rect, set};
use super::palette::ink::*;
use super::{fbm, hash, seed32, smooth, Knob, Layout, Params, Sun};
use crate::pixels::Frame;

/// Where the sun and the moon are, for the sea's reflections.
#[derive(Clone, Copy, Debug, Default)]
pub struct Marks {
    pub sun_x: Option<i32>,
    pub moon_x: Option<i32>,
}

/// The sky down to the surface, in six even steps from top to horizon.
pub fn sky(f: &mut Frame, l: &Layout, p: &Params, t: f32, sun: &Sun) -> Marks {
    let hz = l.horizon.max(1);
    for y in 0..(l.ledge + 2).min(f.h as i32) {
        let k = ((y as f32 / hz as f32).min(1.0) * 6.0 + 0.5) as u8;
        rect(f, 0, y, f.w as i32, 1, SKY + k.min(6));
    }
    let s = seed32(p.seed);
    if sun.night > 0.3 {
        for i in 0..46 {
            let x = (hash(&[i, 1, s]) * f.w as f32) as i32;
            let y = (hash(&[i, 2, s]) * hz as f32 * 0.85) as i32;
            let twinkle = hash(&[i, (t * 1.5) as i32]) > 0.12;
            if twinkle && sun.night > 0.3 + hash(&[i, 3]) * 0.5 {
                set(f, x, y, STAR);
            }
        }
    }
    let height = |e: f32| (hz as f32 - e * (hz - 14) as f32).round() as i32;
    let mut marks = Marks::default();
    if sun.elev > -0.08 {
        let x = (f.w as f32 * (0.12 + 0.76 * (p.hour - 6.0) / 12.0)).round() as i32;
        disc(f, x, height(sun.elev), 4, SUN);
        marks.sun_x = Some(x);
    }
    let me = ((p.hour - 18.0) / 12.0 * std::f32::consts::PI).sin();
    if me > -0.05 && p.moon != 0 {
        let fr = (p.hour - 18.0).rem_euclid(24.0) / 12.0;
        let (x, y) = (
            (f.w as f32 * (0.15 + 0.7 * fr)).round() as i32,
            height(me * 0.85),
        );
        disc(f, x, y, 3, MOON);
        // The phase: a disc of sky over the dark part, to the left while
        // it waxes, to the right while it wanes.
        let off = (p.moon as i32 - 4).abs();
        if off > 0 {
            let dx = (7 - 2 * off) * if p.moon < 4 { -1 } else { 1 };
            let k = ((y as f32 / hz as f32).min(1.0) * 6.0 + 0.5) as u8;
            disc(f, x + dx, y, 3, SKY + k.min(6));
        }
        marks.moon_x = Some(x);
    }
    marks
}

/// Up to 16 clouds, as many as the clouds knob says, drifting with the
/// wind and wrapping round.
pub fn clouds(f: &mut Frame, l: &Layout, p: &Params, t: f32) {
    let cov = p.k(Knob::Clouds);
    let wind = p.k(Knob::Wind);
    let s = seed32(p.seed);
    for i in 0..16 {
        if hash(&[i, 9, s]) * 0.95 > cov {
            continue;
        }
        let cw = (16.0 + hash(&[i, 5, s]) * 34.0 + cov * 18.0).round() as i32;
        let ch = (cw as f32 * 0.22 + 2.0).round() as i32;
        let span = (f.w as i32 + cw * 2) as f32;
        let speed = (1.5 + wind * 9.0) * (0.6 + hash(&[i, 8]) * 0.6);
        let x = (hash(&[i, 6, s]) * span + t * speed).rem_euclid(span) as i32 - cw;
        let y = (8.0 + hash(&[i, 7, s]) * l.horizon as f32 * 0.55).round() as i32;
        for dx in 0..cw {
            let u = dx as f32 / cw as f32 * 2.0 - 1.0;
            let hh = ((1.0 - u * u).sqrt() * ch as f32 + (dx as f32 * 0.45 + i as f32).sin() * 1.3)
                .round() as i32;
            for dy in -hh..=1 {
                set(f, x + dx, y + dy, if dy >= 0 { CLOUD_D } else { CLOUD });
            }
        }
    }
}

/// Birds by day, fireflies at night.
pub fn critters(f: &mut Frame, l: &Layout, p: &Params, t: f32, sun: &Sun) {
    let c = p.k(Knob::Critters);
    let s = seed32(p.seed);
    if sun.day > 0.3 {
        for i in 0..(c * 6.0).round() as i32 {
            let span = f.w as f32 + 40.0;
            let x =
                ((hash(&[i, 1, s]) * span + t * (7.0 + hash(&[i, 2]) * 7.0)) % span) as i32 - 20;
            let y = (12.0
                + hash(&[i, 3, s]) * l.horizon as f32 * 0.45
                + (t * 0.9 + i as f32).sin() * 2.0)
                .round() as i32;
            let up = if ((t * 5.0) as i32 + i) & 1 == 1 {
                -1
            } else {
                1
            };
            for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (-2, up), (2, up)] {
                set(f, x + dx, y + dy, NEAR);
            }
        }
    }
    if sun.night > 0.45 {
        for i in 0..(c * 16.0).round() as i32 {
            let x =
                (hash(&[i, 4, s]) * f.w as f32 + (t * 0.4 + i as f32).sin() * 9.0).round() as i32;
            let span = (l.ledge - l.horizon) as f32;
            let y = (l.horizon as f32 - 6.0
                + hash(&[i, 5]) * span
                + (t * 0.7 + i as f32 * 2.0).sin() * 4.0)
                .round() as i32;
            if (t * 1.6 + i as f32 * 2.3).sin() > 0.35 {
                set(f, x, y, LIT);
            }
        }
    }
}

/// Rain: straight streaks slanted by the wind, a far layer short and a
/// near one long; splashes on the surface outdoors. `clip` keeps it to
/// the window.
pub fn rain(f: &mut Frame, l: &Layout, p: &Params, t: f32, clip: Option<&Glass>) {
    let r = p.k(Knob::Rain);
    if r <= 0.01 {
        return;
    }
    let area = (f.w * f.h) as f32 / 57_600.0;
    let n = (r * 90.0 * area).round() as i32;
    let slant = 0.1 + p.k(Knob::Wind) * 0.5;
    let (w, hh) = (f.w as f32, f.h as f32 + 20.0);
    for i in 0..n {
        let near = i % 3 == 0;
        let speed = if near { 150.0 } else { 100.0 } + hash(&[i, 1]) * 30.0;
        let y = (hash(&[i, 2]) * hh + t * speed) % hh - 10.0;
        let x = (hash(&[i, 3]) * w + y * slant).rem_euclid(w);
        let len = if near { 4 } else { 2 };
        let c = if near { RAIN } else { CLOUD_D };
        for k in 0..len {
            let (px, py) = ((x - k as f32 * slant).round() as i32, y as i32 - k);
            if py >= l.ledge || clip.is_some_and(|c| !c(f, px, py)) {
                continue;
            }
            set(f, px, py, c);
        }
        if clip.is_none() && near && y as i32 >= l.ledge - 2 && (y as i32) < l.ledge + 1 {
            set(f, x as i32 - 1, l.ledge - 1, RAIN);
            set(f, x as i32 + 1, l.ledge - 1, RAIN);
        }
    }
}

/// Whether a pixel of a frame is window glass that rain shows on.
pub type Glass = dyn Fn(&Frame, i32, i32) -> bool;

/// Drops running down the window glass.
pub fn drops_on_glass(f: &mut Frame, l: &Layout, p: &Params, t: f32) {
    let r = p.k(Knob::Rain);
    let Some((x0, y0, x1, y1)) = l.win else {
        return;
    };
    for i in 0..(r * 14.0).round() as i32 {
        let x = x0 + 2 + (hash(&[i, 7]) * (x1 - x0 - 4) as f32) as i32;
        let period = 6.0 + hash(&[i, 8]) * 10.0;
        let y = y0 + 2 + (((t / period + hash(&[i, 9])) % 1.0) * (y1 - y0 - 4) as f32) as i32;
        set(f, x, y, GLINT);
    }
}

/// Mist over the view, thickest near the ground, drifting with the wind.
pub fn fog(f: &mut Frame, l: &Layout, p: &Params, t: f32, clip: Option<&dyn Fn(i32, i32) -> bool>) {
    let amount = p.k(Knob::Fog);
    if amount <= 0.01 {
        return;
    }
    let wind = p.k(Knob::Wind);
    let y0 = l.horizon - 34;
    // The noise changes along x only, in bands of rows (5 and 9 tall):
    // each band's row of it is made once, not once per pixel.
    let w = f.w;
    let (mut fine, mut coarse) = (vec![0.0f32; w], vec![0.0f32; w]);
    let (mut fine_band, mut coarse_band) = (i32::MIN, i32::MIN);
    for y in y0.max(0)..l.ledge.min(f.h as i32) {
        let rise = amount * smooth(0.0, 44.0, (y - y0) as f32);
        if y / 5 != fine_band {
            fine_band = y / 5;
            for (x, v) in fine.iter_mut().enumerate() {
                *v = 0.35 * fbm(x as f32 * 0.03 + t * (0.15 + wind * 0.6), 40 + fine_band);
            }
        }
        if y / 9 != coarse_band {
            coarse_band = y / 9;
            for (x, v) in coarse.iter_mut().enumerate() {
                *v = 0.3 * fbm(x as f32 * 0.012 - t * 0.05, 41 + coarse_band);
            }
        }
        for x in 0..f.w as i32 {
            if clip.is_some_and(|c| !c(x, y)) {
                continue;
            }
            let a = rise * (0.45 + fine[x as usize] + coarse[x as usize]);
            let d = bayer(x, y);
            if a > 0.74 + d * 0.06 {
                set(f, x, y, FOG_L);
            } else if a > 0.42 + d * 0.08 {
                set(f, x, y, FOG);
            }
        }
    }
}
