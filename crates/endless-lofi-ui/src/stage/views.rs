//! The views: backgrounds generated column by column from hashes of the
//! seed and the world x, so they scroll forever (past the train) and any
//! frame width shows more of the same world. Density and height are
//! knobs; layers farther away scroll slower.

use super::draw::{bayer, rect, set, vline};
use super::palette::ink::*;
use super::sky::Marks;
use super::{fbm, hash, seed32, Knob, Layout, Params, Sun, View};
use crate::pixels::Frame;

struct Gen {
    seed: i32,
    dens: f32,
    ht: f32,
    scroll: f64,
}

impl Gen {
    /// World x of frame column `x` in a layer scrolling at `rate`.
    fn wx(&self, l: &Layout, x: i32, rate: f64) -> i32 {
        (x as f64 - l.cx as f64 + self.scroll * rate).floor() as i32
    }
}

pub fn draw(f: &mut Frame, l: &Layout, p: &Params, t: f32, scroll: f64, marks: &Marks, sun: &Sun) {
    let g = Gen {
        seed: seed32(p.seed),
        dens: p.k(Knob::Density),
        ht: 0.3 + p.k(Knob::Height),
        scroll,
    };
    match p.view {
        View::City => city(f, l, &g, t, sun),
        View::Hills => hills(f, l, &g),
        View::Sea => sea(f, l, &g, t, marks, sun),
        View::Forest => forest(f, l, &g, t, p.k(Knob::Wind)),
    }
}

/// Two rows of buildings: a pale far skyline, and nearer towers with
/// windows that light up as the night comes.
fn city(f: &mut Frame, l: &Layout, g: &Gen, t: f32, sun: &Sun) {
    let (hz, w, s) = (l.horizon, f.w as i32, g.seed);
    for x in 0..w {
        let wx = g.wx(l, x, 0.25);
        let c = wx.div_euclid(11);
        let mut top = hz - ((7.0 + hash(&[c, 1, s]) * 24.0) * g.ht).round() as i32;
        if hash(&[c, 2, s]) > 0.3 + g.dens * 0.7 {
            top = hz - (3.0 * g.ht).round() as i32;
        }
        if hash(&[c, 11, s]) < 0.12 && wx.rem_euclid(11) == 5 {
            top -= 5;
        }
        vline(f, x, top, hz, FAR);
    }
    rect(f, 0, hz + 1, w, f.h as i32 - hz - 1, STREET);
    let lit = 0.05 + sun.night * 0.55;
    let mut tallest: Option<(i32, i32)> = None;
    for x in 0..w {
        let wx = g.wx(l, x, 1.0);
        let c = wx.div_euclid(20);
        let fx = wx - c * 20;
        let bw = 12 + (hash(&[c, 3, s]) * 7.0) as i32;
        if fx >= bw || hash(&[c, 4, s]) > 0.2 + g.dens * 0.8 {
            continue;
        }
        let top = hz + 6 - ((9.0 + hash(&[c, 5, s]) * 40.0) * g.ht).round() as i32;
        if tallest.map_or(true, |(_, y)| top < y) {
            tallest = Some((x - fx + bw / 2, top));
        }
        for y in top.max(0)..f.h as i32 {
            let mut ink = MID;
            if fx >= 2 && fx < bw - 1 && fx % 3 == 1 && y > top + 2 && (y - top) % 4 == 1 {
                ink = if hash(&[c, fx, y - top, s]) < lit {
                    LIT
                } else {
                    WIN_DARK
                };
            }
            set(f, x, y, ink);
        }
    }
    if let Some((x, y)) = tallest {
        if sun.night > 0.3 && (t * 1.2) as i32 % 2 == 1 {
            set(f, x, y - 1, HOT);
        }
    }
}

/// Far hills, nearer hills with trees, fields with furrows, and telegraph
/// poles with their wires.
fn hills(f: &mut Frame, l: &Layout, g: &Gen) {
    let (hz, w, s) = (l.horizon, f.w as i32, g.seed);
    for x in 0..w {
        let wx = g.wx(l, x, 0.08) as f32;
        let top = hz - ((5.0 + 20.0 * fbm(wx * 0.014, s)) * g.ht).round() as i32;
        vline(f, x, top, hz + 2, FAR);
    }
    for x in 0..w {
        let wx = g.wx(l, x, 0.3);
        let mut top = hz + 4 - ((2.0 + 11.0 * fbm(wx as f32 * 0.026, s + 7)) * g.ht).round() as i32;
        let c = wx.div_euclid(6);
        if hash(&[c, s, 3]) < g.dens * 0.55 {
            top -= (3 - (wx - c * 6 - 3).abs()).max(0);
        }
        vline(f, x, top, f.h as i32, MID);
    }
    let g0 = hz + 8;
    const FURROWS: [i32; 8] = [2, 5, 9, 14, 20, 27, 35, 44];
    for y in g0..f.h as i32 {
        let furrow = FURROWS.contains(&(y - g0));
        for x in 0..w {
            let wx = g.wx(l, x, 1.1) + l.cx;
            let dash = furrow && (wx + y * 5).rem_euclid(9) < 6;
            set(f, x, y, if dash { FIELD_D } else { FIELD });
        }
    }
    rect(f, 0, g0, w, 1, FIELD_D);
    const POLES: i32 = 90;
    let top = hz - 16;
    for x in 0..w {
        let m = g.wx(l, x, 1.7).rem_euclid(POLES);
        if m == 0 {
            vline(f, x, top, l.ledge, NEAR);
            rect(f, x - 3, top + 2, 7, 1, NEAR);
        }
        let u = m as f32 / POLES as f32;
        let sag = (28.0 * u * (1.0 - u)).round() as i32;
        set(f, x, top + 4 + sag, NEAR);
        set(f, x, top + 7 + sag, NEAR);
    }
}

/// The sea to the shore: islands on the horizon, glints, the sun's or
/// the moon's path, foam, sand.
fn sea(f: &mut Frame, l: &Layout, g: &Gen, t: f32, marks: &Marks, sun: &Sun) {
    let (hz, w, s, sh) = (l.horizon, f.w as i32, g.seed, l.shore);
    for x in 0..w {
        let v = fbm(g.wx(l, x, 0.1) as f32 * 0.02, s);
        let thr = 0.72 - g.dens * 0.25;
        if v > thr {
            vline(f, x, hz - ((v - thr) * 34.0 * g.ht).round() as i32, hz, FAR);
        }
    }
    let path = match (marks.sun_x, marks.moon_x) {
        (Some(x), _) if sun.elev > 0.0 && sun.elev < 0.6 => Some(x),
        (_, Some(x)) if sun.night > 0.5 => Some(x),
        _ => None,
    };
    let tick = (t * 2.5) as i32;
    for y in hz + 1..=sh.min(f.h as i32 - 1) {
        let u = (y - hz) as f32 / (sh - hz).max(1) as f32;
        for x in 0..w {
            let wx = (x as f64 + g.scroll * (0.3 + u as f64)).floor() as i32;
            let mut ink = if u > 0.45 && bayer(x, y) < (u - 0.45) * 2.2 {
                SEA_D
            } else {
                SEA
            };
            if hash(&[wx.div_euclid(3), y, tick, s]) < 0.008 + 0.014 * (1.0 - u) {
                ink = GLINT;
            }
            if let Some(px) = path {
                let half = i32::from(y - hz > 8);
                if (x - px).abs() <= half && hash(&[x, y, (t * 3.0) as i32]) < 0.22 {
                    ink = GLINT;
                }
            }
            set(f, x, y, ink);
        }
    }
    let foam = sh - 1 + ((t * 0.9).sin() * 1.5).round() as i32;
    for y in sh + 1..f.h as i32 {
        for x in 0..w {
            let speck = y > foam + 1 && hash(&[x, y]) < 0.06;
            set(f, x, y, if speck { SAND_D } else { SAND });
        }
    }
    let ft = (t * 2.0) as i32;
    for x in 0..w {
        if hash(&[x / 3, ft]) > 0.28 {
            set(f, x, foam, FOAM);
        }
        if hash(&[x / 2, ft, 5]) > 0.6 {
            set(f, x, foam + 1, FOAM);
        }
    }
}

/// Three rows of pines, the nearest swaying in the wind.
fn forest(f: &mut Frame, l: &Layout, g: &Gen, t: f32, wind: f32) {
    let (hz, w, s) = (l.horizon, f.w as i32, g.seed);
    let rows = [
        (hz - 2, 7, 15.0, FAR, 0.15),
        (hz + 7, 9, 24.0, MID, 0.4),
        (hz + 20, 13, 42.0, NEAR, 1.0),
    ];
    for (k, &(base, cw, tall, ink, rate)) in rows.iter().enumerate() {
        let k = k as i32;
        for x in 0..w {
            let wx = g.wx(l, x, rate) as f32;
            let c0 = (wx / cw as f32).floor() as i32;
            let mut top = (base + 4) as f32;
            for c in c0 - 3..=c0 + 3 {
                if hash(&[c, k, s]) > 0.5 + 0.5 * g.dens {
                    continue;
                }
                let th = tall * g.ht * (0.55 + 0.45 * hash(&[c, k, s, 2])) + 4.0;
                let sway = if k == 2 {
                    wind * (t * 1.7 + c as f32).sin() * 1.6
                } else {
                    0.0
                };
                let tc = c as f32 * cw as f32 + hash(&[c, k, s, 3]) * cw as f32 + sway;
                let d = (wx - tc).abs();
                let mut y = base as f32 - th + d * 2.1;
                if d > 1.0 && (y as i32).rem_euclid(4) == 0 {
                    y -= 1.0;
                }
                top = top.min(y);
            }
            vline(f, x, top.round() as i32, f.h as i32, ink);
        }
    }
}
