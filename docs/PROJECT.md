# Project identity and GitHub setup

## Name

**endless-lofi**: says exactly what it does, endless lo-fi music. It works as a crate prefix (`endless-lofi-core`, Rust module `endless_lofi_core`).

The project started as `hushbeat` (quiet beats for focus and rest) and was renamed in December 2026. Other names considered: `lofield`, `tapehiss`, `driftbeat`, `mellowgen`.

> Before publishing, check that the name is free on GitHub, crates.io, the Play Store and as a domain.

## GitHub "About"

**Description (≤ 350 chars):**
> Endless lo-fi music generated locally, in pure Rust. Focus, work, energize, relax and sleep moods. Runs offline on desktop, Android and the web. No streaming, no account.

**Website:** (GitHub Pages web build, Phase 1)

**Topics:**
`lofi` `generative-music` `procedural-generation` `music-generation` `rust` `audio` `dsp` `synthesizer` `wasm` `webassembly` `android` `cpal` `focus` `ambient` `offline-first`

## Repository settings

- Default branch: `main`, protected; require CI to pass before merging.
- Enable Discussions, used for sound feedback and mood ideas.
- Issue labels: `sound`, `composition`, `synth`, `fx`, `platform:web`, `platform:android`, `ml`, `assets`, `good first issue`, `help wanted`.
- Pin an issue called "Listening feedback" for people to post seeds and timestamps of good and bad moments.

## First commit

```bash
git add .
git commit -m "feat: initial prototype (core engine, desktop player, docs)"
git remote add origin git@github.com:ImanolGo/endless-lofi.git
git push -u origin main
```

`Cargo.toml` already points at `ImanolGo/endless-lofi`.
