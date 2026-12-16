"""Export the shared Espresso radio to desktop, web and Android icons.

Run python3 tools/icon.py with Pillow installed. Rust supplies both grids
from the actual in-scene drawing, at the Focus station with the meter on.
"""
import subprocess
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "apps/endless-lofi-web/static"
MIPMAP = ROOT / "apps/endless-lofi-android/app/src/main/res/mipmap-xxxhdpi"

BG = "#1b2030"  # the app's background

def pixels(data: bytes, grid: int) -> dict[tuple[int, int], str]:
    assert len(data) == grid * grid * 4
    return {(i % grid, i // grid): "#" + data[i*4:i*4+3].hex()
            for i in range(grid * grid) if data[i*4+3]}


def mono(px):
    # Cut out the smoked glass so the slats, tuner and meter show.
    return {p: c for p, c in px.items() if c != "#16141b"}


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



if __name__ == "__main__":
    raw = subprocess.check_output(
        ["cargo", "run", "-q", "-p", "endless-lofi-ui", "--example", "icon_rgba"], cwd=ROOT
    )
    small, large = pixels(raw[:4096], 32), pixels(raw[4096:], 64)
    (OUT / "favicon.svg").write_text(svg(32, small))
    (OUT / "icon.svg").write_text(svg(64, large))
    (OUT / "icon-mono.svg").write_text(svg(64, mono(large), ink=True))
    png(small, 32, 1).save(OUT / "icon-32.png", optimize=True)
    png(large, 64, 3).save(OUT / "icon-192.png", optimize=True)
    png(large, 64, 8).save(OUT / "icon-512.png", optimize=True)
    png(large, 64, 6, pad=64).save(OUT / "icon-maskable-512.png", optimize=True)
    png(large, 64, 3).save(MIPMAP / "ic_launcher.png", optimize=True)
    # Centre the 240 px cabinet within the 432 px adaptive layer.
    png(large, 64, 4, pad=88, bg=None).save(MIPMAP / "ic_launcher_foreground.png", optimize=True)
    ink = {p: "#ffffff" for p in mono(large)}
    png(ink, 64, 4, pad=88, bg=None).save(MIPMAP / "ic_launcher_monochrome.png", optimize=True)
