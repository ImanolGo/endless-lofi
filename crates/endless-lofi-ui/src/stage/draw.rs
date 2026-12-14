//! Drawing into an indexed frame, clipped: points, rectangles, lines,
//! discs, and ordered dithering for soft edges.

use crate::pixels::Frame;

/// A 4 × 4 Bayer matrix, as thresholds in 0..1.
const BAYER: [f32; 16] = {
    let m = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    let mut out = [0.0; 16];
    let mut i = 0;
    while i < 16 {
        out[i] = (m[i] as f32 + 0.5) / 16.0;
        i += 1;
    }
    out
};

pub fn bayer(x: i32, y: i32) -> f32 {
    BAYER[((y & 3) * 4 + (x & 3)) as usize]
}

pub fn set(f: &mut Frame, x: i32, y: i32, c: u8) {
    if x >= 0 && y >= 0 && (x as usize) < f.w && (y as usize) < f.h {
        f.px[y as usize * f.w + x as usize] = c;
    }
}

/// `set` at the nearest pixel.
pub fn setf(f: &mut Frame, x: f32, y: f32, c: u8) {
    set(f, x.round() as i32, y.round() as i32, c);
}

pub fn get(f: &Frame, x: i32, y: i32) -> u8 {
    if x >= 0 && y >= 0 && (x as usize) < f.w && (y as usize) < f.h {
        f.px[y as usize * f.w + x as usize]
    } else {
        0
    }
}

/// `set` where `a` (0..1) beats the dither threshold: a pattern `a` full.
pub fn dither(f: &mut Frame, x: f32, y: f32, c: u8, a: f32) {
    let (x, y) = (x.round() as i32, y.round() as i32);
    if a > bayer(x, y) {
        set(f, x, y, c);
    }
}

pub fn rect(f: &mut Frame, x: i32, y: i32, w: i32, h: i32, c: u8) {
    let (x0, x1) = (x.clamp(0, f.w as i32), (x + w).clamp(0, f.w as i32));
    let (y0, y1) = (y.clamp(0, f.h as i32), (y + h).clamp(0, f.h as i32));
    for row in y0..y1 {
        let r = row as usize * f.w;
        f.px[r + x0 as usize..r + x1.max(x0) as usize].fill(c);
    }
}

/// A column from `y0` to `y1`, both included.
pub fn vline(f: &mut Frame, x: i32, y0: i32, y1: i32, c: u8) {
    if x < 0 || x >= f.w as i32 {
        return;
    }
    for y in y0.max(0)..=y1.min(f.h as i32 - 1) {
        f.px[y as usize * f.w + x as usize] = c;
    }
}

pub fn line(f: &mut Frame, x0: f32, y0: f32, x1: f32, y1: f32, c: u8) {
    let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1.0) as i32;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        setf(f, x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, c);
    }
}

pub fn disc(f: &mut Frame, cx: i32, cy: i32, r: i32, c: u8) {
    let lim = (r * r) as f32 + r as f32 * 0.6;
    for dy in -r..=r {
        for dx in -r..=r {
            if ((dx * dx + dy * dy) as f32) <= lim {
                set(f, cx + dx, cy + dy, c);
            }
        }
    }
}
