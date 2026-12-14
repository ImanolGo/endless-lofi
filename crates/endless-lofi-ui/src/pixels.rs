//! The renderer for scenes (docs/PLAN2.md U1): a small indexed framebuffer
//! (320 × 180, a palette of up to 256 colours), drawn by whole-pixel copies
//! of strips made once per seed, and coloured at the end through a palette.
//! Mood and time of day are palettes, not redraws; a palette can cycle a
//! range of its colours for flicker and glints. No browser types: scenes
//! are tested natively (`Frame::hash`), and a platform only has to show
//! the RGBA bytes (`Host::present`).

/// Frame size in pixels: 16:9 on a landscape screen, 9:16 on a portrait
/// one (the same scene, cropped taller), scaled up by a whole number of
/// device pixels.
pub const W: usize = 320;
pub const H: usize = 180;
/// The longest side a frame gets (`Frame::for_screen`).
pub const MAX_SIDE: usize = 400;
/// Colours in a palette. Index 0 in a strip is transparent.
pub const COLOURS: usize = 256;
/// Frames per second of scene time.
pub const FPS: f64 = 12.0;

/// A colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// From `0xRRGGBB`.
    pub const fn hex(c: u32) -> Rgb {
        Rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
    }

    /// The colour `t` (0..1) of the way to `other`.
    pub fn mix(self, other: Rgb, t: f32) -> Rgb {
        let t = t.clamp(0.0, 1.0);
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Rgb(m(self.0, other.0), m(self.1, other.1), m(self.2, other.2))
    }
}

/// Up to 256 colours, by index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette(pub [Rgb; COLOURS]);

impl Palette {
    /// The palette with entries `lo..hi` rotated by `by` places: index `i`
    /// in that range shows the colour that was at `lo + (i - lo + by) % n`.
    /// A frame drawn once flickers or glints as `by` counts up.
    pub fn cycled(&self, lo: usize, hi: usize, by: usize) -> Palette {
        let mut out = *self;
        let n = hi.saturating_sub(lo);
        if n > 1 && hi <= COLOURS {
            for i in 0..n {
                out.0[lo + i] = self.0[lo + (i + by) % n];
            }
        }
        out
    }
}

/// A layer drawn once (per seed), copied into frames at whole-pixel
/// offsets. Index 0 is transparent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Strip {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Strip {
    pub fn new(w: usize, h: usize) -> Strip {
        Strip {
            w,
            h,
            px: vec![0; w * h],
        }
    }

    /// Fill a rectangle, clipped to the strip.
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        let (x0, x1) = (
            x.clamp(0, self.w as i32) as usize,
            (x + w).clamp(0, self.w as i32) as usize,
        );
        let (y0, y1) = (
            y.clamp(0, self.h as i32) as usize,
            (y + h).clamp(0, self.h as i32) as usize,
        );
        for row in y0..y1 {
            self.px[row * self.w + x0..row * self.w + x1.max(x0)].fill(c);
        }
    }

    pub fn set(&mut self, x: i32, y: i32, c: u8) {
        if (0..self.w as i32).contains(&x) && (0..self.h as i32).contains(&y) {
            self.px[y as usize * self.w + x as usize] = c;
        }
    }
}

/// A frame of indices into a palette.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Default for Frame {
    /// A landscape frame.
    fn default() -> Self {
        Frame::new(W, H)
    }
}

impl Frame {
    pub fn new(w: usize, h: usize) -> Frame {
        Frame {
            w,
            h,
            px: vec![0; w * h],
        }
    }

    /// A frame the shape of a `width` × `height` area: its short side `H`
    /// pixels, its long side to match, at most `MAX_SIDE` (wider areas are
    /// cropped). A 16:9 screen gets `W` × `H`.
    pub fn for_screen(width: f64, height: f64) -> Frame {
        let long = |a: f64, b: f64| {
            let r = if b > 0.0 { a / b } else { 1.0 };
            ((H as f64 * r).round() as usize).clamp(H, MAX_SIDE)
        };
        if height > width {
            Frame::new(H, long(height, width))
        } else {
            Frame::new(long(width, height), H)
        }
    }

    pub fn clear(&mut self, c: u8) {
        self.px.fill(c);
    }

    /// Fill rows `y0..y1` with one colour (bands of sky).
    pub fn rows(&mut self, y0: usize, y1: usize, c: u8) {
        let (y0, y1) = (y0.min(self.h), y1.min(self.h));
        self.px[y0 * self.w..y1.max(y0) * self.w].fill(c);
    }

    /// Copy `strip` with its top-left corner at (`x`, `y`), skipping its
    /// transparent pixels. With `wrap`, the strip repeats across the frame
    /// (`x` taken modulo its width), for layers that drift forever.
    pub fn blit(&mut self, strip: &Strip, x: i32, y: i32, wrap: bool) {
        for sy in 0..strip.h {
            let fy = y + sy as i32;
            if !(0..self.h as i32).contains(&fy) {
                continue;
            }
            let src = &strip.px[sy * strip.w..(sy + 1) * strip.w];
            let w = self.w;
            let dst = &mut self.px[fy as usize * w..(fy as usize + 1) * w];
            if wrap {
                // The strip from column `start`, wrapping to its start as
                // often as the frame needs.
                let mut sx = (strip.w - x.rem_euclid(strip.w as i32) as usize) % strip.w;
                let mut fx = 0;
                while fx < w {
                    let n = (strip.w - sx).min(w - fx);
                    for (d, &c) in dst[fx..fx + n].iter_mut().zip(&src[sx..sx + n]) {
                        if c != 0 {
                            *d = c;
                        }
                    }
                    fx += n;
                    sx = 0;
                }
            } else {
                for (sx, &c) in src.iter().enumerate() {
                    let fx = x + sx as i32;
                    if c != 0 && (0..w as i32).contains(&fx) {
                        dst[fx as usize] = c;
                    }
                }
            }
        }
    }

    /// The frame as RGBA bytes (`w * h * 4`), for a canvas.
    pub fn rgba(&self, palette: &Palette, out: &mut Vec<u8>) {
        let rgba = palette.0.map(|Rgb(r, g, b)| [r, g, b, 255]);
        out.resize(self.px.len() * 4, 0);
        for (o, &i) in out.chunks_exact_mut(4).zip(&self.px) {
            o.copy_from_slice(&rgba[i as usize % COLOURS]);
        }
    }

    /// FNV-1a of the indices, for golden tests.
    pub fn hash(&self) -> u64 {
        self.px.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
            (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3)
        })
    }
}

/// Scene time from animation-frame timestamps: whole ticks at `FPS`,
/// accumulated so a slow or uneven display keeps the pace. A long gap (a
/// hidden page, a pause) moves on by one tick, not by all it missed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ticker {
    last_ms: Option<f64>,
    acc_ms: f64,
    pub tick: u64,
}

impl Ticker {
    /// Feed the timestamp of an animation frame (ms); true if the scene
    /// moved on by a tick, so the frame needs drawing.
    pub fn advance(&mut self, now_ms: f64) -> bool {
        let step = 1000.0 / FPS;
        let Some(last) = self.last_ms.replace(now_ms) else {
            return true;
        };
        let dt = now_ms - last;
        if !(0.0..=4.0 * step).contains(&dt) {
            self.acc_ms = 0.0;
            self.tick += 1;
            return true;
        }
        self.acc_ms += dt;
        let ticks = (self.acc_ms / step).floor();
        self.acc_ms -= ticks * step;
        self.tick += ticks as u64;
        ticks > 0.0
    }

    /// Forget the last timestamp (after a pause), so the next frame starts
    /// a fresh count.
    pub fn rest(&mut self) {
        self.last_ms = None;
        self.acc_ms = 0.0;
    }
}

/// A tiny generator for pictures: never for the music.
pub struct Lcg(pub u64);

impl Lcg {
    pub fn below(&mut self, n: u32) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n.max(1) as u64) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blits_clip_wrap_and_keep_transparency() {
        let mut s = Strip::new(4, 2);
        s.rect(0, 0, 4, 2, 3);
        s.set(1, 0, 0);
        let mut f = Frame::default();
        f.clear(1);
        f.blit(&s, -2, H as i32 - 1, false);
        // Only the last row and the strip's right half land.
        assert_eq!(&f.px[(H - 1) * W..(H - 1) * W + 3], &[3, 3, 1]);
        assert_eq!(f.px[(H - 2) * W], 1);
        let mut g = Frame::default();
        g.blit(&s, 1, 0, true);
        let mut tall = Frame::for_screen(9.0, 16.0);
        tall.blit(&s, 0, W as i32 - 2, true);
        assert_eq!((tall.w, tall.h), (H, W));
        assert_eq!(&tall.px[(W - 1) * H..(W - 1) * H + 2], &[3, 3]);
        let f = |w, h| {
            let f = Frame::for_screen(w, h);
            (f.w, f.h)
        };
        assert_eq!(f(1920.0, 1080.0), (W, H));
        assert_eq!(f(412.0, 531.0), (H, 232));
        assert_eq!(f(3440.0, 1440.0), (MAX_SIDE, H));
        assert_eq!(f(0.0, 0.0), (H, H));
        // Wrapped: column 1 shows the strip's column 0, column 2 its
        // transparent column 1, and the pattern repeats every 4.
        assert_eq!(&g.px[..9], &[3, 3, 0, 3, 3, 3, 0, 3, 3]);
        assert_eq!(&g.px[W..W + 4], &[3, 3, 3, 3]);
    }

    #[test]
    fn palettes_cycle_and_colour_the_frame() {
        let mut p = Palette([Rgb(0, 0, 0); COLOURS]);
        for i in 0..4 {
            p.0[10 + i] = Rgb(i as u8, 0, 0);
        }
        let c = p.cycled(10, 14, 1);
        assert_eq!((c.0[10], c.0[13]), (Rgb(1, 0, 0), Rgb(0, 0, 0)));
        assert_eq!(p.cycled(10, 14, 4), p);
        let mut f = Frame::default();
        f.px[1] = 12;
        let mut out = Vec::new();
        f.rgba(&c, &mut out);
        assert_eq!(out.len(), W * H * 4);
        assert_eq!(&out[4..8], &[3, 0, 0, 255]);
        assert_eq!(
            Rgb::hex(0x102030).mix(Rgb::hex(0x302010), 0.5),
            Rgb(32, 32, 32)
        );
    }

    #[test]
    fn the_ticker_keeps_twelve_frames_a_second() {
        let mut t = Ticker::default();
        assert!(t.advance(0.0));
        // A 60 Hz display: one tick every five frames, on average.
        let drawn = (1..=600)
            .filter(|&i| t.advance(i as f64 * 1000.0 / 60.0))
            .count();
        assert_eq!(t.tick, 120);
        assert_eq!(drawn, 120);
        // A hidden page for a minute moves on by one tick.
        assert!(t.advance(70_000.0));
        assert_eq!(t.tick, 121);
        // Going back in time (a new clock) too.
        assert!(t.advance(5.0));
        assert_eq!(t.tick, 122);
    }
}
