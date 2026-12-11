# Reference tracks per mood

Listening and measurement references for each mood in `mood.rs`. RESEARCH.md measured six Creative Commons tracks as one pooled set. This file splits references by mood, so each mood gets its own targets.

Two kinds of reference:

- **[M] Measurable:** free to download (Creative Commons). Run them through `tools/analysis/measure.py` and `repeat.py`, and keep the audio out of the repo.
- **[L] Listening only:** commercial releases. SOUND.md's rule still applies: keep the audio private, never commit it, never train on it.

Tempos in this file have not been measured. Lo-fi tempos on BPM sites are often doubled (130 for a track that grooves at 65) or come from the wrong track. Measure before you tune `bpm` against any of them. A track belongs to a mood when it matches that mood's row in MOODS.md: tempo window, swing, brightness, drums, melody density and instruments.

## 1. Sort the six existing references by mood (no new downloads)

The RESEARCH.md numbers already split the six tracks into rough groups:

| Track | Key numbers | Best fit | Why |
|---|---|---|---|
| Purrple Cat, Spring Showers | roll-off 926 Hz, 1.4 onsets/s, side/mid −38 dB | **relax** (and the brightness target for sleep) | Darkest and sparsest of the six; matches relax's 5–7.5 kHz LPF and 0.22 melody density |
| Purrple Cat, Sigh | roll-off 2186 Hz, centroid 316 Hz, crest 18.6 dB | **focus** | Brightest of the six with moderate activity (2.5 onsets/s) |
| Kuromaru, 'laxin | perc/harm +6.2 dB, env p95/p50 15.4 dB | **work / energize drums** | The most drum-forward and punchy; the target for drum level and transients |
| Purrple Cat, Brain Fog | 3.8 onsets/s, level std 8.5 dB | **work** | Busy, with big differences between sections (arrangement target) |
| Sappheiros, Perspective | 3.5 onsets/s, dark (1152 Hz) | **work** | Busy but dark |
| Coffee Jelly | −11 LUFS, 3.6 onsets/s | **energize** (activity only) | Busy and loud; ignore its loudness, since the engine aims for −16 |

Nothing in the set fits **sleep**: every track has drums. Sleep needs new references (section 4).

## 2. New measurable references [M]

Purrple Cat releases free albums on itch.io (purrplecat.itch.io): *Up All Night*, *Now or Never*, *Indigo Dreams*, *Brain Fog*, *Nostalgia and Moving On*. That is about 30 tracks by the same artist as three of the current six, so the production stays constant while the mood changes. The licence is stated differently in different places (CC BY-SA 4.0 on the itch.io album page, CC BY 4.0 in the artist's own forum post, CC BY-SA 3.0 on free-stock-music.com). Both allow analysis; credit Purrple Cat in RESEARCH.md as before.

Suggested process:
1. Download the five albums.
2. Run `measure.py` on each track and add a tempo estimate (`librosa.beat.beat_track`; halve anything above 110).
3. Put each track in the mood whose BPM window and roll-off fit it (focus 70–85, work 80–92, energize 90–106, relax 65–78), and drop any track that fits none.
4. Average each group into a per-mood target row and put it next to `cargo xtask audit`'s numbers.

Track titles that suggest a mood (check by measuring, not by name): "Cold & Rainy" (relax), "Entering the Dream World" (relax/sleep), "Squeaky Computer Chair" and "It's Going to Be a Good Day" (work/energize), "Remembering Something I Forgot" (focus).

## 3. Listening references [L], by mood

### focus: 70–85 BPM, swing 0.55–0.60, sparse hook, e-piano/vibes/nylon, light pad
| Track | Listen for |
|---|---|
| Jinsang, "affection" (*Life*, 2016) | Soft keys with a hook of a few notes per bar over a gentle boom bap: the 0.30 density target |
| idealism, "snowfall" | Simple piano melody over steady, softened drums; how little the hook needs to do |
| Tomppabeats, "Monday Loop" (*Harbor*, 2016) | A patient walking bass under the loop: the `walking` bass pattern at focus tempo |

### work: 80–92 BPM, medium density, organ and muted guitar, pushed and syncopated bass, 16th hats
| Track | Listen for |
|---|---|
| Nujabes, "aruarian dance" (*Samurai Champloo Music Record: Departure*, 2004) | Built on samples of Laurindo Almeida's guitar recording of "The Lamp Is Low": the nylon-lead timbre and a counter-melody that answers in the rests. A guitar tab lists it at 98 BPM, which is above work's window, so use it for timbre and phrasing, not tempo |
| Nujabes, "reflection eternal" (*Modal Soul*, 2005) | Instrumental; the piano hook repeats unchanged while the drums carry the motion. This is the "write a loop, then arrange it" model in PLAN.md |
| Tomppabeats, *Harbor* (other tracks) | Short loops, dry drums, chords that comp in rhythm |

### energize: 90–106 BPM, straighter swing 0.52–0.57, brighter (10–14 kHz), funk grooves, no pad
| Track | Listen for |
|---|---|
| Kiefer, *Happysad* (Stones Throw, 2018), e.g. "Socially Awkward" | Fast jazz piano runs over a blown-out hip-hop beat: busier keys and comping, the "off-beat stabs" and "8th arp" styles |
| Kiefer, *Kickinit Alone* (2017) | Bleaker than *Happysad*, but the same keys vocabulary; a check on how dense energize's rootless and close voicings can get before they stop being lo-fi |

Energize is the mood with the fewest good references: most upbeat jazz-hop has vocals or rap. Stick to instrumental cuts, per MOODS.md's no-lyrics rule.

### relax: 65–78 BPM, heavy swing 0.57–0.62, dark (5–7.5 kHz), strong pad, rain, flute/vibes
| Track | Listen for |
|---|---|
| Purrple Cat, "Spring Showers" (already measured, section 1) | The brightness and density target |
| softy, *The Breeze* (Lofi Girl) | Soft lo-fi with a dark top; listen for how loud the pad and textures are against the keys |
| Mondo Loops & softy, *Midnight Gazing* (Lofi Girl) | Same, with sparse drums: compare to relax's 0.55 hat density |

### sleep: 55–65 BPM, no drums, pad always on, 3–4.5 kHz LPF, vibes/harp/flute, −20 LUFS
| Track | Listen for |
|---|---|
| Brian Eno, "An Ending (Ascent)" (*Apollo*, 1983) | The beatless benchmark: pads with no transients and slow, gradual level changes. Sleep's "must never surprise" rule, as a recording |
| Sleepermane, *Dreamtime* (Lofi Girl) | Sleep-oriented lo-fi; use only the beatless tracks |
| amies & cxlt., *Nocturne* (Lofi Girl) | Same |
| spencer hunt, *Sound Asleep* (Lofi Girl) | Same |
| BVG & møndberg, *Floating Dreams* (Lofi Girl) | Same |

Many Lofi Girl "sleep" tracks still have soft drums. Skip those: sleep has no drums.

## 4. What to compare

Per mood, against `cargo xtask audit`:
- **Tempo and swing:** estimate both from the references; check them against `bpm` and `swing`/`hat_swing`.
- **Roll-off and centroid:** against `master_lpf_hz`. Relax and sleep should sit near Spring Showers or darker.
- **Perc/harm and env p95/p50:** RESEARCH.md found the engine's drums 10–20 dB too quiet. Per-mood references show how far each mood should move (work and energize toward 'laxin; relax much less).
- **Onsets/s:** a proxy for `melody_density` plus `hat_density`.
- **Loop corr:** the references are about twice as loop-like; check this per mood.
- **Level std:** section contrast from `song.rs` arrangements.

## 5. Measured so far (2026-12-11)

[RESEARCH2.md](RESEARCH2.md) has the numbers: 27 Creative Commons tracks from Wikimedia Commons (25 by Purrple Cat, which covers most of section 2 without itch.io) and 13 commercial ones, against 600 s of each mood. `cargo xtask audit` does not yet print the new columns (width per band, pump, flux, noise floor, octave bands); until PLAN2 step T0 adds them, use `tools/analysis/deep.py` on a render.

Where the audio lives, all gitignored: Creative Commons tracks in `listening/round2/refs/` (download list in `listening/round2/urls.tsv`), commercial tracks in `listening/refs-commercial/`. The commercial files on disk: "affection", "snowfall", "Monday Loop", Tomppabeats "Far Away" (in place of the rest of *Harbor*), "aruarian dance", "reflection eternal", "Socially Awkward", "Kickinit Alone", "An Ending (Ascent)", "Dreamtime", "Nocturne", "Sound Asleep" (one 17-minute file) and "Almost Home". Not there yet: softy's *The Breeze*, *Midnight Gazing*, *Floating Dreams*.

Rough tempo estimates from the analysis script (autocorrelation, folded into 52–112 bpm; check by ear before tuning `bpm`): "affection" 84, "snowfall" 83, "Monday Loop" 69, "Far Away" 73, "reflection eternal" 94, "aruarian dance" 99, "Socially Awkward" 91, "Dreamtime" 64, "Nocturne" 64. They fit the mood windows above, except "aruarian dance", as section 3 already says.

One finding changes section 3's sleep row: every Lofi Girl sleep track measured has soft percussion (percussive-to-harmonic ratio about −5 dB, against −27 dB for the Eno track), a strong sub at 30–60 Hz, and almost nothing above 4 kHz. The engine's sleep has no sub and a bright noise bed. PLAN2 step C5 and decision 7 follow from that.

