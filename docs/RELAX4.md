# C4 Relax arrangement audition

The stock Relax passage at 0:48 on seed 1 exposes broad, separate chord attacks. This study uses rolled electric keys with common tones and staggered releases. A rounded bass, soft kick and sparse shaker share the same score and levels in each version.

The 16-bar study runs at 80 BPM. The nylon control repeats a two-bar phrase in each four-bar cycle. The spaced nylon version gives the second half of the cycle to a quieter reply on the far side of the stereo field. The third version plays the spaced phrase and reply on electric keys. The first comparison tests foreground space and the second compares lead instruments.

Run the fixture with a fresh output directory.

```sh
cargo xtask relax-study 1 listening/plan4/c4/study-1
cargo xtask relax-study 17 listening/plan4/c4/study-17
```

The WAVs share a measured loudness target. The manifest records the seed, transposition, tempo, and measured loudness and peaks. Listen for chord continuity, space between foreground phrases, and whether the reply retains enough depth without pulling attention. Use the stock six-minute captures as context for the later extended form.
