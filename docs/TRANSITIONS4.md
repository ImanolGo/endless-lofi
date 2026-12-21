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
