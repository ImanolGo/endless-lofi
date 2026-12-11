"""Draw the app's icon: an endless loop of tape around two reels, as pixel art.

The tape makes an infinity sign: warm (the lamp) on the left, cool (the
window at night) on the right, the two colours of the app's scenes. One
description of the picture gives every file, so they always match:

    apps/endless-lofi-web/static/icon.svg           32 x 32 grid, for big sizes
    apps/endless-lofi-web/static/favicon.svg        16 x 16 grid, for the tab
    apps/endless-lofi-web/static/icon-192.png       "any" purpose
    apps/endless-lofi-web/static/icon-512.png       "any" purpose
    apps/endless-lofi-web/static/icon-maskable-512.png   full-bleed, picture in
                                                    the central 80% circle
    apps/endless-lofi-web/static/icon-mono.svg      one colour, for themed icons
    apps/endless-lofi-android/.../mipmap-xxxhdpi/ic_launcher.png   the Android launcher

    python3 tools/icon.py            # needs Pillow (development only)
"""

from math import cos, hypot, pi, sin
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "apps/endless-lofi-web/static"
ANDROID = ROOT / "apps/endless-lofi-android/app/src/main/res/mipmap-xxxhdpi/ic_launcher.png"

NIGHT = "#1b2030"  # the app's background
STAR = "#56608a"
WARM = ["#c9785a", "#e3a87a", "#f6d7a7"]  # shade, tape, highlight
COOL = ["#5a6fb0", "#9db8ff", "#dbe6ff"]
HUB = "#f6d7a7"


def loop(t: float, a: float, b: float) -> tuple[float, float]:
    """A point of the infinity sign: a lemniscate, `a` wide and fattened to `b`."""
    d = 1 + sin(t) ** 2
    return a * cos(t) / d, b * sin(t) * cos(t) / d


# The 16 x 16 picture is drawn by hand: at that size every pixel counts.
SMALL = [
    "................",
    "................",
    "................",
    "................",
    "................",
    "...www....ccc...",
    "..w...w..c...c..",
    "..w.h..wc..h.c..",
    "..w.h..wc..h.c..",
    "..w...w..c...c..",
    "...www....ccc...",
    "................",
    "................",
    "................",
    "................",
    "................",
]


def small() -> dict[tuple[int, int], str]:
    key = {"w": WARM[1], "c": COOL[1], "h": HUB}
    return {(x, y): key[ch] for y, row in enumerate(SMALL) for x, ch in enumerate(row) if ch != "."}


def picture() -> dict[tuple[int, int], str]:
    """The icon on the 32 x 32 grid, as a colour per pixel."""
    n = 32
    cx = cy = n / 2
    a, b = 11.6, 14.6
    half = 1.2  # half the tape's width, in pixels
    points = [loop(2 * pi * i / 720, a, b) for i in range(720)]

    def dist(u: float, v: float) -> float:
        return min(hypot(u - p, v - q) for p, q in points)

    hx = a * 0.62  # the middle of each loop
    px: dict[tuple[int, int], str] = {}
    for y in range(n):
        for x in range(n):
            u, v = x + 0.5 - cx, y + 0.5 - cy
            if dist(u, v) > half:
                continue
            side = -1 if u < 0 else 1
            ramp = WARM if side < 0 else COOL
            # Lit from above: a highlight on the outer top edge of each loop
            # and a shade on its outer bottom edge.
            outside = hypot(u - side * hx, v * a / b) > a * 0.42
            tone = 1
            if outside and v < -1 and dist(u, v - 1) > half:
                tone = 2
            elif outside and v > 1 and dist(u, v + 1) > half:
                tone = 0
            px[(x, y)] = ramp[tone]
    # The reels: a hub in each loop.
    for side in (-1, 1):
        x0, y0 = round(cx + side * hx - 1.5), round(cy - 1.5)
        for dx in range(3):
            for dy in range(3):
                if (dx, dy) != (1, 1):
                    px[(x0 + dx, y0 + dy)] = HUB
    return px


STARS_32 = [(5, 5), (12, 3), (26, 6), (20, 27), (8, 26), (28, 24)]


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


def svg(n: int, px: dict[tuple[int, int], str], mono: bool = False) -> str:
    body = "".join(
        f'<rect x="{x}" y="{y}" width="{w}" height="1"' + ("" if mono else f' fill="{c}"') + "/>"
        for x, y, w, c in runs(px)
    )
    if mono:
        return (
            f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}" '
            f'shape-rendering="crispEdges" fill="currentColor">{body}</svg>\n'
        )
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}" shape-rendering="crispEdges">'
        f'<rect width="{n}" height="{n}" rx="{n * 3 // 16}" fill="{NIGHT}"/>{body}</svg>\n'
    )


def png(size: int, px: dict[tuple[int, int], str], scale: float = 1.0) -> Image.Image:
    """The 32-grid picture at `size` pixels; `scale` < 1 shrinks it into the
    middle, for the maskable icon's safe zone."""
    img = Image.new("RGB", (size, size), NIGHT)
    d = ImageDraw.Draw(img)
    cell = int(size * scale) // 32
    off = (size - cell * 32) // 2
    for (x, y), c in px.items():
        d.rectangle([off + x * cell, off + y * cell, off + (x + 1) * cell - 1, off + (y + 1) * cell - 1], fill=c)
    return img


if __name__ == "__main__":
    big = picture()
    stars = {p: STAR for p in STARS_32 if p not in big}
    (OUT / "icon.svg").write_text(svg(32, stars | big))
    (OUT / "favicon.svg").write_text(svg(16, small()))
    (OUT / "icon-mono.svg").write_text(svg(32, big, mono=True))
    for size in (192, 512):
        png(size, stars | big).save(OUT / f"icon-{size}.png", optimize=True)
    # Launchers crop maskable icons to a circle 80% wide: the loop is 23 of
    # 32 pixels wide, so at 0.8 it spans 58% and stays well inside.
    png(512, stars | big, 0.8).save(OUT / "icon-maskable-512.png", optimize=True)
    png(192, stars | big).save(ANDROID, optimize=True)
