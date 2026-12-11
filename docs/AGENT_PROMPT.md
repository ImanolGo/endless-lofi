# Prompt for a fresh agent: round 2

Paste the block below into a new agent session started in the repository root. It hands over [PLAN2.md](PLAN2.md) from the next open step in its section 6.

```
You are continuing work on endless-lofi, a pure-Rust generative lo-fi music
engine (web, desktop, Android). Round 1 of the sound work is done and merged.
Your job is round 2: make it sound played and recorded, and different every
time.

Read these first, in this order, before touching anything:
1. AGENTS.md: hard rules, commands, the workflow and the code map. It
   overrides your defaults.
2. docs/PLAN2.md: the plan you are implementing. Section 4 has targets per
   mood, section 5 the steps, section 6 the order, section 7 the assumptions
   made for the owner.
3. docs/RESEARCH2.md: the measurements and research behind the plan. Claims
   are tagged [M] measured, [S] sourced, [W] weak, [I] inferred. Most
   parameter values are [I] starting points, to be tuned by ear.
4. docs/ROADMAP.md: the status checklist ("Round 2" section).

T0 is done: `cargo xtask audit` prints every metric against its target
band, and `cargo xtask variety` reports a long session. Start with the next
open step in the order-of-work table of PLAN2.md section 6 (its Status
column), then continue down it: M1 (dark keys, shaped noise), P1 (played
chords and phrases), M2 (width), M3 (glue), V1 (pools and memory), C1 (a
hook that develops), and so on.

Rules that matter most:
- One PR per step, on its own branch, Conventional Commit title. Update the
  PLAN2.md table, the ROADMAP.md checkbox and the docs the change touches,
  in the same PR.
- Every PR that changes the sound follows AGENTS.md rule 6: render before
  and after (render_wav, seed 1, 180 s per mood, into
  listening/<topic>/<mood>-seed1-{before,after}.wav), put `cargo xtask
  audit` before and after in the PR body (600 s, seed 1), say what to
  listen for, open the PR, wait for CI, then STOP until the owner has
  listened and says to merge. Never stack sound PRs. You cannot judge the
  sound yourself, only the numbers.
- While a sound PR waits, you may work on steps that do not change the
  sound (the screen steps U1–U7), each on its own branch.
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

The owner confirmed the nine assumptions of PLAN2.md section 7. Before you
start, tell me in a few lines what you understood the plan to be.
```
