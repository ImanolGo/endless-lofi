# Credits

## Code

endless-lofi contributors. MIT OR Apache-2.0.

## Inspiration and references

- [jacbz/Lofi](https://github.com/jacbz/Lofi): ML-supported lo-fi generator. Its parameterization inspired this project.
- [Generative.fm](https://generative.fm) by Alex Bainter: procedural generative music on the web.
- Freeverb (Jezar at Dreampoint): the reverb design in `fx.rs` follows its public-domain structure.
- Dexed, Surge XT, Vital: open-source synths studied for sound design (no code copied).
- Full list of papers, techniques, crates and projects: [docs/REFERENCES.md](docs/REFERENCES.md).

## Assets

The three default drum kits are recordings by Karoryfer Samples, released under CC0. The sampled electric piano is Greg Sullivan's Wurlitzer EP200 (SFZ mapping by kinwie), released under CC BY 3.0 (https://creativecommons.org/licenses/by/3.0/); the web app credits it in its sound drawer. Everything else is synthesized in code. The exact files used are listed in `assets/manifest.toml`; `cargo xtask assets` rebuilds the kits and instruments from it and prints this table.

| File(s) | Title | Author | Source | License | Changes |
|---|---|---|---|---|---|
| `crates/endless-lofi-assets/data/drums.lofikit`, kit "rusty" (48 source files) | Big Rusty Drums | Karoryfer Samples | https://github.com/sfzinstruments/karoryfer.big-rusty-drums | CC0-1.0 | mics mixed, pitched -3 semitones, trimmed, low-passed (hats), tape-saturated, softened attack, 12-bit at 26040 Hz |
| `crates/endless-lofi-assets/data/drums.lofikit`, kit "swirly" (33 source files) | Swirly Drums | Karoryfer Samples | https://github.com/sfzinstruments/karoryfer.swirly-drums | CC0-1.0 | mics mixed, pitched -4 semitones, trimmed, low-passed (hats), tape-saturated, softened attack, 12-bit at 26040 Hz |
| `crates/endless-lofi-assets/data/drums.lofikit`, kit "unruly" (45 source files) | Unruly Drums | Karoryfer Samples | https://github.com/sfzinstruments/karoryfer.unruly-drums | CC0-1.0 | mics mixed, pitched -2 semitones, trimmed, low-passed (hats), tape-saturated, softened attack, 12-bit at 26040 Hz |
| `crates/endless-lofi-assets/data/keys.lofikit`, instrument "wurlitzer" (`Wurlitzer EP200/Wurlitzer EP200.sfz`) | E-Pianos (Wurlitzer EP200) | Greg Sullivan (SFZ by kinwie) | https://github.com/sfzinstruments/GregSullivan.E-Pianos | CC-BY-3.0 | mp and f layers only (24 of 48 regions), resampled to 24000 Hz, trimmed to its onset and to 3.5 s with a 1 s fade, scaled as a whole and tape-saturated (drive 1.3) |

When adding assets, add them to the manifest and regenerate this table.

## Models

None yet. Models trained on CC BY-NC-SA data (e.g. Hooktheory) will be released under CC BY-NC-SA.
