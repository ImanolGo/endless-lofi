# C3 Sleep audition

The owner heard the existing Sleep station as the strongest of the
initial comparisons. Its useful sustained pad gives us the control.
The [A0 excerpt](LISTENING4.md#a0-baseline-set) also exposes small ticks
and discrete high notes around 48–58 s on seed 1. The earlier
[beatless study](PRODUCTION4.md) found that chord swells could carry the
space on their own, and flagged the vowel-like upper layer.

## Independent swells

This 152-second study keeps D3 and A3 as common tones, with a quiet
upper layer that crosses from E4 to C4. The three layers repeat at
37, 53 and 71 seconds. Their first entrances are staggered and each
re-entry overlaps the previous note by 18 seconds. A small plate
supports the tails. There are no drums, mallet notes, samples, added
noise or rhythmic gain modulation.

| Version | Upper layer | Filter |
|---|---|---|
| Vowel | Vowel pad | Steady at 1.7 kHz |
| Warm | Warm pad | Steady at 1.7 kHz |
| Wind-down | Warm pad | Eases from 1.7 kHz to 600 Hz between 32 and 128 s |

The first comparison fixes the score and envelopes while changing
the upper synth voice. The second keeps the warm voice and changes
only the filter. Listen for softness at note entries and whether
the upper part draws attention. The twelve- to twenty-minute form,
slower event rate and player integration follow the sound choice.

```fish
set root /mnt/data/scratch/endless-lofi/plan4-c3
mkdir -p $root
cargo xtask sleep-study $root/study
```

The command writes three stereo WAVs and `study.json`. The quiet
matched packet is `listening/plan4/c3/study/review.md`. Its stock
reference uses the seed-1 Sleep render after the rain and vinyl
updates. The study also reproduced its original mixes from before
those updates byte for byte.

All three studies measured −20 LUFS with true peaks at −9.1 dBTP or
quieter. In the 32–136 s body, the warm pad reduced the spread between
the 5th and 95th percentiles of 250 ms levels from 4.6 to 3.1 dB. The
largest adjacent quarter-second rise was 2.2 dB across the studies.
In the late window, the wind-down reduced energy at 1–8 kHz relative to
70 Hz–1 kHz by 10.5 dB compared with the same warm score at fixed cutoff.
These measurements describe continuity and colour. The quiet
comparison still decides whether the changes serve Sleep.

GPT-6.3 Astra passed the study for owner audition. It preferred the
warm pad in both matched texture excerpts and the gradual filter in
the late window. The rising note around 95–98 s still drew attention.
It heard all four short pairs in 24 kHz mono. Full-envelope repetition,
stereo and sustained fatigue remain open.

The owner selected the warm pad and gradual darkening for the next
study.

## Sixteen-minute form

The longer audition keeps the overlapping 37-, 53- and 71-second
swells. The seed transposes the pitch set and staggers the non-drone
entrances. Low notes continue to overlap as the upper color changes.
From minute 4 to minute 14, the cutoff eases from 1.7 kHz to 600 Hz and
the gap between entrances gradually grows by up to 18 seconds. Each
note keeps its 18-second overlap with the next. The ending fades over
30 seconds. The steady control keeps the initial filter and entrance
rates, with the same starting score, texture and ending.

The score lives in the core. The short study, long wind-down and
steady control reproduced their original exports after the move.
The player selects the form for an explicit version-4 Sleep link.

```fish
set root /mnt/data/scratch/endless-lofi/plan4-c3/form
mkdir -p $root
cargo xtask sleep-form 2093803890 $root/sleep-2093803890
cargo xtask sleep-form 2093803890 $root/steady-2093803890 --steady
```

The command records the actual entrance times in `form.json`. The two
changes in the wind-down can shift the notes heard in time-aligned late
excerpts. For whether the longer evolution suits Sleep, listen to the
complete form at a quiet level. The local index is
`listening/plan4/c3/long-form/review.md`.

All ten holdout renders ran for sixteen minutes at −20 LUFS and
peaked at or below −8.7 dBTP. Each had 29 entrances in the first
eight minutes and 23 or 24 in the second. Between 45 and 925 s,
the 5th-to-95th percentile spread of the 250 ms levels was 2.6–3.1 dB.
The largest rise between adjacent windows was 3.35 dB, at 10:40.5
on seed 3768914301. The local packet includes that passage to check
whether it draws attention at a comfortable listening level.

GPT-6.3 Astra (high reasoning) passed the form for owner audition
after a blind review of four 14-second pairs in 24 kHz mono. It tied
the 6:02 pair and the identical control, and preferred the wind-down
at 13:06 and 13:44, where the steady version's brighter inner voice
drew more attention. It also heard the opening, an overlap, the
ending and the largest measured rise as continuous. The review
covered audio revision `015697c` over `97b09ed` before the rebase.
The owner chose to keep the sixteen-minute wind-down as the reference
for an opt-in playback candidate.

## Frozen seeds

The long-form comparison uses these ten seeds:
2093803890, 2079782702, 3317977503, 1700668006, 2293945937, 324924358,
349834736, 1492877803, 3768914301 and 2591934186. The study is a fixed
rerecording of a written score. No holdout seed was used to choose it.

## Opt-in playback

An explicit link such as `#mood=sleep&seed=2093803890&v=4` selects
the sixteen-minute form. A saved tape or a link with `track=2`
replays the corresponding seeded track. Version 4 carries forward
the version-3 Focus and version-2 Work forms. New sessions use
version 2.

The Sleep schedule runs in seconds on the engine's sample clock. The
warm upper layer and the two low swells share a plate, then pass
through the wind-down filter. The player narrows the stereo side below
235 Hz before the limiter so the two low swells stay centred. A fixed gain
matches the median of the ten offline renders. Manual textures remain
available. The form completes its thirty-second fade before the next
common tone swells in. Skip and mood changes use the player's shorter
transport fades.

```fish
set root /mnt/data/scratch/endless-lofi/plan4-c3/playback
mkdir -p $root
env ENDLESS_LOFI_REPLAY_VERSION=4 cargo run --release --example render_wav -- sleep 1000 $root/sleep-2093803890.wav 2093803890
cargo xtask audit 600 1 4
```
