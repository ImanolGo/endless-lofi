# References

Sources behind the design decisions in this repo. Licenses and numbers were checked in December 2026. Re-verify before relying on them.

The sources behind round 2 (tape and vinyl emulation, chorus and reverb designs, modal and pickup synthesis, performance research, sample libraries, QOA, learned models, pixel-art techniques) are listed where they are used, in [RESEARCH2.md](RESEARCH2.md). Move a source into the tables below in the PR that first relies on it.

## Prior art and inspiration

- jacbz/Lofi: ML-supported lo-fi generator (VAE in PyTorch, Tone.js rendering). https://github.com/jacbz/Lofi
- Generative.fm (Alex Bainter): procedural generative music on the web. https://medium.com/@alexbainter/how-to-host-a-generative-music-platform-on-the-web-3c71e25b225a
- Endel: procedural, stem-based on-device soundscapes. https://techcrunch.com/2022/05/20/endel-sony-partnership/ · https://endel.zendesk.com/hc/en-us/articles/360011795480-What-is-Endel

## Why symbolic generation and procedural structure (ARCHITECTURE.md)

- Dai, Yu & Dannenberg (ISMIR 2022), *What is missing in deep music generation? A study of repetition and structure in popular music*. https://archives.ismir.net/ismir2022/paper/000079.pdf
- Emotion-conditioned lead-sheet transformer (38M params, Hooktheory + EMOPIA). https://arxiv.org/pdf/2407.20176
- Midi-LLM: text-to-MIDI by adapting LLMs. https://arxiv.org/html/2511.03942v1
- Systematic study of symbolic piano transformers (950M params, 80K MIDI). https://arxiv.org/abs/2511.07268v2

## On-device audio models (why they're not used at runtime)

- Stable Audio Open Small on Arm CPUs (Arm blog). https://developer.arm.com/community/arm-community-blogs/b/ai-blog/posts/audio-generation-arm-cpus-stable-audio-open-small-kleidiai
- Stability AI × Arm announcement. https://stability.ai/news-updates/stability-ai-and-arm-release-stable-audio-open-small-enabling-real-world-deployment-for-on-device-audio-control
- Stable Audio on a Raspberry Pi with a native C runtime (2026 preprint). https://arxiv.org/pdf/2607.08526
- RAVE (Caillon & Esling): real-time neural audio synthesis. https://arxiv.org/pdf/2111.05011
- MusicGen LoRA/DreamBooth fine-tuning. https://github.com/ylacombe/musicgen-dreamboothing

## Variety and repetition metrics (ARCHITECTURE.md, ROADMAP.md)

- BEAT tokenization paper ("unique beat ratio" diversity metric). https://arxiv.org/pdf/2604.19532

## Moods and listening research (MOODS.md)

- Souza, A. S. & Barbosa, L. C. L. (2023). *Should We Turn off the Music? Music with Lyrics Interferes with Cognitive Tasks.* Journal of Cognition. https://journalofcognition.org/articles/10.5334/joc.273
- Vasilev, M. R., Kirkby, J. A. & Angele, B. (2018). *Auditory Distraction During Reading: A Bayesian Meta-Analysis of a Continuing Controversy.* Perspectives on Psychological Science 13(5), 567–597. doi:10.1177/1745691617747398 · open access: https://pmc.ncbi.nlm.nih.gov/articles/PMC6139986
- Kämpfe, J., Sedlmeier, P. & Renkewitz, F. (2011). *The impact of background music on adult listeners: A meta-analysis.* Psychology of Music 39(4), 424–448. doi:10.1177/0305735610376261
- Woods, K. J. P. et al. (2024). *Rapid modulation in music supports attention in listeners with attentional difficulties.* Communications Biology 7, 1376. doi:10.1038/s42003-024-07026-3 · https://pmc.ncbi.nlm.nih.gov/articles/PMC11499863 (Brain.fm-affiliated; an author correction was published in 2025)

## Datasets (ML.md)

- Groove MIDI Dataset (CC BY 4.0), used for the groove templates: J. Gillick, A. Roberts, J. Engel, D. Eck, D. Bamman, "Learning to Groove with Inverse Sequence Transformations", ICML 2019. https://magenta.tensorflow.org/datasets/groove · https://arxiv.org/abs/1905.06118
- Hooktheory annotations via SheetSage (CC BY-NC-SA 3.0). https://github.com/chrisdonahue/sheetsage · https://arxiv.org/html/2212.01884.pdf
- Lakh MIDI Dataset. https://colinraffel.com/projects/lmd/
- EMOPIA (ISMIR 2021). https://archives.ismir.net/ismir2021/paper/000039.pdf · https://arxiv.org/pdf/2108.01374
- VGMIDI. https://arxiv.org/pdf/2512.17946
- Lo-Fi Hip Hop MIDI (Kaggle). https://www.kaggle.com/datasets/zakarii/lofi-hip-hop-midi

## Samples and assets (ASSETS.md)

- Karoryfer Samples drum kits (CC0), the default kits: Big Rusty Drums https://github.com/sfzinstruments/karoryfer.big-rusty-drums · Swirly Drums https://github.com/sfzinstruments/karoryfer.swirly-drums · Unruly Drums https://github.com/sfzinstruments/karoryfer.unruly-drums
- Sonic Pi bundled samples (CC0, from Freesound; considered, not used). https://github.com/sonic-pi-net/sonic-pi/tree/dev/etc/samples
- E-mu SP-1200 (12-bit, 26.04 kHz: the target of the kit treatment). https://en.wikipedia.org/wiki/E-mu_SP-1200
- Versilian VCSL (CC0). https://versilian-studios.com/vcsl/
- Versilian VSCO-2 CE concert flute (CC0). Sam Gossner and Simon Dalzell recorded the library and Elan Hickler edited the samples. The proposal pins the source and SFZ pitch mapping. [Lead flute proposal](FLUTE4.md) · [Library](https://github.com/sgossner/VSCO-2-CE/tree/440300901dfe9275fd84e0b7763af1f8443ae62e)
- SFZ Instruments: pianos https://sfzinstruments.github.io/pianos/ · drums https://sfzinstruments.github.io/drums/ · basses https://sfzinstruments.github.io/basses/ · guitars https://sfzinstruments.github.io/guitars/
- jRhodes3c / 3d. https://sfzinstruments.github.io/pianos/jrhodes3c/ · https://sfzinstruments.github.io/pianos/jrhodes3d/
- FreePats. https://freepats.zenvoid.org/Synthesizer/synth-pad.html · https://freepats.zenvoid.org/Percussion/electric-percussion.html
- Freesound (filter by CC0 / CC BY). https://freesound.org
- SF3 compression (MuseScore). https://musescore.org/en/node/20818

## Physical flute modeling

- Gary P. Scavone and Perry R. Cook, *Real-time Computer Modeling of Woodwind Instruments* (1998). The lead flute proposal uses this as background for a possible waveguide prototype. [Paper](https://caml.music.mcgill.ca/lib/exe/fetch.php?media=publications:isma98_rtmodels.pdf) · [STK flute implementation](https://github.com/thestk/stk/blob/master/src/Flute.cpp)

## Synthesis and DSP techniques used in `synth.rs` / `fx.rs`

| Technique | Where | Reference |
|---|---|---|
| Juno-style chorus | `fx::Chorus` | Juno-60 chorus rates and opposite-phase modulation, from a secondary write-up: https://roberttylman.github.io/portfolio-site/tillysynth-chorus/index.html (docs/RESEARCH2.md, [W]) |
| 1/f timing drift (Voss-McCartney pink noise) | `rng::Pink`, `engine.rs` `Performance` | H. Hennig et al., "The nature and perception of fluctuations in human musical rhythms", *PLoS ONE* 6(10), 2011, https://dx.doi.org/10.1371/journal.pone.0026457 · Voss-McCartney algorithm: https://www.dsprelated.com/showarticle/908.php |
| FM synthesis (e-piano) | `synth.rs` EPiano | J. Chowning, "The Synthesis of Complex Audio Spectra by Means of Frequency Modulation", *JAES* 21(7), 1973 · J. O. Smith, *Spectral Audio Signal Processing*, FM chapter: https://ccrma.stanford.edu/~jos/sasp/Frequency_Modulation_FM_Synthesis.html |
| Karplus-Strong plucked string | `synth.rs` Pluck | K. Karplus & A. Strong, "Digital Synthesis of Plucked-String and Drum Timbres", *Computer Music Journal* 7(2), 1983 · https://ccrma.stanford.edu/~jos/pasp/Karplus_Strong_Algorithm.html |
| Biquad low-pass | `fx.rs` Lowpass | R. Bristow-Johnson, *Audio EQ Cookbook* (W3C note): https://www.w3.org/TR/audio-eq-cookbook/ |
| Plate reverb | `fx.rs` `Plate` | J. Dattorro, "Effect Design, Part 1: Reverberator and Other Filters", *J. Audio Eng. Soc.* 45(9), 1997 · https://ccrma.stanford.edu/~dattorro/EffectDesignPart1.pdf |
| Feedback delay network | `fx.rs` `Fdn` | J.-M. Jot and A. Chaigne, "Digital delay networks for designing artificial reverberators", AES 90th Convention, 1991 · https://ccrma.stanford.edu/~jos/pasp/FDN_Reverberation.html |
| Modulated delay (wow/flutter) | `fx.rs` WowFlutter | https://ccrma.stanford.edu/~jos/pasp/Variable_Delay_Lines.html |
| Extended Karplus-Strong (tuning all-pass, pick position) | `synth.rs` Pluck | D. Jaffe & J. O. Smith, "Extensions of the Karplus-Strong Plucked-String Algorithm", *Computer Music Journal* 7(2), 1983 |
| polyBLEP anti-aliased oscillators | `synth.rs` pads and pluck bass | V. Välimäki & A. Huovilainen, "Antialiasing Oscillators in Subtractive Synthesis", *IEEE Signal Processing Magazine* 24(2), 2007 |
| TR-808-style drum synthesis | 808-style drum kit (`synth.rs`) | K. J. Werner, J. S. Abel & J. O. Smith, "A Physically-Informed, Circuit-Bounded, Analog Emulation of the Roland TR-808 Bass Drum", DAFx 2014 |
| Loudness measurement | `xtask` loudness test, `cargo xtask loudness` | EBU R 128 / ITU-R BS.1770: https://tech.ebu.ch/publications/r128 |
| SFZ format | Zone and velocity mapping for S5 melodic samples: `xtask/src/instruments.rs` reads a subset | https://sfzformat.com |
| Greg Sullivan E-Pianos (Wurlitzer EP200) | The sampled e-piano (S5 step 1), CC BY 3.0, SFZ by kinwie | https://github.com/sfzinstruments/GregSullivan.E-Pianos |
| VCSL (Versilian Community Sample Library) | The sampled upright piano (S5 step 2), CC0, Knight upright recorded by Simon Dalzell | https://github.com/sgossner/VCSL |
| Karoryfer Meatbass | The sampled upright bass (S5 step 3), CC0, pizzicato | https://github.com/sfzinstruments/karoryfer.meatbass |
| Windowed-sinc resampling | `cargo xtask assets` (pitching and resampling the kits) | J. O. Smith, "Digital Audio Resampling Home Page": https://ccrma.stanford.edu/~jos/resample/ |
| xorshift* PRNG | `rng.rs` | G. Marsaglia, "Xorshift RNGs", *Journal of Statistical Software* 8(14), 2003 · S. Vigna, "An experimental exploration of Marsaglia's xorshift generators, scrambled", *ACM TOMS*, 2016 |

## Open-source synthesizers (to study, not to embed)

These are C++ and GPL. Read them for design ideas. Don't copy code into the MIT/Apache core.

| Project | Why it's useful | License | Link |
|---|---|---|---|
| Dexed | DX7 emulator. The classic FM e-piano patches are the reference for our EPiano voice | GPL-3.0 | https://github.com/asb2m10/dexed |
| Surge XT | Huge, well-documented synth. Filters, oscillators, FX | GPL-3.0 | https://github.com/surge-synthesizer/surge |
| Vital | Modern wavetable synth. Pads and modulation design | GPL-3.0 | https://github.com/mtytel/vital |

## Rust crates (current or candidate dependencies)

Licenses checked on crates.io.

| Crate | Role | License | Link |
|---|---|---|---|
| cpal | Audio I/O: desktop, Android (AAudio), web | Apache-2.0 | https://github.com/RustAudio/cpal |
| fundsp | DSP graph library for building synth voices and FX | MIT OR Apache-2.0 | https://github.com/SamiPerttu/fundsp |
| rustysynth | Pure-Rust SoundFont (SF2) synth | MIT | https://github.com/sinshu/rustysynth |
| rustysynth_ext | Fork with SF3 (Ogg-compressed SoundFont) support | see docs | https://docs.rs/rustysynth-ext/latest/rustysynth_ext/ |
| OxiSynth | Rust port of FluidSynth | **LGPL-2.1** (static linking needs care) | https://github.com/PolyMeilex/oxisynth |
| ferraus-synth | Rust SFZ sampler on top of rustysynth | see docs | https://docs.rs/ferraus-synth/latest/ferraus_synth/ |
| rtrb | Real-time-safe lock-free ring buffer: commands to the audio thread and status back in the desktop app (later: composer → audio thread) | MIT OR Apache-2.0 | https://github.com/mgeier/rtrb |
| crcbl_audio | AudioWorklet pull model without SharedArrayBuffer | see docs | https://docs.rs/crcbl-audio/latest/crcbl_audio/ |
| lewton | Pure-Rust Ogg Vorbis decoder (sample loading) | MIT OR Apache-2.0 | https://github.com/RustAudio/lewton |
| ebur128 | EBU R128 loudness measurement (`xtask`: loudness test and `cargo xtask loudness`; later the asset pipeline) | MIT | https://github.com/sdroege/ebur128 |
| rustfft | FFT for the spectra in `cargo xtask audit` | MIT OR Apache-2.0 | https://github.com/ejmahler/RustFFT |
| hound | WAV decoding in `cargo xtask assets` | Apache-2.0 | https://github.com/ruuda/hound |
| claxon | FLAC decoding in `cargo xtask assets` | Apache-2.0 | https://github.com/ruuda/claxon |
| toml, serde | Reading `assets/manifest.toml` in `cargo xtask assets` | MIT OR Apache-2.0 | https://github.com/toml-rs/toml · https://serde.rs |
| symphonia | Multi-format decoder (alternative to lewton) | **MPL-2.0** | https://github.com/pdeljanov/Symphonia |
| tract | ONNX inference, pure Rust, WASM-capable | MIT OR Apache-2.0 | https://github.com/sonos/tract |
| Burn | Deep-learning framework, ONNX → Rust codegen | MIT OR Apache-2.0 | https://github.com/tracel-ai/burn |

## UI frameworks and the web

| Framework | Targets | License | Link |
|---|---|---|---|
| Dioxus | Web, desktop, mobile. **Used** for the web app (0.7, `web` feature, no `dx` CLI) | MIT OR Apache-2.0 | https://github.com/DioxusLabs/dioxus |
| wasm-bindgen, js-sys, web-sys | The web UI's bindings; `wasm-bindgen-cli-support` runs the bindgen step inside `cargo xtask web` (versions pinned together) | MIT OR Apache-2.0 | https://github.com/wasm-bindgen/wasm-bindgen |
| serde, serde_json, futures | The web UI: reading the engine's status JSON, and the event channel | MIT OR Apache-2.0 | https://serde.rs |
| Web Audio: AudioWorklet | The engine runs in an `AudioWorkletProcessor`, pulling render quanta | W3C | https://www.w3.org/TR/webaudio/#AudioWorklet |
| Media Session API | Lock-screen and media-key controls | W3C | https://www.w3.org/TR/mediasession/ |
| Pillow | `tools/icon.py` draws the app icons (development only) | MIT-CMU | https://python-pillow.org |
| egui | Web, desktop (Android possible) | MIT OR Apache-2.0 | https://github.com/emilk/egui |
| Slint | Desktop, Android, web | **GPL-3.0 or Slint royalty-free / commercial license** | https://github.com/slint-ui/slint |

## ML tooling and related projects

- MidiTok: MIDI tokenization for PyTorch. https://github.com/Natooz/MidiTok
- Magenta MusicVAE: latent-space interpolation of melodies, the idea behind jacbz/Lofi. https://magenta.tensorflow.org/music-vae
- Music Transformer (Huang et al., 2018). https://arxiv.org/abs/1809.04281
- Generative.fm source (procedural pieces and sample organization). https://github.com/generative-music

## Training infrastructure (ML.md)

GPU prices change often. These are the comparisons used (Q3–Q4 2026):

- https://www.runpod.io/gpu-cloud/pricing
- https://www.hostinger.com/my/tutorials/cloud-gpu-pricing/

## Round 4 production research (16 December 2026)

- [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5)
- [Stable Audio Open Small](https://huggingface.co/stabilityai/stable-audio-open-small)
- [Magenta RealTime 2](https://magenta.withgoogle.com/magenta-realtime-2)
- [music-composition](https://www.skills.sh/sjy051/music-composition/music-composition)
- [a production skill](https://www.skills.sh/calesthio/generative-media-skills/audioshake-stem-separation)

### Instrument and production review

- [Larry Heard on making house](https://www.redbullmusicacademy.com/lectures/larry-heard-fingers-inc-lecture/)
- [Rhythmic placement in Dilla's production](https://mc2.dlib.nyu.edu/imr/content/lagging-erykah-badu-and-j-dillas-temporal-strategies%C2%A0)
- [Angine de Poitrine on looping](https://www.guitarworld.com/artists/guitarists/angine-de-poitrine-2026-interview)
- [King Gizzard on modified instruments](https://newnoisemagazine.com/interviews/interview-king-gizzard-flying-banana/)
- [José Padilla on pacing](https://areweonair.com/awoa-interviews/jose-padilla)
- [Eno's description of loops](https://www.worldradiohistory.com/Archive-All-Music/Musician/1980/1985/Musician-1985-09.pdf#page=68)
- [Frost's recordings](https://ethermachines.com/)
- [SFZ sequencing](https://sfzformat.com/opcodes/seq_position/)
- [Karoryfer's free libraries](https://shop.karoryfer.com/pages/free-samples)
- [Plaits' MIT Rust port](https://github.com/sourcebox/mi-plaits-dsp-rs)
- [Surge XT](https://surge-synthesizer.github.io/)
- [Vital](https://vital.audio/)
- [FunDSP](https://github.com/SamiPerttu/fundsp)
- [MIT notice](https://opensource.org/license/mit)
- [Mutable Instruments repository](https://github.com/pichenettes/eurorack)
- [Surge's GPL-3.0 source](https://github.com/surge-synthesizer/surge/blob/main/LICENSE)
- [EU software directive, articles 5 and 6](https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:32009L0024)
- [Jeffrey Learman, jRhodes3d sample terms at the audition revision](https://github.com/sfzinstruments/jlearman.jRhodes3d/blob/4508215a0ec6613a2af19d6f4dc7b329e0e7bba0/LICENSE)
