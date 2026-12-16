# Continue PLAN4 in a fresh session

> Read and follow `docs/AGENT_PROMPT.md`. Resume PLAN4 from the latest verified progress and carry the next actionable step through implementation and verification.

## Find the handoff

You are continuing endless-lofi, an on-device generative music player for web, desktop and Android. Work from the repository root. Read `AGENTS.md`, `README.md` and [ARCHITECTURE](ARCHITECTURE.md). Then read the **Round 4** section of [ROADMAP](ROADMAP.md), [PLAN4](PLAN4.md) and the relevant findings in [PRODUCTION4](PRODUCTION4.md). Consult SOUND, MOODS, ASSETS, ML, REFERENCES and CREDITS as the step requires.

1. Check `git status -sb`, the current branch, recent commits, relevant diffs and any open PRs or owner decisions you can access. Preserve unfinished and unrelated work. A clean checkout may lack local listening files.
2. Use the Round 4 checklist for progress and PLAN4 for intent, dependencies and acceptance tests. Check the latest milestone against the implementation, tests and PR evidence. Earlier rounds reuse step IDs. Their unchecked boxes are historical.
3. Resume unfinished work on the active step, including verification or requested PR revisions. If the step has merged, reconcile stale status and take the earliest unmet prerequisite or next eligible Round 4 item. Skip explicitly retired or deferred work. If the evidence conflicts, investigate before repeating work. Ask only when a consequential choice remains unresolved.
4. Respect pending listening gates. For a sound PR awaiting the owner, surface the PR, listening files and decision needed. Never assume approval or stack another sound PR. Independent work may proceed only where the workflow permits. If Round 4 is complete, report the outcome and remaining release decisions.

Briefly state the last verified milestone, what remains and which step you are taking. Then do the work. Keep each PR focused on one step.

## Listen like a producer

The owner wants records worth leaving on for hours. Listen for artificial attacks, sour intervals, disconnected parts, obvious resets and fatigue. Preserve a recognizable groove or texture while creating a reason to hear the next phrase. Judge how each station serves its listener.

| Station | Musical brief |
|---|---|
| Focus | Calm deep house with a dependable pulse, space between kick and bass and gradual movement |
| Work | Sample-driven lo-fi hip-hop with a played pocket and memorable looping phrases |
| Energize | Interlocking Angine de Poitrine and King Gizzard-inspired riffs, intentional modal or microtonal colour and a clear groove |
| Relax | Balearic chill-out in the spirit of Café del Mar, with warm acoustic details and spacious replies |
| Sleep | Beatless ambient with Eno-like gradual change and the quieter textural detail of Ben Frost. No drums or startling attacks |

For audio work, listen to matched renders, isolated parts and relevant references. Use the current project's listening tools first. Earlier sessions could hear short WAV excerpts by converting 6–14 seconds with FFmpeg to mono at 24 kHz and passing the audio bytes to an audio-capable tool. For example, in fish, replace the path and time as needed.

```fish
ffmpeg -v error -ss 47 -i listening/plan4/work.wav -t 10 -ac 1 -ar 24000 -f wav -n listening/plan4/excerpt.wav
```

Pass the resulting WAV to the audio tool. A successful render alone provides no listening evidence. If playback is unavailable, state that limitation. Reserve stereo and long-form judgments for appropriate listening. Separate what you heard, what you measured and what you infer.

Look for prior experiments in `listening/plan4/`, `target/plan4/` and `training/plan4-jrhodes/` when relevant. Treat them as local experiments. Recreate missing fixtures from documented commands where possible. Commercial references under `listening/refs-commercial/` are for private listening and measurement only. Never commit, redistribute, train or fit on them.

## Implement, verify and leave the next handoff

- Follow the Codex roles in `AGENTS.md`. Sol implements, Luna handles substantial read-only exploration, and a fresh GPT-6.3 Astra subagent listens to the final audio for every sound PR. On resumption verify the review covers the current audio. Preserve the verdict and any pending owner decision in the handoff.
- Preserve the dependency-free Rust core, deterministic playback, real-time safety and cross-platform budgets. Discuss new dependencies first. Evaluate samples, synth ports or models against a specific audible gap. Verify code and asset licenses separately.
- Follow the current `AGENTS.md` workflow and PLAN4 listening gates. For sound changes, keep the same-seed before/after renders and timelines, run both audits and wait for explicit owner approval before merging. For other changes verify byte-identical audio as required. Include relevant tests and platform checks.
- Update the Round 4 section of ROADMAP and the relevant PLAN4 and technical documentation as progress warrants. Keep the current handoff near the top of ROADMAP. Record the last verified result, step and branch or PR, evidence or reproduction commands, pending decisions and the next concrete action. Distinguish work in progress from merged work. Keep this prompt independent of the current step.
- End with what changed, what you verified, what remains uncertain and where the next session should resume. For listening decisions include file paths, timestamps and what to compare.
