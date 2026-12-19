"""Compare the envelope and stereo field of complete Work fixture pairs."""

import argparse
import json
from pathlib import Path
import subprocess

import numpy as np

from work_holdout import compare_long_form, read_json


def load_mix(folder, frames):
    audio = subprocess.check_output(
        ["ffmpeg", "-v", "error", "-i", str(folder / "mix.wav"), "-f", "f32le", "-"]
    )
    mix = np.frombuffer(audio, dtype="<f4").reshape(-1, 2)
    if len(mix) != frames or not np.isfinite(mix).all():
        raise ValueError(f"{folder}: invalid audio for fixture")
    return mix


def power_db(power):
    return 10 * np.log10(np.maximum(power, 1e-20))


def band_energy(signal, window, band):
    usable = len(signal) // len(window) * len(window)
    blocks = signal[:usable].reshape(-1, len(window)) * window
    spectrum = np.fft.rfft(blocks, axis=1)[:, band]
    return float(np.sum(np.abs(spectrum) ** 2))


def profile(mix, rate):
    mid = (mix[:, 0] + mix[:, 1]) * 0.5
    side = (mix[:, 0] - mix[:, 1]) * 0.5
    # Match the audit's approximate 23 ms envelope window and 50% overlap.
    frame = round(rate * 512 / 22_050)
    hop = frame // 2
    powers = (mid[:len(mid) // hop * hop] ** 2).reshape(-1, hop).sum(axis=1)
    envelope = power_db((powers[:-1] + powers[1:]) / (2 * hop))
    level_window = 3 * rate
    level_samples = mid[:len(mid) // level_window * level_window]
    levels = power_db((level_samples ** 2).reshape(-1, level_window).mean(axis=1))
    window = np.hanning(8192).astype(np.float32)
    frequencies = np.fft.rfftfreq(len(window), d=1 / rate)
    low = (frequencies >= 20) & (frequencies < 200)
    metrics = {
        "seconds": len(mix) / rate,
        "env_p95_p50_db": np.percentile(envelope, 95) - np.median(envelope),
        "level_std_3s_db": np.std(levels),
        "side_mid_db": power_db(np.mean(side ** 2) / np.mean(mid ** 2)),
        "side_mid_20_200_hz_db": power_db(
            band_energy(side, window, low) / band_energy(mid, window, low)
        ),
        "lr_correlation": np.corrcoef(mix.T)[0, 1],
    }
    return {name: float(value) for name, value in metrics.items()}


def compare(short, long):
    compare_long_form(short, long)
    old = read_json(short, "fixture.json")
    new = read_json(long, "fixture.json")
    rate = new["sample_rate_hz"]
    join = next(bar["clip_frame"] for bar in old["bars"] if bar["section"] == "outro")
    outro = next(bar["clip_frame"] for bar in new["bars"] if bar["section"] == "outro")
    previous_mix = load_mix(short, old["frames"])
    short_profile = profile(previous_mix, rate)
    short_body = profile(previous_mix[:join], rate)
    del previous_mix
    longer_mix = load_mix(long, new["frames"])
    return {
        "seed": new["seed"],
        "short": short_profile,
        "long": profile(longer_mix, rate),
        "short_body": short_body,
        "long_body": profile(longer_mix[:join], rate),
        "reprise": profile(longer_mix[join:outro], rate),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("short_root", type=Path, help="directory with the shorter Work fixtures")
    parser.add_argument("long", type=Path, nargs="+", help="complete longer Work fixtures")
    args = parser.parse_args()
    report = [compare(args.short_root / long.name, long) for long in args.long]
    print(json.dumps(report, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
