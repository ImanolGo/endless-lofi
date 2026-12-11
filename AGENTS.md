# AGENTS.md

Instructions for AI coding agents (and humans) working in this repo.

## What this project is

endless-lofi generates never-ending lo-fi music on the device, in pure Rust. It targets desktop, Android and web (WASM) from one core crate. Read `README.md`, then `docs/ARCHITECTURE.md`, before making non-trivial changes. The current direction and the order of work are in `docs/PLAN.md`; where it disagrees with an older document, the plan wins. Sound and instrument work follows `docs/SOUND.md`. Sources for design decisions are in `docs/REFERENCES.md`. Add to it when you rely on a new paper, dataset or asset source.

## Commands

```bash
cargo fmt --all                                  # format (CI enforces)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --release                 # tests render audio, so use release
cargo run --release --example render_wav -- focus 60 out.wav [seed]
cargo xtask audit [seconds] [seed]              # mix measurements per mood (docs/RESEARCH.md)
cargo xtask assets                               # rebuild the drum kits from assets/manifest.toml
cargo run --release -p endless-lofi-desktop -- relax
cargo check -p endless-lofi-core --target wasm32-unknown-unknown
```

On Linux, the desktop app needs `libasound2-dev`.

## Hard rules

1. **Pure Rust for the engine and the UI.** No C/C++ dependencies in `endless-lofi-core`, and no musical or audio logic outside Rust. Two exceptions, both platform glue only: a small hand-written AudioWorklet script on the web, and a thin Kotlin shell on Android (media session, foreground service, audio focus). Python is allowed for development tools in `tools/`; it is never part of a build.
2. **`endless-lofi-core` stays dependency-free and platform-free.** No I/O, no threads, no `std::time`, no platform APIs. It must build for `wasm32-unknown-unknown` and Android. Discuss before adding any dependency. The core may play samples: it receives already-decoded `f32` buffers before playback. Reading and decoding files lives in a separate crate (`endless-lofi-assets`), which may embed a default kit in the binary.
3. **Real-time safety in the audio path.** Nothing reachable from `Engine::render` may allocate, lock, block, do I/O, or panic on valid input. Preallocate in constructors. Use `try_recv` and lock-free queues to talk to the audio thread.
4. **Determinism.** All randomness goes through `rng::Rng`, seeded from the engine seed. The same seed and the same sequence of commands must produce bit-identical audio. Never use `rand` with OS entropy inside the core.
5. **Licensing.** Never add an audio asset, dataset or model without recording its source, author and license in `CREDITS.md` and `docs/ASSETS.md`. Never add assets under "all rights reserved" or unclear terms. Code stays MIT OR Apache-2.0.
6. **No sound-breaking changes without listening.** If you change composition, synthesis or FX, render before and after with the same seed (`render_wav`), describe the audible difference in the PR, and include `cargo xtask audit` before and after. Tests check that audio is finite, non-silent and peaks at or below 1.0. They cannot check that it sounds good.

## Code map

| File | Responsibility |
|---|---|
| `crates/endless-lofi-core/src/engine.rs` | Conductor (a loop per track and its sections, transitions), composers (chords, bass, the hook and its answers, drums), performer (drum feel, swing, centred jitter), mixer |
| `src/melody.rs` | Melody: motifs and their variations, phrase forms, call and response, realizing scale steps over a chord |
| `src/drums.rs` | Drum grooves as step strings per instrument (accents, ghost notes, maybe-hits), tagged by mood; section-end fills; `Feel`: per-track timing and accent shape per instrument (ranges per mood in `mood.rs`) |
| `src/bassline.rs` | Bass lines: patterns of chord degrees per bar, approach notes, walk-ups into sections |
| `src/arrange.rs` | Layers (keys, bass, drums, pad, lead, counter) and comping styles for the keys |
| `src/song.rs` | Song form: a track's sections (intro, groove, hook, B, breakdown, return, outro), their layers and lengths |
| `src/mood.rs` | `Mood` enum and the per-mood parameter ranges (keep in sync with `docs/MOODS.md`) |
| `src/theory.rs` | Chord qualities, progression library (tagged by mood), scales, chord scales |
| `src/voicing.rs` | Chord voicings: styles (close, drop 2, rootless, shell, spread), voice leading, registers |
| `src/harmony.rs` | Harmony: the chords of a track's loop per half bar (harmonic rhythm, tritone subs), and approach chords into sections |
| `src/synth.rs` | Instrument presets (`Inst` → `Patch`, varied per track) and voices: e-piano (3 FM pairs), FM vibraphone and bells, organ, Karplus-Strong plucks (pick position, body), flute, polyBLEP pads, basses, an 808-style drum kit (kick, snare, hats) varied per track, rimshot, shaker |
| `src/control.rs` | `Command`: every control a UI has (play, pause, mood, textures, skip, seed, sleep timer, volume), applied with `Engine::apply` |
| `src/fx.rs` | Filters, saturation (`drive`), sidechain ducker, bus compressor, lookahead limiter, drum crunch (sample-rate and bit reduction), wow and flutter, reverb, vinyl, ambience textures (rain, tape hiss, room tone) |
| `src/rng.rs` | Deterministic xorshift PRNG |
| `src/sampler.rs` | `SampleBank`: sampled drum kits by lane, velocity layer and round robin, handed over with `Engine::load_samples` |
| `crates/endless-lofi-assets` | The embedded drum kits (`data/drums.lofikit`, built by `cargo xtask assets` from `assets/manifest.toml`), their file format, `drum_bank()` (feature `engine`). No dependencies |
| `apps/endless-lofi-desktop` | cpal terminal player; `Command`s go to the audio thread and `Status` comes back over lock-free `rtrb` queues |
| `xtask` | Development tasks with dependencies the core can't have: `cargo xtask loudness` and the loudness test (`ebur128`); `cargo xtask assets` (`src/kits.rs`: downloads, treats and packs the drum kits); `cargo xtask audit` (`src/audit.rs`: drum-to-music ratio from `Engine::render_stems`, crest, punch, level spread, low-end width, roll-off, loop self-similarity) |

## Conventions

- Audio is `f32` with interleaved stereo `[L, R, ...]` at any sample rate. Never hardcode 44.1/48 kHz; derive from `sr`.
- Musical time: 16 steps per bar; a loop of 4 or 8 bars; sections of 4 to 32 bars, planned per track in `song.rs` (2–3 minutes).
- Keep musical numbers (tempo ranges, densities) in `mood.rs`, not scattered through code.
- Prefer small, readable DSP over clever DSP. Comment the math (cutoffs, time constants).
- Write tests for theory and logic. For sound, add a render-based smoke test.
- Commit style: Conventional Commits (`feat(synth): add tine bark to e-piano`).

## Where help is wanted

See `docs/ROADMAP.md`. The current phase is listed at the top.
