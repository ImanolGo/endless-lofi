#!/usr/bin/env python3
"""Compare matched PLAN4 movement fixtures and report the applied pitch factors."""

import argparse
from array import array
import json
import math
from pathlib import Path
import subprocess
import sys


def load(folder):
    return tuple(json.loads((folder / f"{name}.json").read_text()) for name in ("fixture", "score"))


def read_stem(path, start, end):
    return subprocess.check_output([
        "ffmpeg", "-v", "error", "-nostdin", "-i", str(path),
        "-af", f"atrim=start_sample={start}:end_sample={end}",
        "-f", "f32le", "-",
    ])


def floats(data):
    result = array("f")
    result.frombytes(data)
    if sys.byteorder != "little":
        result.byteswap()
    return result


def compare_wav(a, b):
    if len(a) != len(b):
        raise ValueError("the stereo excerpts have different lengths")
    if a == b:
        return {"bit_identical": True}
    a, b = floats(a), floats(b)
    reference = math.fsum(x * x for x in a)
    error = math.fsum((x - y) ** 2 for x, y in zip(a, b))
    return {
        "bit_identical": False,
        "difference_dbfs": db(error / len(a)),
        "difference_relative_db": db(error / reference) if reference else None,
    }


def db(power):
    return round(10 * math.log10(power), 2) if power else None


def cents(ratio):
    return 1200 * math.log2(ratio)


def pitch_rows(score, part, start, end):
    notes = {n["id"]: n for n in score["notes"] if not part or n["part"] == part}
    samples = {s["id"]: s for s in score["samples"]}
    grouped = {}
    rate = score["sample_rate_hz"]
    for row in score["pitch"]:
        if row["id"] not in notes or not start <= row["frame"] < end:
            continue
        grouped.setdefault(row["id"], []).append(row)
    result = []
    for id, rows in grouped.items():
        note = notes[id]
        nominal = samples.get(id, {}).get("nominal_step")
        values = [
            cents(row["source_samples_per_frame"] / nominal if nominal else row["voice_ratio"])
            for row in rows
        ]
        result.append({
            "id": id, "part": note["part"], "midi": note["midi"],
            "nominal_onset_s": round((note["frame"] + note["delay_frames"]) / rate, 5),
            "first_age_ms": round(rows[0]["age_frames"] * 1000 / rate, 2),
            "first_cents": round(values[0], 3),
            "range_cents": [round(min(values), 3), round(max(values), 3)],
        })
    return result


def delay_ranges(score, start, end):
    points = [p for p in score["delays"] if start <= p["frame"] < end]
    taps = [
        ("keys_chorus", 0), ("keys_chorus", 1), ("pad_chorus", 0), ("pad_chorus", 1),
        ("azimuth", None), ("wow", None), ("echo", None),
    ]
    return {
        key if channel is None else f"{key}_{'lr'[channel]}": delay_range(points, key, channel)
        for key, channel in taps
    }


def delay_range(points, key, channel):
    values = []
    for a, b in zip(points, points[1:]):
        if a[key] is None or b[key] is None:
            continue
        frames = b["track_frame"] - a["track_frame"]
        if frames <= 0 or frames != b["frame"] - a["frame"]:
            continue
        x, y = (a[key], b[key]) if channel is None else (a[key][channel], b[key][channel])
        ratio = 1 - (y - x) / frames
        if ratio > 0:
            values.append(cents(ratio))
    return [round(min(values), 3), round(max(values), 3)] if values else None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("variants", type=Path, nargs="+")
    parser.add_argument("--start", type=float, required=True, help="first render time in seconds")
    parser.add_argument("--end", type=float, required=True, help="exclusive render end in seconds")
    parser.add_argument("--stems", default="mix", help="comma-separated WAV names without extension")
    parser.add_argument("--part", choices=["bass", "keys", "lead", "counter", "pad"])
    args = parser.parse_args()
    base, base_score = load(args.baseline)
    first, rate = base["first_frame"], base["sample_rate_hz"]
    start, end = round(args.start * rate), round(args.end * rate)
    if not first <= start < end <= first + base["frames"]:
        parser.error("analysis range must fit the fixture")
    files = args.stems.split(",")
    base_wavs = {name: read_stem(args.baseline / f"{name}.wav", start - first, end - first) for name in files}
    outputs = [{
        "mode": base["movement"], "pitch": pitch_rows(base_score, args.part, start, end),
        "read_head_cents": delay_ranges(base_score, start, end),
    }]
    for folder in args.variants:
        meta, score = load(folder)
        for key in ("mood", "seed", "bank", "asset_sha256", "first_frame", "frames", "sample_rate_hz", "commands", "note_hash"):
            if meta[key] != base[key]:
                parser.error(f"{folder} differs in {key}")
        for key in ("notes", "samples", "chords"):
            if score[key] != base_score[key]:
                parser.error(f"{folder} differs in scheduled {key}")
        outputs.append({
            "mode": meta["movement"],
            "stems": {
                name: compare_wav(base_wavs[name], read_stem(folder / f"{name}.wav", start - first, end - first))
                for name in files
            },
            "pitch": pitch_rows(score, args.part, start, end),
            "read_head_cents": delay_ranges(score, start, end),
        })
    print(json.dumps(outputs, indent=2))


if __name__ == "__main__":
    main()
