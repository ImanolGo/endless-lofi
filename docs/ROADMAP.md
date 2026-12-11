# Roadmap

**Current phase: Phase 0 (prototype, desktop).**

Sound quality is a track that runs through every phase. The details for each item are in [SOUND.md](SOUND.md), and the sources are in [REFERENCES.md](REFERENCES.md).

## Phase 0: sound and core (desktop)

**Core:**
- [x] Workspace, CI, docs
- [x] Dependency-free core: theory, progressions, voicing
- [x] Conductor: tracks, sections, transitions, mood switching
- [x] Desktop terminal player (cpal) and WAV renderer

**Arrangement** (from the listening feedback in issue #2):
- [x] Layers enter and leave per 4-bar phrase: arrangement templates (slow build, beat first, late lead, straight, duet) adapted to the mood (replaced by the song form in S4)
- [x] Comping styles for the keys: held, charleston, push, broken, half notes, 8th/quarter arpeggios, off-beat stabs
- [x] Counter-melody layer on the other melodic voice, answering the lead's rests
- [x] More instruments and several sounds per instrument: vibraphone, bells, organ, muted guitar, harp, flute, string pad, sub and pluck basses; an ensemble per track from per-mood pools
- [x] Texture layers: rain, tape hiss, room tone (synthesized; CC0 samples later)
- [x] Solo sections where the lead gets more space: 8 bars of runs and motif quotes that build and settle (removed in S4: the hook repeats instead)
- [x] Bigger progression library (29: secondary dominants, tritone subs, borrowed chords, passing diminished, 8-bar forms) tagged by mood, with half-bar and two-bar chords, a slow harmonic rhythm per track, a contrasting progression in section B, and per-track reharmonisation (tritone subs, approach chords)
- [x] Melodies follow altered chords (chord scales)

**Composition:**
- [x] Drum pattern library: 12 grooves tagged by mood (boom bap, lazy, push, half-time, rim shuffle, four on the floor, 16th hats, sparse, broken, ride, bossa, shaker groove) with accents, ghost notes and maybe-hits, open hats choked by the closed hat, rimshots, shaker, five section-end fills, and a second groove in section B
- [x] Melody motifs: one motif per track (and one for section B), developed through phrase forms (sentence, period, call and response, echo, breathing)
- [x] Call and response: the counter-melody answers the lead in the bars it rests
- [x] Chord voicing variety: close, drop 2, rootless, shell and spread voicings per track, inversions and octaves chosen by voice leading, no muddy low intervals; pads always spread
- [x] Bass lines: 9 patterns of chord degrees tagged by mood (held, breathing, pulse, two-feel, dotted, walking, pushed, syncopated, octaves), approach notes into chord changes (chromatic or dominant, per track), walk-ups into new sections

**Sound, synth v1 → v2:**
- [x] Synth voices v1: FM e-piano, pluck, pad, bass, kick, snare, hat
- [x] FX v1: saturation, wow and flutter, master LPF, reverb, vinyl, sidechain
- [x] Fix pluck tuning: all-pass fractional delay (Jaffe & Smith 1983)
- [x] Pluck pick-position comb and body filter
- [x] FM e-piano v2: 3 operator pairs, velocity → brightness, key scaling, tremolo, bark
- [x] polyBLEP oscillators for pads (Välimäki & Huovilainen 2007)
- [x] 808-style drum voices: kick tuned to the key with pitch drop, click and drive; snare with two tuned head modes and snappy noise; hats from the 808's six square oscillators with open/closed choke; a kit varied per track
- [x] Per-track timbre drift (small random offsets on FM index, cutoff, envelopes)
- [x] Bit/sample-rate reduction stage ("crunch") on the drum bus, amount per mood
- [x] Loudness test with `ebur128` (in `xtask`, outside `endless-lofi-core`): −16 LUFS integrated (sleep −20), ≤ −1 dBTP; `cargo xtask loudness` measures every mood
- [x] Audit tool (docs/PLAN.md S0): `Engine::render_stems` taps the music and drum buses; `cargo xtask audit` prints the measurements of docs/RESEARCH.md per mood
- [x] Mix and dynamics (docs/PLAN.md S1): drum, bass and music buses saturated separately (drums hardest); kick sidechain on keys, pad and bass (4–8 dB, 150–250 ms, per track) timed to the hit; slow 2:1 bus compressor with a 150 Hz detector high-pass; lows mono below 150 Hz; band-limited reverb send with 0.4–0.8 s decay on moods with drums; wow on the keys only; lookahead peak limiter instead of the output `tanh`
- [x] Groove (docs/PLAN.md S2, first half): per-track `Feel` with the kick on the grid, hats swung 54–62% with their own offset, snare and rim a fixed 10–25 ms late (sometimes 5–12 ms early), bass a few ms behind the kick, ±2 ms jitter; hat accents on the beat with off-beats at 40–60%; pitched jitter centred instead of always late. Templates from the Groove MIDI Dataset come later (PLAN order of work, #12)
- [x] Sampler and drum kits (docs/PLAN.md S3): `SampleBank` in the core (velocity layers, round robins, level-matched to the synth voices); `endless-lofi-assets` with three embedded CC0 kits from Karoryfer (1.25 MB); `cargo xtask assets` with the lo-fi treatment; the 808 kit stays for energize and A/B
- [x] Loop-first composer (docs/PLAN.md S4): one 4- or 8-bar loop per track (chords, bass, a two-bar groove with its chance hits fixed, and a hook written once to fixed pitches, with the counter's answers in its rests), arranged as intro → groove → hook → (B) → breakdown → return → outro over 130–170 s; fades and filter moves on the intro and outro; fills, one-beat drops or filter dips at section ends
- [ ] Listening pass on every mood; tune levels and timbres

**Exit criterion:** 30 minutes of any mood that friends would leave on while working.

## Phase 1: platforms
- [ ] Web: WASM build, AudioWorklet pull model, UI, static hosting (GitHub Pages)
- [ ] Android: cpal/AAudio, foreground media service, media session, notification controls
- [ ] Shared UI crate (Dioxus or egui; Slint only if its license fits)
- [x] Control layer (docs/PLAN.md, Apps): `Command` and `Engine::apply` for play, pause (fade), mood, textures, skip, seed, sleep timer (with a fade, in the engine) and volume; `Status` with seed, elapsed time, sleep time left and output RMS; the desktop player uses `rtrb` queues both ways
- [ ] Sleep timer in the UIs: 15, 30, 60 minutes with a 30–60 s fade (the engine side is done)

## Phase 2: samples, variety and polish

**Samples:**
- [ ] Asset pipeline (`cargo xtask assets`): manifest → trim/normalize → 32 kHz mono → Ogg Vorbis → SFZ/SF3, and generate the `CREDITS.md` table
- [ ] Sampler v1: SF2/SF3 via `rustysynth` / `rustysynth_ext`
- [ ] Sampled acoustic piano kit (VCSL or a trimmed Salamander)
- [ ] Drum one-shot layers from CC0 sources (Gogodze Phu, Freesound CC0)
- [ ] Texture library from Freesound CC0: vinyl, tape hiss, rain, room, café
- [ ] Alternate Rhodes kit: jRhodes3c (NC) as a stopgap
- [ ] Record a CC0 Rhodes (2 layers, every minor third), then make jRhodes3 optional
- [ ] Sampler v2: our own SFZ subset in the core (round robins, per-voice drift and filters)
- [ ] Per-instrument blind A/B: synth v1 vs synth v2 vs sample → pick defaults

**Variety and polish:**
- [x] Level sliders for the ambience layers: `Engine::set_texture` pins a level or hands it back to the mood; the desktop player takes `rain 0.8`, `hiss +`, `room off`, `rain auto` (GUI sliders come with the web and Android apps)
- [ ] Session-level style drift and a longer no-repeat memory
- [ ] Repetition metrics logged per session (unique-chord-sequence ratio, kit reuse)
- [ ] Blind listening panel (10–20 people, 30-minute sessions)
- [ ] Optional 16 Hz amplitude-modulation "focus boost" (experimental; Woods et al. 2024)

## Phase 3: ML (optional)
- [ ] Data pipeline (Hooktheory, POP909, Lakh), tokenizer with mood/attribute tokens
- [ ] Train a small (5–20M parameter) chord+melody transformer in PyTorch
- [ ] Export → ONNX → `tract` (or hand-written inference for a tiny GRU)
- [ ] Composer thread/worker that generates ahead
- [ ] A/B test against the rule engine. **Ship only if it wins.**

## Ideas parking lot
- Per-user "more like this" steering
- Seed sharing ("listen to seed 4182")
- Export a session to WAV/OGG
- MIDI out for musicians
