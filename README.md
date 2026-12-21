<p align="center">
  <img src="apps/endless-lofi-web/static/icon-512.png" width="200" height="200" alt="The endless-lofi icon: a pixel-art radio, its meter lit">
</p>

# endless-lofi

**Endless lo-fi music, made on your device as it plays. Pure Rust. Web, desktop and Android.**

### [▶ Listen in your browser](https://imanolgo.github.io/endless-lofi/)

[![CI](https://github.com/ImanolGo/endless-lofi/actions/workflows/ci.yml/badge.svg)](https://github.com/ImanolGo/endless-lofi/actions/workflows/ci.yml)
[![Web app](https://github.com/ImanolGo/endless-lofi/actions/workflows/pages.yml/badge.svg)](https://imanolgo.github.io/endless-lofi/)
[![License: MIT or Apache-2.0](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue)](#license)

[![Espresso radio in five animated scenes — a room, a train, a rooftop, a beach and a forest campsite](docs/media/demo.gif)](docs/media/demo.mp4)

*See all five moods in 28 seconds. [Watch with sound](docs/media/demo.mp4) to hear each track as its scene plays.*

endless-lofi composes and plays never-ending lo-fi hip hop for focus, work, energy, relaxation and sleep. Nothing is streamed: each track is written on your device from music theory rules (chords, bass, a groove and a hook), arranged for two to three minutes, played by built-in synthesizers and sampled CC0 instruments, and run through a tape-and-vinyl effects chain. Then the next one starts.

> Status: **prototype**. All five moods play on the web, on the desktop (a window with a tray icon and media keys, or a terminal player) and on Android (with background play). The first round of sound work made the mix, the drums and the loop measure like the genre. A second round is planned to make it sound played and recorded, and different every time (see [Where it is going](#where-it-is-going)). What is done is on the [roadmap](docs/ROADMAP.md).

## What it is

- **Five moods:** `focus`, `work`, `energize`, `relax` and `sleep`, each with its own tempo, harmony, density, instruments and colours ([details](docs/MOODS.md)).
- **Always changing:** each track repeats and develops its own loop, the way the genre does; the next one changes key, tempo, progression, instruments and drummer.
- **Textures:** rain, tape hiss and room tone, each on its own slider.
- **Offline, no account:** music is generated on your device. endless-lofi requires no account and includes no analytics. The web app can reload and play offline after its first successful load and cache setup. Online, it downloads app updates, sampled instruments and recorded room sounds. If those sounds are unavailable offline, it uses synthesized voices and room tone.
- **Same seed, same music:** every track comes from a seed, so a link brings back the same music.
- **Controls:** play, pause, next track, a sleep timer that fades out, volume, and a share link.
- **Lo-fi sound:** e-piano, vibraphone, harp, bells, upright and synth basses, drum kits from CC0 samples and the timing of real drummers, swing, tape saturation, wow and flutter, vinyl crackle, reverb and sidechain.

**Try a mood** (seed 1; each link opens the web app on it):
[focus](https://imanolgo.github.io/endless-lofi/#mood=focus&seed=1) ·
[work](https://imanolgo.github.io/endless-lofi/#mood=work&seed=1) ·
[energize](https://imanolgo.github.io/endless-lofi/#mood=energize&seed=1) ·
[relax](https://imanolgo.github.io/endless-lofi/#mood=relax&seed=1) ·
[sleep](https://imanolgo.github.io/endless-lofi/#mood=sleep&seed=1)

## Platforms

| Platform | How to get it | Notes |
|---|---|---|
| **Web** | [imanolgo.github.io/endless-lofi](https://imanolgo.github.io/endless-lofi/), installable as an app | Any recent desktop browser; phones are being tested |
| **Linux desktop** | `cargo install` (below) | A window with a tray icon and media keys (MPRIS), or a terminal player |
| **macOS, Windows** | `cargo install` (below) | Should build and play; not tested yet. Media keys on macOS through Now Playing; none yet on Windows |
| **Android 8+** | `cargo xtask android install` (below) | Plays in the background with a media notification and lock-screen controls; not yet tested on a real phone |

There are no downloads or app-store releases yet.

## Install and run

```bash
# The desktop window, with a tray icon and media keys. Linux needs ALSA,
# WebKitGTK 4.1, GTK 3 and libxdo (Debian/Ubuntu: libasound2-dev
# libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev), and for the tray
# libayatana-appindicator
cargo install --locked --git https://github.com/ImanolGo/endless-lofi endless-lofi-gui

# The terminal player, installed as `endless-lofi` (Linux needs only ALSA)
cargo install --locked --git https://github.com/ImanolGo/endless-lofi endless-lofi-desktop
endless-lofi focus
```

From a clone of the repository:

```bash
# The desktop window, or the terminal player
cargo run --release -p endless-lofi-gui
cargo run --release -p endless-lofi-desktop -- focus
# type 1-5 or a mood name + Enter to switch, q to quit
# p play/pause · n skip · seed 42 · sleep 30 (minutes; sleep off) · vol 70 · s now playing
# Textures work like sliders: rain 0.8 · hiss + · room off · rain auto · t to show
# The player prints its seed on start; --seed N plays the same music again
cargo run --release -p endless-lofi-desktop -- focus --seed 42
# For scripts and plugins: commands on stdin, JSON lines on stdout (see --help)
cargo run --release -p endless-lofi-desktop -- relax --json --volume 60 --rain 0.5

# The Android app, installed on a connected phone or emulator (needs the
# Android SDK and NDK, cargo-ndk and a JDK 17 or newer)
cargo xtask android install

# The web app: build it and open http://localhost:8080
cargo xtask web serve

# Render to a WAV file (no audio device needed)
cargo run --release --example render_wav -- relax 120 relax.wav

# Measure every mood's loudness (EBU R 128; target -16 LUFS, sleep -20),
# and the mix per mood: drums vs music, crest, punch, loop-likeness
cargo xtask loudness
cargo xtask audit
```

## Use the engine in your own program

The engine is one dependency-free crate, `endless-lofi-core`, that fills audio buffers. It doesn't allocate, lock or block while rendering, so it can run in an audio callback, and it builds for wasm32 and Android as well. It isn't on crates.io yet:

```toml
[dependencies]
endless-lofi-core = { git = "https://github.com/ImanolGo/endless-lofi" }
```

```rust
use endless_lofi_core::{Command, Engine, Mood};

let mut engine = Engine::new(48_000.0, 42, Mood::Focus); // same seed, same music
let mut buffer = [0.0f32; 2 * 512]; // interleaved stereo: [L, R, L, R, ...]
engine.render(&mut buffer); // in your audio callback, again and again
engine.apply(Command::SetMood(Mood::Relax)); // changes after a one-bar transition
// Also: Play, Pause (with a fade), Skip, SetSeed, SetVolume, SetTexture, SleepTimer.
```

On its own the engine plays its synthesized instruments and drums. For the sampled drum kits and instruments, add `endless-lofi-assets` with its `engine` feature and call `engine.load_samples(endless_lofi_assets::bank())`. A complete program is in [`crates/endless-lofi-core/examples/quick_start.rs`](crates/endless-lofi-core/examples/quick_start.rs); [`render_wav.rs`](crates/endless-lofi-core/examples/render_wav.rs) writes a WAV file.

## How it works

```mermaid
flowchart LR
    seed["seed + mood"] --> loop["the loop<br/>key, tempo, progression,<br/>bass, groove, hook"]
    loop --> form["arrangement<br/>intro, groove, hook,<br/>B or breakdown, outro"]
    form --> play["performance<br/>a drummer's timing,<br/>swing, strum, velocity"]
    play --> inst["instruments<br/>synthesizers and<br/>CC0 samples"]
    inst --> mix["mix<br/>saturation, sidechain, wow,<br/>reverb, vinyl, textures"]
    mix --> out["audio out<br/>cpal, AAudio or<br/>an AudioWorklet"]
```

Every track starts from the seed: it picks a key, a tempo, a chord progression, a bass line, a groove and a hook, and writes them as a loop of four or eight bars. The arrangement brings layers in and out over two to three minutes, a drummer's template (from the Groove MIDI Dataset) shapes the timing, and the mix gives it the worn tape sound. There is no neural model: where data helps, it comes in as tables the rules read ([docs/ML.md](docs/ML.md)).

The full design is in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), the sound and instrument plan in [docs/SOUND.md](docs/SOUND.md), and the sources in [docs/REFERENCES.md](docs/REFERENCES.md).

## How the sound is reviewed

Tests check that the music is right in theory, but whether it sounds good is decided by ear. Every change to the sound comes with renders of every mood, made before and after the change, often as blind A/B pairs, and it waits until someone has listened to them. `cargo xtask audit` and `cargo xtask loudness` measure the mix and loudness of each mood, so a change can't drift there unnoticed. Listening notes from anyone are welcome in the [Listening feedback](https://github.com/ImanolGo/endless-lofi/issues/2) issue ([how](CONTRIBUTING.md)).

## Where it is going

The first round made the music correct: level, punch and loop measure like the genre. The second, [docs/PLAN2.md](docs/PLAN2.md), measured against 40 reference tracks ([docs/RESEARCH2.md](docs/RESEARCH2.md)), made it sound played and recorded: darker keys under brighter drums, width, a tape chain and real space, chords voiced as a hand plays them, a hook that develops, many song forms, recorded and modelled instruments, recorded textures, and parametric scenes where any mood plays in any place.

The third round, [docs/PLAN3.md](docs/PLAN3.md), is about a **1.0 release**:

- **Proof with listeners:** a blind listening panel against free human-made lo-fi, and a blind tournament between every recorded instrument and its synthesized voice.
- **Proof on devices:** CPU, memory, download and battery budgets checked in CI and on phones, eight-hour runs, and the same seed playing the same music on every platform.
- **Sound that earns its place:** oversampled distortion, filters that can move, better instrument models, and recordings only where they win.
- **Sessions with a shape:** an energy arc over hours, related keys between tracks, and sleep that winds down.
- **Release builds:** web on phones, a signed Android APK, desktop packages, credits in every app.

## Repository layout

```
crates/endless-lofi-core/    engine: theory, composition, synth, sampler, FX (no dependencies)
crates/endless-lofi-assets/  the embedded drum kits and their format
crates/endless-lofi-wasm/    the engine for the browser (a C ABI for the AudioWorklet)
crates/endless-lofi-ui/      the one screen in Dioxus, shared by the web and desktop apps
apps/endless-lofi-web/       the web app: the screen, an AudioWorklet, PWA
apps/endless-lofi-gui/       the desktop window: the screen in a webview, cpal
apps/endless-lofi-android/   the Android app: a Kotlin shell, the screen in a WebView, AAudio
crates/endless-lofi-player/  the engine on a native audio thread (desktop window, Android)
apps/endless-lofi-desktop/   terminal player using cpal; --json for scripts and plugins
xtask/                       dev tasks: loudness, audit, building the kits
assets/manifest.toml         source, author and licence of every sample
docs/                        roadmap (status), plans, research, architecture, moods, sound, assets
tools/analysis/              Python scripts behind the measurements in docs/RESEARCH*.md
tools/demo/                  makes the demo video above (docs/media)
tools/icon.py                draws the icon in every size it is needed
```

## Contributing

Contributions are welcome, especially from musicians and sound designers. See [CONTRIBUTING.md](CONTRIBUTING.md). If you use an AI coding agent, point it at [AGENTS.md](AGENTS.md).

## License

- **Code:** dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
- **Samples and data:** each has its own license, listed in [CREDITS.md](CREDITS.md) and [docs/ASSETS.md](docs/ASSETS.md): CC0 or public domain, or CC BY with credit. Nothing non-commercial or share-alike goes into the build.
- **Music you generate:** yours to enjoy. If you publish it, check the licenses of the assets that were active.
