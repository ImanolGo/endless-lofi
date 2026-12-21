# C6 transition baseline

The transition capture exercises the engine's own transport. Each mood
gets a natural join, a skip, and a switch to each of the other four
moods. The skip or switch is requested about twenty seconds into a
fresh track. Natural joins are captured as played, including the long
Sleep form. Each WAV contains about seven seconds on either side of the
boundary at its original playback level.

```sh
cargo xtask transitions listening/plan4/c6/v2-seed1 1 2
cargo xtask transitions listening/plan4/c6/v6-seed1 1 6
cargo xtask transitions listening/plan4/c6/v6-seed17 17 6
```

The report timestamps the block where the mood or track changed.
The boundary position has about 2.9 ms precision at 44.1 kHz.
The level difference compares the first and last two seconds of the
clip. A long natural fade can still overlap those windows. The true peak covers
the complete clip. The largest adjacent-sample change near the
boundary helps find passages to inspect. A large sample change can
also come from ordinary music.

Listen for an unexpected gap, a hard restart, or a jump in perceived
loudness. The numerical level difference also reflects the different
arrangements and the quieter Sleep target. Compare it with the
unmatched audio before changing a fade or introducing gain matching.

## Baseline

The three runs above yielded 90 clips. Among switches between beat stations,
V6 Relax → Work (seed 17) and Focus → Work (seed 1) had the largest drops
between the first and last two seconds, at 18.4 and 16.1 dB respectively.
Within two seconds of the boundary, the longest runs of consecutive 20 ms RMS
windows below −55 dBFS were 920 and 500 ms. Both Work tracks open with a
four-bar intro. The 39-second renders put the next section roughly ten
seconds after the switch, outside the short capture.

Natural V6 Sleep joins had 3.8 seconds and at least 4.0 seconds below that
threshold for seeds 1 and 17 respectively. The measurement window limits
the latter result. Review Sleep against its gradual wind-down brief and use
the Work switches to evaluate continuity between beat stations. The boundary
falls near 0:07 in each short clip.

## Work arrival audition

Astra heard the beat fall away on Relax, Focus and Energize switches into Work,
with the sharpest contrast when drums and bass returned in the longer
captures. The owner confirmed that listening result and agreed to audition a
quiet rhythmic part. Astra preferred the natural Sleep dissolve as heard.

Build the offline renderer with
`cargo build --release -p endless-lofi-core --example render_wav --features listening`.
For each row, render both with and without `ENDLESS_LOFI_WORK_ARRIVAL_STUDY=1`,
using `ENDLESS_LOFI_REPLAY_VERSION=6 ENDLESS_LOFI_AT=20:work` and
`target/release/examples/render_wav MOOD 39 OUT.wav SEED`.

| Source mood | Seed | Work band entrance |
| --- | ---: | --- |
| Relax | 17 | 0:30 |
| Focus | 1 | 0:31 |
| Energize | 17 | 0:31 |

The study adds one soft offbeat shaker voice to the four-bar Work intro after
a mood switch from a beat station. The first bar is softer. Listen from
0:20 through 0:33 for whether the pulse carries the intro and whether the
existing downbeat still feels abrupt. The study is available in the offline
renderer through an explicit switch.

Astra preferred the shaker in all three pairs on the second pass. The pulse
made the entrance easier to anticipate, especially through the Focus flute
rest. Relax and Energize still gained substantial weight at the downbeat.
Astra recommended keeping the current shaker level, citing the exposed final
hit in Focus. The review covered 0:19–0:34.5 at 24 kHz with two channels
supplied. Stereo image and long-session fatigue remain unverified.

The switch and section timestamps matched within each pair. The highest
measured true peak was −1.5 dBTP on both sides of Energize → Work. Focus,
Work and Sleep without mood switches were byte-identical with the study
enabled and disabled.

## Opt-in playback

Replay version 7 carries the approved shaker into playback. Open
`#mood=relax&seed=17&v=7`, then switch to Work during the opening
Relax track to hear it. The shaker plays only during the intro on a
mood switch into Work from Focus, Relax or Energize. Compare with
`v=6` at the same seed and switch time. The replay version selects
the rule. A directly opened Work link starts its track without the
preceding mood switch.

A fresh Astra review preferred version 7 on all three Work arrivals and tied
the five steady station controls. It heard no new clicks in the 14-second mono
excerpts. The level dip after Energize remained audible, and the shaker made the
full-band entrance easier to anticipate. Stereo and long-session fatigue remain
open. Version 7 matches the approved offline audition on all three routes.
The 180-second steady renders match version 6 byte for byte, and the seed-1
600-second audits report identical measurements. A render test covers a
Work mood switch, a Work skip and a saved-tape recall.
