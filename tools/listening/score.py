#!/usr/bin/env python3
"""Rank possible clashes in an aligned PLAN4 score.json trace."""

import argparse
import json
import math
from collections import defaultdict
from itertools import combinations
from pathlib import Path


def pc(midi):
    return round(midi) % 12


def pcm_db(peak):
    return 20 * math.log10(peak)


def time_span(row, start, end):
    return max(start, row["first_frame"]), min(end, row["end_frame"])


def nearest(midi, classes):
    return next(
        (midi + shift for shift in (0, -1, 1, -2, 2)
         if (midi + shift) % 12 in classes),
        None,
    )


def inspect(trace):
    rate = trace["sample_rate_hz"]
    clip_start, clip_end = trace["clip_first_frame"], trace["clip_end_frame"]
    notes = {note["id"]: note for note in trace["notes"]}
    samples = {sample["id"]: sample for sample in trace["samples"]}
    activity = sorted(trace["activity"], key=lambda row: row["first_frame"])
    first_audible = {}
    for span in activity:
        first_audible.setdefault(span["id"], span["first_frame"])
    by_part = defaultdict(list)
    for note in trace["notes"]:
        if note["id"] in first_audible:
            by_part[note["part"]].append(note)
    for part in by_part.values():
        part.sort(key=lambda note: first_audible[note["id"]])
    ranked = defaultdict(list)

    def finding(category, spans, chord, start, end, **extra):
        # The bounding spans can have quiet gaps. The number of frames
        # above the floor limits the overlap estimate but cannot prove it.
        frames = min(end - start, *(s["frames_above_floor"] for s in spans))
        if frames < round(0.06 * rate):
            return
        involved = [notes[s["id"]] for s in spans]
        peak = min(s["peak"] for s in spans)
        low_midi = min(n["midi"] for n in involved)
        low_register = 1.0 + max(0.0, 60 - low_midi) / 36
        priority = frames / rate * math.sqrt(peak) * low_register
        ranked[category].append({
            "priority": priority,
            "render_time_s": round(start / rate, 4),
            "clip_time_s": round((start - clip_start) / rate, 4),
            "span_ms": round(frames * 1000 / rate, 1),
            "weaker_peak_dbfs": round(pcm_db(peak), 1),
            "bar": chord["bar"], "half": chord["half"],
            "chord": [chord["root_pc"], chord["quality"]],
            "voices": [
                {"id": n["id"], "midi": n["midi"], "part": n["part"],
                 "release": s["release"], "recording": samples.get(n["id"])}
                for s, n in zip(spans, involved)
            ],
            **extra,
        })

    chords = trace["chords"]
    for i, chord in enumerate(chords):
        limit = chords[i + 1]["frame"] if i + 1 < len(chords) else clip_end
        start, end = max(chord["frame"], clip_start), min(limit, clip_end)
        if end <= start:
            continue
        previous = chords[i - 1] if i else None
        tones = set(chord["pitch_classes"])
        old_tones = set(previous["pitch_classes"]) if previous else set()
        join = (
            previous is not None
            and chord["section_index"] == previous["section_index"]
            and chord["track"] == previous["track"]
            and chord["half"] == chord["loop_bar"] == 1
            and previous["loop_bar"] == previous["loop_bars"]
        )
        active = [s for s in activity if s["first_frame"] < end and s["end_frame"] > start]

        def followup(note):
            for other in by_part[note["part"]]:
                if other["frame"] < chord["grid_frame"] or other["id"] == note["id"]:
                    continue
                onset = first_audible[other["id"]]
                if onset < start:
                    continue
                if onset >= end:
                    break
                return {
                    "midi": other["midi"], "render_time_s": round(onset / rate, 4),
                    "stepwise_to_chord": (
                        0 < abs(round(other["midi"]) - round(note["midi"])) <= 2
                        and pc(other["midi"]) in tones
                    ),
                }
            return None

        for s in active:
            note = notes[s["id"]]
            pitch = pc(note["midi"])
            on, off = time_span(s, start, end)
            carried = note["frame"] < chord["grid_frame"]
            if carried and pitch in old_tones and pitch not in tones:
                midi = round(note["midi"])
                finding(
                    "loop_join_carry" if join else "chord_change_carry",
                    [s], chord, on, off,
                    common_tone=nearest(midi, old_tones & tones),
                    stepwise_target=nearest(midi, tones),
                    same_part_followup=followup(note),
                )
            if note["part"] == "bass" and not carried and pitch not in tones:
                finding("nonchord_bass", [s], chord, on, off, same_part_followup=followup(note))
        for a, b in combinations(active, 2):
            left, right = notes[a["id"]], notes[b["id"]]
            if left["id"] == right["id"]:
                continue
            distance = abs(round(left["midi"]) - round(right["midi"]))
            lo = min(left["midi"], right["midi"])
            roles = {left["part"], right["part"]}
            place = "loop_join" if join else "other"
            on_a, off_a = time_span(a, start, end)
            on_b, off_b = time_span(b, start, end)
            on, off = max(on_a, on_b), min(off_a, off_b)
            if 1 <= distance <= 2 and lo < 60:
                finding("low_seconds", [a, b], chord, on, off, position=place)
            if distance % 12 in (1, 11) and roles.intersection({"lead", "counter"}):
                finding("melodic_semitones", [a, b], chord, on, off, position=place)
            interval = (pc(left["midi"]) - chord["root_pc"]) % 12
            if (
                (left["part"] != right["part"] or distance > 0) and distance % 12 == 0
                and interval in (3, 4) and pc(left["midi"]) in tones
            ):
                finding("doubled_thirds", [a, b], chord, on, off, position=place)
    return ranked


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    parser.add_argument("--top", type=int, default=5, help="findings per category")
    args = parser.parse_args()
    if args.top < 1:
        parser.error("--top must be positive")
    trace = json.loads(args.trace.read_text())
    result = {
        category: sorted(rows, key=lambda row: -row["priority"])[:args.top]
        for category, rows in sorted(inspect(trace).items())
    }
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
