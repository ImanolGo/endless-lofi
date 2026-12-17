# PLAN4 pitch movement

Use the A3 fixture mode to change one source of pitch movement while replaying the same seed, arrangement, note starts, gates, selected recordings and velocity. The mode applies only to the offline fixture renderer. Run each comparison from frame zero so the voices, delays and feedback have the same lead-in.

```fish
mkdir -p listening/plan4/a3/focus listening/plan4/a3/work
cargo xtask fixture focus 1 listening/plan4/a3/focus/stock --bar 13 --bars 6 --movement stock
cargo xtask fixture focus 1 listening/plan4/a3/focus/straight --bar 13 --bars 6 --movement straight
cargo xtask fixture focus 1 listening/plan4/a3/focus/bass-slide --bar 13 --bars 6 --movement only:bass-slide
python3 tools/listening/movement.py listening/plan4/a3/focus/straight \
    listening/plan4/a3/focus/bass-slide --start 49 --end 52 --part bass --stems mix,dry-bass
```

`stock` records the engine as it plays. `straight` fixes the external pitch controls listed below. The recording's native tuning and the synth patch's internal motion stay in the signal. `only:SOURCE` restores one control to the straight render, and `without:SOURCE` removes one from stock. `coherent-detune` gives every pitched voice a constant +3-cent offset with the other controls straight. Compare it with `only:detune` to hear a shared offset versus the existing note-by-note offsets. The average tuning and spread can both differ between those clips.

| Source | What changes |
|---|---|
| `sample-drift` | The per-note sample read step's deterministic offset of up to 4 cents |
| `detune` | The performance stream's note offset of up to 3 cents, with its independent brightness draw preserved |
| `bass-slide`, `scoop`, `vibrato` | The pitch bend or delayed vibrato on an eligible voice. Articulation draws and grace notes are preserved. |
| `chorus` | Motion of the two wet taps. With motion off, both taps read at their centre delay and retain the wet mix and filters. |
| `azimuth` | Right-channel delay modulation. With motion off, it holds its centre delay. |
| `wow` | Wow, flutter and slow drift. The 8 ms centre delay, tape colour and vinyl rotation stay in the path. |
| `echo-wobble`, `echo-glide` | The echo read head's periodic wobble and the glide toward its new delay time. The band still follows the wobble phase in either comparison. Sends, feedback and holds keep their normal routing. |

This experiment targets the identified phrases during a track. It leaves track-end tape stops and synth-internal modulation in place. Fixture captures require a new output directory. With `--movement`, the trace is on automatically. Add `--score` to also write the three A2 staged previews.

## Read the measurements

`score.json` records the ratio the voice will use just before its next tick at 5 ms intervals for up to 1.5 s of each note. For sampler voices, divide the effective source samples per output frame by the nominal rate-and-transposition step to get the combined offset. This measures the applied pitch factor and keeps the recording's own intonation from A1 as a separate observation.

The same trace records the actual delay in frames for the chorus taps, azimuth, wow and echo. The reported cents use the read head's average advance between observations, `1 − change_in_delay / change_in_track_frames`. This is a pitch factor for that delayed component. A mix may sum dry signal, different tap phases and old material in a feedback loop, so the tap ranges describe movement without assigning a single pitch to a mix.

The comparison command checks the fixture clocks, command schedule, note hash, chords, scheduled notes and region choices before looking at waveform differences. It reports nulls or the RMS of the difference on the named stems and the measured factor ranges. The null in each fixture also compares the tapped mix with an ordinary render using the same mode. A difference establishes that a control changed the passage. Listening determines whether that change addresses the complaint.

## Results on the seed-1 passages

- **Focus bass, 49–52 s.** The F3 attack at 50.282 s starts 97.4 cents below the tagged pitch in stock and reaches its +2.5-cent steady offset by the 70 ms trace point. The slide-only render starts 99.9 cents below and returns to zero. Sample drift contributes +2.24 cents and performance detune +0.27 cents on that F3. The next F2 at 51.034 s has a steady +4.14-cent applied offset and no slide. Removing only the slide changes the dry bass while the other five dry buses and the echo return null. These factors are separate from the decoded sample's A1 intonation. The lead also has an independent scoop at 49.599 s, which moves from −40.7 to −3.0 cents in stock.
- **Work wraps at 43.666 and 54.575 s.** The D4 keys release at the first wrap stays above the dry trace floor for about 1.29 s in both stock and straight. The wow tap moves from −13.0 to +12.3 cents over the listening window. Removing only wow changes the full mix while the dry parts and the tapped plate and echo returns remain bit-identical. In this phrase the keys chorus is off, the pad is silent and the echo return is silent. Restoring chorus or scoop alone leaves the measured mix identical. Azimuth contributes −0.01 to +0.01 cents of right-channel read motion.
- **Independent and shared detune.** In Work the two repeated D4 attacks have independent offsets of −3.00 and +1.36 cents. Both are +3.00 cents in the shared offset render. Both renders retain the D4 release across Fm9. The shared read-head movement from wow is a separate effect on the combined music path. The organ control verifies that the vibrato switch removes only its applied pitch movement. No organ vibrato is exposed in the selected passages.
- **Focus breakdown return, 59–63 s.** Echo is active here. Removing its wobble fixes the read head's measured −2.30 to +2.29-cent motion and changes the repeats and the plate fed by them. The dry lead nulls. The delay glide has already settled in the mid-track bass window, where the echo return is silent. The breakdown also gives an active pad chorus control. Its two wet taps move about ±6.9 cents. Fixing those taps changes the processed mix and leaves the dry pad identical.

All rendered variants replay the same note schedule and source selections within each case. The stock excerpts of Focus and Work also match the corresponding A2 samples. The five 60-second `render_wav` files match the prior revision byte for byte.

## Listening handoff

The measurements, stems and anonymous pairs are under gitignored `listening/plan4/a3/`. Start with Focus at 49–52 s, where the comparison isolates the bass slide in the stock mix. For Work use the first 12 seconds of the bar-17 fixture, covering both joins. There are also paired comparisons of independent and shared detune, and of the active Focus echo at 59–63 s. The organizer keys stay outside `review/`. Peak headroom and the 0.2 LU matching tolerance were checked, including the identical control.

Playback was unavailable in the session. The Focus slide and Work's dry carry and wow are separate, measured candidates. Listening still needs to establish which, if any, warrants a repair. Keep the existing tuning until a specific passage and change meet the sound review gate.

The owner approved the A3 work and continuation on 17 December 2026. A specific production repair still follows the sound review workflow.
