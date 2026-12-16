# Data and machine learning (optional)

> December 16, 2026. [PLAN4](PLAN4.md) supersedes the earlier priorities and reopens composition and model evaluation. The original decisions below are historical.

The rule-based composer is the product. This document follows [PLAN.md](PLAN.md) section 3, which replaced the earlier plan of a chord-and-melody transformer trained on Hooktheory and run with `tract` (decision 6 in PLAN.md).

## Why no neural model for now

- **The problem is not note choice.** Listeners already like the progressions. What needed work was timbre, mix, feel and structure (PLAN steps S1–S4), and a symbolic model fixes none of those.
- **Realtime neural audio does not fit the targets.** The open models that stream (Magenta RealTime) need desktop-class hardware; nothing runs in a browser or on a mid-range phone in realtime.
- **The datasets are a licensing problem.** Hooktheory data is CC BY-NC-SA at best, and Lakh MIDI contains copyrighted transcriptions.

## Where data helps: tables

1. **Groove** (S2, second half). The Groove MIDI Dataset (CC BY 4.0) has human drum performances with microtiming and velocity. `cargo xtask groove` reads it from `training/data/gmd` (never committed) and writes 58 templates (hip-hop, soul and funk beats at 60–100 bpm) as a `const` table, `groove_table.rs`: per step, a velocity and a timing push for the kick, snare and hats. Details in docs/ASSETS.md.
2. **Harmony** (S6, dropped). Chordonomicon has chord-transition counts that could weight or extend `theory::PROGRESSIONS`, but its data on Hugging Face is CC BY-NC 4.0 (checked 2026-12-11; an earlier note said MIT, from an unrelated repository; the authors' GitHub repository is Apache-2.0 but holds only code), so it can't be used (decision 4). No permissively licensed replacement was looked for: harmony is not the complaint.

## Later, only if needed

- A 1–5M-parameter GrooVAE-style humaniser, trained on the GTX 1650 in under a day and run from a hand-written forward pass, if the groove tables are not enough.
- A melody model, only after the loop-first composer and only if it beats the rules in a blind A/B. Small models meander; a motif repeated with one change is what the genre does.
- Offline generation of assets (textures, fills, one-shots) with an openly licensed model is possible. CC0 recordings are simpler.

Round 2's learned steps (PLAN2 L1–L3: sound-matched presets, a DDSP-style lead, a drum-hit VAE) were dropped when it closed: round 3 improves the synthesized models directly (PLAN3 S2) and finds neural synthesis not worth its cost here (PLAN3 section 2).

## Rules for any data or model

- Raw datasets live in `training/data/` (gitignored) and are never committed.
- Read the licence file of every dataset and model before use, and record it in `CREDITS.md` and `docs/ASSETS.md`. Nothing non-commercial or share-alike in the default build (PLAN decision 4).
- Anything learned ships as data the core can read without dependencies (`const` tables or a hand-written forward pass), so `endless-lofi-core` stays dependency-free.

Sources: [REFERENCES.md](REFERENCES.md) and PLAN.md's sources section.
