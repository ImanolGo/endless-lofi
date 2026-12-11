# endless-lofi

**Endless lo-fi music, generated locally. Pure Rust. Runs on desktop, Android and the web.**

endless-lofi composes and plays never-ending lo-fi hip hop for focus, work, energy, relaxation and sleep. It runs entirely on your device, with no streaming, no account and no network. Each track writes a loop from music theory rules (chords, bass, a groove and a hook) and arranges it for two to three minutes. It is played by built-in synthesizers and sampled CC0 drum kits, then run through a tape-and-vinyl effects chain.

> Status: **prototype**. All five moods play in the browser (the web app), in a desktop window and in a terminal player. The Android app is next. What is done and what comes next is on the [roadmap](docs/ROADMAP.md); the reasoning is in the [plan](docs/PLAN.md).

## Features

- **Endless and always changing:** each track repeats and develops its own loop, the way the genre does; the next one changes key, tempo, progression, instruments and effects.
- **Five moods:** `focus`, `work`, `energize`, `relax` and `sleep`, each with its own tempo, harmony, density and brightness ([details](docs/MOODS.md)).
- **Fully local:** a small binary with no runtime downloads required.
- **Controls for any app:** play, pause, skip, a sleep timer with a fade, volume, texture levels, and a seed you can share to hear the same music again.
- **Pure Rust core:** zero dependencies, deterministic (same seed, same music), and real-time safe.
- **Cross-platform:** one engine crate for desktop (cpal), Android (cpal/AAudio) and web (WASM + AudioWorklet).
- **Lo-fi sound:** FM electric piano, plucked strings, warm pads, sampled CC0 drum kits (or 808-style synthesized drums), swing, humanization, tape saturation, wow and flutter, vinyl crackle, reverb and sidechain.

## Install

From the first release on, packages for Linux (`.deb` and a tarball), macOS (`.dmg`) and Windows (installer) are attached to each [release](https://github.com/ImanolGo/endless-lofi/releases); each has the window and the terminal player. On Arch, build `packaging/aur/endless-lofi-git` with `makepkg -si`. The macOS and Windows builds are not signed yet, so the system warns before the first start.

## Quick start

```bash
# Play through your speakers (Linux needs: sudo apt install libasound2-dev)
cargo run --release -p endless-lofi-desktop -- focus
# then type 1-5 or a mood name + Enter to switch, q to quit
# Background textures work like sliders: rain 0.8 · hiss + · room off · rain auto · t to show
# p play/pause · n skip · seed 42 · sleep 30 (minutes; sleep off) · vol 70 · s now playing
# The player prints its seed on start; pass --seed N to hear the same music again
cargo run --release -p endless-lofi-desktop -- focus --seed 42
# For scripts and plugins: commands on stdin, JSON lines on stdout (see --help)
cargo run --release -p endless-lofi-desktop -- relax --json --volume 60 --rain 0.5

# The desktop window, with a tray icon and media keys (Linux also needs
# WebKitGTK 4.1, GTK 3 and libxdo; the tray, libayatana-appindicator)
cargo run --release -p endless-lofi-gui

# The web app: build it and open http://localhost:8080
cargo xtask web serve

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
 (mood,        (the loop:    (per-track    (synth       (sat, comp,  (cpal /
  loop,         chords,       feel,         voices,      wow, filter, AudioWorklet)
  sections,     bass, hook,   swing,        sampled      reverb,
  transitions)  drums)        strum)        drums)       vinyl)
```

The full design is in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), and the sound and instrument plan is in [docs/SOUND.md](docs/SOUND.md). All sources are collected in [docs/REFERENCES.md](docs/REFERENCES.md). There is no neural model: where data helps (drum timing, chord transitions), it comes in as tables the rules read ([docs/ML.md](docs/ML.md)).

## Repository layout

```
crates/endless-lofi-core/    engine: theory, composition, synth, sampler, FX (no dependencies)
crates/endless-lofi-assets/  the embedded drum kits and their format
crates/endless-lofi-wasm/    the engine for the browser (a C ABI for the AudioWorklet)
crates/endless-lofi-ui/      the one screen in Dioxus, shared by the web and desktop apps
apps/endless-lofi-web/       the web app: the screen, an AudioWorklet, PWA
apps/endless-lofi-gui/       the desktop window: the screen in a webview, cpal
apps/endless-lofi-desktop/   terminal player using cpal; --json for scripts and plugins
packaging/                   desktop entry, metainfo and icons for Linux; the AUR package
xtask/                       dev tasks: loudness, audit, building the kits
assets/manifest.toml         source, author and licence of every sample
docs/                        roadmap (status), plan, architecture, moods, sound, assets
tools/analysis/              Python scripts behind docs/RESEARCH.md
```

## Contributing

Contributions are welcome, especially from musicians and sound designers. See [CONTRIBUTING.md](CONTRIBUTING.md). If you use an AI coding agent, point it at [AGENTS.md](AGENTS.md).

## License

- **Code:** dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
- **Assets and trained models:** each has its own license, listed in [CREDITS.md](CREDITS.md) and [docs/ASSETS.md](docs/ASSETS.md). Some may be non-commercial (CC BY-NC). endless-lofi itself is a non-commercial project.
- **Music you generate:** yours to enjoy. If you publish it, check the licenses of the assets that were active.
