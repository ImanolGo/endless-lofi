# AGENTS.md

Instructions for AI coding agents (and humans) working in this repo.

## What this project is

endless-lofi generates never-ending lo-fi music on the device, in pure Rust. It targets desktop, Android and web (WASM) from one core crate. Read `README.md`, then `docs/ARCHITECTURE.md`, before making non-trivial changes.

## Status and where to look

| Question | Where |
|---|---|
| How do I resume round 4? | `docs/AGENT_PROMPT.md` describes how to verify progress and continue from the current handoff |
| What is done, and what is next? | `docs/ROADMAP.md`: the status page. Its top lines say what is being worked on now and next |
| What did each round-3 step find? | `docs/LOG3.md`: the note of every finished round-3 step (what was built, measured and decided), newest first |
| Why, and in what order? | `docs/PLAN4.md`: current production and composition plan. `docs/PLAN3.md`: previous plan (round 3: readiness tools, a listening panel, DSP quality, a sound policy, the session shape, distribution and a 1.0 release), with its targets and the order-of-work table. `docs/PLAN2.md` is round 2 (tone, width, performance, composition, instruments, scenes) and `docs/PLAN.md` round 1; both are closed, kept as records, and PLAN2's section 4 mix bands still hold |
| What is the evidence? | `docs/RESEARCH2.md`: the engine measured against 40 reference tracks, and the research behind round 2. `docs/RESEARCH.md`: the round-1 baseline. `docs/REFERENCE_TRACKS.md`: the reference tracks per mood |
| How does it work? | `docs/ARCHITECTURE.md` (pipeline, time structure, API), `docs/MOODS.md` (per-mood parameters), `docs/SOUND.md` (instruments, sampler, mix) |
| How do I change and judge the sound? | `.claude/skills/lofi-sound-review/`: the sound-review skill (diagnosis, the before-and-after loop, the self-check before the owner listens, the PR body), with what every audit row means, listener words mapped to causes, every A/B switch, and the owner's verdicts so far |
| Assets, licences, data | `docs/ASSETS.md`, `CREDITS.md`, `docs/ML.md` |
| Sources | `docs/REFERENCES.md`. Add to it when you rely on a new paper, dataset or asset source |

Where an older document disagrees with the plans, the plans win (`docs/PLAN4.md` over `docs/PLAN3.md`, `docs/PLAN3.md` over `docs/PLAN2.md`, and `docs/PLAN2.md` over `docs/PLAN.md`): fix the older document in the same PR.

## Commands

```bash
cargo fmt --all                                  # format (CI enforces)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --release                 # tests render audio, so use release
cargo run --release --example render_wav -- focus 60 out.wav [seed]
cargo xtask fixture <mood> <seed> <out>         # PLAN4 aligned exports, --score adds a trace (docs/SCORE4.md)
cargo xtask pitch-bench <out>                   # PLAN4 decoded and played tuning, see docs/PITCH4.md
cargo xtask work-rhythm <out>                   # PLAN4 two-bar Work rhythm fixture, see docs/WORK4.md
cargo xtask audit [seconds] [seed]              # mix measurements per mood, against the targets of docs/PLAN2.md
cargo xtask loopcost [seconds] [seeds] [variation ...]  # per-track loop corr with each round-2 variation off in turn (PLAN3 K2, docs/SOUND.md)
cargo xtask variety [minutes] [seed]            # what a long session is made of (instruments, grooves, forms...)
cargo xtask bench [seconds] [seeds] [--check]   # render speed per mood and where the time goes (PLAN3 R0); run on an idle machine
cargo xtask bench [seconds] [seeds] --web [--check]  # the same for engine.wasm in Node, as the AudioWorklet runs it; needs node
cargo xtask determinism   # the composed notes' hashes natively, in WebAssembly (node) and on ARM64 (an Android phone on adb, else skipped), and web audio against native (PLAN3 R2)
cargo xtask soak [hours] [seed] [--check]   # every mood for hours, a thread each: finiteness, peak, loudness, voices, speed and heap per 10-minute window, and over 2 hours or more loudness drift and heap growth (PLAN3 R1); 0.333 is the nightly 20 minutes
cargo xtask budgets [--check] [--android]   # download sizes (gzipped), package sizes and licences against PLAN3 section 4 (R3); --android builds the APK
cargo xtask assets                               # rebuild the drum kits from assets/manifest.toml
cargo xtask groove                               # rebuild the groove templates (groove_table.rs)
cargo run --release -p endless-lofi-desktop -- relax
cargo run --release -p endless-lofi-desktop -- relax --json   # JSON lines, for plugins (--help)
cargo run --release -p endless-lofi-gui                       # the desktop window
cargo check -p endless-lofi-core --target wasm32-unknown-unknown
cargo xtask web                                  # build the web app into target/site
cargo xtask web serve                            # build it and serve it at http://localhost:8080
cargo xtask android [install]                    # build the Android app (and install it on a device or emulator)
```

On Linux, the desktop apps need `libasound2-dev`, and the window (`endless-lofi-gui`) also needs `libwebkit2gtk-4.1-dev`, `libgtk-3-dev` and `libxdo-dev` (Arch: `webkit2gtk-4.1`, `gtk3`, `xdotool`). The tray icon loads `libayatana-appindicator3` at run time; without it the window runs with no tray. The tray menu and MPRIS can be driven over D-Bus for testing (`busctl --user`, `com.canonical.dbusmenu` `Event … clicked`; `org.mpris.MediaPlayer2.endless_lofi`).

The Android app needs the Android SDK and NDK (`ANDROID_HOME`), cargo-ndk (`cargo install cargo-ndk`) and a JDK 17 or newer; it targets Android 8 (API 26) and later, for AAudio. To test without a phone, run an emulator headless with software graphics, so the NVIDIA GPU stays asleep: `emulator -avd <name> -no-window -no-audio -gpu swiftshader_indirect`, then `cargo xtask android install`.

## Hard rules

1. **Pure Rust for the engine and the UI.** No C/C++ dependencies in `endless-lofi-core`, and no musical or audio logic outside Rust. Two exceptions, both platform glue only: small hand-written scripts on the web (the AudioWorklet, a service worker for offline use, and the two-line bootstrap in `index.html`), and a thin Kotlin shell on Android (media session, foreground service, audio focus). Python is allowed for development tools in `tools/`; it is never part of a build.
2. **`endless-lofi-core` stays dependency-free and platform-free.** No I/O, no threads, no `std::time`, no platform APIs. It must build for `wasm32-unknown-unknown` and Android. Discuss before adding any dependency. The core may play samples: it receives already-decoded 16-bit buffers (`sampler::Pcm`) before playback. Reading and decoding files lives in a separate crate (`endless-lofi-assets`), which may embed a default kit in the binary.
3. **Real-time safety in the audio path.** Nothing reachable from `Engine::render` may allocate, lock, block, do I/O, or panic on valid input. Preallocate in constructors. Use `try_recv` and lock-free queues to talk to the audio thread.
4. **Determinism.** All randomness goes through `rng::Rng`, seeded from the engine seed. The same seed and the same sequence of commands must produce bit-identical audio. Never use `rand` with OS entropy inside the core.
5. **Licensing.** Never add an audio asset, dataset or model without recording its source, author and license in `CREDITS.md` and `docs/ASSETS.md`. Never add assets under "all rights reserved" or unclear terms. Code stays MIT OR Apache-2.0.
6. **No sound-breaking changes without listening.** If you change composition, synthesis or FX, render before and after with the same seed (`render_wav`), describe the audible difference in the PR, and include `cargo xtask audit` before and after. Tests check that audio is finite, non-silent and peaks at or below 1.0. They cannot check that it sounds good.

## Workflow

### Codex roles

- The main implementation session uses GPT-6.2 Sol (`gpt-6.2-sol`) by default. Sol owns edits, renders, tests and PR preparation. Respect explicit user overrides.
- For substantial read-only discovery, delegate file searches, call tracing or history checks to `repo_scout` (`gpt-6-luna`). Read small files directly. If Luna is unavailable, Sol can do the lookup.
- For **every sound PR**, delegate the final listening review to a fresh `audio_auditor` (`gpt-6.3-astra`, high reasoning). Give it independent context. Use the named roles in `.codex/agents/` where available. If the client only supports explicit model selection, request the exact model in a fresh context and supply the matching role instructions. Never substitute another model for Astra without asking the owner.

### Pull requests

- One PR per step, on its own branch, with a Conventional Commit title. Merge with `gh pr merge N --squash --delete-branch`.
- In the same PR, update what the change makes true: the checkbox in `docs/ROADMAP.md`, the relevant step in `docs/PLAN4.md`, and the docs that describe the changed code (the code map below, ARCHITECTURE, MOODS, SOUND, REFERENCES, CREDITS).
- **Sound PRs** (composition, synthesis, mix, samples) follow rule 6 and wait for the owner. The skill `.claude/skills/lofi-sound-review/` walks through the steps below, adds a self-check to run before asking the owner, and keeps their verdicts (`references/verdicts.md`: read it before a sound change, and add to it after each listening round):
  1. Render before and after with `render_wav`, seed 1, 180 s per mood, into `listening/<topic>/<mood>-seed1-{before,after}.wav` with the printed notes in a `.txt` next to each. `listening/` is gitignored; never commit it.
  2. Put `cargo xtask audit` before and after in the PR body (600 s, seed 1; average a few seeds when one seed is noisy), and say what to listen for.
  3. Before marking the PR ready, give Astra randomized, level-matched A/B final mixes for each mood, neutral IDs, listening windows and the station brief. Keep the key, expected change and audit numbers out of its initial context. Keep all audio and the key under gitignored `listening/<topic>/`. After its first listening report, give the same reviewer the key, base and candidate revisions, change summary and both audits. Ask for the final verdict. This is separate from the human panel.
  4. Record the model, revisions, seed, coverage, timestamps, preference, concerns and PASS / REVISE / INCOMPLETE in the PR and handoff. If Astra or audio playback is unavailable, report INCOMPLETE and surface the blocker. Address REVISE findings or bring them to the owner. Repeat the review on any subsequent change that affects audio. Only reuse a review across unrelated edits after verifying identical renders and recording that evidence.
  5. Open or update the PR, wait for CI, and **stop until the owner has listened and says to merge**. Don't stack sound PRs. Astra cannot grant owner approval.
- **Other PRs** must leave the sound alone: show that `render_wav` output for a few moods is byte-identical before and after. The effects' golden renders (`crates/endless-lofi-core/tests/golden_fx.rs`, hashes in `tests/golden/fx.txt`) must stay as they are. A sound PR that changes an effect rewrites them with `GOLDEN=bless cargo test -p endless-lofi-core --test golden_fx` and commits the file, whose RMS and peak columns show what moved. Likewise the composed notes (`tests/determinism.rs`, `tests/golden/notes.txt`): a change to composition rewrites them with `GOLDEN=bless cargo test -p endless-lofi-core --test determinism`, and `cargo xtask determinism` checks them in WebAssembly and, with a phone on adb, on ARM64.
- **Web PRs:** run `cargo xtask web serve` and try the change in a browser (play, pause, a mood, skip, the drawer), and check the console for errors. Phone browsers (Android Chrome, iOS Safari) behave differently; say in the PR which ones were tried.
- If a change moves loudness, recalibrate `MoodParams::level_db` over seeds 1–6 (`cargo xtask loudness 300 <seed>`) so the loudness test stays green.
- Downloaded sources and datasets go in `training/` (gitignored). Reference audio goes in `listening/` (gitignored): commercial tracks in `listening/refs-commercial/`, for measuring and listening only. Never commit them, and never train or fit anything on them.

## Code map

| File | Responsibility |
|---|---|
| `crates/endless-lofi-core/src/engine.rs` | Conductor (a loop per track and its sections, transitions), composers (chords, bass, the hook and its answers, drums), performer (drum feel, swing, centred jitter; `Performance`: voiced and rolled chords, phrase shape, 1/f band drift, tempo drift), mixer (a low-pass per part, the noise bed) |
| `src/melody.rs` | Melody: motifs and their variations, phrase forms, call and response, realizing scale steps over a chord |
| `src/drums.rs` | Drum grooves as step strings per instrument (accents, ghost notes, maybe-hits), tagged by mood; section-end fills; `PERCUSSION`: hand-percussion parts (tambourine, conga, tumba) played over the groove on some tracks; `Feel`: per-track timing and accent shape per instrument (ranges per mood in `mood.rs`) |
| `src/groove.rs` | Drummers' groove templates (`groove_table.rs`, generated by `cargo xtask groove` from the Groove MIDI Dataset, CC BY 4.0; do not edit): per-step velocity and timing push for kick, snare and hats; a track picks one among its mood's styles |
| `src/bassline.rs` | Bass lines: patterns of chord degrees per bar, approach notes, walk-ups into sections |
| `src/arrange.rs` | Layers (keys, bass, drums, pad, lead, counter) and comping styles for the keys |
| `src/song.rs` | Song form: a track's sections (intro, groove, hook, B, breakdown, return, outro), their layers and lengths |
| `src/mood.rs` | `Mood` enum and the per-mood parameter ranges (keep in sync with `docs/MOODS.md`) |
| `src/theory.rs` | Chord qualities, progression library (tagged by mood), scales, chord scales |
| `src/voicing.rs` | Chord voicings: styles (close, drop 2, rootless, shell, spread, colour), voice leading, registers |
| `src/harmony.rs` | Harmony: the chords of a track's loop per half bar (harmonic rhythm, tritone subs, side-slips, planing), and approach chords into sections |
| `src/synth.rs` | Instrument presets (`Inst` → `Patch`, varied per track) and voices: e-piano (3 FM pairs), FM vibraphone and bells, organ, Karplus-Strong plucks (pick position, body), flute, polyBLEP pads, basses, an 808-style drum kit (kick, snare, hats) varied per track, rimshot, shaker |
| `src/control.rs` | `Command`: every control a UI has (play, pause, mood, textures, skip, seed, sleep timer, volume), applied with `Engine::apply`; `Words`: a command as five numbers, for shells across a language boundary |
| `src/fx.rs` | Filters, saturation (`drive`), chorus, stereo tremolo (`AutoPan`), azimuth drift, sidechain ducker, glue (parallel peak compressor), lookahead limiter, drum crunch (sample-rate and bit reduction), wow and flutter, reverb, vinyl, ambience textures (rain, tape hiss, room tone); `flush`, which zeroes a decaying state below 1e-25 before it turns subnormal |
| `src/rng.rs` | Deterministic xorshift PRNG, and `Pink` (1/f noise, Voss-McCartney) |
| `src/memo.rs` | `Memo`: a value kept until its input's bits change (coefficients from the sample rate, levels from decibels, key scaling from a note's frequency), so the render does less work for the same bits |
| `src/profile.rs` | Feature `profile` only: time per stage of a frame and per kind of voice, with a clock the host lends (`Engine::set_clock`), for `cargo xtask bench`. Changes no output; the stages are marked with `lap!` in `Engine::next_frame` |
| `src/sampler.rs` | `SampleBank`: sampled drum kits by lane, velocity layer and round robin, and melodic instruments by key zone and velocity layer (standing in for an `Inst`), handed over with `Engine::load_samples` |
| `crates/endless-lofi-assets` | The embedded drum kits (`data/drums.lofikit`) and melodic instruments (`data/keys.lofikit`), built by `cargo xtask assets` from `assets/manifest.toml`; their file formats; `bank()` and `KeysLoader`, which loads instruments into a playing engine a recording at a time (feature `engine`). No dependencies |
| `crates/endless-lofi-wasm` | The engine for the web: a C ABI (`lofi_new`, `lofi_render`, `lofi_apply`, `lofi_status`, and `lofi_keys_buffer`/`lofi_keys_step` for the instruments fetched after start) built to `engine.wasm`, with no imports, for the AudioWorklet. It embeds only the drums. The status is JSON written into a preallocated buffer |
| `crates/endless-lofi-ui` | The one screen in Dioxus, shared by the web and desktop apps (`app.rs`: the screen; `scene.rs`: the pixel-art room in SVG, with `?svg`; `pixels.rs`: the scene renderer, an indexed framebuffer of up to 256 colours with palettes, strips and a 12 fps ticker, no browser types; `stage/`: the parametric scenes (U8): a place (`places.rs`) in front of a view generated from the seed (`views.rs`) under the sky and the weather (`sky.rs`), the radio (the Espresso drawing, its tuner on the mood's station), lamp, mug and plant positioned per scene with their tap targets (`espresso/mod.rs` and `espresso/radio.rs`), moods as palettes (`palette.rs`), and `auto.rs`, which sets every knob from the mood, track, clock, textures and music; `view.rs`: the scene on its canvas, the fades, the scene picker and the `?debug` panel; `clock.rs`: the pixel clock; `tapes.rs`: saved seeds as tapes on a shelf (U7); `link.rs`: the link of mood, seed and textures; `status.rs`: the status JSON; `style.css`). Everything platform-specific goes through the `Host` trait (`host.rs`): starting the sound, timers, keeping the link, sharing, media controls |
| `apps/endless-lofi-web` | The web app: the shared screen on the browser's `Host` (`host.rs`; `audio.rs`: the audio graph and media element; `web.rs`: browser helpers), or, inside the Android app, on the app's bridge (`android.rs`). `static/`: `worklet.js`, `sw.js`, the page, the manifest and icons. Built by `cargo xtask web` |
| `crates/endless-lofi-player` | The engine on a native audio thread (cpal), for the desktop window and Android: commands and status over `rtrb` queues, the status JSON written off the audio thread |
| `apps/endless-lofi-android` | The Android app: a thin Kotlin shell (`app/`: `MainActivity` shows the web build of the shared screen in a WebView, `Bridge` is the page's `AndroidLofi`, `Native` the JNI declarations; `PlaybackService` is the Media3 session service that keeps the music playing in the background, with audio focus and becoming-noisy; `LofiPlayer` is the engine as Media3 sees it, passing notification and headset commands to the page as `lofiMedia(...)`; `Playback` joins the two) and the native library (`rust/`: `endless-lofi-player` on AAudio, JNI functions). Built by `cargo xtask android [install]` (cargo-ndk, the web build, Gradle) |
| `apps/endless-lofi-gui` | The desktop window: the shared screen in a Dioxus desktop webview, on the desktop's `Host` (`host.rs`: the link in a settings file, share by copying the web link, the window title, and the pixel scene: frames sent to the webview as base64 through `document::eval` to `SCENE_JS` in the head, `ENDLESS_LOFI_SVG` for the SVG room, `ENDLESS_LOFI_DEBUG` for the debug panel); the sound from `crates/endless-lofi-player`; `tray.rs`: the tray icon and menu (with a tray, closing the window keeps the music); `media.rs`: media keys and MPRIS / Now Playing through `souvlaki` (zbus, no libdbus). Tray clicks arrive through `use_muda_event_handler`, not the tray hook: muda keeps the first event handler set, and Dioxus sets the menu bar's first |
| `apps/endless-lofi-desktop` | cpal terminal player; `Command`s go to the audio thread and `Status` comes back over lock-free `rtrb` queues. `--json` turns it into a pipe for scripts and plugins: commands on stdin, the web app's status JSON (plus `ok` and `error` events) on stdout |
| `crates/endless-lofi-core/examples/render_wav.rs` | Render a mood to a WAV file and print the timeline (tracks, sections, kits, feel); `ENDLESS_LOFI_808=1` plays the 808 voices |
| `tools/analysis` | Python scripts behind `docs/RESEARCH.md` and `docs/RESEARCH2.md` (development only): `measure.py` and `repeat.py` (round 1), `deep.py` (one file to JSON: octave bands, width per band, noise floor, flux, pump) and `summarize.py` (medians per group) |
| `tools/demo` | `make_demo.py` (with `record.mjs`) makes the README's demo, `docs/media/demo.mp4` and `demo.gif`: the web app recorded in headless Chromium, with the engine's render of the same mood and seed as the sound. Remake it when the sound changes audibly |
| `tools/icon.py` | Draws the icon (the scenes' radio, drawn by `stage/espresso/radio.rs` through the `icon_rgba` example: tuner on a station, meter lit) from one description per size: the web app's SVG, favicon, PNGs, maskable and monochrome icons, and the Android launcher icon, square and adaptive (`mipmap-anydpi-v26`: foreground, monochrome, the app's background) |
| `xtask` | Development tasks with dependencies the core can't have: `cargo xtask loudness` and the loudness test (`ebur128`); `cargo xtask assets` (`src/kits.rs`: downloads, treats and packs the drum kits; `src/textures.rs`: the recorded texture beds, decoded with ffmpeg); `cargo xtask groove` (`src/groove.rs`: the groove templates from the Groove MIDI Dataset); `cargo xtask web` (`src/web.rs`: builds both wasm modules, runs wasm-bindgen, writes the site and its service worker list, cutting each place's bed out of `keys.lofikit` into `beds/<name>.lofikit` and keeping both out of the precache; `serve` for local testing); `cargo xtask audit` (`src/audit.rs`: drum-to-music ratio from `Engine::render_stems`, crest, punch, level spread, width overall and per band, L/R correlation, pump on `Engine::beat_phase`, flux, noise floor, octave bands, slope, roll-off, loop self-similarity; `checks` holds the target bands of PLAN2.md section 4); `cargo xtask variety` (`src/variety.rs`: shares, runs and repeats over a long session, composed with `Engine::advance` without sound); `cargo xtask bench` (`src/bench.rs`: each mood in 128-frame blocks at 48 kHz on one thread, the real-time factor from the thread's CPU time, the worst and percentile blocks, and the core's `profile` per stage and voice kind; `--check` fails outside PLAN3 section 4's desktop budget; `--web` builds engine.wasm and runs `src/bench_web.mjs` in Node, which drives it as `worklet.js` does, compiled afresh and warmed up per seed, loading the instruments a step a block, and reports the worst block before and after they are in, the loading and the memory, against the web budget; blocks a JavaScript garbage collection overlapped are counted apart, from Node's `gc` performance entries); `cargo xtask determinism` (`src/determinism.rs`: `tests/golden/notes.txt` checked by the core's test natively, by `src/determinism.mjs` against the web build's `lofi_note_hash` in Node, and by the same test built with cargo-ndk and run over adb; then 60 s of each mood rendered by the web build and natively, compared sample by sample); `cargo xtask soak` (`src/soak.rs`: every mood on its own thread with the instruments loaded, per 10-minute window the integrated loudness against the mood's target, the peak, non-finite samples, the most voices, the voices stolen at the limit (`Engine::take_stolen`: a problem only if one was above −60 dBFS), the real-time factor from the thread's CPU time and the thread's heap (`soak::Counting`, the xtask binary's allocator, counts it per thread); over 2 hours or more the loudness trend and heap growth after the first hour; `--check` fails on any problem); `cargo xtask budgets` (`src/budgets.rs`: the site built and gzipped, before the first sound and a listener's download, the stripped release binaries, with `--android` the APK less its x86_64 library, the asset sources against `kits::allowed` and the apps' crates from `cargo metadata` against `CRATE_LICENCES`) |

## Conventions

- Audio is `f32` with interleaved stereo `[L, R, ...]` at any sample rate. Never hardcode 44.1/48 kHz; derive from `sr`.
- Musical time: 16 steps per bar; a loop of 4 or 8 bars; sections of 4 to 32 bars, planned per track in `song.rs` (2–3 minutes).
- Keep musical numbers (tempo ranges, densities) in `mood.rs`, not scattered through code.
- Prefer small, readable DSP over clever DSP. Comment the math (cutoffs, time constants).
- Keep the render cheap (`cargo xtask bench`): compute what doesn't change per sample once (`Memo`, or at note-on), step decaying envelopes and fixed-rate LFOs with `synth::Fall` and `synth::Turn` instead of an `exp` or `cos` a sample, use `fx::fract`, `fx::floor` and `fx::wrap_index` (for `%` on a ring buffer) in the render (bit for bit the same, without the library call `f32::fract` and `f32::floor` are on baseline x86-64, or the division `%` is), and pass every state that decays toward zero (filters, feedback, envelopes multiplied down, resonators) through `fx::flush`, because subnormal floats cost most CPUs a hundredfold and WebAssembly can't switch them off. `fx::tests::decays_never_turn_subnormal` guards the shared filters and reverbs.
- Write tests for theory and logic. For sound, add a render-based smoke test.
- Commit style: Conventional Commits (`feat(synth): add tine bark to e-piano`).
