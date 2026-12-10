# Sound plan: synths, instruments and samples

The composer decides *what* plays. This document is about *how it sounds*, which is where most of the perceived quality comes from. All sources are listed in [REFERENCES.md](REFERENCES.md).

## Strategy: hybrid, per instrument

Synthesize what synthesis does well (drums, bass, pads, plucks, FM keys). Sample what it does poorly (acoustic piano, a real Rhodes, maybe guitar). Synthesis keeps the app small and lets every track get a slightly different instrument. Samples add realism where the ear is most sensitive.

| Instrument | Now | v2 synth target | Sample option | Sample source → license |
|---|---|---|---|---|
| Electric piano | 3 FM operator pairs (body, tine, detuned), velocity → brightness, key scaling, tremolo, bark | — | Yes, as an alternative kit | jRhodes3c → CC BY-NC(-SA) (NC, swappable) · own recording → CC0 |
| Vibraphone, bells | FM presets: vibes (partials 1 : 4, motor tremolo), bells (inharmonic 3.5 ratio) | — | Optional | VCSL → CC0 |
| Organ, flute | Organ: 3 drawbar sines + percussion + slow tremolo. Flute: sine harmonics + breath noise + delayed vibrato | — | Optional | VCSL → CC0 |
| Acoustic piano | — | — (hard to synthesize well) | **Yes, primary** | Salamander (trimmed) → CC BY 3.0 · VCSL → CC0 · FreePats small piano → CC0 |
| Bass | Round (sine + 2nd harmonic), sub (near-pure sine), pluck (polyBLEP saw through a closing filter) | KS "upright" variant | Optional | Karoryfer Meatbass (upright) / Growlybass → CC0 |
| Pad | 3 polyBLEP saws + LPF with slow LFO: warm pad, brighter string pad | chorus, pan LFOs | No | — |
| Pluck / guitar | Karplus-Strong with tuning all-pass, pick-position comb and two body resonators: nylon, muted guitar, harp | Dispersion for stiffer strings | Optional | Karoryfer Emilyguitar → CC0 |
| Kick | Sine with pitch envelope | 808-style: pitch env + click + saturation, tunable to key | Layer | Freesound CC0 one-shots, Gogodze Phu → CC0 |
| Snare / rim | Noise + 185 Hz tone | Two tuned body modes + band-passed noise; rimshot and brush variants | Layer | Gogodze Phu → CC0, Freesound CC0 |
| Hats | High-passed noise | 808-style 6 square oscillators → band-pass; open/closed with choke | Layer | Gogodze Phu → CC0 |
| Textures | Vinyl hiss + crackle; synthesized rain (band-passed noise, gusts, droplets), tape hiss, room tone, chosen per track and faded over ~4 s | Crackle with dust-density control | **Yes** | Freesound CC0: vinyl, tape, rain, room tone |

## Synth work (v2)

**FM electric piano (v2, done)**
- Three operator pairs in the spirit of the DX7 "E.PIANO 1" algorithm (`RhodesPatch`): a 1:1 body pair, a tine pair whose 14× modulator gives the metallic attack and decays fast, and a pair detuned by a few cents for slow beating warmth.
- Velocity sets the body index by velocity squared, so hard notes are much brighter than soft ones (test `epiano_is_brighter_when_played_harder`), and drives a little even-harmonic "bark".
- Key scaling: above middle C the index and the decay time shrink, so high notes are darker and shorter (test `epiano_high_notes_fade_sooner`).
- Suitcase-style amplitude tremolo (about 4 Hz, varied per track). Stereo auto-pan would need per-sample panning in the mixer; not done.
- Reference: Chowning (1973).

**Pluck: pick position and body (done)**
- The noise burst goes through a comb, x[i] − x[i − d] with d = pick × N, which cancels the harmonics that have a node at the pick point (Jaffe & Smith 1983). Nylon is plucked at 0.18 of the string, the muted guitar near the bridge at 0.12, and the harp near the middle at 0.45, which is round and a little hollow. The test `pick_position_cancels_harmonics_with_a_node_there` checks it.
- Two resonant band-passes (state-variable, Q ≈ 3) add the body: around 105 and 215 Hz for the nylon guitar, 180 and 360 Hz for the harp's soundbox.

**Pluck: tuning (fixed)**
- v1 averaged two delay-line samples in place, which made the loop N − 0.5 samples long with N rounded down. Every note was sharp, and the error grew with pitch: about +27 cents at C6 (44.1 kHz) and up to +139 cents at C7 (48 kHz).
- Now the loop is an N-sample delay line, a two-point average (0.5 samples) and a first-order all-pass for the remaining fraction Δ ∈ [0.1, 1.1), as in Jaffe & Smith (1983). The all-pass coefficient gives exactly Δ samples of phase delay at the fundamental. The test `pluck_is_in_tune` checks the fundamental (±1 cent) and 2nd harmonic (±2 cents) from C2 to C7 at 44.1 and 48 kHz.
- Still to do: a pick-position comb and a body filter.

**Oscillators (done)**
- Pads and the pluck bass use polyBLEP saws (Välimäki & Huovilainen 2007), which removes the aliasing of naive saws when filters open on brighter moods.

**Drums**
- Model kick, snare and hats on TR-808-style circuits (pitch-enveloped sine, tuned body modes, metallic square-wave hats). See the DAFx 808 emulation paper.
- Add optional per-kit "crunch": sample-rate and bit reduction.

**Per-track timbre drift (done)**
- Each track rolls small random offsets for FM index, filter cutoff, envelope times and detune within safe ranges (`Inst::patch`). Only timbre varies, never pitch. This is cheap variety that samples can't give.

**Preset balance**
- Each preset has an output gain so that the first 200 ms of a note matches the reference preset of its role (e-piano, warm pad, round bass) within 3 dB. The test `presets_are_balanced` enforces it. Plucks need large gains (≈3–6×), because a Karplus-Strong burst is quiet for its peaks, and their peaks run 2–3× higher than the e-piano's. The master soft clipper absorbs them: mix peaks stay ≤ 0.66 in 20-minute renders of every mood.

## Sampler

**Crate boundary (AGENTS.md hard rule 2):** `endless-lofi-core` stays dependency-free and has no threads or I/O. File reading, decoding (`lewton`) and SoundFont parsing (`rustysynth`) live in the apps or in a separate crate such as `endless-lofi-assets`. The core only receives already-decoded `f32` sample buffers, handed over before playback, and plays them back without allocating. Adding any of these dependencies still needs the discussion the rule asks for.

1. **Phase 2a: SF2/SF3 via `rustysynth`/`rustysynth_ext`** (MIT, pure Rust). Fastest route. SF3 stores Ogg Vorbis, so assets stay small.
2. **Phase 2b: our own SFZ-subset sampler.** Playback (voices, round robins, envelopes) lives in `endless-lofi-core`; SFZ parsing and file loading live outside it, once we need lo-fi tricks such as per-voice pitch drift, random round robins and per-voice filters.
   - Opcodes to support: `sample`, `lokey`/`hikey`, `pitch_keycenter`, `lovel`/`hivel`, `seq_length`/`seq_position` or `lorand`/`hirand`, `loop_mode`/`loop_start`/`loop_end`, `ampeg_attack`/`ampeg_release`, `tune`, `volume`, `pan`.
   - Format reference: sfzformat.com.
3. **Decoding:** `lewton` (pure-Rust Ogg Vorbis, MIT/Apache). Decode at load time on a non-audio thread in the app, never in the callback and never inside `endless-lofi-core`. `symphonia` is an alternative but is MPL-2.0.

## Asset pipeline

A Rust `xtask` (`cargo xtask assets`), run offline, not shipped:

1. Read source files and a manifest (`assets/manifest.toml`: source URL, author, license, zones).
2. Trim silence, cut notes to 3–5 s with a release fade, and normalize per instrument.
3. Resample to 32 kHz mono (stereo comes from FX), then encode Ogg Vorbis around q3.
4. Emit SFZ/SF3 plus an updated `CREDITS.md` table generated from the manifest. Licensing can't drift from the files.

Size targets are in [ASSETS.md](ASSETS.md#size-budget): **≤ 40 MB native, ≤ 8 MB initial web download.**

## Recording a CC0 Rhodes (closes the biggest gap)

- 2 velocity layers (soft and medium-hard), every minor third from E1 to C6 (about 24 zones).
- 4–5 s per note with natural release. Record DI plus a mic if possible.
- About an afternoon of work. The result is released as CC0 by the project, and the NC jRhodes3 becomes optional.

## Mixing and loudness

- Target **−16 LUFS integrated** for background listening, measured with `ebur128` (pure Rust, MIT) in a test that lives outside `endless-lofi-core` (for example in the xtask), so the core keeps zero dependencies, with a true-peak ceiling of −1 dBTP.
- Each mood also gets a loudness offset (sleep −4 LU) and a gentle master compressor before the soft clipper.

## How we judge sound

- **Reference set:** each contributor keeps 5–10 commercial lo-fi tracks as *private* listening references. Never commit them, never train on them.
- **Per-instrument blind A/B:** synth v1 vs synth v2 vs sample, rendered with the same seed. The winner becomes the default and the others stay as alternate kits.
- **Checklist for every sound PR:** in tune across the range, no clicks or aliasing, no harsh 2–5 kHz buildup, balanced against the other instruments, and fine on phone speakers *and* headphones.
