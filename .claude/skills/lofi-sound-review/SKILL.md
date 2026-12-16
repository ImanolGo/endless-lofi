---
name: lofi-sound-review
description: How to change and judge endless-lofi's sound. Use before and during any change to composition, arrangement, synthesis, samples, effects or the mix; when asked whether something sounds right, why a mood sounds wrong, or what a listening comment means; and when recording the owner's verdict after a listening round.
---

# Sound review for endless-lofi

The project's ears belong to the owner. This skill is how you prepare a sound change so that their listening time is spent on judgement, not on catching faults a measurement or a checklist would have caught. It collects what is spread over `AGENTS.md` (rule 6 and the workflow), `docs/SOUND.md`, `docs/PLAN3.md` section 4, `docs/RESEARCH2.md` and `docs/LOG3.md`. Where this skill and those disagree, they win: fix this skill in the same PR.

## Principles

1. **Diagnose, then prescribe.** Start from what is wrong (a listening comment, an audit row out of band), say which cause you think it is and why, and only then change code. Never "improve the sound" in general.
2. **Measure before you touch.** Render and audit the current main first. A change without a baseline can't be judged.
3. **One cause per PR.** One change you can describe in a sentence, so the owner knows what to listen for, and a bad result has one suspect.
4. **Numbers catch regressions; ears decide.** The audit's bands come from reference tracks and are [I] starting points. A change that pushes a number into its band but sounds worse loses. A change that sounds better and leaves a band should say so and propose moving the band.
5. **Lo-fi is a loop genre.** Variation comes by subtraction and at phrase boundaries (4 or 8 bars), not by changing every bar. Variety lives *between* tracks. See `references/craft.md`.
6. **Read before you write, ask before you lose.** Read the code and the docs behind a parameter before changing it. Never delete a render, a kit, a golden file or a reference without being asked.
7. **The owner's verdicts are data.** Read `references/verdicts.md` before you start: don't reopen a decision they have made, and don't repeat a change they have already rejected.

## The loop

### 1. Classify the change

- **Sound change:** composition, arrangement, synthesis, samples, effects, mix, levels. Steps 2–8 apply, and the PR waits for the owner (AGENTS.md rule 6).
- **Sound-neutral change** (refactor, performance, tooling): show that `render_wav` output for a few moods is byte-identical before and after, and that the golden files (`tests/golden/fx.txt`, `tests/golden/notes.txt`) are unchanged. Then stop here.

### 2. Baseline

On main, before any edit:

```bash
for m in focus work energize relax sleep; do
  cargo run --release --example render_wav -- $m 180 listening/<topic>/$m-seed1-before.wav 1 > listening/<topic>/$m-seed1-before.txt
done
cargo xtask audit 600 1 > listening/<topic>/audit-before.txt
```

Add `cargo xtask loopcost 600 4` when the change touches form, arrangement, timing or variation, and `cargo xtask variety 60 1` when it touches what a session is made of. Use seeds 1–4 (or 1–6 for levels) where one seed is noisy. `listening/` is gitignored: never commit it.

### 3. Diagnose

- Read the out-of-band rows in the audit, and the comment you are answering.
- Map them to causes with `references/metrics.md` (what each row measures and what moves it) and `references/craft.md` (listener words to likely causes).
- Isolate the cause by switching things off: `references/switches.md` lists every A/B switch (`ENDLESS_LOFI_*`, `Engine::new_without` variations, kits, keys, grooves).
- Write the diagnosis down in one or two sentences before you edit. It goes in the PR body.

### 4. Change one thing

- Keep the real-time rules (no allocation, locks or I/O in `Engine::render`) and determinism (every random choice from its own `rng::Rng` stream, so the rest of the music stays the same).
- New random choices take their own stream.
- If loudness moves, recalibrate `MoodParams::level_db` over seeds 1–6 (`cargo xtask loudness 300 <seed>`).

### 5. After

The same renders with `-after`, the same audit, and `loopcost` or `variety` if you ran them before. If an effect changed, bless the golden renders (`GOLDEN=bless cargo test -p endless-lofi-core --test golden_fx`), and if composition changed, the notes (`... --test determinism`). Their RMS and peak columns show what moved.

### 6. Check before anyone listens

Go through this list yourself, on the after renders and the numbers. Fix anything that fails before asking the owner.

- **Safe:** `cargo test --workspace --release` green; no NaN or silence; true peak ≤ −1 dBTP; LUFS within ±1 of the mood's target (−16, sleep −20).
- **Clean:** no clicks at note starts, note ends, loop points, section changes or track changes; no DC; no aliasing (for example the pickup's "tink" partial above C7, SOUND.md "Oversampling"); no zipper noise on moving filters or levels.
- **Balanced:** drums against music within the mood's range; no instrument masking the hook; the bass audible on small speakers (its harmonics); nothing harsh at 2–5 kHz; lows mono (side/mid < 200 Hz ≤ −20 dB).
- **In tune:** across the instrument's range; sampled zones matched to the synth they stand in for (±2 cents, level-matched).
- **Loop-like enough:** per-track loop corr at or above the mood's target (PLAN3 section 4), and no more than about 0.05 lower than before unless lowering it was the point.
- **Still the same music elsewhere:** the notes' golden hashes changed only for what you meant to change.
- **Listened to by you, as far as you can:** look at the `.txt` timelines for odd picks (an instrument outside its pool, a tempo out of range, an empty section). Spot-check a spectrogram or the level over time if the change is about tone or dynamics (`tools/analysis/measure.py`, `deep.py`, `repeat.py`).

### 7. Ask the owner to listen

Open the PR with this body:

```markdown
**What changed:** <one sentence>
**Why:** <the diagnosis: the comment or audit row, and the cause>
**Listen for:** <what should sound different, where (mood, seconds), and what must not change>
**Renders:** listening/<topic>/<mood>-seed1-{before,after}.wav (180 s, seed 1)
**Audit, 600 s seed 1, before → after:** <only the rows that moved, plus any still out of band>
**Loop corr per track:** <before → after per mood, if relevant>
**Checks:** <step 6 list: what was checked, anything that failed and why it is acceptable>
**Risks:** <what might sound worse, and on which speakers>
```

Wait for CI, then **stop**. Don't stack sound PRs, and don't start the next sound change until the owner has answered.

### 8. Record the verdict

When the owner answers, add an entry to `references/verdicts.md` in the same PR (or a docs PR after a merge): the date, the PR, what they heard, and what was decided. Also update `docs/LOG3.md` and `docs/ROADMAP.md` as AGENTS.md's workflow says. A rejected change is worth recording as much as an accepted one.

## Reference files

- `references/metrics.md`: every row of `cargo xtask audit`, what it measures, its band per mood, and what moves it.
- `references/craft.md`: what makes lo-fi convincing, and listener words mapped to likely causes and the first place to look.
- `references/switches.md`: every switch for A/B renders and isolating a cause.
- `references/verdicts.md`: the owner's listening verdicts and sound decisions so far. Append to it; never rewrite old entries.
