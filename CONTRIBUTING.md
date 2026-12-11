# Contributing to endless-lofi

Thanks for helping! Musicians, sound designers and Rust developers are all welcome.

## Ways to help

- **Listen and report.** Run a mood for 20+ minutes. The player prints its seed when it starts (or pass `--seed N`). Note the seed, the commit and the timestamps of moments that sound great or wrong, and post them in the [Listening feedback](https://github.com/ImanolGo/endless-lofi/issues/2) issue.
- **Compose rules.** Add chord progressions (`theory.rs`), grooves and fills (`drums.rs`), bass patterns (`bassline.rs`), phrase forms (`melody.rs`) or song forms (`song.rs`).
- **Design sounds.** Improve synth voices (`synth.rs`) and effects (`fx.rs`).
- **Contribute assets.** Add CC0 or CC BY samples. Follow [docs/ASSETS.md](docs/ASSETS.md) and record every file in `CREDITS.md`.
- **Port.** The Android and desktop apps, and the web app on phones (`cargo xtask web serve`). What is being worked on now is at the top of [docs/ROADMAP.md](docs/ROADMAP.md), and the plan for each app is in [docs/PLAN.md](docs/PLAN.md).

## Development

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --release
cargo run --release --example render_wav -- focus 60 before.wav 7
# make your change, then:
cargo run --release --example render_wav -- focus 60 after.wav 7
cargo xtask audit 600 1   # mix and loop measurements per mood, before and after
```

Please read [AGENTS.md](AGENTS.md). Its hard rules (pure Rust, dependency-free core, real-time safety, determinism, licensing) apply to everyone.

## Pull requests

- Keep PRs focused, and use Conventional Commit titles.
- For audible changes, describe what changed in the sound. Attach a short before/after render if you can (compressed and under 2 MB).
- By contributing code, you agree to license it under MIT OR Apache-2.0. Assets keep the license you declare in `CREDITS.md`.
