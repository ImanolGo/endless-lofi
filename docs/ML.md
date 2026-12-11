# Data and machine learning (optional)

The rule-based composer is the product. This document follows [PLAN.md](PLAN.md) section 3, which replaced the earlier plan of a chord-and-melody transformer trained on Hooktheory and run with `tract` (decision 6 in PLAN.md).

## Why no neural model for now

- **The problem is not note choice.** Listeners already like the progressions. What needed work was timbre, mix, feel and structure (PLAN steps S1–S4), and a symbolic model fixes none of those.
- **Realtime neural audio does not fit the targets.** The open models that stream (Magenta RealTime) need desktop-class hardware; nothing runs in a browser or on a mid-range phone in realtime.
- **The datasets are a licensing problem.** Hooktheory data is CC BY-NC-SA at best, and Lakh MIDI contains copyrighted transcriptions.

## Where data helps: tables

1. **Groove** (S2, second half). The Groove MIDI Dataset (CC BY 4.0) has human drum performances with microtiming and velocity. `cargo xtask groove` will read it from `training/data/` (never committed), extract per-instrument offset and velocity templates for hip-hop and soul grooves at 60–100 bpm, and write them as `const` tables into `drums.rs`, credited in `CREDITS.md`, `docs/ASSETS.md` and `docs/REFERENCES.md`.
2. **Harmony** (S6, optional). Chordonomicon (MIT) gives chord-transition counts. Filtered for jazz, soul and R&B, they can weight or extend `theory::PROGRESSIONS`.

## Later, only if needed

- A 1–5M-parameter GrooVAE-style humaniser, trained on the GTX 1650 in under a day and run from a hand-written forward pass, if the groove tables are not enough.
- A melody model, only after the loop-first composer and only if it beats the rules in a blind A/B. Small models meander; a motif repeated with one change is what the genre does.
- Offline generation of assets (textures, fills, one-shots) with an openly licensed model is possible. CC0 recordings are simpler.

## Rules for any data or model

- Raw datasets live in `training/data/` (gitignored) and are never committed.
- Read the licence file of every dataset and model before use, and record it in `CREDITS.md` and `docs/ASSETS.md`. Nothing non-commercial or share-alike in the default build (PLAN decision 4).
- Anything learned ships as data the core can read without dependencies (`const` tables or a hand-written forward pass), so `endless-lofi-core` stays dependency-free.

Sources: [REFERENCES.md](REFERENCES.md) and PLAN.md's sources section.
