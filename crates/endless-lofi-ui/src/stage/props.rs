//! The props, at the same spot in every place: the radio (its meter on
//! the music), the mug (its steam), the plant (up by day, drooping at
//! night) and the lamp (a bulb, a soft glow of a few rings, and short
//! shadows away from it).

use super::draw::{dither, get, line, rect, set, setf, vline};
use super::layout::{RADIO_H, RADIO_W};
use super::palette::ink::*;
use super::{clamp01, hash, Knob, LampKind, Layout, Memory, Params, Sun};
use crate::pixels::Frame;

pub fn draw(f: &mut Frame, l: &Layout, p: &Params, t: f32, sun: &Sun, mem: &mut Memory) {
    let b = p.k(Knob::Lamp);
    for (x0, x1) in [
        (l.radio, l.radio + RADIO_W),
        (l.mug, l.mug + 10),
        (l.plant, l.plant + 10),
    ] {
        shadow(f, l, x0, x1, b);
    }
    radio(f, l, p, t, mem);
    mug(f, l);
    plant(f, l, p, t, sun);
    lamp(f, l, p, t);
    glow(f, l, b);
    lamp(f, l, p, t);
    steam(f, l, p, t);
    if b > 0.5 && sun.night > 0.4 {
        let (cx, cy) = l.bulb;
        for i in 0..(p.k(Knob::Critters) * 3.0).round() as i32 {
            let a = t * (2.0 + i as f32) + i as f32 * 2.0;
            let r = (5 + i * 2) as f32;
            setf(
                f,
                cx as f32 + a.cos() * r,
                (cy - 3) as f32 + (a * 1.3).sin() * (3 + i) as f32,
                SUN,
            );
        }
    }
}

/// A prop's shadow on the surface, away from the bulb, longer the brighter
/// and nearer the lamp.
fn shadow(f: &mut Frame, l: &Layout, x0: i32, x1: i32, b: f32) {
    let mid = (x0 + x1) / 2;
    let dir = if mid >= l.bulb.0 { 1 } else { -1 };
    let d = (mid - l.bulb.0).abs() as f32;
    let len = (b * (4.0 + 60.0 / (8.0 + d / 6.0))).round() as i32;
    let ink = shade(get(f, x0.max(0), l.ledge));
    let from = if dir > 0 { x1 } else { x0 };
    for i in 0..len {
        set(f, from + dir * i, l.ledge, ink);
        if (i as f32) < len as f32 * 0.6 {
            set(f, from + dir * i, l.ledge + 1, ink);
        }
    }
    rect(f, x0, l.ledge, x1 - x0, 1, ink);
}

/// The darker ink of a surface's top.
fn shade(top: u8) -> u8 {
    match top & 63 {
        FRAME_L => FRAME_D,
        METAL => METAL_D,
        CONCRETE => CONCRETE_D,
        WOOD | WOOD_L => WOOD_D,
        MOSS => TRUNK,
        _ => NEAR,
    }
}

/// The radio, the same drawing as the app's icon (`tools/icon.py`): a
/// handle, a slanted antenna, a round speaker, the tuner (its needle on the
/// mood's station, gliding to the next on a change) and the meter.
fn radio(f: &mut Frame, l: &Layout, p: &Params, t: f32, mem: &mut Memory) {
    let (x, y1) = (l.radio, l.ledge);
    // The handle and the antenna.
    rect(f, x + 6, y1 - 17, 14, 2, METAL_D);
    vline(f, x + 6, y1 - 17, y1 - 15, METAL_D);
    vline(f, x + 19, y1 - 17, y1 - 15, METAL_D);
    line(
        f,
        (x + 21) as f32,
        (y1 - 15) as f32,
        (x + 25) as f32,
        (y1 - 24) as f32,
        METAL,
    );
    set(f, x + 25, y1 - 25, MUG);
    // The body, its corners cut.
    let y0 = y1 - RADIO_H;
    let corners = [
        (x, y0),
        (x + RADIO_W - 1, y0),
        (x, y1 - 1),
        (x + RADIO_W - 1, y1 - 1),
    ];
    let under = corners.map(|(cx, cy)| get(f, cx, cy));
    rect(f, x, y0, RADIO_W, RADIO_H, RADIO);
    rect(f, x, y0, RADIO_W, 1, RADIO_L);
    rect(f, x, y1 - 1, RADIO_W, 1, RADIO_D);
    for ((cx, cy), c) in corners.into_iter().zip(under) {
        set(f, cx, cy, c);
    }
    // The round speaker: a rim, a weave.
    let (sx, sy) = (x as f32 + 6.5, y1 as f32 - 7.5);
    for yy in y1 - 13..y1 - 1 {
        for xx in x + 1..x + 13 {
            let d = (xx as f32 - sx).hypot(yy as f32 - sy);
            if d <= 4.6 {
                set(f, xx, yy, if (xx + yy) % 2 == 0 { RADIO_D } else { RADIO });
            } else if d <= 5.5 {
                set(f, xx, yy, RADIO_D);
            }
        }
    }
    // The tuner: a lit scale, ticks, and the needle on the mood's station
    // (a little drift while it plays).
    let (dx, dy) = (x + 13, y1 - 13);
    rect(f, dx, dy, 11, 3, SCREEN);
    rect(f, dx + 1, dy + 1, 9, 1, SCREEN_LIT);
    for k in (0..9).step_by(2) {
        set(f, dx + 1 + k, dy, SCREEN_LIT);
    }
    let drift = if p.music { (t * 0.6).sin() * 0.4 } else { 0.0 };
    let needle = dx + 1 + (clamp01(p.station) * 8.0 + drift).round().clamp(0.0, 8.0) as i32;
    vline(f, needle, dy, dy + 2, HOT);
    // The meter: five bars on the music's energy, each with a falling
    // peak, all inside the glass.
    let my = y1 - 9;
    rect(f, dx, my, 11, 7, SCREEN);
    for (i, peak) in mem.peaks.iter_mut().enumerate() {
        let fi = i as f32;
        let v = clamp01(
            p.energy * (0.55 + 0.45 * (t * (5.0 + fi) + fi * 1.7).sin()) * (1.1 - fi * 0.06),
        );
        *peak = v.max(*peak - 0.04);
        let bx = dx + 1 + i as i32 * 2;
        let bottom = my + 5;
        for k in 0..(v * 4.0).round() as i32 {
            set(f, bx, bottom - k, if k >= 3 { HOT } else { METER });
        }
        let top = (*peak * 4.0).round() as i32;
        if top > 0 {
            set(f, bx, bottom - top, SUN);
        }
    }
}

fn mug(f: &mut Frame, l: &Layout) {
    let (x, y) = (l.mug, l.ledge);
    rect(f, x, y - 9, 8, 9, MUG);
    rect(f, x, y - 9, 8, 1, MUG_D);
    rect(f, x + 1, y - 9, 6, 1, COFFEE);
    rect(f, x + 6, y - 8, 1, 8, MUG_D);
    rect(f, x + 8, y - 7, 2, 1, MUG);
    rect(f, x + 9, y - 6, 1, 3, MUG);
    rect(f, x + 8, y - 3, 2, 1, MUG);
}

/// Three wisps, taller with more steam, leaning with the wind.
fn steam(f: &mut Frame, l: &Layout, p: &Params, t: f32) {
    let (s, wind) = (p.k(Knob::Steam), p.k(Knob::Wind));
    let (x, y) = ((l.mug + 3) as f32, (l.ledge - 11) as f32);
    let step = (t * 5.0) as i32;
    for i in 0..3 {
        let fi = i as f32;
        let len = (3.0 + s * 14.0).round() as i32;
        let rise = ((t * 6.0 + fi * 3.0) as i32 % 2) as f32;
        for k in 0..len {
            let kf = k as f32;
            let px = x + fi - 1.0 + (t * 2.2 + kf * 0.45 + fi * 2.1).sin() * 1.3 + wind * kf * 0.45;
            let a = s * (1.0 - kf / len as f32) * 1.3;
            if hash(&[k, i, step]) > 0.3 {
                dither(f, px, y - kf - rise, STEAM, a);
            }
        }
    }
}

/// Four stems from a pot: upright and leaning to the sun by day,
/// drooping at night, swaying in the wind.
fn plant(f: &mut Frame, l: &Layout, p: &Params, t: f32, sun: &Sun) {
    let (x, y) = (l.plant, l.ledge);
    let up = clamp01(p.k(Knob::Plant) + if p.perk { 0.3 } else { 0.0 });
    let wind = p.k(Knob::Wind);
    let window = l.win.map_or(l.w * 7 / 10, |(x0, _, x1, _)| (x0 + x1) / 2);
    let lean = sun.day * 0.18 * if window > x { 1.0 } else { -1.0 };
    for (i, a0) in [-0.55f32, -0.18, 0.15, 0.5].into_iter().enumerate() {
        let fi = i as f32;
        let mut a = a0 * (0.55 + 0.45 * up) + lean;
        let (mut px, mut py) = ((x + 5) as f32, (y - 8) as f32);
        let n = 9 + (i % 2) as i32 * 3 + (up * 3.0).round() as i32;
        for k in 0..n {
            a += (1.0 - up) * 0.2 * a0.signum() + wind * 0.03 * (t * 2.3 + fi).sin();
            px += a.sin();
            py -= a.cos();
            setf(f, px, py, GREEN);
            if k % 3 == 2 {
                let s = if k % 6 == 2 { 1.0 } else { -1.0 };
                setf(f, px + s * a.cos(), py + s * a.sin(), GREEN_L);
                setf(
                    f,
                    px + 2.0 * s * a.cos(),
                    py + 2.0 * s * a.sin() + (1.0 - up),
                    GREEN_L,
                );
            }
        }
        setf(f, px, py - 1.0, GREEN_L);
        setf(f, px + 1.0, py, GREEN_L);
    }
    rect(f, x - 1, y - 8, 12, 2, POT);
    rect(f, x, y - 6, 10, 6, POT);
    rect(f, x, y - 6, 10, 1, POT_D);
    rect(f, x + 8, y - 5, 2, 5, POT_D);
}

fn lamp(f: &mut Frame, l: &Layout, p: &Params, t: f32) {
    let (x, y) = (l.lamp, l.ledge);
    match l.lamp_kind {
        LampKind::Desk => {
            rect(f, x, y - 2, 13, 2, FRAME_D);
            vline(f, x + 6, y - 24, y - 2, FRAME_D);
            line(
                f,
                (x + 6) as f32,
                (y - 24) as f32,
                (x + 14) as f32,
                (y - 28) as f32,
                FRAME_D,
            );
            for r in 0..7 {
                let rf = r as f32;
                let ink = if r == 0 { FRAME_L } else { FRAME };
                rect(
                    f,
                    x + 14 - (rf * 0.9).round() as i32,
                    y - 29 + r,
                    6 + (rf * 1.8).round() as i32,
                    1,
                    ink,
                );
            }
            rect(f, x + 14, y - 22, 6, 2, BULB);
        }
        LampKind::Table => {
            rect(f, x + 1, y - 2, 10, 2, METAL_D);
            vline(f, x + 6, y - 10, y - 2, METAL_D);
            for r in 0..6 {
                let rf = r as f32;
                let half = (2.0 + rf * 0.8).round() as i32;
                rect(
                    f,
                    x + 6 - half,
                    y - 17 + r,
                    (4.0 + rf * 1.6).round() as i32 + 1,
                    1,
                    CLOTH,
                );
            }
            rect(f, x + 3, y - 11, 7, 1, GLASS);
            rect(f, x + 5, y - 12, 3, 1, BULB);
        }
        LampKind::Lantern => {
            rect(f, x, y - 2, 9, 2, METAL_D);
            rect(f, x + 1, y - 12, 7, 10, METAL_D);
            rect(f, x + 2, y - 11, 5, 8, GLASS);
            // The flame flickers: a pixel of it dims now and then.
            let dim = p.k(Knob::Lamp) > 0.0 && (t * 9.0).sin() > 0.6;
            rect(f, x + 3, y - 9, 3, 4, BULB);
            set(f, x + 4, y - 10, if dim { GLASS } else { BULB });
            rect(f, x, y - 13, 9, 1, METAL_D);
            rect(f, x + 2, y - 15, 5, 1, METAL_D);
            set(f, x + 1, y - 14, METAL_D);
            set(f, x + 7, y - 14, METAL_D);
        }
    }
}

/// The lamp's light: up to three rings round the bulb, each a step of
/// lamplight on whatever is there (the palette does the colour). The
/// view through a window only catches the brightest.
fn glow(f: &mut Frame, l: &Layout, b: f32) {
    if b <= 0.02 {
        return;
    }
    let (cx, cy) = l.bulb;
    let r = (14.0 + 30.0 * b).round() as i32;
    let in_view = |x: i32, y: i32| match l.win {
        Some((x0, y0, x1, y1)) => x >= x0 && x < x1 && y >= y0 && y < y1,
        None => y < l.horizon,
    };
    for y in (cy - r).max(0)..(cy + r).min(f.h as i32) {
        for x in (cx - r).max(0)..(cx + r).min(f.w as i32) {
            let dy = (y - cy) as f32 * 1.25;
            let d = ((x - cx) as f32).hypot(dy) / r as f32;
            if d >= 1.0 {
                continue;
            }
            let mut step = ((1.0 - d) * 4.0) as u8;
            if in_view(x, y) {
                step /= 3;
            }
            if step > 0 {
                let i = y as usize * f.w + x as usize;
                let c = f.px[i] & 63;
                f.px[i] = c | (step.min(3) << 6);
            }
        }
    }
}
