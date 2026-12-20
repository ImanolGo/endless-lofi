# C4 Relax arrangement audition

The stock Relax passage at 0:48 on seed 1 exposes broad, separate chord attacks. This study uses rolled electric keys with common tones and staggered releases. A rounded bass, soft kick and sparse shaker share the same score and levels in each version.

The 16-bar study runs at 80 BPM. The nylon control repeats a two-bar phrase in each four-bar cycle. The spaced nylon version gives the second half of the cycle to a quieter reply on the far side of the stereo field. The third version plays the spaced phrase and reply on electric keys. The first comparison tests foreground space and the second compares lead instruments.

Run the fixture with a fresh output directory.

```sh
cargo xtask relax-study 1 listening/plan4/c4/study-1
cargo xtask relax-study 17 listening/plan4/c4/study-17
```

The WAVs share a measured loudness target. The manifest records the seed, transposition, tempo, and measured loudness and peaks. Listen for chord continuity, space between foreground phrases, and whether the reply retains enough depth without pulling attention. Use the stock six-minute captures as context for the later extended form.

## Listening result and longer form

Astra preferred the quiet reply over the repeated nylon phrase on both
seeds. It preferred the Wurlitzer over nylon on both seeds for the
softer attack. On seed 17 the low reply nearly blended into the backing
at 0:09–0:11. Astra heard the complete short pairs in mono.

The 6:24 version carries the spaced Wurlitzer and quiet reply forward.
The backing opens alone and returns to the foreground twice. The
shaker thins during the first break. The final two cycles leave room
for the backing and a twelve-second fade.

```sh
cargo xtask relax-study 1 listening/plan4/c4/form-1 --long
cargo xtask relax-study 17 listening/plan4/c4/form-17 --long
```

Check whether the reply stays audible at low volume and whether the
phrase spacing holds up across a complete stereo listen.

## Playback preparation

The owner selected the 6:24 Wurlitzer arrangement with its quieter
reply. The shared score defines the chord voicings, bass roots, phrase
and breaks used by the offline render. The player implementation will
use that score for an explicit replay version. Check saved tracks and
the skip and natural boundaries before the playback audition.

## Opt-in playback

An explicit link such as `#mood=relax&seed=17&v=5` selects the 6:24
Relax form. The conductor schedules the score on its 80 BPM clock
and uses the shared limiter, transport and manual texture controls.
The first bar fades in and the last twelve seconds dissolve before
the next track. The playback audition compares whole tracks, the
natural join and an explicit skip.

```sh
ENDLESS_LOFI_REPLAY_VERSION=5 cargo run --release -p endless-lofi-core --example render_wav -- relax 406 relax.wav 17
```
