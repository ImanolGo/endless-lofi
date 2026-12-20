#!/usr/bin/env python3
"""Make a randomized, level-matched A/B pair from two aligned stereo WAVs."""

import argparse
import json
import math
from pathlib import Path
import re
import secrets
import subprocess


def run(program, *args):
    return subprocess.run(
        [program, *map(str, args)], check=True, text=True, capture_output=True
    )


def stream(path):
    data = run(
        "ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries",
        "stream=channels,sample_rate,time_base,duration_ts", "-of", "json", path,
    )
    audio, = json.loads(data.stdout)["streams"]
    rate = int(audio["sample_rate"])
    if audio["channels"] != 2 or audio["time_base"] != f"1/{rate}":
        raise ValueError(f"{path} must have stereo audio and a sample-based clock")
    return rate, int(audio["duration_ts"])


def measure(path, window="anull"):
    result = run(
        "ffmpeg", "-nostdin", "-hide_banner", "-i", path, "-af",
        f"{window},loudnorm=print_format=json", "-f", "null", "-",
    )
    report = json.loads(re.findall(r"\{[^{}]*\}", result.stderr)[-1])
    loudness, peak = float(report["input_i"]), float(report["input_tp"])
    if not math.isfinite(loudness) or not math.isfinite(peak):
        raise ValueError(f"{path} has no measurable loudness in the selected window")
    return loudness, peak


def make_pair(sources, out, start, frames, target_lufs=-18.0):
    rates, lengths = zip(*(stream(source) for source in sources))
    if rates[0] != rates[1]:
        raise ValueError("the sources must have the same sample rate")
    if frames is None:
        if lengths[0] != lengths[1]:
            raise ValueError("the sources must have the same length or use --frames")
        frames = lengths[0] - start
    if start < 0 or frames <= 0 or start + frames > min(lengths):
        raise ValueError("the window must fit both sources")
    window = f"atrim=start_sample={start}:end_sample={start + frames}"
    measurements = [measure(path, window) for path in sources]
    # Use one target and static gain only. Give the louder peak 0.1 dB
    # clearance from the verification threshold to allow meter rounding.
    if not math.isfinite(target_lufs) or target_lufs > 0.0:
        raise ValueError("target loudness must be a finite nonpositive value")
    target = min(target_lufs, *(lufs - peak - 1.1 for lufs, peak in measurements))
    order = [0, 1]
    if secrets.randbelow(2):
        order.reverse()

    out.mkdir()
    review = out / "review"
    review.mkdir()
    key = {}
    loudness = []
    for label, i in zip(("A", "B"), order):
        destination = review / f"{label}.wav"
        gain = target - measurements[i][0]
        run(
            "ffmpeg", "-nostdin", "-v", "error", "-i", sources[i],
            "-af", f"{window},volume={gain:.6f}dB", "-map_metadata", "-1",
            "-c:a", "pcm_f32le", destination,
        )
        measured_lufs, measured_peak = measure(destination)
        if measured_peak > -1.0 or stream(destination) != (rates[0], frames):
            raise ValueError("written pair failed peak or alignment check")
        loudness.append(measured_lufs)
        key[label] = {
            "source": str(sources[i].resolve()), "source_slot": i + 1,
            "gain_db": gain, "lufs": measured_lufs, "dbtp": measured_peak,
        }
    if abs(loudness[0] - loudness[1]) > 0.2:
        raise ValueError("written pair differs by more than 0.2 LU")

    (out / "key.json").write_text(json.dumps({
        "start_frame": start, "frames": frames, "sample_rate_hz": rates[0],
        "target_lufs": target, "identity": key,
    }, indent=2) + "\n")
    print(review)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    parser.add_argument("out", type=Path, help="new directory under listening/")
    parser.add_argument("--start", type=int, default=0, help="start frame within both WAVs")
    parser.add_argument("--frames", type=int, help="number of frames to keep")
    parser.add_argument("--target-lufs", type=float, default=-18.0, help="maximum listening level")
    args = parser.parse_args()
    try:
        make_pair((args.first, args.second), args.out, args.start, args.frames, args.target_lufs)
    except subprocess.CalledProcessError as error:
        parser.exit(1, f"{error}\n{error.stderr}")
    except (OSError, ValueError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
