//! Espresso scenes. Landscape landmarks use the area to the right of the
//! control card. Detail and hit targets share the final double-resolution grid.
mod radio;
use super::{colours, fbm, hash, seed32, Knob, Params, Place, Sun, View};
use crate::pixels::{Rgb, FPS};
use endless_lofi_core::Mood;
pub use radio::icon;

#[derive(Default, Clone, Copy)]
pub(crate) struct Targets {
    pub w: i32,
    pub h: i32,
    radio: (i32, i32),
    mug: (i32, i32),
    plant: (i32, i32),
    lamp: (i32, i32),
}
impl Targets {
    pub fn hit(self, x: i32, y: i32) -> Option<usize> {
        use super::layout::{TAP_HISS, TAP_RAIN, TAP_ROOM};
        let near = |(u, v): (i32, i32), dx, dy| (x - u).abs() <= dx && (y - v).abs() <= dy;
        if near(self.radio, 31, 20) {
            Some(TAP_HISS)
        } else if near(self.mug, 18, 18) || near(self.plant, 23, 26) || near(self.lamp, 25, 25) {
            Some(TAP_ROOM)
        } else if y < self.h * 4 / 5 {
            Some(TAP_RAIN)
        } else {
            None
        }
    }
}
struct Scene {
    w: i32,
    h: i32,
    px: Vec<Rgb>,
}
impl Scene {
    fn bar(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        let a = x.clamp(0, self.w);
        let b = (x + w).clamp(a, self.w);
        for j in y.max(0)..(y + h).min(self.h) {
            let k = j * self.w;
            self.px[(k + a) as usize..(k + b) as usize].fill(c)
        }
    }
    fn oval(&mut self, x: i32, y: i32, r: i32, h: i32, c: Rgb) {
        for i in -h..=h {
            let d = (r as f32 * (1. - (i as f32 / h as f32).powi(2)).sqrt()) as i32;
            self.bar(x - d, y + i, d * 2 + 1, 1, c)
        }
    }
    fn glow(&mut self, x: i32, y: i32, r: i32, c: Rgb, p: f32) {
        for j in (y - r).max(0)..(y + r).min(self.h) {
            for i in (x - r).max(0)..(x + r).min(self.w) {
                let q = &mut self.px[(j * self.w + i) as usize];
                let d = ((i - x).pow(2) + (j - y).pow(2)) as f32 / (r * r) as f32;
                *q = q.mix(c, p * (1. - d).powi(2) / (1. + 8. * d));
            }
        }
    }
    fn pine(&mut self, x: i32, y: i32, h: i32, c: Rgb) {
        self.bar(x - 1, y - h, 3, h, c);
        for i in 0..h * 9 / 10 {
            let r = i / 7 + (i % (h / 6 + 1)) / 3;
            self.bar(x - r, y - h + i, 2 * r + 1, 1, c)
        }
    }
}

pub(crate) fn render(
    p: &Params,
    mood: Mood,
    time: u64,
    size: (usize, usize),
    panel: usize,
    out: &mut Vec<u8>,
) -> Targets {
    let (w, h) = (size.0 as i32, size.1 as i32);
    let left_pad = (panel as i32).clamp(0, w - 150);
    let span = w - left_pad;
    let at = |percent: i32| left_pad + span * percent / 100;
    let place = p.place;
    let seed = seed32(p.seed).rem_euclid(1 << 24);
    let tick = (time % (12 * 3600 * 24)) as i32;
    let hour = p.hour;
    let rain = p.k(Knob::Rain);
    let lamp = 0.28 + 0.72 * p.k(Knob::Lamp);
    let mut targets = Targets {
        w: w * 2,
        h: h * 2,
        ..Targets::default()
    };
    let style = match mood {
        Mood::Energize => 1,
        Mood::Sleep => 2,
        Mood::Work => 3,
        _ => 0,
    };
    let mut f = Scene {
        w,
        h,
        px: vec![Rgb::hex(0); (w * h) as usize],
    };
    let rnd = |i, j| hash(&[i, j, seed]);
    let c = colours(mood);
    let black = Rgb::hex(0x100e20);
    let ink = black.mix(c[4], 0.35);
    let wood = ink.mix(c[5], 0.65);
    let gold = Rgb::hex(0xff9a53).mix(c[6], 0.32);
    let white = Rgb::hex(0xfff3cf);
    let accent = Rgb::hex([0xff8967, 0xed73ac, 0x68e4d4, 0xffcd86][style]);
    let night = Sun::at(hour).night;
    let light = wood.mix(white.mix(gold, 0.28), lamp);
    let t = tick as f32 / FPS as f32;
    let hz = h * 63 / 100;
    let x = if place == Place::Bedroom {
        (w * 60 / 100).max(at(40))
    } else {
        at(34)
    };
    let y = h * if place == Place::Bedroom { 37 } else { 31 } / 100;
    let r = w.min(h) / 9;
    let sky = c[0].mix(black, 0.26 + night * 0.52);
    let rim = c[3].mix(accent, 0.56).mix(sky, night * 0.61 + rain * 0.23);
    let mid = c[1].mix(accent, 0.21).mix(sky, night * 0.55);
    for j in 0..h {
        let k = (j * 40 / hz) as f32 / 40.;
        f.bar(
            0,
            j,
            w,
            1,
            if k < 0.5 {
                sky.mix(mid, k * 2.)
            } else {
                mid.mix(rim, k * 2. - 1.)
            },
        );
    }
    for i in 0..95 {
        let u = (rnd(i, 31) * w as f32) as i32;
        let v = (rnd(i, 32) * hz as f32 * 0.8) as i32;
        let glow = sky.mix(white, 0.55 + 0.29 * (i as f32 + t).sin());
        f.bar(u, v, 1, 1, glow);
        if i % 17 == 0 {
            f.bar(u - 1, v, 3, 1, glow);
            f.bar(u, v - 1, 1, 3, glow);
        }
    }
    f.glow(x, y, r * 4, accent, 0.8);
    f.oval(x, y, r, r, white.mix(gold, 0.22));
    if style == 2 {
        f.oval(x + 7, y - 5, r - 1, r - 1, mid);
    }
    if style == 1 {
        for i in 0..5 {
            f.bar(x - r, y + i * 4, 2 * r + 1, 1 + i / 3, mid)
        }
    }
    if style == 3 {
        for i in -2 * r..2 * r {
            f.bar(x + i, y - i / 4, 1, 2, white)
        }
    }
    // Scalloped cloud banks with a bright edge toward the sun.
    for i in 0..(5. + p.k(Knob::Clouds) * 18.) as i32 {
        let u = ((rnd(i, 4) * (w + 144) as f32
            + t * (0.5 + p.k(Knob::Wind)) * (0.6 + i as f32 * 0.09)) as i32
            % (w + 144))
            - 72;
        let v = (h as f32 * (0.06 + rnd(i, 5) * 0.37)) as i32;
        let z = 6 + (rnd(i, 6) * 13.) as i32;
        for j in -3 * z..3 * z {
            let mut rise = 0;
            for k in -4i32..=4 {
                let rad = (z as f32 * (0.45 + rnd(i, k + 9) * 0.64)) as i32;
                let dx = j - k * z / 2;
                rise = rise
                    .max((((rad * rad - dx * dx).max(0) as f32).sqrt() as i32) * (6 - k.abs()) / 9);
            }
            let dx = u + j;
            if dx < 0 || dx >= w {
                continue;
            }
            for dy in 0..rise {
                if v - dy < 0 {
                    continue;
                }
                let q = &mut f.px[((v - dy) * w + dx) as usize];
                let edge = dy == rise - 1;
                *q = q.mix(
                    if edge {
                        rim.mix(white, 0.42)
                    } else {
                        sky.mix(mid, dy as f32 / 14.)
                    },
                    if edge { 0.52 } else { 0.36 },
                );
            }
        }
    }
    for layer in 0..if place == Place::Train { 0 } else { 3 } {
        let hue = rim.mix(ink, 0.29 + layer as f32 * 0.21);
        for i in 0..w {
            let v = hz - h / 6 + layer * h / 16
                - (fbm(i as f32 * 0.016, seed + layer * 11) * h as f32 * 0.18) as i32;
            f.bar(i, v, 1, h, hue);
            if p.view == View::Forest && i % 5 == 0 {
                f.pine(i, v + 6, 10 + (rnd(i, layer) * 29.) as i32, hue)
            }
        }
    }
    if p.view == View::City || place == Place::Rooftop {
        for l in 0..3 {
            let mut i = -3;
            while i < w {
                let width = 7 + (rnd(i, l) * (27. - 11. * p.k(Knob::Density))) as i32;
                let v = hz + l * h / 10
                    - (rnd(i, l + 8) * h as f32 * (0.16 + 0.16 * p.k(Knob::Height))) as i32;
                let hue = mid.mix(ink, 0.42 + l as f32 * 0.24);
                f.bar(i, v, width, h, hue);
                f.bar(i + 2, v - 3, width / 2, 4, hue);
                f.bar(i, v, 1, h, hue.mix(rim, 0.25));
                for u in (i + 3..i + width - 1).step_by(4) {
                    for j in (v + 3..h).step_by(6) {
                        if rnd(u, j) > 0.63 {
                            f.bar(u, j, 2, 2, hue.mix(gold, 0.28 + rnd(j, u) * 0.58));
                            if rnd(j, u) > 0.71 {
                                f.glow(u, j, 5, gold, 0.22)
                            }
                        }
                    }
                }
                i += width + 1;
            }
        }
    } else if p.view == View::Sea || place == Place::Beach {
        for j in hz..h {
            let k = (j - hz) as f32 / (h - hz) as f32;
            f.bar(0, j, w, 1, mid.mix(ink, 0.18 + k * 0.8));
            for i in 0..10 {
                let u = (rnd(i, j) * w as f32 + 3. * (t + j as f32).sin()) as i32;
                f.bar(
                    u,
                    j,
                    2 + (rnd(j, i) * 13.) as i32,
                    1,
                    if (u - x).abs() < r + j % 13 {
                        rim.mix(white, rnd(i, j) * 0.8)
                    } else {
                        mid.mix(ink, k * 0.65)
                    },
                );
            }
        }
    }

    let base = if place == Place::Bedroom && h > w {
        h * 44 / 100 + w * 35 / 100 + 16
    } else {
        h * 78 / 100
    };
    let fog = p.k(Knob::Fog);
    if fog > 0.01 {
        for j in hz / 2..hz {
            let k = fog * (j - hz / 2) as f32 / hz as f32;
            for px in &mut f.px[(j * w) as usize..((j + 1) * w) as usize] {
                *px = px.mix(rim, k);
            }
        }
    }
    // Paint precipitation on the exterior plane, before glass frames and props.
    let weather = |f: &mut Scene| {
        for i in 0..(rain * 370.) as i32 {
            let u = (rnd(i, 5) * w as f32) as i32;
            let v = ((rnd(i, 8) * h as f32) as i32 + tick * 9) % h;
            for j in v..(v + 5).min(h) {
                let q = &mut f.px[(j * w + u) as usize];
                *q = q.mix(white, 0.26);
            }
        }
    };
    match place {
        Place::Bedroom => {
            weather(&mut f);
            // Listening loft with a round, recessed window and radio.
            let radius = (w * 35 / 100).min(h * 43 / 100);
            for j in 0..h {
                for i in 0..w {
                    let d = (((i - x).pow(2) + (j - h * 44 / 100).pow(2)) as f32).sqrt() as i32;
                    if d >= radius - 5 {
                        let col = match d - radius {
                            -5..=-4 => rim,
                            -3..=1 => ink,
                            2..=3 => wood,
                            _ => {
                                if (i + j / 3) % 16 == 0 {
                                    ink
                                } else {
                                    ink.mix(wood, 0.25 + rnd((i + j / 3) / 16, 9) * 0.19)
                                }
                            }
                        };
                        f.bar(i, j, 1, 1, col)
                    }
                }
            }
            for i in 0..3 {
                let top = h / 4 + i * 28;
                let end = x - radius - 7;
                if i == 1 {
                    continue;
                }
                f.bar(0, top, end, 4, ink);
                f.bar(0, top, end, 1, wood);
                for j in 0..end / 5 {
                    let z = 10 + (rnd(i, j) * 13.) as i32;
                    f.bar(j * 5, top - z, 4, z, wood.mix(accent, rnd(j, i) * 0.55));
                    f.bar(j * 5, top - z + 3, 4, 1, wood);
                }
            }
            f.bar(0, base, w, h, wood);
            for i in 0..(h - base + 4) / 5 {
                f.bar(0, base + i * 5, w, 1, ink);
                f.bar((rnd(i, 91) * w as f32) as i32, base + i * 5, 1, 5, ink)
            }
            let u = if left_pad > 0 { at(8) } else { w / 5 };
            targets.lamp = (2 * u, 2 * (h / 3 + 14));
            f.bar(u, 0, 2, h / 3, black);
            for i in 0..14 {
                f.bar(u - 6 - i, h / 3 + i, 14 + 2 * i, 1, ink)
            }
            f.oval(u, h / 3 + 14, 18, 3, gold.mix(white, lamp));
            f.glow(u, h / 3 + 16, 64, gold, lamp);
        }
        Place::Train => {
            // A continuous 128-second route. Distant ridge lines move at 3 and 6 px/s.
            let sill = h * 79 / 100;
            let travel = (tick as f32 * p.k(Knob::Speed) * 1.5) as i32;
            for layer in 0..2 {
                for i in 0..w {
                    let phase = (i + travel / (4 - layer * 2)).rem_euclid(384) as f32
                        * std::f32::consts::TAU
                        / 384.;
                    let v = hz - h / 8
                        + layer * h / 11
                        + (h as f32
                            * (0.075 * (phase * 2. + layer as f32).sin()
                                + 0.03 * (phase * 5. + seed as f32).cos()))
                            as i32;
                    f.bar(i, v, 1, h, rim.mix(ink, 0.38 + layer as f32 * 0.19));
                }
            }
            for j in 0..18 {
                let u = (j * 42 + (rnd(j, 2) * 19.) as i32 - travel).rem_euclid(768) - 40;
                let v = hz + 6;
                if j % 5 < 2 {
                    let col = mid.mix(ink, 0.44);
                    f.bar(u, v - 12, 23, 14, col);
                    f.bar(u + 4, v - 22, 3, 10, wood);
                    // Center the roof over the wall, with a one-pixel eave on each side.
                    for row in 0..9 {
                        let half_width = row * 12 / 8;
                        f.bar(
                            u + 11 - half_width,
                            v - 20 + row,
                            2 * half_width + 1,
                            1,
                            ink,
                        );
                    }
                    for i in 0..3 {
                        f.bar(u + i * 7 + 2, v - 9, 3, 5, gold)
                    }
                } else {
                    f.pine(u, v + 6, 21 + (rnd(j, 9) * 26.) as i32, ink.mix(mid, 0.32))
                }
            }
            for i in 0..w {
                let v = hz
                    + 6
                    + ((i + travel * 2) as f32 * std::f32::consts::TAU / 128.)
                        .sin()
                        .mul_add(3., 0.) as i32;
                f.bar(i, v, 1, h, wood);
                f.bar(i, v, 1, 2, rim.mix(wood, 0.6));
            }
            for i in 0..42 {
                let u = (i * 18 - travel * 2).rem_euclid(768) - 24;
                f.oval(u, hz + 19, 13, 5 + (rnd(i, 22) * 11.) as i32, ink)
            }
            for i in 0..3 {
                let u = (i * 256 - travel * 2).rem_euclid(768) - 14;
                f.bar(u, hz - 38, 3, 80, ink);
                f.bar(u - 7, hz - 35, 17, 2, ink)
            }
            for i in 0..w {
                let dx = (i + travel * 2) % 256 - 128;
                f.bar(i, hz - 26 - dx * dx / 1960, 1, 1, wood)
            }
            weather(&mut f);
            // Rounded rubber gasket and enamel trim.
            for j in 0..h {
                for i in 0..w {
                    let dx = (25 - i.min(w - 1 - i)).max(0);
                    let dy = (31 - j).max(j - sill + 13).max(0);
                    let d = dx * dx + dy * dy;
                    if d > 144 {
                        f.bar(
                            i,
                            j,
                            1,
                            1,
                            match d {
                                145..=225 => black,
                                226..=288 => c[5],
                                289..=324 => ink,
                                _ => wood,
                            },
                        )
                    }
                }
            }
            f.bar(0, sill + 5, w, 5, ink);
            f.bar(0, sill + 5, w, 1, rim);
            f.bar(0, 5, w, 3, ink);
            f.bar(0, 5, w, 1, c[2]);
            for u in [w / 5, w * 4 / 5] {
                f.bar(u - 2, 5, 5, 16, ink);
                f.oval(u, 23, 7, 7, black);
                f.oval(u, 23, 5, 5, c[5]);
                f.oval(u, 23, 4, 4, ink);
            }
            for side in [0, w] {
                for j in 0..h / 3 {
                    let width = w / 9 + (j / 3).min(9);
                    let u = if side == 0 { 0 } else { w - width };
                    f.bar(
                        u,
                        h - h / 3 + j,
                        width,
                        1,
                        if j < 12 { c[2].mix(wood, 0.5) } else { ink },
                    );
                    if j > 15 {
                        for k in (3..width).step_by(9) {
                            f.bar(u + k, h - h / 3 + j, 2, 1, wood)
                        }
                    }
                }
            }
            f.bar(at(16), sill + 16, span * 68 / 100, 6, ink);
            f.bar(at(16), sill + 15, span * 68 / 100, 2, c[5]);
        }
        Place::Rooftop => {
            let floor = h * 78 / 100;
            for i in (0..w).step_by(19) {
                f.bar(i, floor - 28, 2, 29, ink)
            }
            f.bar(0, floor - 29, w, 3, ink);
            f.bar(0, floor, w, h, wood);
            for i in 0..h - floor {
                if i % 8 == 0 {
                    f.bar(0, floor + i, w, 1, ink)
                }
            }
            for i in 0..w {
                let k = i as f32 / w as f32;
                let v = 5 + (h as f32 * 0.12 * (k * std::f32::consts::PI).sin()) as i32;
                f.bar(i, v, 1, 1, ink);
                if i % 19 == 8 {
                    f.bar(i, v, 1, 5, ink);
                    f.oval(i, v + 6, 2, 3, light);
                    {
                        f.glow(i, v + 6, 15, gold, lamp * 0.84)
                    }
                }
                if i % 19 == 16 {
                    for j in 0..6 {
                        f.bar(
                            i - 5 + j,
                            v + j,
                            11 - 2 * j,
                            1,
                            if i % 2 == 0 { accent } else { c[2] },
                        )
                    }
                }
            }
            let left = at(6);
            let right = at(56);
            for u in [left, right] {
                f.bar(u - 2, floor - 58, 5, 62, black);
                f.bar(u - 2, floor - 58, 1, 59, wood)
            }
            for i in left..=right {
                let k = (i - left) as f32 / (right - left) as f32;
                let curve = 4. * k * (1. - k);
                let v = floor - 50 + (curve * (29. + 1.8 * t.sin())) as i32;
                let d = (curve * 13.) as i32;
                f.bar(
                    i,
                    v,
                    1,
                    d + 1,
                    if !(0.12..=0.88).contains(&k) {
                        ink
                    } else if (i - left) % 12 < 4 {
                        white.mix(gold, 0.36)
                    } else {
                        accent
                    },
                );
                f.bar(i, v + d, 1, 2, ink);
                if i % 5 == 1 {
                    f.bar(i, v + d + 2, 1, 3, gold)
                }
            }
            let u = at(78);
            f.bar(u - 30, floor - 3, 61, 6, ink);
            for i in [-24, 21] {
                f.bar(u + i, floor, 4, 19, ink)
            }
        }
        _ => {
            let beach = place == Place::Beach;
            let base = h * 78 / 100;
            if beach {
                // Curved shoreline and a pair of swaying date palms.
                for i in 0..w {
                    let k = i as f32 / w as f32;
                    let v = base - h / 21 + ((k - 0.44).powi(2) * h as f32 * 0.19) as i32;
                    f.bar(i, v, 1, h, gold.mix(wood, 0.67 + night * 0.22));
                    f.bar(
                        i,
                        v + ((k * 18. + t).sin() * 2.) as i32,
                        1,
                        2,
                        white.mix(mid, 0.3),
                    );
                }
                for (u, sign, height) in
                    [(w / 12, 1, h * 45 / 100), (w * 94 / 100, -1, h * 52 / 100)]
                {
                    let ground = base + if sign == 1 { 8 } else { h / 8 };
                    for j in 0..height {
                        let x = u + sign * 24 * j * j / (height * height);
                        f.bar(x, ground - j, 8 - 4 * j / height, 1, ink);
                        if j % 6 == 0 {
                            f.bar(x, ground - j, 4, 1, wood)
                        }
                    }
                    for (dx, dy) in [
                        (-32, 14),
                        (-35, -5),
                        (-21, -18),
                        (-9, -25),
                        (14, -19),
                        (30, -10),
                        (34, 9),
                        (20, 21),
                    ] {
                        for j in 0..32 {
                            let x = u + 24 * sign + dx * j / 32;
                            let v = ground - height + dy * j / 32 - j * (32 - j) / 22
                                + (t.sin() * j as f32 / 17.) as i32;
                            f.bar(x, v, 2, 2, ink);
                            if j % 3 != 0 {
                                f.bar(x, v + 1, 2, 2 + (32 - j) / 6, ink)
                            }
                        }
                    }
                }
                let u = at(50);
                f.bar(u, hz - 14, 1, 16, wood);
                for j in 1..14 {
                    f.bar(u - j / 2, hz - 14 + j, j / 2, 1, white)
                }
                f.bar(u - 9, hz + 1, 16, 2, ink);
            } else {
                f.bar(0, hz, w, h, ink.mix(c[1], 0.14));
                for layer in 0..2 {
                    for j in 0..32 {
                        let u = (rnd(j, layer) * w as f32) as i32;
                        let v = hz + layer * h / 10 + (rnd(j, 9) * 12.) as i32;
                        let size = h / 4 + (rnd(j, layer + 7) * h as f32 * 0.48) as i32;
                        if (u - x).abs() > r + 8 {
                            f.pine(u, v, size, ink.mix(mid, 0.27 - layer as f32 * 0.22))
                        }
                    }
                }
                for i in 0..170 {
                    let u = (rnd(i, 6) * w as f32) as i32;
                    let v = hz + (rnd(i, 7) * (h - hz) as f32) as i32;
                    f.bar(u, v, 3 + i % 7, 1, wood)
                }
                let u = at(30);
                let size = (w.min(h) / 4).min(span / 5);
                for j in 0..size {
                    let d = j * 4 / 5;
                    f.bar(
                        u - d,
                        base - size + j,
                        d * 2 + size,
                        1,
                        gold.mix(wood, 0.56),
                    );
                    f.bar(u - d, base - size + j, 2 * d, 1, gold);
                    f.bar(u - d / 2, base - size + j, d, 1, ink);
                    f.bar(u + d, base - size + j, 2, 1, accent);
                    f.bar(u - d, base - size + j, 2, 1, white);
                }
                f.bar(u - size * 4 / 5, base, size * 13 / 5, 3, black);
                for u in [4, w - 8] {
                    f.bar(u, 0, 9, h, black);
                    f.pine(u, h + 13, h.min(w * 2 / 3), black)
                }
                for i in 0..(p.k(Knob::Critters) * 32.) as i32 {
                    let u = (rnd(i, 3) * w as f32) as i32;
                    let v = (rnd(i, 5) * h as f32 * 0.53) as i32
                        + (t + i as f32).sin().mul_add(3., 15.) as i32;
                    f.glow(u, v, 7, gold, 0.55);
                    f.bar(u, v, 1, 2, white)
                }
            }
            if !beach {
                let u = at(68);
                let v = h * 88 / 100;
                targets.lamp = (2 * u, 2 * v - 16);
                f.oval(u, v, 27, 6, ink);
                for i in -16i32..=16 {
                    for sign in [-1, 1] {
                        f.bar(u + i, v + i * sign / 4, 1, 4, wood)
                    }
                }
                {
                    let heat = 0.71 + 0.07 * (t * 5.).sin();
                    f.glow(u, v - 5, 68, gold, lamp * heat);
                    for i in -2i32..=2 {
                        let height =
                            23 - i.abs() * 5 + ((t * 6. + i as f32 * 4.).sin() * 4.) as i32;
                        for j in 0..height {
                            let d = 5 - j * 5 / height;
                            let dx = (j as f32 * 0.23 + t * 4.).sin() * j as f32 * 0.19;
                            f.bar(
                                u + i * 4 - d + dx as i32,
                                v - j,
                                d * 2 + 1,
                                1,
                                if j < height / 3 {
                                    white
                                } else if j < height * 2 / 3 {
                                    gold
                                } else {
                                    Rgb::hex(0xff673a)
                                },
                            );
                        }
                    }
                    for i in 0..9 {
                        let j = (tick / 2 + 13 * i) % 43;
                        let dx = (rnd(i, 4) * 22.) as i32 - 11;
                        f.bar(u + dx + j / 5, v - j - 6, 1, 2, gold)
                    }
                }
            }
        }
    }
    if !place.indoor() {
        weather(&mut f);
    }

    detail(&mut f, p, mood, &mut targets, t, (base, left_pad), accent);
    out.clear();
    out.reserve(f.px.len() * 4);
    for Rgb(r, g, b) in f.px {
        out.extend_from_slice(&[r, g, b, 255]);
    }
    targets
}

fn detail(
    f: &mut Scene,
    p: &Params,
    mood: Mood,
    targets: &mut Targets,
    t: f32,
    (base, pad): (i32, i32),
    accent: Rgb,
) {
    let (w, h) = (f.w, f.h);
    let span = w - pad;
    let at = |percent: i32| 2 * (pad + span * percent / 100);
    let place = p.place;
    let seed = seed32(p.seed).rem_euclid(1 << 24);
    let rnd = |i, j| hash(&[i, j, seed]);
    let c = colours(mood);
    let lamp = 0.28 + 0.72 * p.k(Knob::Lamp);
    let hz = h * 63 / 100;
    let black = Rgb::hex(0x100e20);
    let ink = black.mix(c[4], 0.35);
    let wood = ink.mix(c[5], 0.65);
    let gold = Rgb::hex(0xff9a53).mix(c[6], 0.32);
    let white = Rgb::hex(0xfff3cf);
    let light = wood.mix(white, lamp);
    let mid = c[1].mix(accent, 0.21);
    let rim = c[3].mix(accent, 0.56);

    // Keep the original composition grid for motion. Work in half-size pixels
    // for surface grain, thin edges, fabric, vegetation and foreground objects.
    let coarse = std::mem::take(&mut f.px);
    f.w *= 2;
    f.h *= 2;
    for row in coarse.chunks(w as usize) {
        for _ in 0..2 {
            for &p in row {
                f.px.extend_from_slice(&[p, p])
            }
        }
    }
    let (ww, hh) = (2 * w, 2 * h);
    let green = Rgb::hex(0x497b64).mix(mid, 0.28);
    let leaf = green.mix(gold, 0.43);
    let shade = green.mix(ink, 0.65);
    let mut plant = |f: &mut Scene, u: i32, v: i32| {
        targets.plant = (u, v - 18);
        let size = 24 + (p.k(Knob::Plant) * 7.) as i32 + if p.perk { 3 } else { 0 };
        f.oval(u, v, 17, 3, black);
        for i in 0..13 {
            let dx = (hash(&[i, 307]) * size as f32 * 1.6) as i32 - size * 4 / 5;
            let len = size / 2 + (hash(&[i, 411]) * size as f32 * 0.85) as i32;
            for j in 0..len {
                let a = u + dx * j * j / (len * len);
                let b =
                    v - if matches!(place, Place::Beach | Place::Forest) {
                        2
                    } else {
                        12
                    } - j;
                let d = (j.min(len - j) / 3).min(5);
                f.bar(
                    a - d,
                    b,
                    2 * d + 1,
                    1,
                    if i % 3 == 0 { shade } else { green },
                );
                f.bar(a - d, b, d, 1, if i % 3 == 0 { green } else { leaf });
            }
        }
        if matches!(place, Place::Beach | Place::Forest) {
            f.oval(u, v, 14, 3, shade);
            return;
        }
        for j in 0..18 {
            let d = 13 - j / 5;
            f.bar(u - d, v - 18 + j, 2 * d, 1, wood.mix(accent, 0.44));
            f.bar(u + d / 3, v - 18 + j, d * 2 / 3, 1, wood)
        }
        f.bar(u - 15, v - 21, 30, 5, accent.mix(wood, 0.37));
        f.bar(u - 15, v - 21, 30, 1, gold);
    };
    let mut mug = |f: &mut Scene, x: i32, y: i32| {
        targets.mug = (x, y - 10);
        f.oval(x, y, 15, 3, black);
        f.oval(x + 11, y - 11, 6, 7, white);
        f.oval(x + 11, y - 11, 4, 5, wood);
        f.bar(x - 10, y - 19, 21, 19, white);
        f.bar(x + 5, y - 18, 6, 18, gold);
        f.bar(x - 10, y - 7, 21, 3, accent);
        f.oval(x, y - 19, 10, 3, white);
        f.oval(x, y - 19, 8, 2, ink);
        for k in 0..2 {
            for j in 0..17 {
                let u = x - 4 + 7 * k + (2.6 * (t * 2. + j as f32 * 0.37 + k as f32).sin()) as i32;
                let idx = ((y - 24 - j) * ww + u) as usize;
                f.px[idx] = f.px[idx].mix(white, (0.63 - j as f32 / 30.) * p.k(Knob::Steam));
            }
        }
    };
    let mut radio = |f: &mut Scene, x: i32, y: i32| {
        targets.radio = (x, y - 16);
        let playing = p.music;
        radio::draw(f, x, y, p, t);
        if playing && place != Place::Forest {
            f.glow(x + 9, y - 14, 32, gold, lamp * 0.16)
        }
    };
    let mut lantern = |f: &mut Scene, u: i32, v: i32| {
        targets.lamp = (u, v - 14);
        f.oval(u, v, 15, 3, black);
        f.oval(u, v - 27, 7, 9, ink);
        f.oval(u, v - 27, 5, 7, wood);
        f.bar(u - 10, v - 26, 21, 26, black);
        f.bar(u - 7, v - 22, 15, 17, wood.mix(gold, lamp));
        f.bar(u - 3, v - 18, 7, 13, light);
        f.bar(u - 12, v - 26, 25, 3, wood);
        f.bar(u - 11, v - 27, 22, 1, gold);
        f.bar(u - 12, v - 4, 25, 4, wood);
        f.glow(u, v - 13, 60, gold, lamp * 0.58);
    };
    if place == Place::Bedroom || place == Place::Rooftop {
        let deck = 2 * base;
        for y in deck..hh {
            for x in 0..ww {
                let q = &mut f.px[(y * ww + x) as usize];
                if *q != ink && *q != black {
                    let grain = rnd((x + y / 4) / 31, y);
                    *q = q.mix(black, 0.13 + grain * 0.19 + (y - deck) as f32 / 360.);
                    if grain > 0.94 {
                        *q = q.mix(rim, 0.11)
                    }
                }
            }
        }
        if place == Place::Bedroom {
            // Trailing pothos around the curved window, with separate leaf faces.
            for i in 0..9 {
                let u = ww - 9 - i * 9;
                let len = 28 + (rnd(i, 14) * 88.) as i32;
                for j in 0..len {
                    let x = u + (4. * (j as f32 * 0.11 + t * 0.24 + i as f32).sin()) as i32;
                    f.bar(x, j, 1, 1, shade);
                    if j % 12 == 5 {
                        let dir = if j % 24 == 5 { 1 } else { -1 };
                        for k in 0..13 {
                            let d = k.min(12 - k).min(4);
                            f.bar(x + dir * k / 2 - d, j + k, d * 2 + 1, 1, shade);
                            f.bar(x + dir * k / 2 - d, j + k, d, 1, green);
                        }
                    }
                }
            }
            f.glow(ww / 5, deck, 116, gold, lamp * 0.23);
        } else {
            let u = at(78);
            f.bar(u - 60, deck - 6, 122, 2, gold.mix(wood, 0.44));
            for i in [-47, 41] {
                f.bar(u + i, deck - 1, 2, 35, wood)
            }
            if span >= 240 {
                plant(f, ww - 34, deck + 9);
            } else {
                plant(f, at(7), deck + 8);
            }
            lantern(f, u + 43, deck - 6);
            mug(f, u - 48, deck - 6);
            // Pillow, tassels and seam follow the hammock's sway.
            let start = at(6);
            let span = at(56) - at(6);
            for i in 0..span {
                let k = i as f32 / span as f32;
                let v = deck - 100 + (4. * k * (1. - k) * (58. + 3.6 * t.sin())) as i32;
                f.bar(start + i, v, 1, 2, gold);
                if (0.18..0.4).contains(&k) {
                    let d = ((k - 0.18).min(0.4 - k) * 160.) as i32;
                    f.bar(start + i, v - d, 1, d, green);
                    f.bar(start + i, v - d, 1, 2, leaf);
                }
            }
            f.glow(u + 42, deck + 12, 68, gold, lamp * 0.26);
        }
    }
    if place == Place::Train {
        let sill = 2 * (h * 79 / 100);
        // Reflections remain fixed to the glass while the scenery passes.
        for y in 41..sill - 10 {
            for x in 38..ww - 38 {
                let stripe = x + y / 2;
                if (ww / 3..ww / 3 + 22).contains(&stripe)
                    || (ww / 3 + 32..ww / 3 + 38).contains(&stripe)
                {
                    let q = &mut f.px[(y * ww + x) as usize];
                    *q = q.mix(white, 0.063);
                }
            }
        }
        for side in [0, 1] {
            let x = if side == 0 { 6 } else { ww - 2 * (w / 9) - 5 };
            let v = 2 * (h - h / 3);
            for j in (v + 32..hh).step_by(9) {
                for i in (0..2 * w / 9).step_by(9) {
                    f.bar(x + i, j, 3, 1, wood);
                    f.bar(x + i + 1, j - 1, 1, 3, wood);
                }
            }
            f.bar(x, v + 4, 2 * w / 9, 2, c[2]);
            f.bar(x, v + 19, 2 * w / 9, 1, wood);
        }
        f.bar(at(16), sill + 31, 2 * span * 68 / 100, 2, rim);
        for i in [at(33), at(67)] {
            f.bar(i, sill + 44, 7, hh, ink);
            f.bar(i, sill + 44, 1, hh, c[5])
        }
    }
    if matches!(place, Place::Beach | Place::Forest) {
        let u = at(68);
        let v = 2 * (h * 88 / 100);
        if place == Place::Beach {
            for i in 0..ww {
                let k = i as f32 / ww as f32;
                let shore = 2 * (base - h / 21 + ((k - 0.44).powi(2) * h as f32 * 0.19) as i32);
                let edge = shore + (4. * (k * 18. + t).sin()) as i32;
                for j in 0..7 {
                    if rnd(i / 4, j) > 0.42 {
                        f.bar(i, edge + j, 1, 1, rim.mix(white, 0.42));
                    }
                }
                for j in shore + 8..hh {
                    let d = rnd(i / 3, j);
                    if d > 0.975 && ((i - u).abs() > 54 || (j - v).abs() > 15) {
                        f.bar(
                            i,
                            j,
                            1,
                            1,
                            if d > 0.98 { wood } else { gold.mix(wood, 0.44) },
                        );
                    }
                }
            }
            for j in 0..100 {
                let y = 2 * hz + 2 + (rnd(j, 2) * h as f32 * 0.13) as i32;
                let x = (rnd(j, 34) * ww as f32 + 4. * (t + j as f32).sin()) as i32;
                if x > ww / 5 && x < ww * 4 / 5 {
                    f.bar(
                        x,
                        y,
                        3 + j % 15,
                        1,
                        if (x - ww / 3).abs() < 45 {
                            white.mix(gold, 0.34)
                        } else {
                            mid.mix(rim, 0.3)
                        },
                    )
                }
            }
            // Frayed striped beach blanket.
            for j in 0..33 {
                let x = at(25) - j;
                let y = hh - 40 + j;
                let width = 2 * span / 5 + j;
                f.bar(
                    x,
                    y,
                    width,
                    1,
                    if j % 10 < 3 {
                        white.mix(gold, 0.36)
                    } else {
                        accent.mix(wood, 0.49)
                    },
                );
                if j % 3 == 0 {
                    f.bar(x - 6, y, 6, 1, white);
                    f.bar(x + width, y, 6, 1, white)
                }
            }
        } else {
            let x = at(30);
            let y = 2 * base;
            let size = 2 * (w.min(h) / 4).min(span / 5);
            for j in 0..size {
                let dx = j * 4 / 5;
                let q = gold.mix(wood, 0.56);
                for i in 3..size {
                    let fold = (i + j / 6) % 18;
                    let cloth = q.mix(black, 0.12 + 0.22 * fold as f32 / 18.);
                    f.bar(x + dx + i, y - size + j, 1, 1, cloth);
                }
                f.bar(x + dx + size - 2, y - size + j, 2, 1, gold);
                f.bar(x - dx / 2, y - size + j, 1, 1, accent);
                if j % 6 < 3 {
                    f.bar(x + dx + 4, y - size + j, 1, 1, gold)
                }
            }
            for j in 0..size + 9 {
                f.bar(x - j, y - size + j, 1, 1, rim);
                f.bar(x + size + j, y - size + j, 1, 1, rim)
            }
            f.bar(x, y - size, size, 2, white);
            f.oval(x, y - 5, size / 5, 4, wood);

            // Ferns and grasses along the clearing.
            for i in 0..42 {
                let x = (rnd(i, 107) * ww as f32) as i32;
                let y = hh - (rnd(i, 83) * hh as f32 * 0.08) as i32;
                if (x - u).abs() < 72 {
                    continue;
                }
                for k in -3i32..=3 {
                    let len = 5 + (rnd(i, k) * 19.) as i32;
                    for j in 0..len {
                        let a = x + k * j / 4;
                        f.bar(a, y - j, 2, 1, if k % 2 == 0 { shade } else { green });
                        if j % 4 == 0 {
                            f.bar(a - 3, y - j, 7, 1, shade)
                        }
                    }
                }
            }
        }
        if place == Place::Forest {
            for i in 0..15 {
                let angle = i as f32 * std::f32::consts::TAU / 15.;
                let x = u + (angle.cos() * 49.) as i32;
                let y = v + (angle.sin() * 12.) as i32;
                if y < v && (x - u).abs() < 34 {
                    continue;
                }
                let r = 7 + i % 5;
                f.oval(x, y, r, 5, black);
                f.oval(x, y - 2, r - 1, 4, wood);
                f.oval(x + (u - x) / 12, y - 4, r - 3, 2, wood.mix(gold, 0.49));
            }
            {
                f.glow(u, v - 8, 110, gold, lamp * (0.32 + 0.04 * (t * 5.).sin()));
            }
        }
    }
    // A few foreground silhouettes break up the large flat regions.
    if place == Place::Train {
        let bottom = 2 * (h * 79 / 100);
        let u = at(50);
        for i in 0..5 {
            let x = u - 21 + i * 10;
            f.bar(x, bottom + 50, 6, 2, c[5]);
        }
        // A route diagram etched into the enamel below the window.
        f.bar(u - 41, bottom + 48, 82, 12, ink);
        f.bar(u - 36, bottom + 53, 72, 1, c[2]);
        for i in 0..7 {
            f.oval(
                u - 36 + i * 12,
                bottom + 53,
                2,
                2,
                if i == 3 { gold } else { c[2] },
            );
        }
    }
    if place == Place::Forest {
        // Framing boughs, needles and suspended cones.
        for side in [0, 1] {
            for i in 0..11 {
                let u = if side == 0 { 7 } else { ww - 10 };
                let sign = 1 - 2 * side;
                let top = (rnd(i, side) * hh as f32 * 0.53) as i32;
                let len = (rnd(i, side + 20) * ww as f32 * 0.17) as i32 + 17;
                for j in 0..len {
                    let v = top - j / 4 + j * j / (len * 6);
                    let x = u + j * sign;
                    f.bar(x, v, 2, 2 + (len - j) / 18, black);
                    if j % 5 == 0 {
                        for k in 0..(len - j) / 6 + 3 {
                            f.bar(x + sign * k, v + k, 2, 4, black);
                            f.bar(x + sign * k, v - k / 2, 2, 3, ink);
                        }
                    }
                }
            }
        }
    }
    match place {
        Place::Bedroom => {
            let x = at(60);
            let tabletop = 2 * base + 5;
            radio(f, x, tabletop);
            mug(f, x - 60, tabletop);
            plant(f, x + 61, tabletop);
        }
        Place::Train => {
            let sill = 2 * (h * 79 / 100);
            let center = at(50);
            if span >= 300 {
                for i in 0..3 {
                    let x = center - 108 + i * 3;
                    let y = sill + 22 - i * 6;
                    f.bar(x, y, 55, 6, [accent, green, wood][i as usize]);
                    f.bar(x + 5, y + 1, 48, 3, white.mix(gold, 0.3));
                }
            }
            radio(f, center - 14, sill + 30);
            mug(f, center + 33, sill + 30);
            plant(f, at(74), sill + 30);
            // Pleated shade, brass stem and a pool of light on the table.
            let x = at(26);
            let y = sill + 29;
            targets.lamp = (x, y - 44);
            f.oval(x, y, 18, 3, black);
            f.oval(x, y - 3, 14, 3, wood);
            f.bar(x - 3, y - 38, 6, 34, ink);
            f.bar(x - 2, y - 38, 2, 34, gold.mix(wood, 0.4));
            let power = lamp;
            for j in 0..23 {
                let d = 14 + j / 3;
                for i in -d..=d {
                    let k = (i as f32 / d as f32).abs();
                    let fold = if (i * 14 / d) % 3 == 0 { 0.16 } else { 0. };
                    f.bar(
                        x + i,
                        y - 58 + j,
                        1,
                        1,
                        wood.mix(gold, 0.16 + power * (0.83 - k * 0.32 - fold)),
                    );
                }
            }
            f.oval(x, y - 35, 21, 3, wood.mix(white, power));
            f.glow(x, y - 32, 68, gold, power * 0.52);
            f.glow(x, y, 41, gold, power * 0.32);
        }
        Place::Rooftop => radio(f, at(78), 2 * base - 6),
        Place::Beach => {
            // The radio sits at the towel's edge, with tea closer to the water.
            let x = at(32);
            radio(f, x, hh - 26);
            mug(f, x + 51, hh - 18);
            let u = at(68);
            lantern(f, u, hh - 44);
            f.glow(u, hh - 41, 74, gold, lamp * 0.46);
            // Rooted in sand beside the towel’s slanted fringe.
            plant(f, at(25) - 43, hh - 24);
        }
        _ => {
            // Scatter the gear in the clearing between the tent and the fire.
            let x = at(30);
            let y = hh - 31;
            f.oval(x, y + 3, 36, 6, shade);
            radio(f, x, y);
            mug(f, x + 49, y + 12);
            plant(f, x - 55, hh - 15);

            for i in 0..5 {
                let u = x - 45 + i * 7;
                let v = hh - 12 - (rnd(i, 9) * 11.) as i32;
                f.bar(u, v, 3, 8, white.mix(wood, 0.6));
                f.oval(u + 1, v, 5, 3, accent.mix(wood, 0.25));
                f.bar(u - 1, v - 1, 2, 1, white);
            }
            {
                f.glow(x + 52, y, 84, gold, lamp * 0.19);
            }
        }
    }
    // Gentle edge falloff leaves the centre open.
    for j in 0..hh {
        for i in 0..ww {
            let dx = (i - w) as f32 / w as f32;
            let dy = (j - h) as f32 / h as f32;
            let d = dx * dx + dy * dy;
            let q = &mut f.px[(j * ww + i) as usize];
            *q = q.mix(black, 0.092 * d * d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage::layout::{TAP_HISS, TAP_ROOM};

    #[test]
    fn props_stay_visible_and_tappable() {
        let mut pixels = Vec::new();
        for place in Place::ALL {
            let p = crate::stage::tests::params(place, View::ALL[0]);
            for (w, h, panel) in [
                (180, 400, 0),
                (180, 180, 0),
                (320, 180, 120),
                (408, 407, 258),
            ] {
                let t = render(&p, Mood::Focus, 80, (w, h), panel, &mut pixels);
                assert_eq!(pixels.len(), w * h * 16);
                for ((x, y), action) in [
                    (t.radio, TAP_HISS),
                    (t.mug, TAP_ROOM),
                    (t.plant, TAP_ROOM),
                    (t.lamp, TAP_ROOM),
                ] {
                    assert!(
                        x >= panel as i32 * 2 && x < t.w && y > 0 && y < t.h,
                        "{place:?} {w} {x} {y}"
                    );
                    assert_eq!(t.hit(x, y), Some(action), "{place:?} {w} {x} {y}");
                }
            }
        }
    }
}
