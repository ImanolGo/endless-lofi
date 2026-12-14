# Plan: make it sound good, then ship it

> **Round 1.** Its sound steps S0–S5 are done. Round 2 is in [PLAN2.md](PLAN2.md) (closed) and round 3, the current plan, in [PLAN3.md](PLAN3.md); the later plans win where they disagree.

Written 2026-12-10 from a review of the code, measurements of the 30-minute renders, and web research. It is addressed to an agent (or person) who will implement it one PR at a time. Read `AGENTS.md` first. **Status:** each step's state and PR are in the order-of-work table (section 7), and [ROADMAP.md](ROADMAP.md) has the full checklist. Sections 1 and 2 describe the code as it was on 2026-12-10, before these steps. Its rules 1 and 2 were relaxed on 2026-12-10 to allow what this plan needs (see [Decisions](#decisions-for-the-owner)).

## 1. Diagnosis

### What was measured

The first 10 minutes of each `listening/phase0/<mood>-30min-seed2026.wav` were compared with six Creative Commons lo-fi tracks from Wikimedia Commons (three by Purrple Cat, one each by Sappheiros and Kuromaru, and "Coffee Jelly"). The scripts are in `tools/analysis/`, and the full tables and sources are in [RESEARCH.md](RESEARCH.md). Six tracks is a small reference set, so treat the reference ranges as rough targets, not truth.

| Metric | endless-lofi (5 moods) | References (6 tracks) | Reading |
|---|---|---|---|
| Percussive vs harmonic energy (HPSS) | −9 to −21 dB | −3 to +6 dB | Drums are 10 to 20 dB too quiet |
| Crest factor (peak / RMS, mid channel) | 9 to 11 dB | 13 to 19 dB | The mix is squashed |
| Envelope p95 / p50 (transient punch) | 3 to 5 dB | 7 to 15 dB | No punch, no pump |
| Level spread over 3 s windows (std) | 1.9 to 3.8 dB | 4.1 to 8.5 dB | Arrangement is flat: nothing drops out |
| Loop self-similarity (best lag, 4 to 40 s) | 0.32 to 0.47 | 0.50 to 0.66 | No loop to recognise |
| Onsets per second | 0.7 to 2.7 | 1.4 to 3.8 | Slightly sparse |
| Spectral centroid | 220 to 400 Hz | 150 to 320 Hz | Fine. Already as dark as the genre |
| 99% roll-off | 1.2 to 3.6 kHz | 0.9 to 2.2 kHz | Fine. Do not brighten |
| Side / mid below 200 Hz | −6 to −19 dB | −14 to −45 dB | Low end should be mono (relax and sleep are the worst) |
| Integrated loudness | −15.6 to −19.2 LUFS | −11 to −17.5 LUFS | Fine |

### Causes in the code

1. **Drums are buried and are the wrong kind of drum.** `engine.rs:next_frame` mixes drums at 0.9 after hat/snare levels of 0.3 to 0.55, and the kit is clean 808 synthesis. Every tutorial found describes sampled, dusty, pitched-down acoustic hits. An 808 is the wrong reference.
2. **Two saturators flatten everything.** The whole mix goes through `saturate(mix * 0.6, 1.8)` and then `tanh` again at the output. That is where the crest factor goes. The kick ducks the music by only 35% (about 3.7 dB).
3. **Nothing repeats, so nothing is a hook.** `compose_bar` writes a new development of the motif every bar, the counter-melody is a random walk over chord tones, and each phrase picks a new register. The genre is a 4- or 8-bar loop that the listener learns, with one small change per pass.
4. **The arrangement never subtracts.** Layers enter per phrase, but there is no intro, breakdown or outro, and the bass and keys rarely leave. The track is one level from start to finish.
5. **Timing is random, not groove.** `humanize` adds random delay (`jitter.abs()`, so always late) to every note, and one swing value applies to every instrument. Roger Linn's account of MPC swing and the analyses of Dilla's beats agree that feel comes from fixed per-instrument offsets and velocity shape; random jitter does not help.
6. **Every sound is synthesized.** The better-regarded generative projects (Endel, generative.fm, Magenta Lo-Fi Player, jacbz/Lofi) all play back recorded material. None synthesizes everything.

The harmony, voicing and loudness work is good and stays.

## 2. Assumptions to change

| Current assumption | Change to | Why |
|---|---|---|
| Endless means non-repeating; compose bar by bar | **Write a loop, then arrange it.** A track is one authored 4- or 8-bar loop (chords, bass, drums, hook) played for 2 to 3 minutes with layers removed and returned. Variety comes from changing track | Causes 3 and 4. Repetition is what makes background music work (Margulis) |
| Synthesize everything | **Samples for drums, keys and bass; synths for pads, sub bass and variety** | Causes 1 and 6 |
| `endless-lofi-core` never touches samples | Core gets a sampler that plays `f32` buffers handed to it before playback. It still has no dependencies, no I/O. Decoding lives in a new `endless-lofi-assets` crate | Keeps rules 2 and 3 intact |
| Humanize with random jitter | Fixed per-instrument timing and velocity templates per track, later taken from recorded drummers | Cause 5 |
| A transformer trained on Hooktheory, run with tract | **No neural model for now.** Use data as tables (section 3) | Licensing, and it attacks the wrong problem |
| Tests cannot judge sound | They can catch the six measured problems. Add `cargo xtask audit` with target bands; listening still decides | Stops regressions between listening passes |
| Pure Rust everywhere, only wasm-bindgen glue | Pure Rust engine and UI. Allow a small hand-written AudioWorklet script on web and a thin Kotlin shell on Android | No pure-Rust route provides an Android media session, and wasm-bindgen glue does not run inside a worklet |

## 3. Would training a model help?

Not yet, and not the model in `docs/ML.md`.

- **The problem is not note choice.** The listening feedback already says the progressions are interesting. What is wrong is timbre, mix, feel and structure, and no symbolic model fixes those.
- **Realtime neural audio does not fit the targets.** Magenta RealTime 2 is the only open model that streams endlessly (Apache-2.0 code, CC-BY weights, 230M parameters for the small one), and its realtime figures are for Apple Silicon. Nothing runs in a browser or on a mid-range Android phone in realtime. Stable Audio and ACE-Step generate clips offline. MusicGen weights are CC-BY-NC.
- **The planned dataset is a licensing problem.** Hooktheory data is CC BY-NC-SA at best with unsettled terms. Lakh MIDI contains copyrighted transcriptions.
- **Where data does help, a table is enough:**
  1. *Groove.* The Groove MIDI Dataset (CC BY 4.0) has human drum performances with microtiming and velocity. Extract per-instrument offset and velocity templates for the hip-hop and soul grooves at 60 to 100 bpm, and embed them as `const` tables. Biggest expected gain of any data-driven step.
  2. *Harmony.* Chordonomicon (666k songs) gives chord-transition counts that could weight or extend `theory::PROGRESSIONS`. Dropped: its data on Hugging Face is CC BY-NC 4.0 (checked 2026-12-11; an earlier note said MIT, from an unrelated repository; the authors' GitHub repository is Apache-2.0 but holds only code), so it can't be used (decision 4).
  3. *Later, optional:* a 1 to 5M-parameter GrooVAE-style humaniser trains on the GTX 1650 in under a day and can run from a hand-written forward pass. Only worth it if the tables are not enough.
- **Melody stays rule-based.** Small models meander; a motif repeated with one change is what the genre does.
- **Offline generation of assets** (textures, fills, one-shots) with Magenta RealTime 2 or ACE-Step 1.5 is possible and cleanly licensed on paper. Defer it; CC0 recordings are simpler.

Model names, versions and licences above come from one research pass. Re-read each licence file before using anything.

## 4. Sound work, in order

Every PR here changes the sound, so each one follows rule 6 and the listening workflow: render before and after (`render_wav`, seed 1, 180 s per mood, into `listening/<topic>/`), report the audit numbers, open the PR and **stop until the owner has listened**. Do not stack sound PRs.

### S0. Audit tool (done, #21)

- Add `Engine::render_stems` (or a debug flag) that returns the music and drum buses separately, and `cargo xtask audit [seconds] [seed]` in `xtask` (dependencies are allowed there).
- Print per mood: drum-to-music RMS ratio from the stems, crest factor, envelope p95/p50, level spread over 3 s windows, side/mid below 200 Hz, 99% roll-off, LUFS.
- Port `tools/analysis/repeat.py` (mel-spectrogram correlation at lags of 4 to 40 s) or keep it as a Python tool in `tools/analysis/`.
- No sound change. Record today's numbers in the PR as the baseline.

### S1. Mix and dynamics (done, #22)

- Give drums, bass and music their own buses. Saturate per bus (drums hardest), not the full mix. Replace the output `tanh` with a slow bus compressor (2:1, about 30 ms attack, 200 ms release, 2 to 3 dB of reduction) and a true-peak limiter at −1 dBTP that rarely acts.
- Raise the drum bus until the stem ratio is near 0 dB (start at −3 dB drums to music) and re-run the loudness calibration.
- Sidechain: kick ducks keys, pad and bass by 4 to 8 dB with 150 to 250 ms release, chosen per track.
- Sum everything below about 150 Hz to mono. Find why relax and sleep have wide lows (probably the pad or reverb).
- Reverb: low-pass and high-pass the send; decay 0.4 to 0.8 s for drums-on moods. Apply wow mostly to keys, not the drum bus.
- **Targets:** crest 13 to 16 dB, envelope p95/p50 ≥ 7 dB, side/mid below 200 Hz ≤ −15 dB, loudness test still green. Sleep is exempt from the drum targets.

### S2. Groove (first half done, #23; the Groove MIDI tables are open)

- Replace `humanize` for drums with a per-track `Feel`: kick on the grid; hats swung 54 to 62% with their own offset; snare a fixed 10 to 25 ms late (or early, per track); bass a few ms behind the kick. Keep random jitter at ±2 ms.
- Velocity templates per lane: hat accents on the beat with off-beats at 40 to 60%, ghost snares near 0.25, beat 1 strongest.
- Fix the always-late `jitter.abs()` for the pitched parts too.
- Then add `cargo xtask groove`: read the Groove MIDI Dataset from `training/data/` (never committed), write a `const` table of templates into `drums.rs`, and credit it in `CREDITS.md`, `docs/ASSETS.md` and `docs/REFERENCES.md`. As built: 58 templates in `groove_table.rs` (hip-hop, soul and funk). The dataset's hip-hop is played nearly straight, so the templates don't replace the moods' swing and snare lateness; they add per-step velocities and pushes on top (docs/ASSETS.md).
- **Target:** tests that a track's snare offset is constant within the track and that hat velocities are not uniform.

### S3. Sampler and a drum kit (done, #24)

- Core: `Sampler` voice kind that plays a preloaded mono `f32` buffer with pitch ratio, linear or cubic interpolation, amplitude envelope, velocity layers and round robins. `Engine::load_samples(SampleBank)` is called before playback; `render` never allocates.
- New crate `endless-lofi-assets`: manifest (`assets/manifest.toml` with source URL, author, licence), decoding, and `include_bytes!` for the default kit so the app still works offline with no downloads. Discuss the decoder dependency as rule 2 asks; a tiny in-house format (16-bit PCM or ADPCM at 22 to 32 kHz mono) avoids one.
- `cargo xtask assets`: trim, normalise, resample, and apply the lo-fi treatment offline: pitch down 2 to 4 semitones, 12-bit at about 26 kHz, tape saturation, soft transient, low-pass near 3 to 6 kHz for hats. Generates the credits table from the manifest.
- First kit from CC0 or public-domain sources only: Karoryfer kits (Big Rusty, Swirly, Unruly, Frankensnare), SM Drums, Sonic Pi's bundled samples, individual Freesound CC0 hits. Three kits of kick, snare, rim, closed and open hat, shaker, with 2 to 3 round robins. Budget: under 2 MB.
- The 808 kit stays as an alternative for the energize mood and for A/B.
- Excluded sources: Pianobook and 99Sounds (no redistribution), Salamander Drumkit (share-alike), jRhodes3 as a default (non-commercial).

### S4. Loop-first composer (done, #25)

The largest change. Keep `theory`, `voicing`, `harmony`, `bassline`, `drums` and `melody::realize`; replace the per-bar decisions in `engine.rs`.

- At `new_track`, write a `Loop`: 4 or 8 bars of chords (one chord per bar or per two bars as the default; half-bar chords only as an exception), a bass line, a two-bar drum groove, and a **hook**: a 1- to 2-bar motif of 2 to 4 notes per bar, realized once to fixed pitches.
- The hook repeats as written. Allowed changes: a different ending in bar 4 or 8, an octave shift for one section, dropping out. No new development every bar, no new register every phrase.
- The counter-melody is also written once: an answer in the hook's rests, or nothing. Remove the chord-tone walk.
- Structure per track (2 to 3 minutes): intro of 4 bars (keys or hook alone, filtered, over the noise bed) → loop with drums → hook enters → breakdown of 4 to 8 bars without drums or bass → full return, sometimes with a second layer → outro of 4 bars. Section B with a contrasting progression becomes occasional.
- Mark boundaries with the existing fills, a filter move, or a one-beat drop.
- Sleep keeps its slow, drumless form but gets the same repeat-and-subtract logic.
- **Targets:** loop self-similarity ≥ 0.5, level spread ≥ 4 dB, and a test that bars 1 to 4 and 5 to 8 of the main section play the same hook pitches.

### S5. Melodic samples (done)

One instrument per PR, each as a blind A/B against its synth (same seed), as `docs/SOUND.md` already describes.

1. Electric piano: the biggest gap. Done (#30): Greg Sullivan's Wurlitzer EP200 (CC BY 3.0), two layers, on 60–80% of the tracks that use an e-piano.
2. Upright piano: done (#31). The VCSL Knight upright (CC0), as a second stand-in for the e-piano: each sampled track picks one.
3. Upright bass: done (#32). Karoryfer Meatbass (CC0), pizzicato, for the round bass on its own share of tracks.
4. Vibraphone: done (#34). VCSL soft mallets (CC0), for the synth's vibraphone on the keys' share.
5. Nylon guitar: done (#35). FreePats Spanish Classical Guitar (CC0), for the nylon pluck on the keys' share. (Karoryfer Emilyguitar turned out to be an electric guitar.)

On the web the instruments load after the music starts, between audio blocks, so the first download is about 1.2 MB (see ASSETS.md).

Zones every minor third, two velocity layers, 22 to 32 kHz mono, 3 to 5 s with a release fade. Budget: 8 to 20 MB in total, loaded after start on the web. Add per-voice pitch drift and the "resample" trick (pitch the whole keys part down a few semitones) as lo-fi options: drift done with step 1, the resample trick done (#36; each note from a recording 2 to 5 semitones higher, slowed down, on a share of tracks per mood).

### S6. Harmony from data (dropped)

Chordonomicon transition tables to weight and extend the progression library. Dropped (2026-12-11): the dataset is CC BY-NC 4.0, which decision 4 rules out. Harmony is not the complaint, so no other dataset was looked for; ChoCo (CC BY 4.0 overall, built from collections with their own licences) is the candidate if it ever is.

## 5. Apps

### Control layer (done, #26)

- One `Command` enum in the core: `Play`, `Pause` (short fade), `SetMood`, `SetTexture`, `Skip` (go to the transition bar), `SetSeed`, `SleepTimer { seconds, fade_seconds }`, `SetVolume`. `Engine::apply(Command)`. The sleep timer and fades run in the engine so they are sample-accurate and work with the screen off.
- `Status` gains what a UI shows: track number, elapsed time, sleep-timer remaining, output RMS for visuals.
- Native shells send commands over a lock-free SPSC queue; the worklet receives them by `postMessage`.

### One screen, all platforms

- A large play button; sound starts one tap after opening. No account, no network.
- Five mood chips. Each mood has its own palette and scene; switching uses the existing one-bar transition.
- A drawer with the three texture sliders and an "auto" state per slider.
- Sleep timer (15, 30, 60 minutes) with a 30 to 60 s fade. Optional pomodoro later.
- The seed is visible: skip, "save this track" (mood + seed + track number), and a share link such as `/#mood=focus&seed=42&rain=0.3`. Streaming competitors cannot offer this.
- A now-playing line (key, tempo, instruments) from `Status`.
- A static pixel-art scene with a little animation driven by output RMS, paused when hidden. Battery use is a common complaint about Endel.

### Web (done, #29)

- Build the core for `wasm32-unknown-unknown` without threads, with a small C ABI: `new(sample_rate, seed, mood)`, `render(ptr, frames)`, `apply(command, value)`, `status(ptr)`.
- A hand-written `AudioWorkletProcessor` (about 60 lines of JavaScript) receives the wasm bytes through `processorOptions`, instantiates the module and pulls 128-frame blocks. No `SharedArrayBuffer`, so it runs on GitHub Pages. cpal's worklet host needs nightly and cross-origin isolation; do not use it.
- Create the `AudioContext` on the play tap. Route output through a `MediaStreamAudioDestinationNode` into an `<audio>` element for Media Session controls and background tabs. This is unverified: test on Android Chrome and iOS Safari before relying on it. On iOS also set `navigator.audioSession.type = "playback"`.
- PWA manifest and service worker for offline use. Samples load per mood after first sound.
- UI in Dioxus (Rust, DOM-based, so accessible), shared with the desktop app.
- As built (#29): the C ABI is `lofi_new`, `lofi_render`, `lofi_apply` (a `control::Words`) and `lofi_status` (JSON in a preallocated buffer). The media-element route works on desktop Chrome and falls back to direct output if the element will not play. Share links start a seed from its first track; samples are only the embedded drums, so there is nothing to load per mood yet.

### Desktop

- The same Dioxus UI in a desktop window, with the engine on a cpal thread. As built: the screen moved to `crates/endless-lofi-ui` behind a `Host` trait, implemented by the web app and by `apps/endless-lofi-gui` (Dioxus desktop: WebKitGTK on Linux, WebView2 on Windows, WKWebView on macOS). Dioxus was kept over iced (2026-12-11) so web, desktop and Android share one screen.
- Tray icon with play, mood and quit; media keys and MPRIS / SMTC / Now Playing through `souvlaki` (check that it is still maintained; `playwire` is the alternative). As built: `souvlaki` 0.9 (released 2026-10) over zbus; the tray menu shows what plays, play/pause, next, the moods, show window and quit, and with a tray, closing the window keeps the music. Windows' SMTC needs the window handle and is still to do.
- Keep the terminal player. Package with cargo-dist (terminal) and cargo-packager (GUI); AUR and Flatpak for Linux. Dropped (2026-12-11): no desktop packages for now; `cargo install` is enough while the app is being tested.

### Android

- As built (first part, foreground play): the one screen is the web build of the shared Dioxus screen, shown in a WebView from the APK's assets; a JavaScript bridge (`AndroidLofi`) passes commands to the native engine (`endless-lofi-player` on AAudio, through JNI) and the page polls its status. One screen for web, desktop and Android, and the engine stays native, where a media service can keep it playing. Then (second part) the media service below, with the page still in charge: media commands reach it as the screen's own media events, and it reports what plays back to the session. Back leaves the app with the music playing; swiping the app away stops it.
- A thin Kotlin shell: Compose UI for the one screen, a Media3 `MediaSessionService` with `foregroundServiceType="mediaPlayback"`, audio focus, becoming-noisy handling and Bluetooth controls. Android 14 and later require the service type, and newer versions restrict background audio further.
- Rust is built with cargo-ndk and reached through UniFFI or JNI. Rust opens AAudio through cpal (its default Android backend); Kotlin exposes a `SimpleBasePlayer` so the session shows state and sends commands.
- No proprietary dependencies, so F-Droid is possible. Check the Android 16 and 17 behaviour-change pages before release.

## 6. README

Rewrite when the web demo exists. GitHub cannot embed audio; an uploaded MP4 plays with sound after the viewer unmutes.

As built: the README shows the GIF, linked to the MP4 in `docs/media` (0.9 MB), both made by `tools/demo/make_demo.py` from the real web app and the engine's render of the same seed. Not done: desktop downloads (there are none, by decision).

1. Name, one-line pitch, and a large "Listen in your browser" link.
2. A 20 to 30 s MP4 of the app with sound, and a GIF fallback.
3. Badges: CI, licence, demo.
4. What it is: five moods, textures, offline, no account, same seed gives the same music.
5. One demo link per mood (`#mood=…&seed=…`).
6. Install: web, desktop downloads, Android, `cargo install`.
7. Library quick start: ten lines around `Engine::render`.
8. How it works: a Mermaid diagram of seed → loop → arrangement → instruments → mix.
9. Platform table, roadmap, how sound changes are reviewed by listening.
10. Credits and licences for code and for every asset.

Drop the claim "non-repeating" and say "always changing" instead.

## 7. Order of work

| # | PR | Sound change | Depends on | Status |
|---|---|---|---|---|
| 1 | S0 audit tool, stems | no | | done, #21 |
| 2 | S1 mix and dynamics | yes | 1 | done, #22 |
| 3 | S2 groove templates | yes | 1 | done, #23 (the Groove MIDI tables moved to #12) |
| 4 | S3 sampler and drum kit | yes | 2 | done, #24 |
| 5 | S4 loop-first composer | yes | 1 | done, #25 |
| 6 | Control layer (`Command`, timer, skip) | no | | done, #26 |
| 7 | Web app | no | 6 | done, #29 (phones still to test) |
| 8 | S5 melodic samples, one instrument each | yes | 4 | done, #30–#36 (web loading #33) |
| 9 | Desktop app | no | 7 | done, #38–#40 (no packages: `cargo install`) |
| 10 | Android app | no | 6 | **in progress**: plays in the foreground and background; a real phone test next |
| 11 | README, demo video | no | 7 | done; remake the video after tuning (`tools/demo/make_demo.py`) |
| 12 | S2 tables from Groove MIDI, S6 harmony tables | yes | 3 | S2 tables done, #43; S6 dropped (CC BY-NC) |

PRs 6 and 7 do not change the sound, so they can proceed while a sound PR waits for a listening pass. In the PR that makes each change real, update this table, the checkbox in `docs/ROADMAP.md`, and whichever of `docs/ARCHITECTURE.md`, `docs/SOUND.md`, `docs/MOODS.md`, `docs/ML.md` and `docs/REFERENCES.md` it touches.

## Decisions for the owner

Decided on 2026-12-10, and now in `AGENTS.md`:

1. **Rule 1 (pure Rust):** the AudioWorklet script on web and a Kotlin shell on Android are allowed.
2. **Rule 2 (core has no assets):** a sampler in the core and a new assets crate with an embedded default kit are allowed.
3. **Python** is allowed for development tools in `tools/`.

Still assumed; say so if not:

4. **Asset licences:** CC0 and public domain by default; CC BY allowed with credit; nothing non-commercial or share-alike in the default build.
5. **UI:** Dioxus for web and desktop (the web app uses it, #29). The alternative is a small TypeScript UI shared through Tauri: faster to build and smaller, but it goes beyond what rule 1 allows.
6. **ML:** `docs/ML.md` now follows the table-based approach of section 3 (rewritten 2026-12-11). A melody-model experiment is deferred until after the loop-first composer (S4).

## Sources

- Roger Linn on swing: https://www.attackmagazine.com/features/interview/roger-linn-swing-groove-magic-mpc-timing/
- Dilla's per-instrument timing: https://pudding.cool/2023/06/groove/ · https://ethanhein.com/wp/2022/get-dis-money/
- Production practice: https://www.soundonsound.com/techniques/sos-artists-lo-fi-beats-modern-plug-ins · https://www.edmprod.com/lofi-hip-hop/ · https://www.native-instruments.com/blogs/blog/lo-fi-hip-hop-beats
- Repetition: https://aeon.co/essays/why-repetition-can-turn-almost-anything-into-music
- Generative systems built on recorded material: https://endel.io/technology · https://magenta.tensorflow.org/lofi-player · https://github.com/jacbz/Lofi
- Magenta RealTime 2: https://huggingface.co/google/magenta-realtime-2
- Groove MIDI Dataset: https://magenta.tensorflow.org/datasets/groove · Chordonomicon (CC BY-NC 4.0, not used): https://huggingface.co/datasets/ailsntua/Chordonomicon
- Samples: https://github.com/sgossner/VCSL · https://sfzinstruments.github.io/drums · https://github.com/sfzinstruments/SalamanderGrandPiano
- Web audio: https://github.com/PaulBatchelor/rust-wasm-audioworklet · https://github.com/WebAudio/web-audio-api/issues/2499 · https://bugs.webkit.org/show_bug.cgi?id=237322
- Android playback: https://developer.android.com/media/media3/session/background-playback
- Media keys: https://github.com/Sinono3/souvlaki
