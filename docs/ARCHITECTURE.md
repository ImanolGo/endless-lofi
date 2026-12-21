# Architecture

## Goals

1. **Endless.** Hours of listening that keep changing. Each track repeats its own loop, as the genre does; no two tracks are alike.
2. **Local.** No network at runtime. Small download.
3. **Cross-platform.** Desktop, Android and web from one Rust core.
4. **Mood-controllable.** Focus, work, energize, relax and sleep, switchable live.
5. **Pure Rust.** No JS audio libraries, no C/C++ in the core.

## Key decisions

| Decision | Choice | Why |
|---|---|---|
| Generate audio or notes? | **Notes (symbolic), then render** | On-device neural audio models (Stable Audio Open Small, MusicGen, Magenta RT) need gigabytes of RAM and flagship hardware, and have no long-term coherence. Symbolic generation costs microseconds per bar. |
| Who composes? | **Rules, with data as tables where it helps** | What makes lo-fi work is timbre, mix, feel and loop structure, not note choice. Deep symbolic models are weak at long-term structure, and the usable datasets have licensing problems. Groove and harmony tables from openly licensed datasets may refine the rules ([ML.md](ML.md)). |
| How does it sound good? | **Synth voices + samples + lo-fi FX chain** | Perceived quality comes from timbre, voicing, humanization and mixing far more than from the composer. |
| Where does variety come from? | **One loop per track, arranged; everything else changes between tracks** | A loop the listener can learn is what makes background music work (PLAN.md section 2). Within a track, layers come and go; between tracks, key, tempo, progression, instruments and sound change (see below). |

## Pipeline

```
                    UI (desktop / Android / web)
                         │  Command: play/pause · mood · textures · skip · seed · sleep · volume
┌────────────────────────▼─────────────────────────────────────────────┐
│ endless-lofi-core                                                    │
│                                                                      │
│ CONDUCTOR   mood → parameter ranges · track lifecycle (2–3 min)      │
│             one 4- or 8-bar loop per track, in sections on one of    │
│             7 form templates (classic, cold open, bridge, two        │
│             breakdowns, build, A-B-A, beat tape)                     │
│ ARRANGER    layers per section (song.rs → mood filter) · fades and   │
│             filter moves · fills, drops, filter dips at section ends │
│             comping style per section · voicing style per track      │
│      │                                                               │
│ COMPOSERS   harmony: the loop's chords (progression library, B       │
│             progression, harmonic rhythm, tritone subs, approach     │
│             chords, side-slips, last-bar events) (→ ML)              │
│             hook: a motif through a phrase form, written to fixed    │
│             pitches, with up to 3 variants planned per 4-bar pass    │
│             · second voice: answers in its rests or a guide-tone     │
│             line under it (counterpoint-filtered) · bass tenths      │
│             bass (patterns, walk-ups) · drums (a two-bar groove,     │
│             fixed per track, and fills)                              │
│      │                                                               │
│ PERFORMER   per-track drum feel (hat swing, snare and bass offsets,  │
│             accent shape) · voiced, rolled chords · phrase-shaped,   │
│             laid-back hook · 1/f band drift · tempo drift, ritard    │
│             · articulation: lengths, bass ghosts and slides, grace   │
│             notes, scoops, vibrato, per-note detune                  │
│      │                                                               │
│ RENDERER    presets per track: FM keys/bells, organ, KS plucks,      │
│             flute, polyBLEP pads, basses · kick, snare, hat          │
│             sampled kits, keys (SampleBank, from endless-lofi-assets)│
│      │      pad ─► FDN tail (relax, sleep) · lead ─► tape echo       │
│      │      keys+pad (ducked) + lead + echo ─► plate (ducked) ─►     │
│      │      tape ─► wow · snare, rim ─► room                         │
│ FX          bass (ducked) ─► drive + harmonics · drums ─► one-sided  │
│             clip ─► crunch ─► drive · sum ─► wear ─► tape stop ─►    │
│             master LPF ─► + vinyl, textures ─► glue (parallel)       │
│             ─► mono below 150 Hz ─► level ─► peak limiter (−1.5 dB)  │
└──────────────────────────┬───────────────────────────────────────────┘
          cpal (desktop, Android/AAudio)  │  AudioWorklet + WASM (web)
```

Composing happens inside the audio callback, one 16th step at a time (each track's loop is written at its first bar). That works because rule-based composition is very cheap. If composition ever gets expensive, it moves to a separate thread (native) or Web Worker (web) that runs 8–16 bars ahead and sends timestamped events through a lock-free ring buffer.

## Time structure

| Level | Length | What changes |
|---|---|---|
| Note | ms | drums and bass: a fixed offset per instrument per track (`drums::Feel`) with ±2 ms jitter; keys and melody (since PLAN2 P1, `Performance` in `engine.rs`, from its own random stream): swing on odd 16ths (the hook 0.8 of it), ±1.5–2.5 ms of white jitter, and a pink-noise drift shared by the band (0.6 shared, 0.4 own, 6–10 ms and ±0.04 velocity per track; the bass half that); chords voiced with the top note 1.25–1.35× louder and 15–25 ms early, the lowest 1.1× (anticipating on one downbeat in ten), inner voices spread ±5–10 ms, rolled 10–25 ms per note at phrase starts and after rests; muted guitar alternating down- and up-strokes; the hook shaped by its phrase (a ±0.08 velocity arch peaking at 60%, the last note softer and 30–40 ms late, louder when higher or outside the chord, a breath before leaps over a fourth) and laid back 15–35 ms on the beat. Since C1 the jitter and each voice's random state come from the performance stream too, so the composition never depends on how many notes play. Tempo drifts ±1.5% over a track and slows to 85–90% over the outro's last two bars. Everything is scheduled 30 ms behind its step so parts can sit ahead of it |
| Bar | 1 bar | the hook plays its bar of the loop: the motif or a variation of it (sequence, inversion, fragment, new tail, displacement, ornaments, cadence), or a rest where the counter-melody answers. Fixed per track |
| Loop | 4 or 8 bars | chords, bass line, the two-bar groove and the hook, written once per track; every section starts it afresh |
| Section | 4–32 bars | layers enter or leave (keys, bass, kick, snare, hats, pad, lead, counter-melody); the hook may play an octave away in the breakdown and closes the return with a variant; the last bar marks the boundary with a fill, a one-beat drop or a filter dip; devices (C3): a filtered bridge, a pedal bass under a breakdown, drums back on the kick alone; bass walk-ups into some sections; the B section switches progression and may switch comping, groove and bass pattern |
| Track | 130–170 s (36–60 bars) | key (usually ±4th/5th), tempo, progression (and one for the B section), harmonic rhythm, reharmonisation, the form (`song.rs`), textures (tape hiss and room tone, usually carried over, faded over ~4 s; in Focus and Sleep, sometimes a passing shower of rain), ensemble (keys, lead, counter, pad, bass) with per-track timbre variation, the hook and its answers, drum groove and which of its chance hits play, bass pattern and approach style, the bass plan (locked to the kick, in its gaps, a riff; the bass stream), comping style, voicing style, reverb, crackle; pre-delay, reverb ducking, pad tail and tape echo (the space stream); tape age, wow and drift, head bump, tape stop and needle drop (the tape stream) |
| Transition | outro and intro | the outro's music fades to −10 dB as the filter closes; in its last bar drums and melody drop and the filter reaches ~900 Hz; the next track's intro fades in from −8 dB, filtered, and opens up over its last bar. The textures keep playing throughout |
| Session | hours | (planned) slow style-vector drift and a longer no-repeat memory |

## Platform shells

| Platform | Audio | UI (proposal) | Notes |
|---|---|---|---|
| Desktop | `cpal` (WASAPI / CoreAudio / ALSA / PipeWire) | Dioxus desktop (`apps/endless-lofi-gui`), the same screen as the web (`crates/endless-lofi-ui`) | `apps/endless-lofi-desktop` is the terminal player; with `--json` it is driven over stdin and stdout by scripts and plugins (start-up flags, a command per line, JSON lines out, stops when stdin closes) |
| Android | `cpal` (AAudio backend), through JNI (`apps/endless-lofi-android/rust`) | The web build of the same Dioxus screen in a WebView, in a thin Kotlin shell; the page reaches the engine through a JavaScript bridge | Needs a foreground media service and a media session for background playback. Use large buffers to save battery. |
| Web | `apps/endless-lofi-web`: a hand-written AudioWorklet instantiates `engine.wasm` (`crates/endless-lofi-wasm`, a C ABI with no imports) and pulls 128-frame blocks, loading the sampled instruments (`keys.lofikit`, fetched after the music starts) and the playing place's recorded bed (`beds/<name>.lofikit`) between them, one file after another; its output goes through a `MediaStreamAudioDestinationNode` into an `<audio>` element for the Media Session and background tabs (`?audio=direct` skips it) | Dioxus web, built with `cargo xtask web` (no `dx` CLI); a PWA with a network-first service worker | Avoids `SharedArrayBuffer`, so it works on static hosts (GitHub Pages). Start audio on a user gesture. |

The core exposes a tiny API: `Engine::new`, `load_samples`, `render`, `apply(Command)` and `status`. Every control a UI offers is one `control::Command`: `Play`, `Pause` (a 0.3 s fade, then the engine holds still), `SetMood`, `SetTexture`, `Skip`, `SetSeed` (the tracks of a fresh engine with that seed, from track 1). A mood change, a skip or a new seed fades the music out over 0.6 s and starts the next track at once, coming up over 0.2 s (`SWITCH_OUT_S`, `SWITCH_IN_S`); only before anything has played does it wait for the transition bar, `SleepTimer { seconds, fade_seconds }` and `SetVolume` (after the limiter). Timers and fades run in the engine, sample by sample, so they keep time with the screen off. `Status` gives what a UI shows: mood, seed and track number, section, key, tempo, instruments, elapsed time, sleep time left, volume and the output RMS for visuals. Shells must not contain musical logic.

### Seed replay versions

Share links and saved tapes carry a seed, mood, track number, textures
and an optional arrangement version. Existing seeded links without a
version select version 1. The link fragment uses `v=2` for version 2.
The two versions can be kept as separate tapes on the shelf.

The browser, desktop and Android initialize the selected replay version
before rendering the first frame. When starting a tape from a playing
session, `Command::SetReplay` carries the seed, track and version together
through the existing transport switch. The version selects arrangement
rules. Sample loading, user controls, and older mixing changes can still
affect the sound of a saved seed. Version 1 keeps the shorter Work forms.
Version 2 adds the Work reprise before the outro and is used for new
seeds. The two versions use the same arrangement rules in the other
stations.

An explicit version-3 link opts into the Focus playback candidate.
Version 3 keeps the version-2 Work arrangement. Version 4 adds
[Sleep in free time](SLEEP4.md#opt-in-playback), bypassing the
step clock and scheduling its swells on the track's sample clock.
Version 5 adds [the C4 Relax form](RELAX4.md#opt-in-playback) on the
conductor's 80 BPM clock and carries forward the prior opt-in arrangements.
Version 6 adds [the C5 Energize form](ENERGIZE4.md#opt-in-playback) on the
conductor's 112 BPM clock. Version 7 adds the [Work arrival pulse](TRANSITIONS4.md#opt-in-playback) on mood switches from Focus, Relax and Energize.
Version 8 selects the six-span Focus form for new sessions. It uses
the version-2 arrangements for Work, Energize, Relax and Sleep.
Explicit replay versions continue to select their existing rules.

## Real-time rules

- `Engine::render` must never allocate, lock, block or do I/O.
- Voices are preallocated (`MAX_VOICES`). When full, the oldest voice is stolen.
- Commands reach the audio thread through a lock-free single-producer queue (`rtrb` in the desktop app; `postMessage` into the worklet on the web, as `control::Words`), and `Engine::apply` never allocates or blocks. On the web, the status comes back as JSON written into a buffer the engine allocated at start, a few times a second (every 2 s while the page is hidden).

## Sound engine plan

See [SOUND.md](SOUND.md): the hybrid synth/sample strategy for each instrument, synth v2 targets, the sampler, the asset pipeline and how sound changes are judged.

Sources for everything above: [REFERENCES.md](REFERENCES.md).

## Espresso scenes

The shared UI in `crates/endless-lofi-ui` draws the room, train, rooftop, beach and forest in Rust. `view.rs` sizes the scene to the available canvas and reserves space for the desktop controls. On narrow screens the player sits below the picture. The picker uses the same renderer for its thumbnails.

`stage/espresso` paints the landscape, then draws the props on a grid with twice the resolution on each axis. It returns the tap positions with the RGBA frame so a resize moves each control with its drawing. The radio tuner follows the mood and the meter responds to playback energy. `tools/icon.py` runs the UI crate's `icon_rgba` example to export that radio at launcher and tray sizes.

In Auto, Work opens the room, Focus the train, Energize the rooftop, Relax the beach and Sleep the campsite. The graphical player requests the existing cricket ambience for the campsite. Choosing a scene overrides Auto across mood changes until the listener selects Auto again or restarts the player.

Espresso weather follows the scene, mood and track seed. The rain in the window follows the rain texture you hear: the slider's level, or the station's automatic one when the slider is on Auto. Clouds, wind, the lamp and the critters follow the rain.
