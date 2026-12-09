# Project identity and GitHub setup

## Name

**hushbeat**: quiet ("hush") beats for focus and rest. It's short, typeable and works as a crate prefix (`hushbeat-core`).

Alternatives considered: `lofield`, `tapehiss`, `driftbeat`, `mellowgen`, `endless-lofi`.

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
git commit -m "feat: initial hushbeat prototype (core engine, desktop player, docs)"
git remote add origin git@github.com:ImanolGo/hushbeat.git
git push -u origin main
```

`Cargo.toml` already points at `ImanolGo/hushbeat`.
