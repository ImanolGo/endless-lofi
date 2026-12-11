# endless-lofi

**Endless lo-fi music, generated locally. Pure Rust. Runs on desktop, Android and the web.**

endless-lofi composes and plays never-ending lo-fi hip hop for focus, work, energy, relaxation and sleep. It runs entirely on your device, with no streaming, no account and no network. Every bar is composed on the fly from music theory rules, rendered with a built-in synthesizer (and, later, sampled instruments), then run through a tape-and-vinyl effects chain.

> Status: **early prototype (Phase 0)**. The core engine already plays all five moods on desktop. See the [roadmap](docs/ROADMAP.md).

## Features

- **Endless and non-repeating:** tracks evolve through sections, then change key, tempo, progression, instruments and effects.
- **Five moods:** `focus`, `work`, `energize`, `relax` and `sleep`, each with its own tempo, harmony, density and brightness ([details](docs/MOODS.md)).
- **Fully local:** a small binary with no runtime downloads required.
- **Pure Rust core:** zero dependencies, deterministic (same seed, same music), and real-time safe.
- **Cross-platform:** one engine crate for desktop (cpal), Android (cpal/AAudio) and web (WASM + AudioWorklet).
- **Lo-fi sound:** FM electric piano, plucked strings, warm pads, sampled CC0 drum kits (or 808-style synthesized drums), swing, humanization, tape saturation, wow and flutter, vinyl crackle, reverb and sidechain.

## Quick start

```bash
# Play through your speakers (Linux needs: sudo apt install libasound2-dev)
cargo run --release -p endless-lofi-desktop -- focus
# then type 1-5 or a mood name + Enter to switch, q to quit
# Background textures work like sliders: rain 0.8 · hiss + · room off · rain auto · t to show
# p play/pause · n skip · seed 42 · sleep 30 (minutes; sleep off) · vol 70 · s now playing
# The player prints its seed on start; pass --seed N to hear the same music again
cargo run --release -p endless-lofi-desktop -- focus --seed 42

# Or render to a WAV file (no audio device needed)
cargo run --release --example render_wav -- relax 120 relax.wav

# Measure every mood's loudness (EBU R 128; target −16 LUFS, sleep −20)
cargo xtask loudness

# Mix measurements per mood: drums vs music, crest, punch, loop-likeness
cargo xtask audit
```

## How it works

```
Conductor ──► Composers ──► Performer ──► Renderer ──► FX bus ──► audio out
 (mood,        (chords,      (swing,       (synth       (sat, wow,   (cpal /
  sections,     bass,         humanize,     voices,      filter,      AudioWorklet)
  transitions)  melody,       strum)        samples)     reverb,
                drums)                                   vinyl)
```

The full design is in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), and the sound and instrument plan is in [docs/SOUND.md](docs/SOUND.md). All sources are collected in [docs/REFERENCES.md](docs/REFERENCES.md). Machine learning is optional and comes later: a small chord and melody model ships only if it beats the rule-based composer in blind listening tests ([docs/ML.md](docs/ML.md)).

## Repository layout

```
crates/endless-lofi-core/   engine: theory, composition, synth, FX (no dependencies)
apps/endless-lofi-desktop/  terminal player using cpal
docs/                   architecture, roadmap, moods, assets, ML plan
assets/                 instrument samples and textures (each with its own license)
```

## Contributing

Contributions are welcome, especially from musicians and sound designers. See [CONTRIBUTING.md](CONTRIBUTING.md). If you use an AI coding agent, point it at [AGENTS.md](AGENTS.md).

## License

- **Code:** dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
- **Assets and trained models:** each has its own license, listed in [CREDITS.md](CREDITS.md) and [docs/ASSETS.md](docs/ASSETS.md). Some may be non-commercial (CC BY-NC). endless-lofi itself is a non-commercial project.
- **Music you generate:** yours to enjoy. If you publish it, check the licenses of the assets that were active.
