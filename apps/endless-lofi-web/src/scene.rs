//! The scene: a pixel-art room with a window, on a 96 × 60 grid. Colours
//! come from CSS variables per mood (`static/style.css`), the skyline from
//! the seed, the lamp's glow and the radio's meter from the output level.
//! The only animation is CSS (rain, steam, tape reels), paused while the
//! page is hidden or the music is paused, so it costs nothing then.

use dioxus::prelude::*;

/// A pixel.
#[derive(Clone, Copy, PartialEq)]
struct Px {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

const fn px(x: u32, y: u32, w: u32, h: u32) -> Px {
    Px { x, y, w, h }
}

/// A tiny generator for the skyline, so each seed has its own city. It is
/// only for the picture, never for the music.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, n: u32) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n as u64) as u32
    }
}

/// Buildings and their lit windows inside the 46 × 28 window.
fn skyline(seed: u64) -> (Vec<Px>, Vec<Px>) {
    let mut rng = Lcg(seed ^ 0x5eed);
    let (mut buildings, mut lit) = (Vec::new(), Vec::new());
    let mut x = 0;
    while x < 46 {
        let w = 4 + rng.next(5);
        let h = 6 + rng.next(10);
        buildings.push(px(x, 28 - h, w, h));
        for wy in (28 - h + 2..27).step_by(2) {
            for wx in (x + 1..x + w - 1).step_by(2) {
                if rng.next(4) == 0 {
                    lit.push(px(wx, wy, 1, 1));
                }
            }
        }
        x += w + rng.next(2);
    }
    (buildings, lit)
}

/// Rain drops over two window heights, so the loop is seamless.
fn drops() -> Vec<Px> {
    let mut rng = Lcg(7);
    (0..36)
        .map(|_| px(rng.next(46), rng.next(56), 1, 2))
        .collect()
}

#[component]
pub fn Scene(seed: u64, rms: f32, rain: f32, playing: bool) -> Element {
    let (buildings, lit) = use_memo(move || skyline(seed))();
    let drops = use_hook(drops);
    // RMS sits around 0.03 to 0.12 while music plays.
    let glow = if playing {
        (0.35 + rms * 6.0).min(1.0)
    } else {
        0.25
    };
    let meter = if playing {
        ((rms * 90.0) as u32).min(16)
    } else {
        0
    };
    let rain = rain.clamp(0.0, 1.0);
    let class = if playing { "scene" } else { "scene still" };
    rsx! {
        svg {
            class,
            view_box: "0 0 96 60",
            shape_rendering: "crispEdges",
            preserve_aspect_ratio: "xMidYMid slice",
            role: "img",
            "aria-label": "A desk by a window",
            rect { class: "wall", x: "0", y: "0", width: "96", height: "60" }
            rect { class: "wall-shade", x: "0", y: "40", width: "96", height: "6" }
            // The window.
            rect { class: "frame", x: "40", y: "5", width: "50", height: "32" }
            svg { x: "42", y: "7", width: "46", height: "28", view_box: "0 0 46 28",
                rect { class: "sky1", x: "0", y: "0", width: "46", height: "8" }
                rect { class: "sky2", x: "0", y: "8", width: "46", height: "7" }
                rect { class: "sky3", x: "0", y: "15", width: "46", height: "6" }
                rect { class: "sky4", x: "0", y: "21", width: "46", height: "7" }
                g { class: "stars",
                    for (x, y) in [(3, 2), (9, 5), (15, 1), (27, 3), (39, 6), (43, 2), (19, 7)] {
                        rect { x: "{x}", y: "{y}", width: "1", height: "1" }
                    }
                }
                g { class: "orb",
                    rect { x: "33", y: "2", width: "3", height: "1" }
                    rect { x: "32", y: "3", width: "5", height: "3" }
                    rect { x: "33", y: "6", width: "3", height: "1" }
                }
                g { class: "city",
                    for b in buildings.iter() {
                        rect { x: "{b.x}", y: "{b.y}", width: "{b.w}", height: "{b.h}" }
                    }
                }
                g { class: "lit",
                    for l in lit.iter() {
                        rect { x: "{l.x}", y: "{l.y}", width: "1", height: "1" }
                    }
                }
                g { class: "rain", opacity: "{rain}",
                    g { class: "drops",
                        for d in drops.iter() {
                            rect { x: "{d.x}", y: "{d.y as i32 - 28}", width: "1", height: "2" }
                        }
                    }
                }
                rect { class: "frame", x: "22", y: "0", width: "2", height: "28" }
                rect { class: "frame", x: "0", y: "13", width: "46", height: "2" }
            }
            rect { class: "sill", x: "38", y: "37", width: "54", height: "2" }
            // A plant on the sill.
            g { class: "leaf",
                rect { x: "81", y: "29", width: "2", height: "4" }
                rect { x: "84", y: "27", width: "2", height: "6" }
                rect { x: "87", y: "30", width: "2", height: "3" }
                rect { x: "79", y: "31", width: "3", height: "1" }
                rect { x: "86", y: "29", width: "3", height: "1" }
            }
            rect { class: "pot", x: "81", y: "33", width: "8", height: "4" }
            // The desk.
            rect { class: "desk", x: "0", y: "46", width: "96", height: "14" }
            rect { class: "desk-top", x: "0", y: "46", width: "96", height: "1" }
            // The lamp and its light, which follows the music.
            g { class: "lamp",
                rect { x: "10", y: "44", width: "9", height: "2" }
                rect { x: "13", y: "30", width: "2", height: "14" }
                rect { x: "13", y: "28", width: "8", height: "2" }
                rect { x: "18", y: "26", width: "8", height: "2" }
                rect { x: "17", y: "28", width: "10", height: "3" }
            }
            rect { class: "bulb", x: "20", y: "31", width: "4", height: "1" }
            // Light under the shade and a pool of it on the desk.
            g { class: "glow", opacity: "{glow}",
                rect { x: "18", y: "31", width: "8", height: "1", opacity: "0.5" }
                rect { x: "8", y: "46", width: "30", height: "1", opacity: "0.5" }
                rect { x: "12", y: "47", width: "22", height: "1", opacity: "0.12" }
            }
            // A mug, steaming.
            g { class: "steam",
                rect { class: "puff p1", x: "33", y: "36", width: "1", height: "2" }
                rect { class: "puff p2", x: "35", y: "35", width: "1", height: "2" }
                rect { class: "puff p3", x: "34", y: "37", width: "1", height: "2" }
            }
            rect { class: "mug", x: "32", y: "40", width: "5", height: "6" }
            rect { class: "mug", x: "37", y: "41", width: "1", height: "3" }
            // A tape radio: reels turn while playing, the meter shows the level.
            rect { class: "radio", x: "60", y: "36", width: "26", height: "10" }
            rect { class: "radio-dark", x: "64", y: "38", width: "14", height: "5" }
            rect { class: "reel r1", x: "66", y: "39", width: "3", height: "3" }
            rect { class: "reel r2", x: "73", y: "39", width: "3", height: "3" }
            g { class: "grille",
                for y in [38, 40, 42] {
                    rect { x: "80", y: "{y}", width: "1", height: "1" }
                    rect { x: "82", y: "{y}", width: "1", height: "1" }
                }
            }
            rect { class: "meter-bg", x: "64", y: "44", width: "16", height: "1" }
            rect { class: "meter", x: "64", y: "44", width: "{meter}", height: "1" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skylines_fit_the_window_and_differ_by_seed() {
        for seed in 0..50 {
            let (buildings, lit) = skyline(seed);
            assert!(!buildings.is_empty());
            for b in buildings.iter().chain(&lit) {
                assert!(b.y + b.h <= 28, "{seed}");
            }
        }
        assert!(skyline(1) != skyline(2));
    }
}
