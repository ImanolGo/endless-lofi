# Audio analysis scripts

Development tools, not part of the build. They produced the measurements in [docs/RESEARCH.md](../../docs/RESEARCH.md).

For the engine's own output, use `cargo xtask audit [seconds] [seed]` instead. It renders in memory and computes the same columns as `measure.py` (except onsets and the harmonic-percussive split, which it replaces with the drum-to-music ratio of the real buses), plus the loop self-similarity of `repeat.py`. On seed 2026 it reproduces the RESEARCH.md table to within 0.1.

Keep these scripts for measuring other audio, such as reference tracks:

```bash
uv venv .venv && uv pip install --python .venv/bin/python numpy scipy librosa soundfile pyloudnorm
.venv/bin/python tools/analysis/measure.py reference.wav   # first 10 minutes
.venv/bin/python tools/analysis/repeat.py  reference.wav   # loop self-similarity
```

For the deeper comparison in [docs/RESEARCH2.md](../../docs/RESEARCH2.md) (octave bands, stereo width per band, noise floor, spectral flux, pump), measure each file to JSON and print the medians per group:

```bash
uv pip install --python .venv/bin/python matplotlib   # only if you plot
ls refs/*.wav | xargs -P 6 -I{} sh -c '.venv/bin/python tools/analysis/deep.py "$1" "m/refs/$(basename "$1" .wav).json"' _ {}
.venv/bin/python tools/analysis/summarize.py references=m/refs focus=m/focus
```

Reference audio stays out of the repository: Creative Commons tracks in `listening/` or `training/`, and commercial tracks in `listening/refs-commercial/` (never committed, never trained on).
