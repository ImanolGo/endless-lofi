//! Where things are in a frame: everything from its size and the part of
//! it the screen shows. Landscape frames keep the props right of the
//! panel (the left two fifths, at the bottom, on a wide screen); portrait
//! frames are the screen above the panel, so the props spread across.

use super::Place;

/// The light a place has on its lamp's spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LampKind {
    /// An angled desk lamp.
    Desk,
    /// A small shaded table lamp.
    Table,
    /// A lantern.
    Lantern,
}

/// Texture sliders a tap opens: `link::TEXTURE_KEYS` order.
pub const TAP_RAIN: usize = 0;
pub const TAP_HISS: usize = 1;
pub const TAP_ROOM: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub w: i32,
    pub h: i32,
    pub portrait: bool,
    /// The top of the surface the props stand on.
    pub ledge: i32,
    pub horizon: i32,
    /// Where the sea meets the sand.
    pub shore: i32,
    /// Shift from frame to world x, so frames of every width centre on
    /// the same world.
    pub cx: i32,
    /// The window's glass (x0, y0, x1, y1, ends excluded), indoors.
    pub win: Option<(i32, i32, i32, i32)>,
    pub radio: i32,
    pub mug: i32,
    pub plant: i32,
    pub lamp: i32,
    pub lamp_kind: LampKind,
    /// The bulb's centre.
    pub bulb: (i32, i32),
}

/// The radio's body (the handle and antenna stand above it).
pub const RADIO_W: i32 = 26;
pub const RADIO_H: i32 = 15;
/// From the radio's left to past the plant's leaves, and a little air
/// before the lamp.
const PROPS_W: i32 = 84;

impl Layout {
    /// For `place` in a `w` × `h` frame whose columns `seen.0..seen.2` and
    /// rows from `seen.1` down are on screen.
    pub fn new(place: Place, w: usize, h: usize, seen: (i32, i32, i32)) -> Layout {
        let (w, h) = (w as i32, h as i32);
        let (left, top, right) = (seen.0.clamp(0, w), seen.1.clamp(0, h), seen.2.clamp(0, w));
        let (left, right) = if right - left < 120 {
            (0, w)
        } else {
            (left, right)
        };
        let portrait = h > w;
        let ledge = h - if portrait { 46 } else { 36 };
        let mut horizon = (ledge as f32 * if portrait { 0.6 } else { 0.7 }).round() as i32;
        let win = match place {
            Place::Bedroom if portrait => Some((left + 16, top + 14, right - 16, ledge - 12)),
            Place::Bedroom => Some((
                (w * 38 / 100).max(left + 8),
                top + 10,
                right - 16,
                ledge - 10,
            )),
            Place::Train if portrait => Some((left + 10, top + 18, right - 10, ledge - 10)),
            Place::Train => Some((
                (w * 30 / 100).max(left + 8),
                top + 16,
                right - 10,
                ledge - 8,
            )),
            _ => None,
        };
        if let Some((_, y0, _, y1)) = win {
            horizon = y0 + (y1 - y0) * 7 / 10;
        }
        let x0 = if portrait {
            left + 8
        } else {
            (w * 42 / 100).max(left + 8)
        };
        let lamp_kind = match place {
            Place::Bedroom => LampKind::Desk,
            Place::Train => LampKind::Table,
            _ => LampKind::Lantern,
        };
        let lamp = right
            - match lamp_kind {
                LampKind::Desk => 36,
                LampKind::Table => 28,
                LampKind::Lantern => 24,
            };
        // Where room is short, the radio, mug and plant close up to the
        // lamp rather than run into it.
        let x0 = x0.min(lamp - PROPS_W);
        let bulb = match lamp_kind {
            LampKind::Desk => (lamp + 17, ledge - 21),
            LampKind::Table => (lamp + 6, ledge - 13),
            LampKind::Lantern => (lamp + 4, ledge - 8),
        };
        Layout {
            w,
            h,
            portrait,
            ledge,
            horizon,
            shore: ledge - if portrait { 16 } else { 12 },
            cx: (w - 320) / 2,
            win,
            radio: x0 + 6,
            mug: x0 + 42,
            plant: x0 + 60,
            lamp,
            lamp_kind,
            bulb,
        }
    }

    /// The texture slider a tap at frame pixel (`x`, `y`) opens: the sky
    /// or the window the rain's, the radio the tape hiss's, the lamp, the
    /// mug or the plant the room tone's.
    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        let l = self.ledge;
        let inside = |x0: i32, y0: i32, x1: i32, y1: i32| x >= x0 && x < x1 && y >= y0 && y < y1;
        if inside(self.radio, l - 34, self.radio + RADIO_W + 6, l + 2) {
            Some(TAP_HISS)
        } else if inside(self.lamp - 2, l - 32, self.lamp + 26, l + 2)
            || inside(self.mug - 2, l - 22, self.mug + 12, l + 2)
            || inside(self.plant - 8, l - 30, self.plant + 20, l + 2)
        {
            Some(TAP_ROOM)
        } else if y < l {
            Some(TAP_RAIN)
        } else {
            None
        }
    }
}
