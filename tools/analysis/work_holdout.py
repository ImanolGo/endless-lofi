"""Measure complete Work listening fixtures. Usage: work_holdout.py FIXTURE ..."""

import argparse
import filecmp
import json
from pathlib import Path
import subprocess

import numpy as np


def read_json(folder, name):
    return json.loads((folder / name).read_text())


def correlation(previous, current):
    a = previous.ravel()
    b = current.ravel()
    norms = np.linalg.norm(a) * np.linalg.norm(b)
    if norms > 0:
        return float(np.clip(np.dot(a, b) / norms, -1.0, 1.0))
    return None


def spectral_shape(mono, step_edges, rate):
    """Relative octave-band levels, with overall step level removed."""
    spectrum_size = 2048
    windows = np.lib.stride_tricks.sliding_window_view(mono, spectrum_size)
    starts = (step_edges[:-1] + step_edges[1:] - spectrum_size) // 2
    starts = np.clip(starts, 0, len(windows) - 1)
    frames = windows[starts] * np.hanning(spectrum_size)
    power = np.abs(np.fft.rfft(frames, axis=1)) ** 2
    freqs = np.fft.rfftfreq(spectrum_size, d=1 / rate)
    bands = np.searchsorted(freqs, [25, 50, 100, 200, 400, 800, 1600, 3200, 6400, 12800])
    energy = np.array([
        power[:, lo:hi].sum(axis=1)
        for lo, hi in zip(bands[:-1], bands[1:], strict=True)
    ])
    db = 10 * np.log10(np.maximum(energy, 1e-12))
    # Remove each step's level, then the bar's average spectral colour.
    db -= db.mean(axis=0, keepdims=True)
    return db - db.mean(axis=1, keepdims=True)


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


def compare_long_form(stock, candidate):
    baseline = read_json(stock, "fixture.json")
    trial = read_json(candidate, "fixture.json")
    shared = ("seed", "mood", "bank", "sample_rate_hz", "asset_sha256", "first_frame")
    long_form = trial.get("long_work_form") or trial.get("replay_version") == 2
    if not long_form or any(baseline[k] != trial[k] for k in shared):
        raise ValueError(f"{candidate}: expected an aligned longer Work fixture")
    rate = trial["sample_rate_hz"]
    if not 240 <= trial["frames"] / rate <= 360:
        raise ValueError(f"{candidate}: duration outside the Work audition range")
    old_bars, new_bars = baseline["bars"], trial["bars"]
    body = len(old_bars)
    while body and old_bars[body - 1]["section"] == "outro":
        body -= 1
    coda = len(new_bars)
    while coda and new_bars[coda - 1]["section"] == "outro":
        coda -= 1
    if not 0 < body < coda or len(old_bars) - body != len(new_bars) - coda:
        raise ValueError(f"{candidate}: original outro length or added body is missing")

    fields = (
        "bar", "clip_frame", "section_index", "section", "loop_bar", "loop_bars",
        "bpm", "kit", "instruments", "progression", "key"
    )
    for old, new in zip(old_bars[:body], new_bars[:body], strict=True):
        if any(old[key] != new[key] for key in fields):
            raise ValueError(f"{candidate}: original body timeline changed")
    added = {}
    for bar in new_bars[body:coda]:
        added.setdefault(bar["section_index"], []).append(bar)
    sections = []
    for i, bars in enumerate(added.values()):
        first = bars[0]
        expected = "return" if i % 2 else "groove"
        if first["section"] != expected or len(bars) % first["loop_bars"] or len(bars) > 32:
            raise ValueError(f"{candidate}: extension must alternate complete loop passes")
        sections.append(
            {
                "section": first["section"], "bars": len(bars),
                "start_s": round(first["clip_frame"] / rate, 3),
            }
        )
    return {
        "stock_seconds": round(baseline["frames"] / rate, 3),
        "stock_outro_s": round(old_bars[body]["clip_frame"] / rate, 3),
        "outro_s": round(new_bars[coda]["clip_frame"] / rate, 3),
        "added_sections": sections,
    }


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
    mono = mix.mean(axis=1)
    edges = [bar["clip_frame"] for bar in bars] + [frames]
    sections = {}
    repeats = {}
    recurrence = []
    spectral_recurrence = []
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
        spectrum = spectral_shape(mono, step_edges, rate)
        key = (section, bar["loop_bar"])
        if key in repeats:
            previous_envelope, previous_spectrum = repeats[key]
            envelope_corr = correlation(previous_envelope, envelope)
            spectral_corr = correlation(previous_spectrum, spectrum)
            if envelope_corr is not None:
                recurrence.append(envelope_corr)
            if spectral_corr is not None:
                spectral_recurrence.append(spectral_corr)
        repeats[key] = (envelope, spectrum)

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
        "spectral_loop_correlation": (
            round(float(np.median(spectral_recurrence)), 3) if spectral_recurrence else None
        ),
        "spectral_loop_bar_pairs": len(spectral_recurrence),
        "rise_p99_db": round(float(np.percentile(rises, 99)), 2) if len(rises) else None,
        "peak_sample_dbfs": round(20 * np.log10(peak_level), 2),
        "peak_sample_s": round(peak_frame / rate, 3),
        "sections": section_levels,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixtures", type=Path, nargs="+")
    comparison = parser.add_mutually_exclusive_group()
    comparison.add_argument("--against", type=Path, help="directory with the corresponding stock fixtures")
    comparison.add_argument(
        "--against-form", type=Path, help="directory with the shorter Work control fixtures"
    )
    args = parser.parse_args()
    rows = []
    for path in args.fixtures:
        row = measure(path)
        if args.against:
            row["muted_lead_notes"] = verify_sparse(args.against / path.name, path)
        if args.against_form:
            row.update(compare_long_form(args.against_form / path.name, path))
        rows.append(row)
    print(json.dumps(rows, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
