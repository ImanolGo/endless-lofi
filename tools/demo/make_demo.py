#!/usr/bin/env python3
"""Make the README's demo: docs/media/demo.mp4 (with sound) and demo.gif.

Five moods, about 6 s each from the hook of their first track, crossfaded.
The picture is the real web app, recorded in headless Chromium through the
DevTools screencast (record.mjs). The sound is the engine's own render of the
same mood and seed (render_wav): the engine is deterministic, so it is what
the page played, without recording audio from a browser.

Needs chromium, node 22 or newer and ffmpeg. Run from the repository root:

    python3 tools/demo/make_demo.py [seed]

It builds and serves the web app itself (cargo xtask web serve, port 8094).
"""

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

MOODS = ["work", "focus", "energize", "relax", "sleep"]
CLIP, FADE = 6.0, 0.6  # seconds per mood, crossfade
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "docs/media"
PORT = 8094


def run(*cmd, **kw):
    return subprocess.run([str(c) for c in cmd], check=True, **kw)


def wait_for(url, seconds):
    for _ in range(seconds):
        try:
            urllib.request.urlopen(url, timeout=2)
            return
        except OSError:
            time.sleep(1)
    sys.exit(f"{url} did not answer")


def hook_start(mood, seed, wav):
    """Renders 75 s of the mood and returns when track 1's hook starts."""
    env = os.environ.copy()
    # The forest uses the room's crickets.
    if mood == "sleep":
        env["ENDLESS_LOFI_PLACE"] = "room"
    log = run("cargo", "run", "-q", "--release", "--example", "render_wav", "--",
              mood, 75, wav, seed, cwd=ROOT, env=env, capture_output=True, text=True)
    text = log.stdout + log.stderr
    m = re.search(r"(\d+):(\d+)\s+hook", text)
    if not m:
        sys.exit(f"no hook in {mood}'s first 75 s")
    return int(m[1]) * 60 + int(m[2])


def clip(work, mood, seed):
    wav = work / f"{mood}.wav"
    start = hook_start(mood, seed, wav) + 1
    frames = work / mood
    run("node", HERE / "record.mjs", f"http://localhost:{PORT}/#mood={mood}&seed={seed}",
        frames, start, CLIP + 0.2)
    rec = json.loads((frames / "times.json").read_text())
    t = rec["times"]
    if len(t) < 2 or t[-1] - t[0] < CLIP or any(b - a > 0.4 for a, b in zip(t, t[1:])):
        raise RuntimeError(f"{mood} capture dropped frames. Record again with the machine idle.")
    lines = ["ffconcat version 1.0"]
    for i in range(len(t)):
        dur = t[i + 1] - t[i] if i + 1 < len(t) else 0.04
        lines += [f"file f{i:05d}.jpg", f"duration {dur:.4f}"]
    lines.append(f"file f{len(t) - 1:05d}.jpg")
    (frames / "list.txt").write_text("\n".join(lines) + "\n")
    out = work / f"{mood}.mkv"
    run("ffmpeg", "-loglevel", "error", "-y",
        "-f", "concat", "-safe", "0", "-i", frames / "list.txt",
        "-ss", f"{rec['offset']:.3f}", "-t", CLIP, "-i", wav,
        "-vf", "fps=30,format=yuv420p", "-t", CLIP,
        "-c:v", "libx264", "-crf", "18", "-c:a", "pcm_s16le", out)
    return out


def assemble(clips):
    inputs = [a for c in clips for a in ("-i", c)]
    v, a, parts = "[0:v]", "[0:a]", []
    for i in range(1, len(clips)):
        parts.append(f"{v}[{i}:v]xfade=transition=fade:duration={FADE}"
                     f":offset={i * (CLIP - FADE):.2f}[v{i}]")
        parts.append(f"{a}[{i}:a]acrossfade=d={FADE}[a{i}]")
        v, a = f"[v{i}]", f"[a{i}]"
    end = len(clips) * (CLIP - FADE) + FADE
    parts.append(f"{a}afade=t=in:d=0.3,afade=t=out:st={end - 1.2:.2f}:d=1.2[aout]")
    parts.append(f"{v}fade=t=out:st={end - 0.8:.2f}:d=0.8[vout]")
    mp4 = OUT / "demo.mp4"
    run("ffmpeg", "-loglevel", "error", "-y", *inputs, "-filter_complex", ";".join(parts),
        "-map", "[vout]", "-map", "[aout]", "-c:v", "libx264", "-crf", "24",
        "-preset", "slow", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "160k",
        "-movflags", "+faststart", mp4)
    run("ffmpeg", "-loglevel", "error", "-y", "-i", mp4, "-vf",
        "fps=12,scale=720:-1:flags=lanczos,split[a][b];"
        "[a]palettegen=max_colors=96:stats_mode=diff[p];"
        "[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle",
        OUT / "demo.gif")


def main():
    seed = sys.argv[1] if len(sys.argv) > 1 else "1"
    OUT.mkdir(parents=True, exist_ok=True)
    (ROOT / "target").mkdir(exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix="demo-", dir=ROOT / "target"))
    server = subprocess.Popen(["cargo", "run", "-q", "-p", "xtask", "--", "web", "serve", str(PORT)],
                              cwd=ROOT, stdout=subprocess.DEVNULL)
    chrome = subprocess.Popen(["chromium", "--headless=new", "--disable-gpu", "--remote-debugging-port=9222",
                               f"--user-data-dir={work / 'profile'}", "--hide-scrollbars",
                               "--autoplay-policy=no-user-gesture-required", "--mute-audio", "about:blank"],
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        wait_for(f"http://localhost:{PORT}/", 600)
        wait_for("http://127.0.0.1:9222/json/version", 30)
        # One at a time: a background tab sends no frames.
        assemble([clip(work, m, seed) for m in MOODS])
    finally:
        chrome.terminate()
        server.terminate()
        shutil.rmtree(work, ignore_errors=True)
    for f in ("demo.mp4", "demo.gif"):
        print(f"{OUT / f}  {(OUT / f).stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
