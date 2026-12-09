# Roadmap

**Current phase: Phase 0 (prototype, desktop).**

## Phase 0: sound and core (desktop)
- [x] Workspace, CI, docs
- [x] Dependency-free core: theory, progressions, voicing
- [x] Synth voices: FM e-piano, pluck, pad, bass, kick, snare, hat
- [x] FX: saturation, wow and flutter, master LPF, reverb, vinyl, sidechain
- [x] Conductor: tracks, sections, transitions, mood switching
- [x] Desktop terminal player (cpal) and WAV renderer
- [ ] Listening pass on every mood; tune levels and timbres
- [ ] Better e-piano (tine bark, tremolo, velocity-dependent brightness)
- [ ] Drum pattern library (10+ families, ghost notes, open hats, rimshots)
- [ ] Melody motifs: repeat and develop a motif instead of only re-rolling notes
- [ ] Chord voicing variety (drop-2, rootless voicings, inversions with voice leading)
- [ ] Bass walk-ups and approach notes
- [ ] Bit/sample-rate reduction stage

**Exit criterion:** 30 minutes of any mood that friends would leave on while working.

## Phase 1: platforms
- [ ] Web: WASM build, AudioWorklet pull model, UI, static hosting (GitHub Pages)
- [ ] Android: cpal/AAudio, foreground media service, media session, notification controls
- [ ] Shared UI crate (Dioxus or Slint, to be decided after a spike)
- [ ] Sleep timer with gradual fade

## Phase 2: variety and polish
- [ ] Sampler (SF2/SF3 via `rustysynth`, or our own SFZ subset)
- [ ] Sample kits per mood from CC0/CC-BY sources (see `ASSETS.md`)
- [ ] Ambience layers (rain, room, café), each with a level slider
- [ ] Session-level style drift and a longer no-repeat memory
- [ ] Repetition metrics logged per session (unique-chord-sequence ratio, kit reuse)
- [ ] Blind listening panel (10–20 people, 30-minute sessions)
- [ ] Optional 16 Hz amplitude-modulation "focus boost" (experimental)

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
