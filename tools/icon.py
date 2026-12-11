"""Draw the web app's icon: a pixel-art cassette on a 16 x 16 grid.

Writes apps/endless-lofi-web/static/icon.svg, icon-192.png and icon-512.png
from one list of rectangles, so the three always match. The picture keeps
inside the central 80% so it also works as a maskable icon.

    python3 tools/icon.py
"""

from pathlib import Path

from PIL import Image, ImageDraw

BG = "#1b2030"
RECTS = [  # x, y, w, h on the 16 x 16 grid, colour
    (2, 4, 12, 8, "#e3a87a"),  # shell
    (3, 5, 10, 3, "#f6d7a7"),  # label
    (5, 8, 6, 3, "#1b2030"),  # window
    (5, 9, 2, 1, "#f6d7a7"),  # left reel
    (9, 9, 2, 1, "#f6d7a7"),  # right reel
    (4, 6, 5, 1, "#c9785a"),  # a line on the label
]
OUT = Path(__file__).resolve().parent.parent / "apps/endless-lofi-web/static"


def svg() -> str:
    rects = "".join(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{c}"/>' for x, y, w, h, c in RECTS)
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" shape-rendering="crispEdges">'
        f'<rect width="16" height="16" rx="3" fill="{BG}"/>{rects}</svg>\n'
    )


def png(size: int) -> Image.Image:
    img = Image.new("RGB", (size, size), BG)
    d = ImageDraw.Draw(img)
    s = size / 16
    for x, y, w, h, c in RECTS:
        d.rectangle([round(x * s), round(y * s), round((x + w) * s) - 1, round((y + h) * s) - 1], fill=c)
    return img


if __name__ == "__main__":
    (OUT / "icon.svg").write_text(svg())
    for size in (192, 512):
        png(size).save(OUT / f"icon-{size}.png", optimize=True)
