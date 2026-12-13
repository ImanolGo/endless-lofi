//! The places: what stands between the view and the camera (a wall with
//! a curtained window, a train's window, a water tower and string
//! lights, palms, tree trunks), and the surface the props stand on.

use super::draw::{rect, set, setf, vline};
use super::palette::ink::*;
use super::{hash, Knob, Layout, Params, Place};
use crate::pixels::Frame;

pub fn mid(f: &mut Frame, l: &Layout, p: &Params, t: f32) {
    let wind = p.k(Knob::Wind);
    match p.place {
        Place::Bedroom => bedroom(f, l, t, wind),
        Place::Train => train(f, l),
        Place::Rooftop => rooftop(f, l, p, t),
        Place::Beach => {
            let (w, port) = (l.w, l.portrait);
            palm(f, l, t, wind, w - 34, if port { 80 } else { 74 }, -1.0, 1.0);
            let x = if port { 24 } else { w / 2 };
            palm(f, l, t, wind, x, if port { 50 } else { 44 }, 1.0, 0.7);
        }
        Place::Forest => {
            trunk(f, l, l.w - 16, 14);
            trunk(f, l, if l.portrait { 6 } else { l.w * 36 / 100 }, 7);
            for x in 0..l.w {
                let y = l.ledge - 6 + ((x as f32 * 0.3).sin() * 1.2).round() as i32;
                vline(f, x, y, l.ledge, TRUNK);
            }
        }
    }
}

/// The wall round the window, the frame and its cross, the sill, and
/// curtains whose hems the wind lifts.
fn bedroom(f: &mut Frame, l: &Layout, t: f32, wind: f32) {
    let Some((x0, y0, x1, y1)) = l.win else {
        return;
    };
    for y in 0..l.ledge {
        if y < y0 || y >= y1 {
            rect(f, 0, y, l.w, 1, WALL);
        } else {
            rect(f, 0, y, x0, 1, WALL);
            rect(f, x1, y, l.w - x1, 1, WALL);
        }
    }
    let (ww, wh) = (x1 - x0, y1 - y0);
    rect(f, x0 - 3, y0 - 3, ww + 6, 3, FRAME);
    rect(f, x0 - 3, y1, ww + 6, 3, FRAME);
    rect(f, x0 - 3, y0, 3, wh, FRAME);
    rect(f, x1, y0, 3, wh, FRAME);
    rect(f, (x0 + x1) / 2 - 1, y0, 2, wh, FRAME);
    rect(f, x0, y0 + wh * 42 / 100, ww, 2, FRAME);
    rect(f, x0 - 6, y1 + 3, ww + 12, 2, FRAME_L);
    rect(f, x0 - 6, y1 + 5, ww + 12, 1, FRAME_D);
    rect(f, x0 - 12, y0 - 7, ww + 24, 2, FRAME_D);
    for (left, cx) in [(true, x0 - 10), (false, x1)] {
        for y in y0 - 5..y1 + 2 {
            let k = (y - y0 + 5) as f32 / (wh + 7) as f32;
            let sway = wind * k * (2.5 * (t * 1.9 + y as f32 * 0.07).sin() + 2.0);
            let off = (sway * if left { 1.0 } else { -1.0 }).round() as i32;
            for i in 0..10 {
                set(f, cx + i + off, y, if i % 4 == 1 { CLOTH_D } else { CLOTH });
            }
        }
    }
}

/// A carriage wall, a window with round corners and a pillar, and the
/// luggage rack.
fn train(f: &mut Frame, l: &Layout) {
    let Some((x0, y0, x1, y1)) = l.win else {
        return;
    };
    const R: i32 = 4;
    for y in 0..l.ledge {
        for x in 0..l.w {
            let inside = x >= x0 && x < x1 && y >= y0 && y < y1;
            let cx = x.clamp(x0 + R, x1 - R - 1);
            let cy = y.clamp(y0 + R, y1 - R - 1);
            let corner = inside && ((x - cx).pow(2) + (y - cy).pow(2)) as f32 > (R * R) as f32;
            if !inside || corner {
                set(f, x, y, if y < y0 - 6 { WALL_D } else { WALL });
            }
        }
    }
    let mx = (x0 + x1) / 2;
    rect(f, mx - 2, y0, 4, y1 - y0, WALL);
    rect(f, mx - 2, y0, 1, y1 - y0, WALL_L);
    rect(f, 0, y0 - 9, l.w, 2, METAL);
    rect(f, 0, y0 - 7, l.w, 1, METAL_D);
    for x in (2..l.w).step_by(6) {
        set(f, x, y0 - 10, METAL_D);
    }
    rect(f, x0, y1, x1 - x0, 2, WALL_D);
}

/// Neighbouring roofs: a water tower, an antenna, vents; string lights
/// that glow with the lamp.
fn rooftop(f: &mut Frame, l: &Layout, p: &Params, t: f32) {
    let w = l.w;
    let tx = if l.portrait {
        w * 62 / 100
    } else {
        w * 56 / 100
    };
    let ty = l.horizon - 4;
    rect(f, tx, ty - 14, 16, 12, NEAR);
    rect(f, tx - 1, ty - 16, 18, 2, NEAR);
    for i in 0..4 {
        vline(f, tx + 1 + i * 4, ty - 2, ty + 8, NEAR);
    }
    rect(f, tx, ty - 9, 16, 1, STREET);
    vline(f, tx + 24, ty - 26, ty + 8, NEAR);
    rect(f, tx + 20, ty - 22, 9, 1, NEAR);
    rect(f, tx + 21, ty - 17, 7, 1, NEAR);
    rect(f, 0, ty + 8, w, l.ledge - ty - 8, STREET);
    for x in (0..w).step_by((w / 5).max(1) as usize) {
        rect(f, x + 6, ty + 2, 12, 6, NEAR);
    }
    // The string: a sagging wire with a bulb every ten pixels.
    let b = p.k(Knob::Lamp);
    for x in 0..w {
        let u = x as f32 / w as f32;
        let y = (6.0 + 16.0 * 4.0 * u * (1.0 - u) + u * 6.0).round() as i32;
        set(f, x, y, NEAR);
        if x % 10 == 5 {
            let on = b * (0.8 + 0.2 * (t * 3.0 + x as f32).sin()) > 0.4;
            set(f, x, y + 1, if on { SUN } else { BULB });
            if on {
                set(f, x, y + 2, LIT);
            }
        }
    }
}

/// A palm standing on the beach at `bx`, `tall` pixels, leaning to
/// `lean` (−1 left, 1 right), its fronds in the wind.
#[allow(clippy::too_many_arguments)]
fn palm(f: &mut Frame, l: &Layout, t: f32, wind: f32, bx: i32, tall: i32, lean: f32, scale: f32) {
    let by = l.shore + 4;
    let (mut tx, mut ty) = (bx as f32, (by - tall) as f32);
    for k in 0..=tall {
        let u = k as f32 / tall as f32;
        let x = bx + (lean * u * u * 16.0 * scale).round() as i32;
        let y = by - k;
        set(f, x, y, NEAR);
        set(f, x + 1, y, NEAR);
        if (k as f32) < tall as f32 * 0.3 {
            set(f, x + 2, y, NEAR);
        }
        if k % 4 == 0 {
            set(f, x - 1, y, NEAR);
        }
        (tx, ty) = (x as f32, y as f32);
    }
    let sway = wind * 0.35 * (t * 1.4).sin() + wind * 0.25 * lean;
    let up = -std::f32::consts::FRAC_PI_2;
    for fr in 0..7 {
        let mut a = up + (fr as f32 - 3.0) * 0.52 + sway;
        let (mut x, mut y) = (tx, ty);
        let len = (13.0 + (fr % 3) as f32 * 3.0) * scale;
        let mut s = 0.0;
        while s < len {
            a += if a > up { 0.06 } else { -0.06 } * (1.0 + wind * 0.4);
            x += a.cos();
            y += a.sin() + 0.25;
            setf(f, x, y, NEAR);
            if (s as i32) % 2 == 0 && s > 2.0 {
                setf(f, x, y + 1.0, NEAR);
                if s < len - 3.0 {
                    setf(f, x, y + 2.0, NEAR);
                }
            }
            s += 1.0;
        }
    }
}

fn trunk(f: &mut Frame, l: &Layout, x: i32, tw: i32) {
    for y in 0..l.ledge {
        for i in 0..tw {
            let bark = i == 1 || (y * 7 + i * 13) % 17 == 0;
            set(f, x + i, y, if bark { NEAR } else { TRUNK });
        }
    }
}

/// The surface along the bottom: a desk, a train table, a brick parapet,
/// a driftwood plank on the sand, a mossy log.
pub fn surface(f: &mut Frame, l: &Layout, p: &Params) {
    let (w, y, h) = (l.w, l.ledge, f.h as i32);
    match p.place {
        Place::Bedroom => {
            rect(f, 0, y, w, 2, FRAME_L);
            rect(f, 0, y + 2, w, h - y - 2, FRAME);
            rect(f, 0, y + 6, w, 1, FRAME_D);
            for x in (w * 55 / 100..w).step_by(46) {
                rect(f, x, y + 12, 10, 1, FRAME_D);
            }
        }
        Place::Train => {
            rect(f, 0, y, w, 2, METAL);
            rect(f, 0, y + 2, w, 3, FRAME_L);
            rect(f, 0, y + 5, w, h - y - 5, WALL_D);
            rect(f, 0, y + 5, w, 1, FRAME_D);
        }
        Place::Rooftop => {
            rect(f, 0, y, w, 3, CONCRETE);
            rect(f, 0, y + 3, w, 1, CONCRETE_D);
            for yy in y + 4..h {
                let row = (yy - y - 4) / 4;
                for x in 0..w {
                    let joint = (yy - y - 4) % 4 == 3 || (x + row * 5) % 10 == 0;
                    set(f, x, yy, if joint { CONCRETE_D } else { WALL_D });
                }
            }
        }
        Place::Beach => {
            rect(f, 0, y + 6, w, h - y - 6, SAND);
            rect(f, 0, y, w, 5, WOOD);
            rect(f, 0, y, w, 1, WOOD_L);
            rect(f, 0, y + 5, w, 1, WOOD_D);
            for x in (3..w).step_by(13) {
                rect(f, x, y + 2, 6, 1, WOOD_D);
            }
        }
        Place::Forest => {
            for x in 0..w {
                set(f, x, y, MOSS);
                set(f, x, y + 1, MOSS);
                if hash(&[x, 3]) > 0.4 {
                    set(f, x, y - 1, MOSS);
                }
            }
            rect(f, 0, y + 2, w, h - y - 2, WOOD);
            for yy in (y + 4..h).step_by(3) {
                for x in 0..w {
                    if hash(&[x / 7, yy]) > 0.45 {
                        set(f, x, yy, WOOD_D);
                    }
                }
            }
        }
    }
}
