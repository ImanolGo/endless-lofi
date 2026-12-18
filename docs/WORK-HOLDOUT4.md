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
