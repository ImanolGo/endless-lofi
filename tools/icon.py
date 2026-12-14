"""Draw the app's icon: a pixel-art radio, its meter lit, the one thing in
every scene (U8).

Two drawings, because one can't serve every size:

- SMALL, on a 16 x 16 grid: the body, a speaker, three meter bars, so it
  stays readable at 16 to 32 px.
- LARGE, on a 32 x 32 grid: antenna, handle, a speaker grille and five
  bars, for the home screen, the window and the launcher.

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
                                                    LARGE in the adaptive icon's
                                                    safe zone, in colour and in
                                                    one colour (Android 8+ masks
                                                    it, a circle on a Pixel)

Every PNG is a whole multiple of its grid, so the pixels stay square.

    python3 tools/icon.py            # needs Pillow (development only)
"""

from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "apps/endless-lofi-web/static"
MIPMAP = ROOT / "apps/endless-lofi-android/app/src/main/res/mipmap-xxxhdpi"

BG = "#1b2030"  # the app's background
CREAM = "#f3ede2"
CORAL, AMBER, TEAL = "#ff7aa2", "#f2b55f", "#96d7bb"
WOOD, WOOD_D = "#966046", "#684032"
METAL, METAL_D = "#787480", "#4e4c5c"
GRILLE, GRILLE_L = "#4e4c5d", "#784e3c"  # the speaker's weave
SCREEN = "#1e242c"


def body(x, y, w, h):
    """The radio's wooden body, its corners cut, a darker bottom edge."""
    return [
        (x, y, w, h, WOOD), (x, y + h - 1, w, 1, WOOD_D),
        (x, y, 1, 1, BG), (x + w - 1, y, 1, 1, BG),
        (x, y + h - 1, 1, 1, BG), (x + w - 1, y + h - 1, 1, 1, BG),
    ]


# x, y, w, h on the grid, colour; painted in order.
SMALL = [(10, 2, 1, 3, METAL)] + [
    (2, 5, 12, 8, WOOD), (2, 12, 12, 1, WOOD_D), (2, 5, 1, 1, BG), (13, 5, 1, 1, BG),
    (3, 6, 4, 5, GRILLE), (4, 7, 1, 1, WOOD), (5, 9, 1, 1, WOOD),  # speaker
    (8, 6, 5, 5, SCREEN),  # meter window
    (8, 9, 1, 2, TEAL), (10, 7, 1, 4, AMBER), (11, 8, 1, 3, CORAL),  # bars
]

LARGE = [
    (20, 4, 1, 7, METAL), (20, 3, 1, 1, CREAM),  # antenna
    (9, 10, 14, 2, METAL_D), (9, 10, 1, 3, METAL_D), (22, 10, 1, 3, METAL_D),  # handle
] + body(4, 12, 24, 15) + [
    (x, y, 1, 1, GRILLE if (x + y) % 2 else GRILLE_L) for y in range(14, 25) for x in range(6, 14)
] + [
    (15, 14, 11, 11, SCREEN),  # meter window
    (15, 25, 11, 1, WOOD_D),
] + [
    (16 + 2 * k, 24 - h, 1, h, c)
    for k, (h, c) in enumerate([(4, TEAL), (7, TEAL), (9, AMBER), (6, TEAL), (8, CORAL)])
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
    img = Image.new("RGBA", (size, size), bg or (0, 0, 0, 0))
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
    # 384 px of drawing in 512: the radio's farthest corner sits 187 px
    # from the centre, inside the maskable safe zone (a circle 80% wide, 205).
    png(large, 32, 12, pad=64).save(OUT / "icon-maskable-512.png", optimize=True)
    png(large, 32, 6).save(MIPMAP / "ic_launcher.png", optimize=True)
    # The adaptive icon: 108 dp layers at xxxhdpi (432 px), of which the
    # mask shows the middle 72 dp and only a circle 66 dp wide is safe. At 8
    # px a cell the radio's farthest corner sits 125 px from the centre,
    # inside the safe circle's 132.
    png(large, 32, 8, pad=88, bg=None).save(MIPMAP / "ic_launcher_foreground.png", optimize=True)
    ink = {p: "#ffffff" for p in mono(large)}
    png(ink, 32, 8, pad=88, bg=None).save(MIPMAP / "ic_launcher_monochrome.png", optimize=True)
