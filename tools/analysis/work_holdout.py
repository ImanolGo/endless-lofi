"""Measure complete Work listening fixtures. Usage: work_holdout.py FIXTURE ..."""

import argparse
import filecmp
import json
from pathlib import Path
import subprocess

import numpy as np


def read_json(folder, name):
    return json.loads((folder / name).read_text())


def verify_sparse(stock, candidate):
    baseline = read_json(stock, "fixture.json")
    trial = read_json(candidate, "fixture.json")
    if not trial.get("sparse_work_hook"):
        raise ValueError(f"{candidate}: expected an alternate-pass hook fixture")
    capture_fields = (
        "seed", "bank", "asset_sha256", "first_frame", "frames", "note_hash", "bars", "commands"
    )
    if any(baseline[key] != trial[key] for key in capture_fields):
        raise ValueError(f"{candidate}: stock and candidate capture metadata differ")

    section_start = {}
    rests = set()
    for bar in trial["bars"]:
        first = section_start.setdefault(bar["section_index"], bar["bar"])
        if bar["section"] in ("hook", "return") and (bar["bar"] - first) // bar["loop_bars"] % 2:
            rests.add(bar["bar"])
    track = trial["bars"][0]["track"]
    reference = read_json(stock, "score.json")["notes"]
    score = read_json(candidate, "score.json")["notes"]
    muted = []
    for original, note in zip(reference, score, strict=True):
        should_mute = note["track"] == track and note["part"] == "lead" and note["bar"] in rests
        # A boundary event may have been collected for the following track.
        if note["track"] == track and note.get("muted", False) != should_mute:
            raise ValueError(f"{candidate}: unexpected muted flag for note {note['id']}")
        if note.get("muted") and note["track"] == track:
            muted.append(note["id"])
        if {key: value for key, value in note.items() if key != "muted"} != original:
            raise ValueError(f"{candidate}: the underlying note schedule changed")
    for stem in ("keys", "pad", "counter", "bass", "drums"):
        wav = f"dry-{stem}.wav"
        if not filecmp.cmp(stock / wav, candidate / wav, shallow=False):
            raise ValueError(f"{candidate}: {stem} dry audio changed")
    mix_changed = not filecmp.cmp(stock / "mix.wav", candidate / "mix.wav", shallow=False)
    if bool(muted) != mix_changed:
        raise ValueError(f"{candidate}: final audio change does not match the saved rests")
    return len(muted)


def measure(folder):
    fixture = read_json(folder, "fixture.json")
    score = read_json(folder, "score.json")
    bars = fixture["bars"]
    first = fixture["first_frame"]
    frames = fixture["frames"]
    rate = fixture["sample_rate_hz"]
    if (
        fixture["mood"] != "work"
        or not fixture.get("whole_track")
        or len(bars) != bars[0]["track_bars"]
        or not fixture["mix_null"]["bit_identical"]
        or (score["clip_first_frame"], score["clip_end_frame"], score["sample_rate_hz"])
        != (first, first + frames, rate)
    ):
        raise ValueError(f"{folder}: expected a verified full Work track with score")
    track = bars[0]["track"]
    notes = [
        note for note in score["notes"]
        if note["track"] == track and bars[0]["bar"] <= note["bar"] <= bars[-1]["bar"]
    ]
    lead = [n for n in notes if n["part"] == "lead" and not n.get("muted")]
    high = [n for n in lead if n["midi"] >= 79 and n["velocity"] >= 0.55]
    lead_bars = len({n["bar"] for n in lead})
    audio = subprocess.check_output(
        ["ffmpeg", "-v", "error", "-i", str(folder / "mix.wav"), "-f", "f32le", "-"]
    )
    mix = np.frombuffer(audio, dtype="<f4").reshape(-1, 2)
    if len(mix) != frames or not np.isfinite(mix).all():
        raise ValueError(f"{folder}: mix frames differ from manifest or contain nonfinite samples")
    power = np.einsum("ij,ij->i", mix, mix) * 0.5
    edges = [bar["clip_frame"] for bar in bars] + [frames]
    sections = {}
    repeats = {}
    recurrence = []
    for bar, start, end in zip(bars, edges[:-1], edges[1:], strict=True):
        section = (bar["section_index"], bar["section"])
        sections.setdefault(section, []).append((start, end))
        # Compare envelope shape at the same bar position on adjacent passes
        # of a section. Actual bar markers account for any tempo drift.
        step_edges = np.linspace(start, end, 17, dtype=int)
        envelope = np.array(
            [
                10 * np.log10(max(float(power[lo:hi].mean()), 1e-12))
                for lo, hi in zip(step_edges[:-1], step_edges[1:], strict=True)
            ]
        )
        envelope -= envelope.mean()
        key = (section, bar["loop_bar"])
        if key in repeats:
            previous = repeats[key]
            norms = np.linalg.norm(previous) * np.linalg.norm(envelope)
            if norms > 0:
                recurrence.append(float(np.dot(previous, envelope) / norms))
        repeats[key] = envelope

    section_levels = []
    for (_, label), rows in sections.items():
        start, end = rows[0][0], rows[-1][1]
        mean_power = max(float(power[start:end].mean()), 1e-12)
        section_levels.append(
            {
                "section": label,
                "start_s": round(start / rate, 3),
                "rms_dbfs": round(10 * np.log10(mean_power), 2),
            }
        )
    hop = round(rate * 0.02)
    windows = power[:len(power) // hop * hop].reshape(-1, hop)
    levels = 10 * np.log10(np.maximum(windows.mean(axis=1), 1e-12))
    # Exclude fades into silence. This is a whole-mix rise, without source labels.
    rises = np.diff(levels)
    rises = rises[(levels[:-1] >= -60) & (rises > 0)]
    peak = np.abs(mix)
    peak_frame = int(np.argmax(peak)) // 2
    peak_level = float(peak.max())
    if peak_level == 0:
        raise ValueError(f"{folder}: the mix is silent")
    high_onsets = [n["frame"] + max(0, n["delay_frames"]) - first for n in high]
    lead_by_pitch = {}
    for note in high:
        pitch = note["midi"]
        lead_by_pitch[pitch] = lead_by_pitch.get(pitch, 0) + 1
    return {
        "seed": fixture["seed"],
        "revision": fixture["commit"],
        "bars": len(bars),
        "seconds": round(frames / rate, 3),
        "bpm": bars[0]["bpm"],
        "progression": bars[0]["progression"],
        "instruments": bars[0]["instruments"],
        "lead_notes": len(lead),
        "lead_bars": lead_bars,
        "high_lead_attacks": len(high),
        "repeated_high_pitch_max": max(lead_by_pitch.values(), default=0),
        "first_high_attack_s": round(min(high_onsets) / rate, 3) if high_onsets else None,
        "envelope_loop_correlation": round(float(np.median(recurrence)), 3) if recurrence else None,
        "envelope_loop_bar_pairs": len(recurrence),
        "rise_p99_db": round(float(np.percentile(rises, 99)), 2) if len(rises) else None,
        "peak_sample_dbfs": round(20 * np.log10(peak_level), 2),
        "peak_sample_s": round(peak_frame / rate, 3),
        "sections": section_levels,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixtures", type=Path, nargs="+")
    parser.add_argument("--against", type=Path, help="directory with the corresponding stock fixtures")
    args = parser.parse_args()
    rows = []
    for path in args.fixtures:
        row = measure(path)
        if args.against:
            row["muted_lead_notes"] = verify_sparse(args.against / path.name, path)
        rows.append(row)
    print(json.dumps(rows, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
