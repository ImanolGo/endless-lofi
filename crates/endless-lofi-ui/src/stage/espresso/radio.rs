// One 64 px master per receiver. All cases rest on row 48.
use super::*;
const CLEAR: Rgb = Rgb(1, 2, 3);
// The compact versions have hand-placed features. In particular, never
// resample the periodic speaker grille or the one-pixel meter frame.
fn sprite(station: f32, t: f32, playing: bool, energy: f32, size: i32) -> Scene {
    let mut f = Scene {
        w: size,
        h: size,
        px: vec![CLEAR; (size * size) as usize],
    };
    let [body, trim, slat, signal, needle] =
        [0x502f25, 0xd39863, 0xa46c46, 0xffb958, 0xff6742].map(Rgb::hex);
    let glass = Rgb::hex(0x16141b);
    let light = if playing {
        signal
    } else {
        glass.mix(trim, 0.42)
    };
    let tick = glass.mix(light, 0.62);
    let drift = if playing {
        (t * 0.91).sin() * 0.13 + (t * 0.42).sin() * 0.035
    } else {
        0.
    };
    let tuning = 0.18 + 0.64 * station + drift;
    // Case, grille, tuner and meter dimensions on each native grid.
    let (
        left,
        top,
        bottom,
        bevel,
        first,
        count,
        step,
        thick,
        right,
        width,
        dial_y,
        meter_y,
        meter_h,
        bars,
    ) = match size {
        32 => (1, 8, 24, 1, 4, 3, 3, 2, 14, 15, 11, 15, 7, 4),
        40 => (1, 10, 30, 1, 5, 4, 3, 2, 18, 18, 14, 19, 8, 5),
        _ => (2, 16, 48, 2, 8, 4, 5, 3, 29, 29, 22, 30, 13, 6),
    };
    for i in [left + step, size - left - 3 * step] {
        f.bar(i, bottom - bevel, step * 2, bevel, glass)
    }
    for i in [first, first + step + thick] {
        f.bar(i, top - bevel, step, bevel, trim)
    }
    for y in top..bottom - bevel {
        let cut = (bevel - (y - top).min(bottom - bevel - y - 1)).max(0);
        f.bar(
            left + cut,
            y,
            size - 2 * (left + cut),
            1,
            if y == top { trim } else { body },
        );
    }
    let face_y = dial_y - bevel;
    f.bar(
        first - bevel,
        face_y,
        right + width - first + 2 * bevel,
        meter_y + meter_h - face_y + bevel,
        glass,
    );
    for i in 0..count {
        f.bar(
            first + i * step,
            dial_y,
            thick,
            meter_y + meter_h - dial_y,
            slat,
        )
    }
    let track_y = meter_y - 2 * bevel;
    f.bar(right + 1, track_y, width - 2, 1, tick);
    if size == 64 {
        for i in [3, 14, 25] {
            f.bar(right + i, track_y - 2, 1, 2, tick)
        }
    }
    let x = right + 1 + (tuning * (width - 2 - bevel) as f32).round() as i32;
    f.bar(
        x,
        dial_y - bevel,
        bevel,
        track_y - dial_y + bevel + 1,
        if playing { needle } else { tick },
    );
    if playing {
        f.bar(x, track_y - 1, bevel, 2, Rgb::hex(0xffedc5))
    }
    // A continuous bezel, a one-pixel gutter and equal-width bars.
    f.bar(right, meter_y, width, meter_h, trim);
    f.bar(right + 1, meter_y + 1, width - 2, meter_h - 2, glass);
    if playing {
        let stride = if size == 64 { 4 } else { 3 };
        let bar_w = if size == 64 { 3 } else { 2 };
        let pad = (width - (bars - 1) * stride - bar_w) / 2;
        for i in 0..bars {
            let phase = (i as f32 * 1.72 + t * (4. + i as f32 * 0.36)).sin() * 0.5 + 0.5;
            let len = 1 + (energy * phase * (meter_h - 5) as f32).round() as i32;
            f.bar(
                right + pad + i * stride,
                meter_y + meter_h - 2 - len,
                bar_w,
                len,
                light,
            );
        }
    }
    f
}
pub(super) fn draw(f: &mut Scene, x: i32, y: i32, p: &Params, t: f32) {
    let face = sprite(p.station, t, p.music, p.energy, 64);
    f.oval(x, y, 31, 3, Rgb::hex(0x100e20));
    let camp = p.place == Place::Forest;
    for (i, &p) in face.px.iter().enumerate() {
        if p != CLEAR {
            f.bar(
                x - 32 + (i % 64) as i32,
                y - 48 + (i / 64) as i32,
                1,
                1,
                if camp {
                    p.mix(Rgb::hex(0x221928), 0.22)
                } else {
                    p
                },
            );
        }
    }
}
/// Static Focus station for the app icon. Small sizes have their own grille.
pub fn icon(size: usize) -> Vec<u8> {
    assert!(matches!(size, 32 | 40 | 64));
    let face = sprite(0.5, 1., true, 1., size as i32);
    face.px
        .into_iter()
        .flat_map(|p| [p.0, p.1, p.2, if p == CLEAR { 0 } else { 255 }])
        .collect()
}
