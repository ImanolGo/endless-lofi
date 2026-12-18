# C1 Work holdout

Use the approved B4 Work mix at `d6a219b` as the stock control. The automatic
noise bed is silent and live keys are the reference. Develop arrangements on
the existing Work diagnostic seeds before comparing them on this set.

## Frozen seeds

These ten seed IDs were chosen before producing or listening to their
renders. Take the first four bytes of SHA-256 as an unsigned big-endian
integer for the string `PLAN4 C1 Work holdout v1/N`, with N from 1 to 10.
Retain the order and all ten seeds when reporting a candidate.

| Order | Seed |
|---:|---:|
| 1 | 534896362 |
| 2 | 3633368423 |
| 3 | 2468327280 |
| 4 | 1813544768 |
| 5 | 3434614724 |
| 6 | 1637719383 |
| 7 | 3669511507 |
| 8 | 2099266986 |
| 9 | 1823934106 |
| 10 | 2145564227 |

## Render and measure

Capture the complete first track at 44.1 kHz with the same bank as the
native player. Use a new output directory for each capture.

```fish
set out /mnt/data/scratch/endless-lofi/plan4-c1
set seeds 534896362 3633368423 2468327280 1813544768 3434614724 1637719383 3669511507 2099266986 1823934106 2145564227
mkdir -p $out
set captures
for seed in $seeds
    set --append captures $out/work-$seed
    cargo xtask fixture work $seed $out/work-$seed --whole-track --score --bank full
end
python3 tools/analysis/work_holdout.py $captures > $out/stock.json
```

The exporter checks the full stereo output against a regular renderer from
frame zero through the next track boundary. Its manifest records the bank,
asset hashes, and bar markers. It exports score events and stems beside the
mix. The analysis uses FFmpeg and NumPy. It reports lead-active bars,
scheduled lead strikes meeting the B4 pitch and velocity cutoffs
(MIDI 79 and velocity 0.55), repeated pitches in those strikes, section
levels, peak sample and time, and the 99th percentile of positive-going
20 ms level steps. The envelope control compares RMS patterns divided into
16 bins per bar only at adjacent same-position bars within a section.
The score and mix measures give places to inspect. A scheduled strike
is a proxy for exposure, and the mix transient measure has no source label.


## Stock result

The ten complete captures at `22c170e` covered 1,872.76 seconds and
all passed the tap-versus-render check. The audio core and asset bank
match the approved B4 build. Durations span 1:40–3:58. Every first
track falls below C1's four-minute lower audition target, including
two 37-bar tracks. BPM spans 81–89.

| Seed | Duration | Lead bars / total | Lead notes | High strikes | Envelope correlation | Rise p99 dB | Peak dBFS |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 534896362 | 1:40.22 | 16/37 | 64 | 0 | 0.963 | 18.60 | -4.37 |
| 3633368423 | 2:55.36 | 21/64 | 83 | 0 | 0.975 | 15.17 | -3.19 |
| 2468327280 | 3:54.96 | 52/80 | 139 | 6 | 0.918 | 14.94 | -3.57 |
| 1813544768 | 3:52.05 | 33/80 | 132 | 0 | 0.908 | 11.40 | -3.79 |
| 3434614724 | 3:40.39 | 25/76 | 148 | 0 | 0.948 | 13.07 | -3.17 |
| 1637719383 | 3:57.84 | 27/80 | 91 | 0 | 0.985 | 19.57 | -3.32 |
| 3669511507 | 3:25.61 | 51/76 | 364 | 0 | 0.979 | 16.36 | -2.81 |
| 2099266986 | 3:03.65 | 23/64 | 66 | 0 | 0.942 | 15.73 | -3.66 |
| 1823934106 | 2:55.19 | 33/64 | 138 | 0 | 0.963 | 17.85 | -4.57 |
| 2145564227 | 1:47.48 | 16/37 | 56 | 0 | 0.968 | 12.60 | -4.86 |


The most scheduled lead attacks occur on seed 3669511507, with 364
notes across 51 of 76 bars. Its return starts near 1:48. Seed
2468327280 has all six strikes that meet the B4 cutoffs. All six
are MIDI 82, including attacks at 64.05 and 75.76 seconds.
Nine seeds have no strikes at those thresholds. The envelope
correlations are high even for the more active tracks. This measure
alone cannot establish melodic repetition or a comfortable pocket.

The local excerpt index is `listening/plan4/c1/review.md`. Full stereo
captures are under `/mnt/data/scratch/endless-lofi/plan4-c1/` and can be
regenerated with the commands above. This baseline does not rank a
candidate. Develop the first sparse Work arrangement on the known
diagnostic seeds, then compare it against these frozen controls. Exact
kick-relative timing, bass overlap, audible release cutoffs and
spectral recurrence still need to be measured for that comparison.

## Alternate hook passes

The owner approved using the frozen stock baseline for C1. The first
arrangement audition keeps all notes in the first hook and return passes,
then silences new lead attacks on alternating passes of the section's
actual four- or eight-bar loop. The next pass brings the lead back.
Earlier lead notes and their effect tails ring through the boundary. The
keys, bass, drums, pad and counterline keep playing their original notes.
This tests the foreground space heard in the hand-written Work phrase.
It uses the approved B4 mix and retains each track's duration and form.

For each seed, add `--sparse-work-hook` to the stock render command and
put the resulting directory under `$out/sparse` with the same basename.
Run `tools/analysis/work_holdout.py --against $out` with the sparse
directories. The comparison checks the note schedule, mute flags, note
hash, bar timing, asset hashes and all five non-lead dry buses. Use
`--stock-work-hook` to recreate the continuous lead with the playback
candidate installed.

The spectral comparison samples a short mono FFT window at the
centre of each of the same 16 bins. It compares octave-band shapes
from 25 Hz to 12.8 kHz after removing the overall level of each bin
and each band's average within the bar. Both recurrence measures
report a median over adjacent loop passes within each section.


### Matched results

All ten candidates passed the mixer null. They match stock byte for
byte in the full mix before the first muted onset and in the five
non-lead dry buses throughout. The score events match when the mute
flags are excluded. This preserves the kick and bass timing and their
overlap. The trial leaves section durations unchanged.

| Seed | Played lead notes, stock → sparse | Lead-active bars, stock → sparse | Envelope corr. | Spectral corr. |
|---:|---:|---:|---:|---:|
| 534896362 | 64 → 32 | 16 → 8 | 0.963 → 0.932 | 0.963 → 0.929 |
| 3633368423 | 83 → 40 | 21 → 10 | 0.975 → 0.976 | 0.900 → 0.861 |
| 2468327280 | 139 → 75 | 52 → 28 | 0.918 → 0.913 | 0.890 → 0.890 |
| 1813544768 | 132 → 76 | 33 → 20 | 0.908 → 0.905 | 0.888 → 0.874 |
| 3434614724 | 148 → 70 | 25 → 12 | 0.948 → 0.940 | 0.904 → 0.881 |
| 1637719383 | 91 → 45 | 27 → 14 | 0.985 → 0.979 | 0.937 → 0.931 |
| 3669511507 | 364 → 188 | 51 → 27 | 0.979 → 0.973 | 0.928 → 0.744 |
| 2099266986 | 66 → 33 | 23 → 12 | 0.942 → 0.928 | 0.943 → 0.929 |
| 1823934106 | 138 → 75 | 33 → 18 | 0.963 → 0.930 | 0.944 → 0.789 |
| 2145564227 | 56 → 28 | 16 → 8 | 0.968 → 0.933 | 0.901 → 0.858 |


The trial leaves 662 of 1,281 scheduled lead notes unmuted, a 48%
reduction in scheduled lead attacks. The median number of
lead-active bars halves from 26 to 13. Seed 2468327280 retains three
of the six high strikes. The median envelope correlation moves from
0.963 to 0.933. Spectral correlation drops from 0.916 to 0.878, with
the biggest spectral change in seed 3669511507. The fairly stable
envelope recurrence reflects repeated backing and does not
describe how much the upper arrangement changes.

The local packet at `listening/plan4/c1-sparse/review.md` compares the
first two frozen seeds and the stock track with the busiest lead.
The excerpts span 17.57–33.57, 17.82–33.82, and 6.79–22.79 seconds
of the respective tracks. Each pair is matched to −18.00 LUFS and
peaks below −4.8 dBTP. Pair 04 is an identical control.

GPT-6.3 Astra gave the listening-only comparison a **PASS** at
`d1941fe` against `176c90e`. It heard both sides of all four
pairs in overlapping 24 kHz mono windows from start to finish.
It preferred the sparse version in Pairs 01 and 02 with high
confidence and in Pair 03 with moderate to high confidence.
It tied Pair 04 with high confidence. At 4–12 seconds in the
changed pairs, the quieter keys and bass replies had space
between the lead phrases. The lead returned around 15 seconds.
Pair 03's middle came closest to sounding bare. No abrupt
cutoff or pitch slip was heard within the excerpts.

The short clips leave stereo, complete transitions and
long-session fatigue open.

### Playback candidate

The owner approved carrying forward the alternate Work hook rests.
The playback candidate applies the same rests when spawning each
voice, while keeping the original note schedule and voice lifetime.
The playback phase leaves earlier releases and the rest of the mix
in place.

The playback build reproduced the sparse mix, stems and score byte for
byte on seeds 534896362, 3633368423, 1813544768 and 1823934106. The
stock override also reproduced the original B4 control. Focus,
Energize, Relax and Sleep matched their seed-1 180-second baselines.
The demonstration soundtrack's Work excerpt ends before the first
rest and is sample-identical.

On the 600-second seed-1 audit, Work measured −16.2 → −16.5 LUFS
with the same −2.6 dBTP ceiling observed in both runs. Per-track loop
correlation was 0.70 → 0.67. The strongest whole-render recurrence
moved from 11.0 s to 21.8 s as lead and rest passes alternated.
Drums-to-music moved from −0.8 to −0.4 dB. The upper stereo band
narrowed from −13.8 to −14.9 dB side-to-mid above 2 kHz.

GPT-6.3 Astra gave `90d24ba` against `798fdf0` a **PASS**.
It preferred the candidate on the two fresh Work passages,
slightly on seed 1813544768 and strongly on seed 1823934106,
and tied the identical control and the other four stations.
In the matched pairs the bass and snare came through more clearly
around 4.1 and 10.1–11.1 s in the first clip. In the second,
the clipped chords carried the gap at 9.8–14.2 s, and the lead
returned around 15.6 s. The Work clips were 18 s, and the other
stations were 12 s. The reviewer heard both sides at 24 kHz mono
and replayed short two-channel excerpts. Stereo imaging and
long-session fatigue remain unverified. The local pair index is
`listening/plan4/c1-playback/review.md`.

The owner approved using their earlier audition verdict and
Astra’s independent listening review for this Work release,
in place of the four-person panel for this one change.

The four- to six-minute form is a separate arrangement change. The
current Work planner starts with a 208–272 s target before rounding
to musical time. The beat-tape template halves that target and
other templates cap the number of bars they add to a section.
Those form choices account for the short tracks in the holdout,
including the two 37-bar beat tapes. The playback candidate keeps
these forms and durations so the rests can be heard in isolation.
