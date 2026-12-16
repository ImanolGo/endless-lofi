# PLAN4 pitch bench

`cargo xtask pitch-bench` measures the embedded melodic bank. It checks the decoded recording against its declared root, then checks the unmodulated sampler output against the MIDI note played at 44.1 kHz and 48 kHz. Both use 440 Hz for MIDI 69 and twelve equal semitones per octave.

```fish
mkdir -p listening/plan4
cargo xtask pitch-bench listening/plan4/a1
cargo xtask pitch-bench listening/plan4/a1-resample --instrument 'nylon guitar' --source-up 4
```

Use a new output directory for each run. Omit `--instrument` to scan all mapped melodic recordings. `--source-up` selects from a higher source zone while retaining the written note, like the player's sampled-keys resampling. The default scans at zero source offset. The JSON records the bank's SHA-256, source offset, output rates and the synthetic controls.

## Measurement and review

- The decoded rows identify each original recording, tagged root, MIDI range and layer. The bank may store QOA or PCM. The bench reads the shipped decoding path. A positive SFZ `tune` lowers the stored source root so the sampler raises playback by the requested amount.
- The player selects the sample at every zone midpoint, edge and neighboring key, and on both sides of each velocity threshold. The report includes the actual picked zone and transposition. It invokes the same sample voice and interpolation as the player, with a held gate, level set to unity and no pitch modulation, bus or master processing.
- The three windows are 100–400, 400–700 and 700–1000 ms, relative to the recording or played note's onset. The reader needs a full window, at least six expected cycles and RMS of at least −65 dBFS. A Hann-windowed FFT searches within 100 cents of the expected pitch. The candidate peak must reach 10% of the strongest spectral peak, and the signal must correlate at least 0.75 with itself one estimated period later.
- The report stores per-window evidence, median cents, spread and the number of accepted windows. A stable estimate needs at least two accepted windows that span no more than 5 cents. A single accepted window or a changing pitch can still be diagnostic. The stable flag is an analysis filter. Piano stretch, attack motion and inharmonic partials need listening context.
- Sustained deviations over 5 cents and changes over 10 cents between stable adjacent picks get separate flags. A boundary comparison subtracts each played note's own equal-tempered target first. The review files pick the largest stable 44.1 kHz deviation and the largest stable boundary per instrument. `sustain.wav` and `reference.wav` share a MIDI note. `zone-a.wav` and `zone-b.wav` play both selected recordings at the first key's pitch so a key step does not mask the comparison. The preview WAVs have fixed per-file gain and 10 ms fades. Their amplitudes are independent of the measurement.
- The sine control travels through a QOA round trip and the real sampler. Its neutral SFZ tag must read within 0.5 cents of zero; `tune=-25` and `tune=18` must produce the signed offsets at both rates. Silence and a tone an octave away are rejected by regression tests.

Use the [A0 fixtures](LISTENING4.md) to check that a flagged sound is exposed in context before changing its mapping. The Focus seed-1 bass and Relax seed-1 nylon reply have known recorded roles. The A0 bar manifests give assigned instruments, so a voice may be silent in the passage or use a different zone than the bench's largest flag. Confirm the sounding note and the selected source before any retune.

## First sweep

The 16 December sweep covered 189 source zones across eight instruments and 574 played note/zone combinations at each rate. Of the 1,148 playback estimates, 808 met the stability rule. Where both rates returned a stable estimate, they agreed within 0.05 cents. The three sine targets were reproduced within 0.01 cents. The two rates and multiple velocity probes can flag the same source boundary more than once.

| Instrument | Largest stable sustain at 44.1 kHz | Largest flagged adjacent change at 44.1 kHz |
|---|---|---|
| Electric bass | MIDI 47, +15.1 cents | MIDI 31 to 32, +18.3 cents |
| Nylon guitar | MIDI 59, +10.5 cents | MIDI 80 to 81, +10.3 cents |
| Jazz guitar | MIDI 46, −19.5 cents | MIDI 46 to 47, +17.8 cents |
| Upright piano | MIDI 109, +17.0 cents | None above 10 cents |
| Upright bass | MIDI 27, −19.6 cents | None above 10 cents |
| Wurlitzer | MIDI 85, +6.0 cents | None above 10 cents |
| Vibraphone | MIDI 55, −5.1 cents | None above 10 cents |
| Tenor sax | Four stable playback estimates, all within 5 cents | None above 10 cents among stable pairs |

The electric-bass root tagged MIDI 48 is +14.9 cents in the decoded recording and +15.1 cents when played as MIDI 47. Jazz guitar's root tagged MIDI 45 is −19.4 cents decoded and −19.5 cents at played MIDI 46. These two offsets already appear in the decoded bank, with similar measured pitch at both output rates. The largest upright-piano result is an extended key above the last zone, and the largest upright-bass result is below the project's usual bass register. The sparse tenor-sax estimates leave most of its takes unclassified.

In the A0 Focus clip at 0:51.08, the electric-bass stem has peaks near 87.5, 175.6, 263.1 and 350.6 Hz, consistent with F2 and its harmonics. In the Relax sample reply between 0:48 and 0:58, the strongest peaks were around MIDI 74, 75 and 79. These are starting points for the sounding-note trace in A2. The largest isolated flags use other played keys in both cases.

The report and audition files are under gitignored `listening/plan4/a1/`. The session's audio tool could not play them. Review the same-pitch zone pairs by ear, starting with electric bass and nylon guitar. Pin the exact sounding zones from the A0 passages before deciding whether a mapping needs to change.
