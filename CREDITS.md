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

The three default drum kits are recordings by Karoryfer Samples, released under CC0. Everything else is synthesized in code. The exact files used are listed in `assets/manifest.toml`; `cargo xtask assets` rebuilds the kits from it and prints this table.

| File(s) | Title | Author | Source | License | Changes |
|---|---|---|---|---|---|
| `crates/endless-lofi-assets/data/drums.lofikit`, kit "rusty" (48 source files) | Big Rusty Drums | Karoryfer Samples | https://github.com/sfzinstruments/karoryfer.big-rusty-drums | CC0-1.0 | mics mixed, pitched -3 semitones, trimmed, low-passed (hats), tape-saturated, softened attack, 12-bit at 26040 Hz |
| `crates/endless-lofi-assets/data/drums.lofikit`, kit "swirly" (33 source files) | Swirly Drums | Karoryfer Samples | https://github.com/sfzinstruments/karoryfer.swirly-drums | CC0-1.0 | mics mixed, pitched -4 semitones, trimmed, low-passed (hats), tape-saturated, softened attack, 12-bit at 26040 Hz |
| `crates/endless-lofi-assets/data/drums.lofikit`, kit "unruly" (45 source files) | Unruly Drums | Karoryfer Samples | https://github.com/sfzinstruments/karoryfer.unruly-drums | CC0-1.0 | mics mixed, pitched -2 semitones, trimmed, low-passed (hats), tape-saturated, softened attack, 12-bit at 26040 Hz |

When adding assets, add them to the manifest and regenerate this table.

## Models

None yet. Models trained on CC BY-NC-SA data (e.g. Hooktheory) will be released under CC BY-NC-SA.
