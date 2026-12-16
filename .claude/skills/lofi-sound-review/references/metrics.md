# What the audit measures

`cargo xtask audit [seconds] [seed]` prints every row below per mood, with its band and `low` or `high` when out of it. The bands live in `xtask/src/audit.rs` (`checks`) and come from PLAN2 section 4, the round-1 targets, and PLAN3 section 4 for loop-likeness. **`audit.rs` is the source of truth:** if a band below differs from it, the code wins, so fix this file.

Columns are focus / work / energize / relax / sleep. "Moves it" names the first places to look, not the only ones.

## Level and dynamics

| Row | Measures | Band | Moves it |
|---|---|---|---|
| LUFS | Integrated loudness (EBU R 128) | target ±1 (−16; sleep −20) | `MoodParams::level_db` (recalibrate over seeds 1–6), the glue, the limiter |
| true peak, dBTP | Highest inter-sample peak | ≤ −1 | The limiter's ceiling, transient-heavy changes |
| crest, dB | Peak to RMS. Low: squashed; high: spiky | 13–17 | Drum crush, glue ratio and wet mix, the drums' clip and drive |
| env p95/p50, dB | How far the loud moments stand above the typical level (punch) | ≥ 6 on moods with drums | Drum level and transients, glue attack, sidechain depth |
| pump, dB | Level dip after each kick, on the engine's beat clock | 3–5 / 3–5 / 2.5–4.5 / 2.5–4.5 / none. RESEARCH2 says treat it as ±1 dB | `MoodParams::duck_db`, glue release, kick level |
| noise floor, dB under | The quietest moments under the median level. Low: the noise bed is too loud | 22–30 / 22–30 / 24–34 / 22–30 / 28–36 | `MoodParams::texture_db`, bloom, tape hiss and crackle levels |
| level std (first table) | Spread of the level over 3 s windows: section contrast | none | Form templates, layers in and out, breakdowns |
| drums/music (first table) | Drum bus against everything else in RMS, from `Engine::render_stems` | none printed; about −4 to +3 dB across moods (SOUND.md) | Drum bus gain, kit trims, keys and pad levels |

## Repetition and movement

| Row | Measures | Band | Moves it |
|---|---|---|---|
| loop corr, per track | Self-similarity of the mel spectrogram at lags of 4–40 s, within each track on the engine's track clock (`audit::loop_corr_tracks`). How much the music comes back to itself | ≥ 0.56 / 0.56 / 0.50 / 0.40 / 0.27 | Tempo drift (the biggest cost, K2), form templates and number of sections, fills, chops, per-note drift. `cargo xtask loopcost` ranks them |
| loop corr, whole render | The same over 150 s from 20 s, across track changes | none, for comparison with RESEARCH2 and the references only | — |
| flux | Spectral change from frame to frame: how much is moving | ≥ 0.047 / 0.047 / 0.050 / 0.044 / 0.036 | Hats and percussion density, comping style, modulation depth |

Loop corr and flux pull against each other. A loop can repeat (high loop corr) and still move within the bar (enough flux): that combination is the genre.

## Stereo

| Row | Measures | Band | Moves it |
|---|---|---|---|
| side/mid, dB | Width over the whole band | −15..−9 / −15..−9 / −16..−10 / −14..−8 / −12..−4 | Chorus mix, tremolo, chord spread, doubling, plate decorrelation, the narrow tracks' share |
| side/mid < 200 Hz, dB | Width of the lows. Must stay mono | ≤ −20 | The side high-pass at 150 Hz, reverb send band-limits |
| side/mid 0.2–2 kHz, > 2 kHz | Width by band | none | As side/mid |
| L/R corr | Correlation of left and right. 1 = mono | 0.80–0.94 / 0.80–0.94 / 0.82–0.95 / 0.75–0.92 / 0.3–0.85 | As side/mid; the pad tail's FDN on relax and sleep |

## Tone

Octave bands are in dB relative to the total.

| Row | Band | Moves it |
|---|---|---|
| 31.5 Hz octave | −18..−10 (relax −16..−10, sleep −14..−8) | Sub and kick tuning, bass harmonics, head bump |
| 4 kHz octave | −28..−24 / −26..−22 / −25..−21 / −30..−25 / −40..−30 | Per-instrument low-passes (`Inst::tone_range`, `MoodParams::tone`), hats, the tape's emphasis |
| 8 kHz octave | ≤ −33 / −31 / −29 / −35 / −42 | Hats and cymbals, crackle and hiss, the tape low-pass |
| 16 kHz octave | ≤ −45 / −44 / −42 / −47 / −55 | The same, and aliasing |
| roll-off 99%, Hz | ≤ 2000 / 2400 / 3000 / 1500 / 1200 | Everything bright; the master ceiling and its inner-groove fall |
| centroid, Hz | 200–280 / 200–280 / 220–300 / 170–250 / 140–220 | The balance of bass against keys and drums |
| slope 0.1–5 kHz, dB/oct | none (references about −3 to −4.5) | Overall darkness |

The 63 Hz to 2 kHz octaves are printed without bands. Use them to find mud (a bump at 250–500 Hz) or a missing low-mid body (thin).

## Other tools

- `cargo xtask loudness [seconds] [seed]`: LUFS per mood only, faster, for recalibrating `level_db`.
- `cargo xtask loopcost [seconds] [seeds] [variation ...]`: per-track loop corr with each variation off in turn (`Engine::new_without`). The table of costs is in SOUND.md, "Loop-likeness: what each variation costs".
- `cargo xtask variety [minutes] [seed]`: what a session is made of (instruments, grooves, forms, keys, tempos).
- `tools/analysis/` (Python, development only): `measure.py` and `deep.py` for reference tracks and engine renders alike, `repeat.py` for repetition, `summarize.py` for tables. RESEARCH2 explains every column.
- `xtask/tests/mix.rs` and `xtask/tests/loudness.rs`: the CI floor (side/mid < 200 Hz, crest, punch, loudness ±1.5 LU).

## The references behind the bands

RESEARCH2 measured the engine against 40 reference tracks. Its group medians are where the bands come from. The commercial references are private (`listening/refs-commercial/`) and are only measured and listened to, never committed or trained on. `docs/REFERENCE_TRACKS.md` lists references per mood, and the Creative Commons ones can be downloaded and measured.
