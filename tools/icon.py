"""Draw the app's icon: the radio from the scenes (U8), the same drawing as
`crates/endless-lofi-ui/src/stage/props.rs`, its tuner on a station and its
meter lit.

Two drawings, because one can't serve every size:

- SMALL, on a 16 x 16 grid: the body, a round speaker, the tuner and three
  bars, so it stays readable at 16 to 32 px.
- LARGE, on a 32 x 32 grid: handle, slanted antenna, round speaker, tuner
  and five bars with their peaks, for the home screen, the window and the
  launcher.

One description of each picture gives every file, so they always match:

    apps/endless-lofi-web/static/favicon.svg        SMALL, for the tab
    apps/endless-lofi-web/static/icon-32.png        SMALL, for the desktop tray
    apps/endless-lofi-web/static/icon.svg           LARGE, "any" size
    apps/endless-lofi-web/static/icon-192.png       LARGE, "any" purpose
    apps/endless-lofi-web/static/icon-512.png       LARGE, "any" purpose
    apps/endless-lofi-web/static/icon-maskable-512.png   LARGE, shrunk into the
                                                    maskable safe zone
    apps/endless-lofi-web/static/icon-mono.svg      LARGE in one colour, for
                                                    themed icons
    apps/endless-lofi-android/.../mipmap-xxxhdpi/ic_launcher.png   LARGE, square
    apps/endless-lofi-android/.../mipmap-xxxhdpi/ic_launcher_foreground.png
    apps/endless-lofi-android/.../mipmap-xxxhdpi/ic_launcher_monochrome.png
                                                    LARGE, the body centred
                                                    and filling the adaptive
                                                    icon's circle (the antenna
                                                    tip may be cut), in colour
                                                    and in one colour

Every PNG is a whole multiple of its grid, so the pixels stay square.

    python3 tools/icon.py            # needs Pillow (development only)
"""

import math
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "apps/endless-lofi-web/static"
MIPMAP = ROOT / "apps/endless-lofi-android/app/src/main/res/mipmap-xxxhdpi"

BG = "#1b2030"  # the app's background
CREAM = "#f3ede2"
CORAL, AMBER, TEAL = "#ff7aa2", "#f2b55f", "#96d7bb"
WOOD, WOOD_D, WOOD_L = "#966046", "#684032", "#b07a5a"
METAL, METAL_D = "#787480", "#4e4c5c"
GRILLE, GRILLE_L = "#4e4c5d", "#784e3c"  # the speaker's weave
SCREEN = "#1e242c"
DIAL = "#3a4a48"  # the tuner's lit scale


def body(x, y, w, h):
    """The radio's body: a lighter top, a darker bottom, corners cut."""
    return [
        (x, y, w, h, WOOD), (x, y, w, 1, WOOD_L), (x, y + h - 1, w, 1, WOOD_D),
        (x, y, 1, 1, BG), (x + w - 1, y, 1, 1, BG),
        (x, y + h - 1, 1, 1, BG), (x + w - 1, y + h - 1, 1, 1, BG),
    ]


def speaker(cx, cy, r, rim):
    """A round speaker: a checked weave inside a dark rim."""
    out = []
    for y in range(math.floor(cy - rim) - 1, math.ceil(cy + rim) + 2):
        for x in range(math.floor(cx - rim) - 1, math.ceil(cx + rim) + 2):
            d = math.hypot(x - cx, y - cy)
            if d <= r:
                out.append((x, y, 1, 1, GRILLE if (x + y) % 2 else GRILLE_L))
            elif d <= rim:
                out.append((x, y, 1, 1, WOOD_D))
    return out


def slant(x0, y0, x1, y1, c):
    n = max(abs(x1 - x0), abs(y1 - y0))
    return [(round(x0 + (x1 - x0) * i / n), round(y0 + (y1 - y0) * i / n), 1, 1, c)
            for i in range(n + 1)]


# x, y, w, h on the grid, colour; painted in order. ANTENNA is drawn too,
# but may be left out where the picture is centred (the adaptive icon).
SMALL_ANTENNA = [(12, 3, 1, 1, METAL), (13, 2, 1, 1, METAL), (13, 1, 1, 1, CREAM)]
SMALL = SMALL_ANTENNA + body(1, 4, 14, 8) + [
    (4, 6, 2, 1, GRILLE), (3, 7, 4, 2, GRILLE_L), (3, 7, 1, 1, GRILLE), (4, 7, 1, 1, GRILLE),
    (5, 8, 1, 1, GRILLE), (6, 8, 1, 1, GRILLE), (4, 9, 2, 1, GRILLE),  # speaker
    (8, 5, 6, 2, SCREEN), (8, 6, 6, 1, DIAL), (11, 5, 1, 2, CORAL),  # tuner
    (8, 8, 6, 3, SCREEN),  # meter
    (9, 9, 1, 1, TEAL), (11, 8, 1, 2, AMBER), (13, 9, 1, 1, CORAL),  # bars
]

# The same picture as the scene's radio, a row lower so it sits in the
# middle of the square.
LARGE_ANTENNA = slant(24, 13, 28, 4, METAL) + [(28, 3, 1, 1, CREAM)]
LARGE = [
    (9, 11, 14, 2, METAL_D), (9, 11, 1, 3, METAL_D), (22, 11, 1, 3, METAL_D),  # handle
] + LARGE_ANTENNA + body(3, 13, 26, 15) + speaker(9.5, 20.5, 4.6, 5.5) + [
    (16, 15, 11, 3, SCREEN), (17, 16, 9, 1, DIAL),  # tuner
] + [(17 + k, 15, 1, 1, DIAL) for k in range(0, 9, 2)] + [
    (21, 15, 1, 3, CORAL),  # needle
    (16, 19, 11, 7, SCREEN),  # meter
] + [
    r
    for k, (h, c) in enumerate([(2, TEAL), (3, TEAL), (4, AMBER), (2, TEAL), (3, CORAL)])
    for r in [(17 + 2 * k, 25 - h, 1, h, c), (17 + 2 * k, 24 - h, 1, 1, CREAM)]  # bar, peak
]


def pixels(rects) -> dict[tuple[int, int], str]:
    """The rectangles painted in order, as a colour per pixel (background
    pixels left out)."""
    px: dict[tuple[int, int], str] = {}
    for x, y, w, h, c in rects:
        for yy in range(y, y + h):
            for xx in range(x, x + w):
                if c == BG:
                    px.pop((xx, yy), None)
                else:
                    px[(xx, yy)] = c
    return px


def mono(px: dict[tuple[int, int], str]) -> dict[tuple[int, int], str]:
    """One colour for themed icons: the body, antenna, handle and bars as
    ink, the meter window and half the speaker's weave cut out, so the bars
    and the grille still read."""
    return {p: c for p, c in px.items() if c not in (SCREEN, GRILLE)}


def runs(px: dict[tuple[int, int], str]) -> list[tuple[int, int, int, str]]:
    """Horizontal runs of one colour: (x, y, width, colour)."""
    out = []
    for x, y in sorted(px, key=lambda p: (p[1], p[0])):
        c = px[(x, y)]
        if out and out[-1][1] == y and out[-1][0] + out[-1][2] == x and out[-1][3] == c:
            out[-1] = (out[-1][0], y, out[-1][2] + 1, c)
        else:
            out.append((x, y, 1, c))
    return out


def svg(n: int, px: dict[tuple[int, int], str], ink: bool = False) -> str:
    body = "".join(
        f'<rect x="{x}" y="{y}" width="{w}" height="1"' + ("" if ink else f' fill="{c}"') + "/>"
        for x, y, w, c in runs(px)
    )
    if ink:
        return (
            f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}" '
            f'shape-rendering="crispEdges" fill="currentColor">{body}</svg>\n'
        )
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}" shape-rendering="crispEdges">'
        f'<rect width="{n}" height="{n}" rx="{n * 0.22:g}" fill="{BG}"/>{body}</svg>\n'
    )


def png(
    px: dict[tuple[int, int], str], grid: int, scale: int, pad: int = 0, bg: str | None = BG
) -> Image.Image:
    """`scale` pixels per grid cell, `pad` pixels of background on each side
    (`bg`, or transparent with `None`)."""
    size = grid * scale + 2 * pad
    return placed(px, size, scale, (pad, pad), bg)


def placed(
    px: dict[tuple[int, int], str], size: int, scale: int, at: tuple[int, int], bg: str | None
) -> Image.Image:
    """A `size` square with the grid's cell (0, 0) at `at`, cells clipped at
    the edge."""
    img = Image.new("RGBA", (size, size), bg or (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    for (x, y), c in px.items():
        x0, y0 = at[0] + x * scale, at[1] + y * scale
        d.rectangle([x0, y0, x0 + scale - 1, y0 + scale - 1], fill=c)
    return img


def centred(px: dict[tuple[int, int], str], size: int, scale: int, bg: str | None) -> Image.Image:
    """`px` at `scale` in a `size` square, the radio without its antenna in
    the middle (the antenna drawn, but left out of the centring)."""
    antenna = {(x, y) for x, y, *_ in LARGE_ANTENNA}
    rest = [p for p in px if p not in antenna]
    x0, x1 = min(x for x, _ in rest), max(x for x, _ in rest) + 1
    y0, y1 = min(y for _, y in rest), max(y for _, y in rest) + 1
    at = (size // 2 - (x0 + x1) * scale // 2, size // 2 - (y0 + y1) * scale // 2)
    return placed(px, size, scale, at, bg)


if __name__ == "__main__":
    small, large = pixels(SMALL), pixels(LARGE)
    (OUT / "favicon.svg").write_text(svg(16, small))
    png(small, 16, 2).save(OUT / "icon-32.png", optimize=True)
    (OUT / "icon.svg").write_text(svg(32, large))
    (OUT / "icon-mono.svg").write_text(svg(32, mono(large), ink=True))
    png(large, 32, 6).save(OUT / "icon-192.png", optimize=True)
    png(large, 32, 16).save(OUT / "icon-512.png", optimize=True)
    # 352 px of drawing in 512: the antenna's tip, the farthest point, sits
    # 202 px from the centre, inside the maskable safe zone (a circle 80%
    # wide, 205).
    png(large, 32, 11, pad=80).save(OUT / "icon-maskable-512.png", optimize=True)
    png(large, 32, 6).save(MIPMAP / "ic_launcher.png", optimize=True)
    # The adaptive icon: 108 dp layers at xxxhdpi (432 px), of which a
    # Pixel's circle shows the middle 72 dp (288 px). At 9 px a cell the
    # radio's body and handle sit in the middle, filling the circle; the
    # antenna's tip may be cut (the owner's choice, over a smaller radio).
    centred(large, 432, 9, None).save(MIPMAP / "ic_launcher_foreground.png", optimize=True)
    ink = {p: "#ffffff" for p in mono(large)}
    centred(ink, 432, 9, None).save(MIPMAP / "ic_launcher_monochrome.png", optimize=True)
