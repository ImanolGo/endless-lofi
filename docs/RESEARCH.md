# Research findings (December 2026)

The evidence behind [PLAN.md](PLAN.md): measurements of our own renders, and three web research passes made on 2026-12-10. Claims are marked:

- **[M]** measured here, with the scripts in `tools/analysis/`.
- **[S]** stated in a source that was read.
- **[W]** weak: one source, or a source of unknown quality.
- **[I]** inference, not sourced.

Model versions, licences and platform facts change quickly. Re-read the licence file of anything before using it.

Section 1 is the baseline from before PLAN steps S0–S4. For current numbers run `cargo xtask audit`; each sound PR lists them before and after.

## 1. Measurements

Method: the first 10 minutes of each `listening/phase0/<mood>-30min-seed2026.wav` (seed 2026, commit after #19), against six Creative Commons lo-fi tracks from Wikimedia Commons: Purrple Cat "Sigh", "Spring Showers" and "Brain Fog", Sappheiros "Perspective", Kuromaru "'laxin", and "Coffee Jelly". The reference audio is not in the repo. Six tracks is a small set.

### Our renders [M]

| Mood | LUFS | Crest dB | Perc/harm dB | Env p95/p50 dB | Level std dB | Loop corr | Onsets/s | Centroid Hz | 99% roll-off Hz | Side/mid < 200 Hz dB |
|---|---|---|---|---|---|---|---|---|---|---|
| focus | −16.5 | 10.6 | −16.6 | 4.5 | 2.5 | 0.32 | 1.7 | 333 | 2229 | −14.4 |
| work | −15.8 | 9.3 | −14.7 | 3.0 | 1.9 | 0.33 | 2.4 | 296 | 2616 | −15.6 |
| energize | −16.4 | 9.8 | −9.2 | 3.7 | 2.1 | 0.37 | 2.7 | 400 | 3650 | −19.4 |
| relax | −15.6 | 9.1 | −16.7 | 2.9 | 2.9 | 0.43 | 1.6 | 224 | 1168 | −10.6 |
| sleep | −19.2 | 10.9 | −20.8 | 5.0 | 3.8 | 0.47 | 0.7 | 290 | 1254 | −6.1 |

### References [M]

| Track | LUFS | Crest dB | Perc/harm dB | Env p95/p50 dB | Level std dB | Loop corr | Onsets/s | Centroid Hz | 99% roll-off Hz | Side/mid < 200 Hz dB |
|---|---|---|---|---|---|---|---|---|---|---|
| Coffee Jelly | −11.0 | 13.9 | −2.6 | 6.7 | 4.3 | 0.66 | 3.6 | 240 | 1760 | −17.1 |
| Kuromaru, 'laxin | −17.5 | 14.4 | +6.2 | 15.4 | 4.7 | 0.60 | 2.9 | 153 | 1136 | −45.2 |
| Purrple Cat, Brain Fog | −14.5 | 15.4 | +1.2 | 11.5 | 8.5 | 0.61 | 3.8 | 195 | 1588 | −18.4 |
| Purrple Cat, Sigh | −16.8 | 18.6 | −0.4 | 11.7 | 4.1 | 0.61 | 2.5 | 316 | 2186 | −14.6 |
| Purrple Cat, Spring Showers | −15.1 | 16.4 | −2.9 | 9.6 | 5.6 | 0.50 | 1.4 | 174 | 926 | −38.2 |
| Sappheiros, Perspective | −11.9 | 13.3 | −3.3 | 7.6 | 7.0 | 0.54 | 3.5 | 151 | 1152 | −35.6 |

Columns:

- **Crest:** peak over RMS of the mid channel.
- **Perc/harm:** energy ratio after harmonic-percussive separation of the first 2 minutes.
- **Env p95/p50:** ratio of the 95th to the 50th percentile of the short-time RMS envelope; higher means more transient punch.
- **Level std:** standard deviation of the level over 3 s windows; higher means sections differ more.
- **Loop corr:** the highest correlation of the mel spectrogram with itself at any lag from 4 to 40 s, over 150 s.

Readings:

- Drums are 10 to 20 dB too quiet relative to the harmonic content.
- The mix has 4 to 8 dB less crest and far less transient punch.
- Sections differ in level about half as much as in the references.
- The references are about twice as loop-like.
- Our spectrum is as dark as the references. Brightness is not the problem.
- Relax and sleep have wide low frequencies; the references keep lows near mono.

### Code review

- `engine.rs:next_frame`: the whole mix is saturated (`saturate(mix * 0.6, 1.8)`) and then goes through `tanh` again. Drums are summed at 0.9 with hat and snare levels of 0.3 to 0.55. The kick ducks the music by 35% with a 120 ms decay.
- `engine.rs:humanize`: random delay per note, always late (`jitter.abs()`), 3 to 10 ms; one swing value for all instruments.
- `engine.rs:compose_bar`: a new development of the motif every bar; a new register every phrase.
- `engine.rs:counter`: a walk over chord tones when it is not answering.
- `engine.rs:new_track`: a track is 32 bars with one transition bar. No intro, breakdown or outro.
- `synth.rs`: all instruments synthesized; drums are 808-style.

## 2. What makes lo-fi hip hop sound good

### Sound sources

- [S] The genre descends from 1990s sample-based instrumental hip hop. "Lo-fi" is the deliberate return of analogue imperfections; producers roll off highs and add sampled or synthetic dust. (Winston & Saywood, IASPM Journal 2019: https://iaspmjournal.net/index.php/IASPM_Journal/article/view/949)
- [S] Drums are sampled in every tutorial found: "crunchy, dusty samples with background noise, compression or saturation, and little high end" (https://www.edmprod.com/lofi-hip-hop/); "rounded kicks, dusty snares, muted or filtered hats" (https://www.soundonsound.com/techniques/sos-artists-lo-fi-beats-modern-plug-ins).
- [S] Melodic parts are sampled or modelled real instruments: Rhodes, intimate piano, strings, a soft pad. Sound on Sound says lo-fi "benefits from being played in rather than drawn in".
- [S] Resampling is a core workflow: render chords to audio, chop, pitch down a few steps (EDMProd; https://www.masteringthemix.com/blogs/learn/how-to-make-lo-fi-hip-hop).
- [S] SP-1200 character: 12-bit, 26.04 kHz, aliasing when pitching without interpolation (https://en.wikipedia.org/wiki/E-mu_SP-1200).
- [I] No source says synthesis cannot work, and none describes doing it. The target for a drum hit is a pitched-down, band-limited acoustic hit with room and noise in it, not an 808.

### Mix

- [S] Drums: gentle low-pass from about 3.1 kHz, high-pass at 20 Hz (https://www.native-instruments.com/blogs/blog/lo-fi-hip-hop-beats).
- [W] Chords cut above 8 to 10 kHz, drums above 10 to 12 kHz, +1 to 2 dB at 200 to 400 Hz (https://musicproductionwiki.com/articles/how-to-make-lo-fi-hip-hop).
- [S] The kick ducks most elements, deliberately hard (EDMProd). No lo-fi-specific figures were found. [I] Try 4 to 8 dB on chords with 150 to 250 ms release.
- [S] Wow is below about 4 Hz and becomes audible on sustained tones near 0.25% deviation; cassette decks run about 0.2% or more (https://en.wikipedia.org/wiki/Wow_and_flutter_measurement). [I] Target 0.2 to 0.5% at 0.5 to 2 Hz with a smaller 6 to 10 Hz component. Sound on Sound applied warble to the pianos, not to everything.
- [W] Crackle around −18 to −24 dBFS; above −14 it distracts. [S] Crackle is itself low-passed.
- [S] Tape saturation on every track, more on drums; light bit reduction on chords and master.
- [S] Plate reverb with the highs rolled off. [W] Decay 0.4 to 0.8 s, pre-delay 10 to 25 ms.
- [S] Bass and kick in the centre, two keyboards panned slightly apart, pads wider.
- [W] −14 to −16 LUFS. Our −16 LUFS is in range.

### Rhythm

- [S] Tempo 60 to 90 bpm in most sources, centred on 70 to 85.
- [S] Roger Linn: 50% is no swing, 66% is a triplet, 54% loosens the feel without sounding swung, and the useful range is 50 to about 70%. He also says random timing offsets and delayed snares have not helped in his experience; swing, velocity dynamics (hats above all) and tight playback matter. (https://www.attackmagazine.com/features/interview/roger-linn-swing-groove-magic-mpc-timing/)
- [S] Dilla's feel is systematic and per instrument: parts are straight, swung or shifted independently, for example swung hats over a straight kick with an early snare. (https://pudding.cool/2023/06/groove/ · https://ethanhein.com/wp/2022/get-dis-money/)
- [S] Microtiming offsets in groove run about 10 to 40 ms. Sound on Sound: kick near the grid, other drums slightly behind.
- [S] Uniform velocity is the clearest sign of programming. Hat accents follow the beat; ghost snares sit near velocity 30 of 127 (https://splice.com/blog/humanize-your-drums/).
- [S] Snare on 2 and 4; kick on 1 and 3 with syncopated extras; an open hat at the end of the pattern.

### Harmony and melody

- [S] ii-V-I and I-vi-ii-V turnarounds, usually one chord per bar or longer, often not resolving, which suits looping (https://www.native-instruments.com/blogs/blog/lo-fi-chord-progressions · https://splice.com/blog/lo-fi-chord-progressions/).
- [S] 7ths and 9ths are standard; voice-lead by holding common tones.
- [S] Loops of 4 or 8 bars. Melodies are simple repeated phrases with a counter-melody in the gaps. [W] 2 to 4 notes per bar.
- [S] Margulis: listeners rated looped segments as more enjoyable than the originals; repetition moves attention to other levels of the music (https://aeon.co/essays/why-repetition-can-turn-almost-anything-into-music).

### Arrangement

- [S] Tracks run 1 to 3 minutes: intro, main loop that builds slightly, breakdown where elements drop out, return. Elements enter one at a time on 4- or 8-bar boundaries; a part is removed when it gets repetitive and brought back (Native Instruments).
- [I] A 24/7 stream is a playlist of short tracks over a continuous noise bed. No source on stream transitions was found.

### Functional music

- [S] Lyrics harm reading and verbal memory; instrumental music, lo-fi included, neither clearly helps nor hurts (https://pmc.ncbi.nlm.nih.gov/articles/PMC10162369/).
- [S] Tempo is the main driver of arousal; slow music lowers heart and breathing rate (https://pmc.ncbi.nlm.nih.gov/articles/PMC1860846).
- [S] Brain.fm: added beta-range amplitude modulation improved sustained attention for listeners with more ADHD symptoms (https://pmc.ncbi.nlm.nih.gov/articles/PMC11499863; the lead author works for Brain.fm).
- [S] Endel assembles sound in real time from a library of stems, using pentatonic material (https://endel.io/technology; self-reported).

### Generative systems

- [S] The better-regarded systems recombine recorded material: Endel (stems), generative.fm (samples), Eno's Music for Airports (tape loops of unequal length: https://reverbmachine.com/blog/deconstructing-brian-eno-music-for-airports/). Magenta's Lo-Fi Player restricts flexibility on purpose so the output "always makes sense" (https://magenta.tensorflow.org/lofi-player).
- [S] Game audio uses vertical layering (add and remove layers of one piece) and horizontal resequencing (reorder authored segments).
- [I] The pattern: constrain note choice to curated material and spend randomness on selection, layering and small variation.

Gaps: no measured spectrum or loudness data for Lofi Girl or Chillhop releases, no lo-fi-specific sidechain figures, nothing on stream transitions.

## 3. Models and data

### Audio models

| Model | Licence (code / weights) | Size | On-device |
|---|---|---|---|
| MusicGen | MIT / CC-BY-NC 4.0 | 300M to 3.3B | A browser demo exists (about 600 MB). Non-commercial weights |
| Stable Audio Open Small | Stability AI Community License | 341M | Clips up to 11 s; 7 to 8 s to generate on an Arm phone. Better at sound effects than music |
| Stable Audio 3 Small / Medium | Community License, gated | about 433M (unverified) | Up to 2 minutes, batch, not streaming |
| Magenta RealTime 2 | Apache-2.0 / CC-BY 4.0, no claim on outputs | 230M (small), 2.4B (base) | The only open model that streams endlessly. Realtime documented for Apple Silicon only |
| Lyria RealTime | Proprietary API, experimental | server | Needs a network |
| ACE-Step 1.5 | MIT | 2B | Offline generation; VRAM claims conflict (4 GB or 12 GB) |
| YuE, DiffRhythm | Apache-2.0 (YuE2 weights CC-BY-NC, one source) | billions | Song and vocal oriented |

Links: https://huggingface.co/google/magenta-realtime-2 · https://huggingface.co/stabilityai/stable-audio-open-small · https://stability.ai/license · https://github.com/ACE-Step/ACE-Step-1.5 · https://huggingface.co/Xenova/musicgen-small · https://ai.google.dev/gemini-api/docs/models/lyria-realtime-exp

For generating assets offline, Magenta RealTime 2 has the cleanest terms and ACE-Step is clean on paper. Stable Audio's licence is revocable. Avoid MusicGen and YuE2. [I] Purely generated audio may not be copyrightable, so treat it as roughly CC0.

### Symbolic models

- Anticipatory Music Transformer: Apache-2.0, smallest is 128M parameters, trained on Lakh. Too big.
- MIDI-LLM: about 2B parameters on Llama. Not for devices.
- Magenta MusicVAE, GrooVAE, DrumsRNN: Apache-2.0, a few MB each (from memory).
- jacbz/Lofi: Apache-2.0 code; an LSTM-VAE writes chords, melody, tempo and key, and a Tone.js client plays samples. Trained on Hooktheory and Spotify data, so reuse the idea, not the weights (https://github.com/jacbz/Lofi).

### Datasets

| Dataset | Licence | Note |
|---|---|---|
| Groove MIDI, E-GMD | CC BY 4.0 | Human drum performances with microtiming and velocity. The safest one (https://magenta.tensorflow.org/datasets/groove) |
| Chordonomicon | CC BY-NC 4.0 (not MIT, as first noted; so not usable) | Progressions of 666k songs, scraped from chord sites (https://huggingface.co/datasets/ailsntua/Chordonomicon) |
| PDMX | Public-domain MusicXML | Cleaner than Lakh; mostly not this genre (https://arxiv.org/abs/2409.10831) |
| Lakh MIDI | Labelled CC BY 4.0 | Contains copyrighted works. Risky |
| MAESTRO | CC BY-NC-SA 4.0 | Avoid |
| Hooktheory | Unclear | Avoid |
| POP909 | Not confirmed | Copyrighted pop arrangements |
| Weimar Jazz Database | ODbL (from memory) | Share-alike on the database |

[I] A GTX 1650 can train a 1 to 5M-parameter chord model or a GrooVAE-style humaniser in a day; either is 1 to 10 MB, or under 3 MB as int8. Expected gain over good rules: large for drum feel, moderate for chord variety, small or negative for melody.

### Running models in Rust

- burn 0.22: a pure-Rust CPU backend that builds for wasm, WebGPU through wgpu (https://docs.rs/crate/burn/latest).
- ort: wraps the C++ ONNX Runtime; the browser needs a separate crate.
- tract and candle: pure Rust, build for wasm (from memory).
- [I] For a model under 5M parameters, a hand-written forward pass with weights from `include_bytes!` keeps the core dependency-free.

### Other projects

- Strudel: AGPL-3.0. Ideas only.
- Sonic Pi: MIT, and its bundled samples are CC0 (https://sonic-pi.net/).
- Glicol: Rust and wasm (https://github.com/chaosprint/glicol).
- magenta/lofi-player: Apache-2.0, archived in January 2026.

## 4. Samples

| Source | Licence | Use |
|---|---|---|
| VCSL | CC0 | Vibraphone, upright piano and more; 20 to 75 MB of WAV per instrument (https://github.com/sgossner/VCSL) |
| VSCO-2 Community Edition | CC0 (from memory) | Orchestral |
| Salamander Grand Piano V3 | CC BY 3.0 | Piano (https://github.com/sfzinstruments/SalamanderGrandPiano) |
| Karoryfer Big Rusty, Swirly, Unruly, Frankensnare | CC0 | Drums (https://sfzinstruments.github.io/drums) |
| SM Drums | Public domain | Drums |
| DRS, Muldjord, Naked Drums | CC BY 4.0 | Drums |
| Karoryfer Meatbass, Emilyguitar | CC0 (per `docs/SOUND.md`) | Upright bass, guitar |
| Freesound | Per sound | Take only CC0, check each one |
| Greg Sullivan E-Pianos | CC BY 3.0 (from memory, unconfirmed) | Electric piano |

Do not use: Pianobook and 99Sounds (no redistribution), Salamander Drumkit (CC BY-SA), jRhodes3 as a default (non-commercial).

Crates: rustysynth (MIT, pure Rust, SF2), oxisynth (sibling crates are LGPL), symphonia (MPL-2.0), hound (Apache-2.0), fundsp (MIT/Apache; replacing our DSP with it would not by itself improve the sound).

[I] A lo-fi sample set (e-piano, upright bass, vibraphone, felt piano, 30 drum hits, textures) is roughly 8 to 20 MB as compressed mono at 22 to 32 kHz.

## 5. Apps

### Comparable products

- Endel: praised for sleep and daily focus use; complaints about billing, variety and battery (https://www.trustpilot.com/review/endel.io).
- Brain.fm is described as music with melody and rhythm, Endel as a soundscape (vendor comparison pages).
- A Soft Murmur: ten sounds with sliders, a timer, sounds stored on the device, and a "meander" option that drifts the levels.
- lofi.cafe: stations paired with pixel-art scenes.
- Not researched: Lofi Girl, Calm, Headspace, Poolsuite FM.

### Web

- [S] cpal 0.18.2 has an AudioWorklet host, but it needs nightly Rust, atomics and cross-origin isolation (https://docs.rs/crate/cpal/latest).
- [S] A single-threaded worklet works on stable `wasm32-unknown-unknown` with hand-written glue (https://github.com/PaulBatchelor/rust-wasm-audioworklet).
- [S] `TextDecoder` is missing in the worklet scope, which breaks wasm-bindgen glue there (https://github.com/WebAudio/web-audio-api/issues/2499).
- [S] GitHub Pages cannot set the cross-origin isolation headers.
- [S] iOS mutes Web Audio with the ringer switch; `navigator.audioSession.type = "playback"` is reported to fix it since iOS 17 (https://bugs.webkit.org/show_bug.cgi?id=237322).
- [W] Media Session controls may appear only with an HTML media element, not raw Web Audio.
- [I] Routing the worklet through a `MediaStreamAudioDestinationNode` into an `<audio>` element should give lock-screen controls. Untested.

### Android

- [S] Background playback needs the `FOREGROUND_SERVICE_MEDIA_PLAYBACK` permission, a service with `foregroundServiceType="mediaPlayback"`, and a media session in a `MediaSessionService` (https://developer.android.com/media/media3/session/background-playback).
- [S] Android 14 and later require a declared service type; Android 17 restricts background audio further (https://developer.android.com/about/versions/17/changes/bg-audio).
- [S] cpal's default Android backend is AAudio (API 26 and later).
- [S] Slint and Dioxus run on Android, but neither documents a media session or foreground service. Tauri 2 has only third-party plugins for it.
- [S] F-Droid needs a free toolchain and no Play Services (https://f-droid.org/en/docs/Inclusion_Policy/).
- [I] Every pure-Rust route would still need hand-written JNI or Kotlin for the media session, audio focus and Bluetooth controls.

### Desktop

- [S] `souvlaki` covers MPRIS, Windows SMTC and macOS Now Playing in one API (https://github.com/Sinono3/souvlaki). A competing crate claims it is unmaintained; check before depending on it.
- [I] Tauri 2 fits a shared web UI; Dioxus fits a shared Rust UI; egui and iced mean a separate UI with weaker accessibility.

### README

- [S] GitHub READMEs can show an uploaded MP4 with sound; playback starts muted. There is no audio embed.
