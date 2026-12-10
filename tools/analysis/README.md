# Audio analysis scripts

Development tools, not part of the build. They produced the measurements in [docs/RESEARCH.md](../../docs/RESEARCH.md).

```bash
uv venv .venv && uv pip install --python .venv/bin/python numpy scipy librosa soundfile pyloudnorm
.venv/bin/python tools/analysis/measure.py listening/phase0/focus-30min-seed2026.wav   # first 10 minutes
.venv/bin/python tools/analysis/repeat.py  listening/phase0/focus-30min-seed2026.wav   # loop self-similarity
```

[docs/PLAN.md](../../docs/PLAN.md) step S0 replaces most of this with `cargo xtask audit`.
