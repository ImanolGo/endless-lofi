# Architecture

## Goals

1. **Endless.** Hours of listening without noticeable repetition.
2. **Local.** No network at runtime. Small download.
3. **Cross-platform.** Desktop, Android and web from one Rust core.
4. **Mood-controllable.** Focus, work, energize, relax and sleep, switchable live.
5. **Pure Rust.** No JS audio libraries, no C/C++ in the core.

## Key decisions

| Decision | Choice | Why |
|---|---|---|
| Generate audio or notes? | **Notes (symbolic), then render** | On-device neural audio models (Stable Audio Open Small, MusicGen, Magenta RT) need gigabytes of RAM and flagship hardware, and have no long-term coherence. Symbolic generation costs microseconds per bar. |
| Who composes? | **Rules first, small ML model later (optional)** | Deep symbolic models are known to be weak at long-term structure. Structure stays procedural. ML may later write chords and melodies, if it wins blind tests. |
| How does it sound good? | **Synth voices + samples + lo-fi FX chain** | Perceived quality comes from timbre, voicing, humanization and mixing far more than from the composer. |
| Where does variety come from? | **Hierarchical randomness** | Different things change at different timescales (see below). |

## Pipeline

```
                    UI (desktop / Android / web)
                         │  set_mood · seed · (later) intensity, timer
┌────────────────────────▼─────────────────────────────────────────────┐
│ endless-lofi-core                                                    │
│                                                                      │
│ CONDUCTOR   mood → parameter ranges · track lifecycle                │
│             sections A A' B A'' · transitions · no-repeat memory     │
│ ARRANGER    layers per 4-bar phrase (template → mood filter)         │
│             comping style per section · voicing style per track      │
│      │                                                               │
│ COMPOSERS   harmony per half bar: progression library, section B,    │
│             harmonic rhythm, tritone subs, approach chords (→ ML)    │
│             melody (motifs developed through phrase forms; solos)    │
│             counter-melody (answers the lead, or plays chord tones)  │
│             bass (patterns, walk-ups) · drums (grooves, fills)       │
│      │                                                               │
│ PERFORMER   per-track drum feel (hat swing, snare and bass offsets,  │
│             accent shape) · swing and centred jitter on keys · strum │
│      │                                                               │
│ RENDERER    presets per track: FM keys/bells, organ, KS plucks,      │
│             flute, polyBLEP pads, basses · kick, snare, hat          │
│             (later: SF2/SFZ sampler)                                 │
│      │      keys+pad (ducked) + lead ─► reverb ─► tape ─► wow        │
│ FX          bass (ducked) ─► tape · drums ─► crunch ─► tape (hard)   │
│             sum ─► master LPF ─► bus comp (2:1) ─► + vinyl, textures │
│             ─► mono below 150 Hz ─► level ─► peak limiter (−1.5 dB)  │
└──────────────────────────┬───────────────────────────────────────────┘
          cpal (desktop, Android/AAudio)  │  AudioWorklet + WASM (web)
```

Today, composing happens inside the audio callback, one 16th step at a time. That works because rule-based composition is very cheap. When an ML model arrives, composition moves to a separate thread (native) or Web Worker (web) that runs 8–16 bars ahead and sends timestamped events through a lock-free ring buffer.

## Time structure

| Level | Length | What changes |
|---|---|---|
| Note | ms | drums and bass: a fixed offset per instrument per track (`drums::Feel`) with ±2 ms jitter; keys and melody: swing on odd 16ths and jitter of ±1.5–5 ms centred on the grid; strum. Everything is scheduled 30 ms behind its step so parts can sit ahead of it |
| Bar | 1 bar | the lead plays the motif, a variation of it (sequence, inversion, fragment, new tail, displacement, ornaments, cadence) or rests while the counter-melody answers |
| Phrase | 4 bars | phrase form of the melody; layers enter or leave (keys, bass, kick, snare, hats, pad, lead, counter-melody) |
| Section | 8 bars | section B gets its own motif; new counter-melody rhythm; a solo section in some tracks; a snare fill at half of the section ends; bass walk-ups into some sections; section B may switch comping style and drum groove |
| Track | 32 bars (≈1.5–2.5 min) | key (usually ±4th/5th), tempo, progression (and one for section B), harmonic rhythm, reharmonisation, textures (rain, tape hiss, room tone; usually carried over, faded over ~4 s), ensemble (keys, lead, counter, pad, bass) with per-track timbre variation, melody motif, drum groove, bass pattern and approach style, arrangement template, comping style, voicing style, wow, reverb, crackle |
| Transition | last bar | drums and melody drop, filter closes to ~900 Hz, then opens on the new track |
| Session | hours | (planned) slow style-vector drift and a longer no-repeat memory |

## Platform shells

| Platform | Audio | UI (proposal) | Notes |
|---|---|---|---|
| Desktop | `cpal` (WASAPI / CoreAudio / ALSA / PipeWire) | Dioxus or egui | `apps/endless-lofi-desktop` is the terminal prototype |
| Android | `cpal` (AAudio backend) | Dioxus mobile, or Slint | Needs a foreground media service and a media session for background playback. Use large buffers to save battery. |
| Web | Hand-written AudioWorklet that instantiates the WASM module and pulls 128-frame blocks | Dioxus web / Leptos | Avoids `SharedArrayBuffer`, so it works on static hosts (GitHub Pages). Start audio on a user gesture. |

The core exposes a tiny API (`Engine::new`, `render`, `set_mood`, `status`). Shells must not contain musical logic.

## Real-time rules

- `Engine::render` must never allocate, lock, block or do I/O.
- Voices are preallocated (`MAX_VOICES`). When full, the oldest voice is stolen.
- Commands reach the audio thread through non-blocking channels.

## Sound engine plan

See [SOUND.md](SOUND.md): the hybrid synth/sample strategy for each instrument, synth v2 targets, the sampler, the asset pipeline and how sound changes are judged.

Sources for everything above: [REFERENCES.md](REFERENCES.md).
