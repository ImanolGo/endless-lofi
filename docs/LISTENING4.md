# PLAN4 listening fixtures

The station-level owner report for A0 covers most of Focus, Work, Energize and Relax. Sleep sounded better. No owner timestamps were supplied. Use the short excerpts below from [PLAN4](PLAN4.md) and [the production review](PRODUCTION4.md) to start diagnosis. Sleep is the relative control and still has isolated ticks worth checking. The fresh seeds are for diagnosis, with listening judgments still open.

## A0 baseline set

Each fixture starts on the listed bar and contains nine bars. This provides eight bars of context and a following bar for the join. The manifest shows actual section resets and loop wraps. All fixtures use track 1 at 44.1 kHz. Files are local to the checkout under `listening/plan4/a0/<station>-<seed>/`.

| Station | Seed 1 starts at bar | Baseline track time to check | Start bar for the fresh seeds | Fresh seeds |
|---|---:|---|---:|---|
| Focus | 13 | 0:48–0:58, rubbery bass onset and chimes | 5 | 23, 47, 83 |
| Work | 1 | 0:02–0:16, pocket and tick into the hook at 0:10.91 | 5 | 29, 53, 89 |
| Energize | 17 | 0:48–0:58, repeated wiry attacks on keys | 5 | 31, 59, 97 |
| Relax | 9 | 0:48–0:58, wavering block chords and exposed attacks | 5 | 37, 61, 101 |
| Sleep | 9 | 0:48–0:58, sustained pad and exposed ticks | 5 | 41, 67, 103 |

For Work's other reported passage, capture seed 1 from bar 17 (0:48–0:58 within that clip) under `work-1-late`. For A1, start with the actual instruments in the fixtures and keep the sample screening results from PRODUCTION4 separate from pitch heard in the full mix.

At `37e5de0`, 21 fixtures passed the tap-to-render bit comparison over 41,457,173 stereo frames, counting the lead-in to each window. Twelve fixtures contain an uninterrupted loop wrap, and the other nine contain a section reset. The six seed-1 fixture mixes match the corresponding excerpts of the original baseline after 16-bit conversion. The full 90-second `render_wav` files also match byte for byte before and after for all five stations. A 48 kHz fixture on track 2 verified a volume change, pause and resume. Playback was unavailable during this capture pass. The impressions above come from the owner report and the earlier review.

## Export and verify

```fish
mkdir -p listening/plan4/a0
cargo xtask fixture work 1 listening/plan4/a0/work-1 --bar 1
cargo xtask fixture work 29 listening/plan4/a0/work-29 --bar 5
```

Run from a Git checkout with `git` and `sha256sum` available. The output argument is a new directory inside an existing parent. A completed export has a `fixture.json` with the revision, tracked changes flag, starting mood and seed, bank and asset SHA-256 digests, applied command words, bar markers and sample counts. Bar numbering and track numbering start at 1. Frame counts and timestamps are zero-based. The first frame of the clip is the first bar's grid downbeat. `track_frame` is on the engine clock, which holds while paused. `frame` is on the render clock, which includes pauses.

- `--track N` plays through the seed's previous tracks, preserving tails and state. `--bar N` and `--bars N` select the start and length. Use `--max-seconds N` to extend the default 600-second search. An interrupted or unfinished range produces no completed manifest.
- `--whole-track` captures the selected track up to the next track boundary. It replaces `--bar` and `--bars`. With `--score`, it writes the score trace alongside the stems and mix. The staged preview WAVs are available from bounded score captures.
- `--rate 44100` and `--rate 48000` select the capture rate. The default `--bank render-wav` reproduces the example renderer's default bank setup. `full` uses the native app bank, which also loads recorded-instrument layer calibration. `drums` loads just the default kits, and `synth` loads no bank. A fixture records the chosen startup bank. Live web downloads can produce a different history.
- `--commands FILE` takes a JSON array in render-frame order. Each object has `frame`, `op` and optional `a`, `b`, `x` and `y`, defaulting to zero. See [the command encoding](../crates/endless-lofi-core/src/control.rs). For example, `[{"frame":0,"op":7,"x":0.8}]` sets output volume before the first frame. The manifest preserves the commands used, including commands applied before the first exported bar.
- The exporter runs a reference engine with the same bank and commands from frame zero and compares both output channels bit for bit through the closing bar boundary. It also checks the note hash. Keep the 32-bit stereo WAVs at unity gain for this check.

All WAVs share a frame origin, sample rate and length. The dry stems are the stereo voice buses after voice generation and panning, before bus filtering, saturation, ducking or tape effects. They retain voice-level pitch and envelopes. Solo or mute these files after capture to keep the performance and sidechain triggers fixed. The sends capture the actual effect inputs, with mono sends copied to both channels. The returns carry the pad tail, echo, plate and snare room at their insertion levels. On sampled drum kits, the snare room's return is muted by the engine. The bed includes noise and ambience before the glue compressor. Compare dry, returns and full mix on the same timeline. The mix includes signal-path delay and shared nonlinear processing. Use `mix.wav` for the final playback signal.

Add `--score` to export the played notes, half-bar harmony, selected recordings and measured voice releases from the same render. The [score trace guide](SCORE4.md) gives the ranking command and the staged listening files.

Use `--movement MODE` for one-source pitch comparisons and read-head traces. The [movement guide](MOVEMENT4.md) lists the controls and explains the ratio measurements.

Use `--mute-bed` to silence the vinyl and ambience input to the glue
compressor. The exported bed stem is silent and the manifest records
`mute_bed: true`. The reference engine uses the same switch. See the
[Work bed comparison](WORK4.md#stock-work-noise-bed).

Use `--stock-work-hook` for the continuous lead from the B4 Work
reference, or `--sparse-work-hook` to explicitly select alternate
hook and return passes with no new lead attacks. Existing releases
and effect tails continue. The score marks silent lead notes with
`muted: true`, and the manifest identifies the setting.
See the [C1 Work comparison](WORK-HOLDOUT4.md#alternate-hook-passes).

Use `--replay-version 1` for the shorter Work control and
`--replay-version 2` for the longer Work form now used by new seeds.
`--long-work-form` remains a Work-only alias for version 2. A fixture
without an explicit version uses the current playback generator. The
[long Work form report](WORK-HOLDOUT4.md#long-work-form) gives the seed
list, comparison and listening windows.

## Blind listening

Use fixture mixes (or other sample-aligned stereo WAVs) with the same frame window and sample rate. The pair tool needs FFmpeg and ffprobe. It measures the exact excerpt and applies fixed gains at a common loudness with peak headroom. It verifies the written pair is within 0.2 LU and at or below −1 dBTP.

```fish
python3 tools/listening/blind_pair.py listening/plan4/a0/work-1/mix.wav \
    listening/plan4/a0/work-1/mix.wav listening/plan4/a0/pair-01 \
    --start 88200 --frames 529200
```

That example produces the identical control. For a comparison, replace the second source with an aligned candidate. Give the reviewer just the files in `review/` and the station brief. Keep `key.json` with the organizer until judgments are recorded. Keep the WAVs and the key under gitignored `listening/`.

For each pair, record station, neutral clip ID, time within the clip, which felt in tune, which moved, which sounded played, and which you would keep listening to. Allow ties. Note what you heard before looking at the key or inferring the cause. For diagnosis, convert clip time back to track time using the bar markers. Cite the revision, seed, bank and exact frame window when handing off a result.
