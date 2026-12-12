# Credits

## Code

endless-lofi contributors. MIT OR Apache-2.0.

## Inspiration and references

- [jacbz/Lofi](https://github.com/jacbz/Lofi): ML-supported lo-fi generator. Its parameterization inspired this project.
- [Generative.fm](https://generative.fm) by Alex Bainter: procedural generative music on the web.
- Freeverb (Jezar at Dreampoint): the reverb design in `fx.rs` follows its public-domain structure.
- Dexed, Surge XT, Vital: open-source synths studied for sound design (no code copied).
- Full list of papers, techniques, crates and projects: [docs/REFERENCES.md](docs/REFERENCES.md).

## Data

The drum feel's groove templates (`crates/endless-lofi-core/src/groove_table.rs`) are measured from the [Groove MIDI Dataset](https://magenta.tensorflow.org/datasets/groove) by Jon Gillick, Adam Roberts, Jesse Engel, Douglas Eck and David Bamman (Google Magenta), released under CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/). Changes: from the hip-hop, soul and funk beats in 4/4 at 60–100 bpm, only a per-step velocity and timing deviation for the kick, snare and hats of each performance are kept (`cargo xtask groove`); no performance is reproduced. Reference: J. Gillick, A. Roberts, J. Engel, D. Eck, D. Bamman, "Learning to Groove with Inverse Sequence Transformations", ICML 2019.

## Assets

The three default drum kits are recordings by Karoryfer Samples, released under CC0. The sampled electric piano is Greg Sullivan's Wurlitzer EP200 (SFZ mapping by kinwie), released under CC BY 3.0 (https://creativecommons.org/licenses/by/3.0/); the web app credits it in its sound drawer. The sampled Rhodes is 陈俊豪 (Chen Junhao)'s Studio Rhodes LA (https://musical-artifacts.com/artifacts/7017), released under the Creative Commons Sampling Plus 1.0 licence (https://creativecommons.org/licenses/sampling+/1.0/); it is resampled, cut, mixed to mono, saturated and QOA-coded here, and the app credits it in its sound drawer. Sampling+ is accepted for this one instrument by the project owner's decision (docs/ASSETS.md); forks that need fully free assets can drop the "rhodes" entry from `assets/manifest.toml` and rebuild. The sampled upright piano is the Knight upright from the Versilian Community Sample Library, recorded by Simon Dalzell (Ivy Audio), released under CC0. The sampled upright bass is Karoryfer Samples' Meatbass (pizzicato), released under CC0. The sampled electric bass is Karoryfer Samples' Swagbass (played by D. Smolken), released under CC0. The sampled vibraphone (soft mallets) is from the Versilian Community Sample Library, released under CC0. The sampled nylon-string guitar is the FreePats project's Spanish Classical Guitar, released under CC0. The sampled jazz guitar is the FreePats project's FSBS Electric Guitar Clean #2 (Jazz), released under CC0. Everything else is synthesized in code. The exact files used are listed in `assets/manifest.toml`; `cargo xtask assets` rebuilds the kits and instruments from it and prints this table.

| File(s) | Title | Author | Source | License | Changes |
|---|---|---|---|---|---|
| `crates/endless-lofi-assets/data/drums.lofikit`, kit "rusty" (48 source files) | Big Rusty Drums | Karoryfer Samples | https://github.com/sfzinstruments/karoryfer.big-rusty-drums | CC0-1.0 | mics mixed, pitched -3 semitones, trimmed, low-passed (hats), tape-saturated, softened attack, 12-bit at 26040 Hz |
| `crates/endless-lofi-assets/data/drums.lofikit`, kit "swirly" (33 source files) | Swirly Drums | Karoryfer Samples | https://github.com/sfzinstruments/karoryfer.swirly-drums | CC0-1.0 | mics mixed, pitched -4 semitones, trimmed, low-passed (hats), tape-saturated, softened attack, 12-bit at 26040 Hz |
| `crates/endless-lofi-assets/data/drums.lofikit`, kit "unruly" (45 source files) | Unruly Drums | Karoryfer Samples | https://github.com/sfzinstruments/karoryfer.unruly-drums | CC0-1.0 | mics mixed, pitched -2 semitones, trimmed, low-passed (hats), tape-saturated, softened attack, 12-bit at 26040 Hz |
| `crates/endless-lofi-assets/data/keys.lofikit`, instrument "wurlitzer" (`Wurlitzer EP200/Wurlitzer EP200.sfz`) | E-Pianos (Wurlitzer EP200) | Greg Sullivan (SFZ by kinwie) | https://github.com/sfzinstruments/GregSullivan.E-Pianos | CC-BY-3.0 | mp and f layers only (24 of 48 regions), resampled to 24000 Hz, trimmed to its onset and to 3.5 s with a 1 s fade, scaled as a whole and tape-saturated (drive 1.3) |
| `crates/endless-lofi-assets/data/keys.lofikit`, instrument "rhodes" (`Rhodes LA.sf2`, instrument "Rhodes LA") | Studio Rhodes LA | 陈俊豪 (Chen Junhao) | https://musical-artifacts.com/artifacts/7017 | CC-Sampling+-1.0 | the layers from velocity 29 and 74 of six, roots every major third to C4 and every minor third above (21 of 58), stereo pairs averaged to mono, no release noises, levels evened 80% toward a line per layer, resampled to 24000 Hz, trimmed to its onset and to 3.5 s with a 1 s fade, scaled as a whole and tape-saturated (drive 1.2) |
| `crates/endless-lofi-assets/data/keys.lofikit`, instrument "upright piano" (`Chordophones/Zithers/Upright Piano, Knight/Sustains/Player_vl{vl}_rr1_{note}.wav`) | Versilian Community Sample Library (Upright Piano, Knight) | Versilian Studios; recorded by Simon Dalzell (Ivy Audio) | https://github.com/sgossner/VCSL | CC0-1.0 | 2 layers, every other recorded note (every major third, A1-A6), levels evened 80% toward a line per layer, resampled to 22050 Hz, trimmed to its onset and to 3 s with a 1 s fade, scaled as a whole and tape-saturated (drive 1.2) |
| `crates/endless-lofi-assets/data/keys.lofikit`, instrument "upright bass" (`Programs/pizz_basic.sfz`) | Meatbass | Karoryfer Samples | https://github.com/sfzinstruments/karoryfer.meatbass | CC0-1.0 | pizzicato, the middle two of four velocity layers, the first of four round robins, levels evened 80% toward a line per layer, resampled to 16000 Hz, trimmed to its onset and to 2.5 s with a 0.8 s fade, scaled as a whole and tape-saturated (drive 1.3) |
| `crates/endless-lofi-assets/data/keys.lofikit`, instrument "electric bass" (`swagbass_clean.sfz`) | Swagbass | Karoryfer Samples (D. Smolken) | https://github.com/sfzinstruments/karoryfer.swagbass | CC0-1.0 | fingered, the soft and middle of three velocity layers, the first of four round robins, no fret noises, levels evened 80% toward a line per layer, resampled to 16000 Hz, trimmed to its onset and to 3 s with a 1 s fade, scaled as a whole and tape-saturated (drive 1.2) |
| `crates/endless-lofi-assets/data/keys.lofikit`, instrument "vibraphone" (`Idiophones/Struck Idiophones/Vibraphone/Soft Mallets/Vibes_soft_{note}_v{vl}_rr1_Main.wav`) | Versilian Community Sample Library (Vibraphone) | Versilian Studios | https://github.com/sgossner/VCSL | CC0-1.0 | resampled to 22050 Hz, trimmed to its onset and to 3.5 s with a 1.2 s fade, scaled as a whole and tape-saturated (drive 1.2) |
| `crates/endless-lofi-assets/data/keys.lofikit`, instrument "nylon guitar" (`SpanishClassicalGuitar-SFZ+FLAC-20190618/samples/{note}.flac`) | FreePats Spanish Classical Guitar (2019-06-18) | Roberto (FreePats project) | https://freepats.zenvoid.org/Guitar/acoustic-guitar.html | CC0-1.0 | resampled to 22050 Hz, trimmed to its onset and to 3 s with a 1 s fade, scaled as a whole and tape-saturated (drive 1.2) |
| `crates/endless-lofi-assets/data/keys.lofikit`, instrument "jazz guitar" (`EGuitarFSBS-jazz SFZ+FLAC-20260807/EGuitarFSBS-jazz bridge 20260807.sfz`) | FreePats FSBS Electric Guitar Clean #2 (Jazz) (2026-08-07) | FreePats project | https://freepats.zenvoid.org/ElectricGuitar/clean-electric-guitar.html | CC0-1.0 | the soft layer (it covers every key), the first of four round robins, stereo averaged to mono, levels evened 80% toward a line, resampled to 16000 Hz, trimmed to its onset and to 2.5 s with a 1 s fade, scaled as a whole and tape-saturated (drive 1.2) |

When adding assets, add them to the manifest and regenerate this table.

## Models

None. Data the engine learns from (such as the drummers' templates above) comes in as tables, under the same rule as every asset: CC0, public domain or CC BY, nothing non-commercial or share-alike (PLAN decision 4).
