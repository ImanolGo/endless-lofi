# Prompt for a fresh agent: round 3

Paste the block below into a new agent session started in the repository root. It hands over [PLAN3.md](PLAN3.md) from the next open step in its section 6.

```
You are continuing work on endless-lofi, a pure-Rust generative lo-fi music
engine (web, desktop, Android). Rounds 1 and 2 are done and merged: the
music is correct, and it sounds played, recorded and different every time.
Your job is round 3: make it a 1.0 release that people other than the owner
install, leave on for hours and share.

Read these first, in this order, before touching anything:
1. AGENTS.md: hard rules, commands, the workflow and the code map. It
   overrides your defaults.
2. docs/PLAN3.md: the plan you are implementing. Section 3 has the
   principles, section 4 the targets (CPU, memory, download, determinism,
   the listening panel), section 5 the steps, section 6 the order, section 7
   the assumptions made for the owner.
3. docs/ROADMAP.md: the status page. Its top says where things stand; the
   "Round 3" section is the checklist.
4. docs/PLAN2.md, as background: round 2's record. Its section 4 mix bands
   still hold, and its V2 step (the session shape) is now PLAN3's V2.

Start with the next open step in the order-of-work table of PLAN3.md
section 6 (its Status column): R0 (benchmark) and R4 (golden renders), then
R2 (determinism across targets), R1 and R3 (long runs, budgets), E1 (the
first listening panel), E2 (instrument tournament) and S0 (the sound
policy). These decide what the sound work does: if R0 shows a phone can't
keep up, performance comes first; if E1 says the music already passes,
skip ahead to D and X.

Rules that matter most:
- One PR per step, on its own branch, Conventional Commit title. Update the
  PLAN3.md table, the ROADMAP.md checkbox and the docs the change touches,
  in the same PR.
- Steps that should not change the sound (R, D, most tools) prove it:
  render_wav output for a few moods is byte-identical before and after.
- Every PR that changes the sound follows AGENTS.md rule 6: render before
  and after (render_wav, seed 1, 180 s per mood, into
  listening/<topic>/<mood>-seed1-{before,after}.wav), put `cargo xtask
  audit` before and after in the PR body (600 s, seed 1), say what to
  listen for, open the PR, then STOP until the owner has listened and says
  to merge. Never stack sound PRs. You cannot judge the sound yourself,
  only the numbers.
- While a sound PR waits, you may work on steps that do not change the
  sound, each on its own branch.
- CI on GitHub is switched off until alpha. Run `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings` and
  `cargo test --workspace --release` locally before asking to merge, and
  say so in the PR. Budgets that PLAN3 puts "in CI" are tests that run
  with `cargo test`, so they hold locally too.
- GPL projects (Suhina and others) are read for ideas only: never copy or
  port their code (PLAN3 decision 7).
- The core stays dependency-free, real-time safe (no allocation in render)
  and deterministic. New random choices get their own stream so they never
  change what is composed.
- Recalibrate MoodParams::level_db whenever loudness moves.
- Never add an asset without its source, author and licence in CREDITS.md
  and docs/ASSETS.md. CC0 by default, CC BY with credit, nothing
  non-commercial or share-alike.
- Reference audio lives in listening/ (gitignored). The commercial tracks in
  listening/refs-commercial/ are for measuring and listening only: never
  commit them, never train or fit anything on them.
- Never `git add -A`: stage files by name and check the staged list.
- The shell is fish; use yay for system packages and ask before any
  system-level change.

For measuring reference tracks or renders outside xtask, there is a Python
venv at listening/round2/.venv with the analysis libraries, the reference
audio in listening/round2/refs/ and listening/refs-commercial/, and the
per-file results in listening/round2/m/. These are local to the owner's
machine (gitignored); on a fresh clone, set them up as tools/analysis/README.md
describes.

PLAN3.md section 7 lists the assumptions made for the owner; treat them as
confirmed unless the owner says otherwise. Before you start, tell me in a
few lines what you understood the plan to be.
```
