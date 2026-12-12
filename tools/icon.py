"""Draw the app's icon: a pixel-art cassette with a striped retro label.

Two drawings, because one can't serve every size:

- SMALL, on a 16 x 16 grid: big shell, thick stripes, few details, so it
  stays readable at 16 to 32 px.
- LARGE, on a 32 x 32 grid: screws, ring reels and a strip of tape, for the
  home screen, the window and the launcher.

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
    apps/endless-lofi-android/.../mipmap-xxxhdpi/ic_launcher.png   LARGE

Every PNG is a whole multiple of its grid, so the pixels stay square.

    python3 tools/icon.py            # needs Pillow (development only)
"""

from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "apps/endless-lofi-web/static"
ANDROID = ROOT / "apps/endless-lofi-android/app/src/main/res/mipmap-xxxhdpi/ic_launcher.png"

BG = "#1b2030"  # the app's background
CREAM = "#f3ede2"
TAB = "#c9b8a0"
CORAL, AMBER, TEAL, BLUE = "#ff7aa2", "#f2b55f", "#96d7bb", "#9db8ff"
TAPE = "#6b3a2a"


def shell(x, y, w, h):
    """A cassette body with its four corner pixels cut off."""
    return [
        (x, y, w, h, CREAM),
        (x, y, 1, 1, BG), (x + w - 1, y, 1, 1, BG),
        (x, y + h - 1, 1, 1, BG), (x + w - 1, y + h - 1, 1, 1, BG),
    ]


# x, y, w, h on the grid, colour; painted in order.
SMALL = shell(1, 2, 14, 12) + [
    (2, 3, 12, 2, CORAL),  # label stripes
    (2, 5, 12, 2, AMBER),
    (2, 7, 12, 2, TEAL),
    (4, 10, 8, 3, BG),  # window
    (5, 11, 3, 1, BLUE), (6, 10, 1, 3, BLUE),  # left reel
    (8, 11, 3, 1, BLUE), (9, 10, 1, 3, BLUE),  # right reel
    (6, 11, 1, 1, BG), (9, 11, 1, 1, BG),  # hubs
    (5, 13, 6, 1, TAB),  # bottom tab
]

LARGE = shell(3, 8, 26, 18) + [
    (5, 10, 1, 1, TAB), (26, 10, 1, 1, TAB), (5, 23, 1, 1, TAB), (26, 23, 1, 1, TAB),  # screws
    (7, 10, 18, 2, CORAL),  # label stripes
    (7, 12, 18, 2, AMBER),
    (7, 14, 18, 2, TEAL),
    (9, 18, 14, 5, BG),  # window
    (15, 21, 2, 1, TAPE),  # tape between the reels
    (9, 24, 14, 2, TAB), (12, 25, 1, 1, BG), (19, 25, 1, 1, BG),  # bottom tab
]
for cx in (12, 19):  # ring reels with a hub
    LARGE += [
        (cx - 1, 18, 3, 1, BLUE), (cx - 2, 19, 1, 3, BLUE), (cx + 2, 19, 1, 3, BLUE),
        (cx - 1, 22, 3, 1, BLUE), (cx, 20, 1, 1, BLUE),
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
    """One colour for themed icons: the shell, reels, tape and tab as ink,
    the label cut out but for its middle stripe, so the cassette still reads
    as one."""
    return {p: c for p, c in px.items() if c not in (CORAL, TEAL)}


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


def png(px: dict[tuple[int, int], str], grid: int, scale: int, pad: int = 0) -> Image.Image:
    """`scale` pixels per grid cell, `pad` pixels of background on each side."""
    size = grid * scale + 2 * pad
    img = Image.new("RGB", (size, size), BG)
    d = ImageDraw.Draw(img)
    for (x, y), c in px.items():
        x0, y0 = pad + x * scale, pad + y * scale
        d.rectangle([x0, y0, x0 + scale - 1, y0 + scale - 1], fill=c)
    return img


if __name__ == "__main__":
    small, large = pixels(SMALL), pixels(LARGE)
    (OUT / "favicon.svg").write_text(svg(16, small))
    png(small, 16, 2).save(OUT / "icon-32.png", optimize=True)
    (OUT / "icon.svg").write_text(svg(32, large))
    (OUT / "icon-mono.svg").write_text(svg(32, mono(large), ink=True))
    png(large, 32, 6).save(OUT / "icon-192.png", optimize=True)
    png(large, 32, 16).save(OUT / "icon-512.png", optimize=True)
    # 384 px of drawing in 512: the shell's corners sit 36% of the width from
    # the centre, inside the maskable safe zone (a circle 80% wide).
    png(large, 32, 12, pad=64).save(OUT / "icon-maskable-512.png", optimize=True)
    png(large, 32, 6).save(ANDROID, optimize=True)
