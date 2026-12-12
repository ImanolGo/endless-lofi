# Research findings, round 2 (11 December 2026)

The evidence behind [PLAN2.md](PLAN2.md). [RESEARCH.md](RESEARCH.md) is the first round (the baseline before PLAN steps S0–S5); this one measures the engine as it is after them, against a larger reference set, and goes deeper into production craft, composition, samples, learned models and the screen.

Claims are marked as before:

- **[M]** measured here (scripts in `tools/analysis/`).
- **[S]** stated in a source that was read.
- **[W]** weak: one source, a search summary, or a source of unknown quality.
- **[I]** inference or a design choice, not sourced. Most parameter values below are [I] starting points built on [S] facts. Tune them by ear.

Each research section ends with what could not be verified. Re-read a licence file before using anything.

## 1. Measurements

### Method [M]

- **Engine:** `render_wav`, 600 s per mood, seeds 1 and 7, sampled kits and instruments loaded, commit `9ad7c0a`.
- **Creative Commons references (27):** 25 Purrple Cat tracks, Kuromaru "'laxin" and "Coffee Jelly" from Wikimedia Commons (CC BY 4.0 / 3.0). Sappheiros "Perspective" and 11 more Purrple Cat tracks are on Commons too but were not fetched (rate limit).
- **Commercial references (13),** the owner's own copies, kept in `listening/refs-commercial/` (gitignored; never commit, never train on): Jinsang "affection", idealism "snowfall", Tomppabeats "Monday Loop" and "Far Away", Nujabes "aruarian dance" and "reflection eternal", Kiefer "Socially Awkward" and "Kickinit Alone"; for sleep, "Dreamtime", "Nocturne", "Sound Asleep" (a 17-minute album file), "Almost Home" and Brian Eno "An Ending (Ascent)". They are 128–256 kbit/s AAC, which removes content above about 16 kHz; nothing below relies on that band alone.
- **Script:** `tools/analysis/deep.py` writes one JSON per file, `tools/analysis/summarize.py` prints group medians. Columns that RESEARCH.md did not have:
  - **Pump:** the harmonic part's level across the beat (16 slices, averaged over all beats): maximum minus minimum, in dB. It shows sidechain and bus-compressor breathing.
  - **Flux:** mean change of the normalised spectrum between frames. Low means the timbre stands still.
  - **Floor:** the 2nd percentile of 46 ms frame levels, relative to the median. A high value means a loud constant noise bed.
  - **Width:** side/mid energy overall, in 200 Hz–2 kHz, and above 2 kHz; and the left/right correlation.
  - **Octave bands** relative to the total, and the slope of the third-octave spectrum from 100 Hz to 5 kHz.
- Tempo and swing estimates from this script are rough and are not used for conclusions.

### Group medians [M]

Median, with the 20th to 80th percentile in brackets where the group has four tracks or more.

| Group (n) | LUFS | Crest dB | Env p95/p50 dB | Pump dB | Perc/harm dB | Flux | Loop corr | Floor dB | Side/mid dB | Width 0.2–2 kHz dB | Width > 2 kHz dB | L/R corr |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Beat references, commercial (8) | −12.5 | 14.1 (11.2..14.8) | 9.5 (7.3..13.7) | 4.0 (2.9..5.7) | −1.4 | 0.053 (0.051..0.061) | 0.47 (0.45..0.78) | −22 | −14 (−29..−13) | −10 (−28..−8) | −15 (−23..−10) | 0.93 |
| Purrple Cat and others, CC (27) | −13.1 | 14.8 (13.9..16.1) | 7.0 (6.2..9.1) | 3.2 (2.2..4.4) | −4.8 | 0.049 (0.044..0.056) | 0.60 (0.56..0.68) | −28 | −10 (−13..−7) | −6 (−9..−3) | −7 (−10..−3) | 0.83 |
| Sleep references, Lofi Girl (4) | −15.7 | 17.1 | 7.1 | 3.5 | −5.3 | 0.041 | 0.50 | −35 | −14 | −6 | −8 | 0.92 |
| Eno, An Ending (1) | −17.9 | 16.5 | 4.5 | 0.4 | −27.2 | 0.046 | 0.24 | −34 | 0 | 0 | 0 | 0.01 |
| engine focus | −15.7 | 15.8 | 7.9 | 1.6 | −1.8 | 0.043 | 0.53 | −23 | −19 | −15 | −12 | 0.98 |
| engine work | −16.2 | 16.2 | 7.6 | 2.0 | −1.6 | 0.040 | 0.53 | −29 | −22 | −17 | −15 | 0.99 |
| engine energize | −16.2 | 16.0 | 7.8 | 2.8 | −4.9 | 0.039 | 0.52 | −41 | −25 | −19 | −16 | 0.99 |
| engine relax | −16.3 | 16.4 | 4.3 | 2.7 | −6.0 | 0.034 | 0.52 | −17 | −15 | −11 | −7 | 0.94 |
| engine sleep | −19.5 | 16.7 | 6.7 | 1.6 | −16.4 | 0.025 | 0.53 | −14 | −9 | −8 | −2 | 0.79 |

Spectrum (octave bands in dB relative to the total):

| Group (n) | Slope dB/oct | Centroid Hz | 85% roll-off Hz | 99% roll-off Hz | 31.5 Hz | 63 Hz | 2 kHz | 4 kHz | 8 kHz | 16 kHz |
|---|---|---|---|---|---|---|---|---|---|---|
| Beat references, commercial (8) | −3.2 (−3.9..−2.6) | 254 | 497 | 2425 | −16 | −4 | −20 | −22 | −31 | −44 |
| Purrple Cat and others, CC (27) | −4.2 (−5.6..−3.4) | 241 | 404 | 1362 | −13 | −4 | −21 | −27 | −34 | −46 |
| Sleep references, Lofi Girl (4) | −4.5 | 148 | 248 | 1086 | −9 | −4 | −23 | −29 | −40 | −55 |
| Eno, An Ending (1) | −5.7 | 569 | 915 | 1553 | −50 | −12 | −18 | −42 | −50 | −64 |
| engine focus | −3.3 | 271 | 432 | 2545 | −14 | −5 | −19 | −22 | −30 | −37 |
| engine work | −3.4 | 250 | 392 | 2387 | −12 | −4 | −19 | −22 | −30 | −39 |
| engine energize | −2.9 | 248 | 347 | 3114 | −17 | −3 | −19 | −21 | −25 | −33 |
| engine relax | −3.8 | 246 | 404 | 1896 | −14 | −5 | −20 | −24 | −30 | −33 |
| engine sleep | −3.9 | 347 | 454 | 1993 | −35 | −8 | −21 | −26 | −28 | −28 |

### Readings [M]

What round 1 fixed holds: loudness, crest factor, drum level, punch and loop-likeness are now inside the reference ranges. Six gaps remain.

1. **The engine is nearly mono.** Side/mid is −19 to −25 dB on the moods with drums and the channels correlate at 0.97 to 0.99. The Creative Commons set sits at −10 dB (0.83) and the stereo commercial tracks at −13 to −15 dB (0.90 to 0.94). Three commercial tracks are mono on purpose (Monday Loop, Far Away, Kickinit Alone), so mono is a valid colour for some tracks, not for all of them. Lows are correctly mono (below 200 Hz the engine is at −25 to −44 dB).
2. **There is a shelf of noise and partials above 5 kHz that the references do not have.** The 16 kHz octave is 7 to 13 dB above the references on focus, work and energize, and 27 dB above the sleep references on sleep. The spectrograms show two causes: a white, full-band noise bed (tape hiss and rain are added after the master low-pass), and key and lead partials that run as straight lines to 8–10 kHz. In "affection" the keys stop near 1.5 kHz and only the drums and crackle reach higher; in "Dreamtime" the keys stop under 1 kHz.
3. **The noise bed is too loud on relax and sleep.** The quietest moments are only 14 to 17 dB below the median level (references: 22 to 35 dB). On sleep the bed is the brightest thing in the mix.
4. **Little breathing.** The harmonic part moves 1.6 to 2.8 dB across the beat; the references move 3 to 5.7 dB. The kick ducks the keys, but nothing compresses the whole beat together, and the noise sits outside the compressor, so nothing swells between hits.
   *Correction (T0) [M]:* the engine's numbers in this column are too low. `deep.py` fits one tempo to a whole file, and a 600 s engine render holds about four tracks at different tempos, so its beat grid smears; on the first track alone (work, seed 1, 80 bpm) it reads 4.4 dB instead of 0.9. Even on one track the script's value moves by about 2 dB with where its tracked grid lands (2.3 dB on the exact grid for the same track). `cargo xtask audit` now measures pump the same way (median-filter separation of the mix, 23 ms envelope, 16 slices) but on the engine's own beat clock, per track (each groove puts its kicks in its own places in the beat, so one profile over several tracks flattens out), averaged over the tracks: 2.5 to 3.0 dB on the moods with drums over 600 s (seed 1), with work, energize and relax already inside their bands. Treat the pump bands of PLAN2.md as approximate, about ±1 dB. The other new columns agree with `deep.py` to the decimal on the same renders (flux over the same first 200 s).
5. **The timbre stands still.** Flux is 0.034 to 0.043 against 0.049 to 0.053 (sleep 0.025 against 0.041). On the spectrogram each note is a set of fixed horizontal lines: no chorus or tremolo movement, no pitch wobble visible, the same brightness on every note.
6. **Sleep is the wrong shape.** The sleep references are dark and deep: centroid about 150 Hz, 85% of the energy below 250 Hz, a strong 30–60 Hz sub (31.5 Hz octave at −9 dB) and almost nothing above 4 kHz. The engine's sleep has a centroid of 347 Hz, no sub at all (−35 dB) and the bright noise shelf. Eno's track is a different model (no bass, fully decorrelated stereo, no transients) and is closer to what the engine attempts, but it is 22 dB quieter than the engine at 8 kHz.

Smaller points: the 2–5 kHz band is 2 to 5 dB hotter than the Creative Commons set on focus and relax (close to the commercial beat references, so it is a tuning matter per mood); relax has little punch (4.3 dB against 7); onset density is about 25% under the references.

### Variety over 90 minutes [M]

`render_wav <mood> 5400 … 3` (34 to 39 tracks per mood), counted from the printed timeline:

- **Form:** every track is intro → groove → hook → breakdown → return → outro. The only variation is a B section on 13 to 32% of tracks (never on sleep).
- **Keys:** vibraphone plays the keys on 31% of focus and work tracks, 34% of relax and 41% of sleep. Organ and muted guitar take another 36 to 46% of focus and work, and 59% of energize.
- **Lead:** bells lead 26% of focus and work tracks. Sleep has three lead instruments (vibraphone, harp, flute) and one bass (sub).
- **Pad:** two presets in total; energize always uses the same one.
- **Bass:** four sounds.
- **Progressions:** 28 distinct in focus, 24 in relax, 16 in work, 13 in energize, 8 in sleep.
- **Hook form:** five forms, reasonably spread.

### Code facts that explain the measurements

- `engine.rs:next_frame`: vinyl and ambience are added after the master low-pass and the compressor, at a fixed 0.7, unfiltered. That is the noise shelf, and why nothing pumps.
- Stereo comes only from static per-note pans of at most ±0.3 and the reverb. There is no chorus, no stereo tremolo and no widening anywhere.
- `chords`, `melody`, `counter`: velocities are constants (0.32 for a chord, 0.38 for the hook, 0.26 for the answer) with ±0.06 of white noise. Timing is the grid plus white jitter of ±1.5 to ±5 ms. `strum` always rolls low to high, 4 to 14 ms per note.
- `song.rs`: one form.
- `melody`: the hook repeats verbatim except for the ending; no development over the track.

## 2. Production and DSP

### Tape

- [S] CHOWTape models hysteresis with the Jiles-Atherton equations at 16× oversampling, too expensive for a phone or a worklet. Its chain is the useful part: input filters → pre-emphasis → compression → hysteresis → de-emphasis → degrade → wow and flutter → playback loss. https://ccrma.stanford.edu/~jatin/420/tape/TapeModel_DAFx.pdf (code GPL: read, do not copy)
- [S] Playback loss depends on tape speed: cassette speed loses highs eight times sooner than 15 ips. Head bump is about +1 dB at 63 Hz at 7.5 ips (https://iasa-web.org/node/484).
- [S] Goodhertz's format targets: cassette 24 Hz–10 kHz ±3 dB, SNR −61 dBA, strong third harmonic in the lows; 7.5 ips reel 18 Hz–13 kHz. Wow defaults: 0.55 Hz, random rate 1 Hz. https://goodhertz.com/wow-ctrl/manual/?v=3.7
- [S] Wow and flutter split near 4–6 Hz; 4 Hz wobble is the most objectionable. Good cassette decks measure 0.08% weighted, average ones 0.2% or more (https://en.wikipedia.org/wiki/Wow_and_flutter_measurement).
- [S] Azimuth error is a small time offset between the channels and is heard as widening (ChowTape manual).
- [S] RC-20's "Magnetic" module is volume-only: slow wear wobble, faster flutter, random dropouts. Its noise module can follow the input level. https://assets.xlnaudio.com/documents/rc-20-retro-color_manual.pdf
- [I] **Cheapest chain with most of the character:** high-shelf pre-emphasis (+4 to 6 dB above 3 kHz) → asymmetric soft clip → the matching de-emphasis → head bump (peaking +1.5 to 3 dB, Q 1, 60–100 Hz, with a 30 Hz high-pass) → low-pass at 10 kHz (cassette) or 13 kHz (reel) → wow and flutter → azimuth (0 to 100 µs on one channel, drifting) → hiss that follows the level. The emphasis pair is what compresses the highs more than the lows.

### Vinyl

- [S] Cutters centre everything below 100–150 Hz (https://www.izotope.com/en/learn/mastering-for-vinyl-tips-for-digital-mastering-engineers). Already done here.
- [S] Rotation gives wow once per turn: 0.556 Hz at 33⅓ rpm. iZotope Vinyl locks dust and scratches to the rotation, and models wear as level-dependent high loss plus distortion.
- [W] Naive random clicks sound unreal (https://arxiv.org/abs/2206.06259, from a summary). [I] Three layers: dense dust (20 to 100 per second, heavy-tailed amplitudes), sparse pops (0.2 to 2 per second, 1 to 3 ms), one or two scratches that return every 1.8 s. Excite a 1–3 kHz resonator, and put the crackle through the RIAA playback curve.
- [I] Inner-groove wear: over each track, let the low-pass drift down about 1 kHz and the drive rise a little.

### The SP-303 pump

- [S] The SP-303's Vinyl Sim is a compressor, noise and wow in one effect; much of *Donuts* and *Madvillainy* went through it (https://en.wikipedia.org/wiki/Boss_SP-303; SP-404MK2 reference manual).
- [W] No measured time constants exist. One open approximation, untested against hardware: peak detector, 8:1, 6 dB knee, attack 0.2 to 15 ms, release 120 ms stretching to 360 ms, +3 dB at 1.4 kHz, low-passes at 9 and 6.5 kHz (https://github.com/Frogspasm/SP303-Compressor).
- [I] **Recipe:** drums, bass, keys and the noise through one compressor: 6 to 10 dB of reduction on kicks, attack 5 to 15 ms so the transient passes, release 120 to 300 ms so it recovers just before the next hit. The crackle swelling between hits is the tell, so the noise must be inside the compressed path.
- [S] Parallel drum compression: 8:1, 1 ms attack, blended under the dry drums (https://waves.com/top-tips-for-producing-better-lofi-hip-hop-beats). The same article: gate or envelope-follow a noise track from the drums, so hiss blooms on each hit.

### Tone

- [S] Pestana, Ma & Reiss (AES 135) fitted spectrum slopes by genre: hip-hop and electronic keep the most low end, jazz the least (https://joshreiss.github.io/documents/2013/Pestana%20Ma%20Reiss%20-%20AES135.pdf). No published measurements of Lofi Girl or Chillhop masters were found; section 1 is the only data.
- [S] A phone speaker is usable from about 500 Hz to 10 kHz; add harmonics to the bass instead of boosting below 80 Hz (https://www.sonarworks.com/blog/learn/make-your-mix-sound-great-on-small-speakers). [I] Band-pass the bass at 60–150 Hz, saturate, band-pass the result at 150–600 Hz, mix it in at −12 dB.
- [S] AES TD1004 recommends −16 to −20 LUFS for streaming; the engine's −16 stands.
- [S] "Sampled from a record": high-pass 400–500 Hz and low-pass 3–3.5 kHz at 24 dB/octave as the intro "phone" filter (Waves article). [I] For sample feel, mono the part, resample it 1 to 3 semitones, and compress the stem as one.

### Modulation and space

- [W] Juno-60 chorus: mode I about 0.5 Hz, mode II about 0.83 Hz, left and right modulated in opposite phase, delay range 0.64 to 12.8 ms (https://roberttylman.github.io/portfolio-site/tillysynth-chorus/index.html). [I] One delay line, two taps at 3.5 ms ± 1.5 to 2 ms with inverted LFO phase, an 8–10 kHz low-pass on the wet path.
- [S] The Rhodes Suitcase vibrato became left/right panning in 1969; phasers (Phase 90, Small Stone) were the ballad sound and need compression after them (https://www.fenderrhodes.com/history/effects.html). MDA ePiano does the pan tremolo with a quadrature oscillator. [I] Rounded triangle at 2 to 5 Hz, depth 20 to 50%, sometimes synced to eighths or triplets; phaser as 4 one-pole all-passes swept 300 Hz–2 kHz at 0.2 to 0.5 Hz.
- [S] Leslie: chorale about 0.8 Hz, tremolo 5.7 to 6.8 Hz (https://en.wikipedia.org/wiki/Leslie_speaker).
- [S] Dattorro's plate: pre-delay, a bandwidth low-pass, four input all-passes (0.75, 0.75, 0.625, 0.625), then a figure-eight tank whose halves each hold a modulated all-pass, a delay, a damping low-pass, an all-pass and a delay. About twelve delay lines, and much smoother than Freeverb at similar cost. https://ccrma.stanford.edu/~dattorro/EffectDesignPart1.pdf
- [S] A feedback delay network for long tails: 8 channels, four diffusion steps with a Hadamard mix, a Householder feedback loop with 100–200 ms delays, a shelf in the loop so highs die twice as fast (https://signalsmith-audio.co.uk/writing/2021/lets-write-a-reverb/).
- [S] The RE-201 Space Echo filters only the echo path. [I] Tape echo: in the loop, high-pass 200–300 Hz, low-pass 2.5–4 kHz, a soft clip and a little wow, so each repeat is darker and thinner.

### Drums

- [S] MDA's overdrive is one-sided (`x -= drive·x·x` on positive samples), which adds even harmonics; tanh is symmetric and polite (https://github.com/hollance/mda-plugins-juce, MIT).
- [I] Transient shaping: gain = 1 + a × (fast envelope − slow envelope), 1 ms and 30 ms followers; a negative `a` softens hats.
- [I] Pitching a sample down by resampling lowers its bandwidth and lengthens it; that is the sound, so pitch by resampling.
- [I] With an upright or round bass, let the bass own 40–100 Hz and seat the kick's weight at 90–120 Hz; with a sub bass, the reverse.
- [I] Hat low-pass mapped to velocity (6 kHz soft to 11 kHz hard); a short band-passed room (0.2 to 0.4 s) on the snare.

### Synthesis

- [S] MDA ePiano is sample playback (11 roots × 3 layers), not a model. Physical Rhodes models are hammer → tine → nonlinear pickup → filter; the pickup's offset from the tine sets the timbre (Falaize & Hélie, https://afalaize.github.io/posts/rhodes). [I] Cheap version: two or three decaying sine modes (fundamental, an inharmonic tine partial, a 20 ms hammer tink) → a static pickup curve `f(x + offset)` → differentiate → one-pole low-pass. Velocity scales `x`, so the bark comes from the pickup instead of an FM index.
- [S] A Wurlitzer is a reed with an electrostatic pickup (https://en.wikipedia.org/wiki/Wurlitzer_electronic_piano). [I] The same sketch with `1/(1 − a·x)`, no differentiator, a faster decay.
- [S] STK's ModalBar: four resonators per voice. Marimba ratios 1, 3.99, 10.65 plus a fixed 2443 Hz mode; vibraphone 1, 2.01, 3.9, 14.37 with long decays; stick hardness sets the excitation (https://github.com/thestk/stk, permissive). Kalimba, glockenspiel, celesta and music box are the same engine with other ratio tables (not sourced).
- [S] A Mellotron plays one 7 to 8 s tape strip per key, with the attack, no loop, and each note with its own wow (https://en.wikipedia.org/wiki/Mellotron). [I] Fake it with any sustained voice: per-note wow, band-limit 150 Hz–6 kHz, hiss gated by the note, a forced fade at 8 s.
- [S] Paulstretch: FFT a window, keep magnitudes, randomise phases, overlap-add (https://hypermammut.sourceforge.net/paulstretch/; GPL, the algorithm is trivial to rewrite). [I] Pre-render a few seconds at track start and loop it with a crossfade: a frozen pad made from the track's own chord.
- [S] Vowel formants (male): a 850/1610, o 360/640, u 250/595 Hz (https://en.wikipedia.org/wiki/Formant). [I] A saw plus noise through two or three band-passes, morphing slowly between "oo" and "ah", with chorus.
- [I] Sax and muted trumpet are not convincing without samples.

### Ambience, and listening for hours

- [W] Textures sit 20 to 30 dB under the music (one blog). Section 1 measured 22 to 35 dB.
- [S] Sleep playlists against general music (225,626 tracks): much lower energy and loudness, more acoustic and instrumental; loudness explains the most variance; but three of six clusters, lo-fi among them, were louder and more energetic, so there is no single recipe (https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0278813).
- [S] Loudness and pitch in music fluctuate as 1/f; white fluctuation sounds random and 1/f² dull (Voss & Clarke, https://www.nature.com/articles/258317a0; the pitch result is disputed).
- [S] Fluctuation strength peaks at 4 Hz modulation, roughness covers about 15 to 300 Hz, and hearing is most sensitive at 3–5 kHz. [I] Keep tremolo and flutter energy away from 4 Hz, avoid mid-range partials beating at 20 to 100 Hz, and dip 2.5–4 kHz by 1 to 3 dB when it builds up.

**Not verified:** SP-303 time constants and Dilla's or Madlib's settings; RC-20 and SketchCassette preset values; cassette head-bump frequency, hiss spectrum and dropout depth; vinyl click statistics for LPs; Small Stone and Suitcase rates in Hz; RE-201 filter corners; foley levels; any link between crest factor and listening fatigue. The Juno values are from secondary write-ups. The Falaize and Pfeifle papers' equations and STK's flute were not read.

## 3. Composition and performance

### Development

- [I] **Sentence form** (Caplin, from memory): bars 1–2 the idea, 3–4 the idea again (exact, or moved to fit the chord), 5–6 its first or last half stated twice, 7–8 the leap dropped and a long last note. **Period:** bars 1–4 end open (on 2 or 5), bars 5–8 repeat and close (on 1 or 3).
- [I] **Operators** on a motif of (step, length, scale degree): diatonic sequence (±1 or ±2 scale steps, strong beats snapped to chord tones), rhythmic displacement (±2 steps), one ornament (an upper neighbour or grace note before the longest note), interval expansion by a step, fragment (keep two notes), augmentation (for outros and sleep). Inversion sometimes; retrograde is rarely recognised.
- [S] Reich builds a pattern by "substituting beats for rests" one note at a time, and reduces it the same way (https://en.wikipedia.org/wiki/Drumming_(Reich)). [I] Order the hook's notes by metric weight; reveal one more every two bars in the intro, remove one every two bars in the breakdown.
- [S] Eno's *Music for Airports* runs loops of unequal length (about 23.5, 25.9, 29.9 s), each a single note or a short phrase, so the composite never repeats (https://reverbmachine.com/blog/deconstructing-brian-eno-music-for-airports/). *Reflection* is rules over a sound library.
- [S] GoGo Penguin write in sequencers and re-arrange for an acoustic trio, stacking ostinati (interviews; no transcription found). [I] A piano cell of 3 or 5 notes over 4/4 with an accent on its first note, reset every 8 bars; bass doubling the piano's left hand for four bars as an event; one layer added per 8 bars.
- [S] Nujabes's "Aruarian Dance" loops one Laurindo Almeida phrase: ii9–V13 twice, then a faster turnaround; its melody is mostly stepwise eighths, 96% diatonic, 89% chord tones (https://www.hooktheory.com/theorytab/view/nujabes/aruarian-dance).
- [S] Liking is an inverted U over surprise and over uncertainty; when uncertainty is high, listeners prefer predictable events (Gold et al. 2019, https://pmc.ncbi.nlm.nih.gov/articles/PMC6867811). Medium syncopation maximises pleasure and the wish to move (Witek et al. 2014, https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0094446).
- [I] **Budget:** one operator per 4-bar pass on at most a quarter of the notes; keep the rhythm in three of four statements (rhythm carries a motif's identity more than pitch); return to the exact original every third or fourth pass; never vary harmony and hook in the same pass.

### Hooks

- [I] Chord tones on strong beats, weighted to the 3rd, 7th and 9th; pentatonic from the root or the fifth; a blue note only as a grace or passing note, about once in four bars.
- [S] The step back after a leap is largely regression to the mean (von Hippel & Huron). [I] About 70% steps or repeats, at most one leap of a fourth or more per bar, then move toward the motif's median; range within a ninth; peak in the middle half or an overall fall.
- [I] Start off the beat about 60% of the time; anticipate the bar line on about 30% of endings; last note at least two beats; at least 40% of the bar silent. Questions end on 2, 5 or 7; answers on 1, 3 or the 9th.
- [I] On the return only: a third or sixth below at −0.15 velocity, or an octave above on another instrument at −0.25.
- [I] Chop effects: a stutter (first note two or three times at sixteenths, each 0.8× as loud), a one-beat reverse swell into the downbeat, a 30 to 50 cent scoop on long notes, and the half-bar slices of the hook replayed 1-3-2-4 in the B section.

### Harmony

- [S][W] Neo-soul voicings add the 2nd and 4th to minor sevenths and the 2nd and 6th to major sevenths, stack fourths, leave out thirds, and slide into a chord from a semitone away (https://pianowithjonny.com/piano-lessons/4-steps-to-play-neo-soul-chords-on-piano/).
- [I] Side-slip: the next chord's voicing a semitone off for the last eighth of the bar, at 0.7× velocity, on about 15% of changes. Line cliché: over a static minor chord an inner voice falls 8–7–♭7–6, a step per bar. Pedal: hold the tonic or dominant in the bass through the first half of the breakdown.
- [S] The royal road, IVmaj7–V7–iii7–vi7, and its variants (https://en.wikipedia.org/wiki/Royal_road_progression). Common lo-fi loops avoid the tonic: IVmaj7–iii7–vi7 (https://blog.native-instruments.com/lo-fi-chord-progressions/).
- [W] "An Ending (Ascent)" is listed as I, IV and V only, at 50 bpm: plain triads with slow attacks are enough for sleep.
- [I] On the last full pass, reharmonise one chord, and return to the original for the outro.
- [S] Compatible keys for consecutive tracks: the same key, a fifth up or down, or the relative major or minor (https://mixedinkey.com/Book/How-To-Use-Harmonic-Mixing-2).

### Counter-voices

- [I] A checkable filter for the answer against the hook: consonant on beats 1 and 3 (3rd, 6th, 10th, octave, 5th); no consecutive fifths or octaves; at least half the motion contrary or oblique; at most a quarter of the onsets together; no crossing; dissonance only on weak steps, resolved by step.
- [I] Ready-made lines: the guide-tone line (on each chord the 3rd or 7th nearest the last note, in half or whole notes); the pad's top note moving only by step; the bass a tenth under the hook's long notes for a bar in eight.
- [I] A 3-bar texture loop against the 4-bar harmony makes a 12-bar composite. At most two melodic foreground voices at once.

### Sounding played

- [S] Pianists sound the melody 20 to 30 ms before the rest of a chord, largely because they strike it harder; all 22 pianists measured played the melody loudest (Goebl 2001, https://iwk.mdw.ac.at/goebl/papers/Goebl_JASA2001_melodyLead.pdf).
- [S] The KTH performance rules: shorter notes shorter and softer, higher notes louder, non-chord tones emphasised, a phrase arch (slow and soft at the edges), final lengthening, micropauses at leaps, a final ritard (https://www.speech.kth.se/music/publications/thesisaf/sammfa2nd.htm).
- [S] Jazz soloists play behind the beat on downbeats and with the drummer on off-beats, with a lower swing ratio than the ride cymbal (Friberg & Sundström, https://www.speech.kth.se/music/performance/Texts/ensemble_swing.htm).
- [S] Listeners prefer timing deviations with long-range (1/f) correlation over white jitter; human offsets are about 10 to 20 ms (Hennig et al. 2011, https://dx.doi.org/10.1371/journal.pone.0026457; a later paper disputes the interpretation). Cheap 1/f noise: Voss-McCartney, a few random rows where step n re-rolls only the row given by the trailing zeros of n (https://www.dsprelated.com/showarticle/908.php).
- [I] **Numbers to start from:** chord top note 1.25 to 1.35× the inner voices and 15 to 25 ms early, inner voices ±5 to 10 ms, bass note 1.1×; rolls of 10 to 25 ms per note at phrase starts, down-strokes and up-strokes for guitars; phrase arch of ±0.08 velocity peaking at 60%, last note −0.1 and 30 to 40 ms late, +0.03 per four semitones of height; hook on-beat notes 15 to 35 ms late, off-beats with the hats; timing drift of 6 to 10 ms from 1/f noise, 60% shared by the band and 40% per instrument, plus 2 to 3 ms of white jitter; tempo drift ±1.5% per track; bass notes 80 to 90% of the beat, a ghost note before beat 3 on 15% of bars, a slide into one note in eight; vibrato after 250 to 400 ms on notes over 600 ms; per-note cutoff ±5% and detune ±3 cents.

### Staying fresh over hours

- [S] Magenta's Lo-Fi Player swaps instruments and ambience per layer and keeps the structure simple so the result always makes sense (https://magenta.tensorflow.org/lofi-player).
- [I] A session state (energy, brightness, tape age, reverb size, swing, density) that drifts over 20 to 45 minutes; each track draws its parameters near the current state. Energy as in a DJ set: three or four tracks rising, one reset.
- [I] No-repeat memory: progression 8 tracks, hook rhythm 6, groove 4, form 3, lead instrument 2, key 2.
- [I] Markov chains, grammars and L-systems are for choosing among written options (which operator, which form), never for writing notes: first-order melodies wander and have no phrases.

**Not verified:** no transcriptions were found for Jinsang, idealism, Tomppabeats, Kiefer, Purrple Cat or the Lofi Girl sleep releases. Caplin, Glass, Riley, Frahm, Portico Quartet, EST, Hania Rani, Boards of Canada, Tycho, Todd and Repp are from memory. The KTH magnitudes, Hennig's exact figures and the soloist delay in ms were not retrievable. Guitar inter-string delays, vibrato onset and pedal timing have no primary source here.

## 4. Samples, compression and learned generation

### Samples (licence quoted from the source page) [S]

| Need | Source | Licence | Size | Verdict |
|---|---|---|---|---|
| Rhodes | tim.kahn, "C_S Fender Rhodes Mark II" (Mark II 73 Stage, direct), Freesound pack 3957 | CC BY 4.0 | about 1 MB and 12 s per note, one velocity | **Use**, with credit; check each file. No CC0 Rhodes was found |
| A second e-piano | Greg Sullivan E-Pianos: the Pianet T | CC BY 3.0 | in the 21.5 MB set already downloaded | Use |
| Jazz guitar | FreePats FSBS Electric Guitar Clean #2 (Jazz) | CC0 | 2.4 MiB small set | Use |
| Jazz guitar | Karoryfer Black and Green Guitars, Shinyguitar | CC0 | 350–500 MB | Use (trim hard) |
| Electric bass, fingered | FreePats Bass Guitar YR | CC0 | 3.1 MiB | Use |
| Electric bass | Karoryfer Swagbass, Growlybass | CC0 | 138–160 MB | Use |
| Electric bass | Karoryfer Fashionbass (Jazz-bass type), Black And Blue Basses (5-string), Pastabass (Bass VI) | CC0 (SFZ Instruments list: https://sfzinstruments.github.io/basses) | not measured | Check articulations, then use |
| Kalimba | FreePats Kalimba; VCSL kalimbas and mbiras | CC0 | 10 MiB | Use |
| Glockenspiel, marimba, harps | VCSL | CC0 | 16–79 MB | Use |
| Tenor sax | VCSL; FreePats Tenor Sax (4.7 MiB) | CC0 | | Use, as a rare lead |
| Flute, clarinet, muted trumpet, string sections, pizzicato bass | VSCO-2 Community Edition | CC0 (repository label; licence text not read) | 2.3 GB in all | Use after reading the licence |
| Sax (four sizes) | MTG Solo Sax | CC BY 4.0 | 110 MB | Use, with credit |
| Lo-fi kit | Karoryfer Gogodze Phu Vol II ("from lo-fi to hi-fi") | CC0 | 133 MB | **Use** |
| Jazz kit, side stick, congas, bongos | Virtuosity Drums | CC0 | | Use |
| Snaps and claps | SFZ Instruments body percussion | CC0 | | Use |
| Shakers, tambourines, congas, cabasa | VCSL percussion | CC0 | small | Use (the shaker lane has no sample yet) |
| Brushes | Karoryfer Swirly (in use) | CC0 | | The only CC0 brush kit found |
| Steel-string guitar | FreePats | GPL-3 with an exception | | Reject |
| jRhodes3, AVL Drumkits, Salamander Drumkit, Sonniss, Free To Use Sounds | | NC, share-alike or no redistribution | | Reject |
| Mellotron (Sforzatron), SM Drums, Philharmonia | | no licence stated or unverified | | Reject until proven |

Not found under a clean licence: celesta, music box, flugelhorn, a true felt piano, steel-string guitar, Mellotron. Synthesize the first two (modal).

"CC0" breakbeat loops on Freesound include obvious lifts from records; an uploader's tag cannot clear those. Make breaks from our own kits and the Groove MIDI data.

Textures on Freesound, CC0, pages read: café ambience 732984 (28 min), vinyl crackle 637931 (1:14), rain loop 584945 (1:12), fireplace 549208 (0:28). Candidates not yet opened: rain 833924, 671409, 767061; vinyl dust 222685, needle drops 688617 and 708198; fire 770108; crickets 579572, 425425; ocean at night 476886, 698108; train interior 341208, 347425; tape hiss 748056. Check each page.

### Compression [S]

- **QOA** ("Quite OK Audio"): a fixed 3.2 bits per sample, so exactly 5× smaller than 16-bit PCM; integer-only decoding with a 4-tap predictor; the spec is CC0 and the reference decoder about 400 lines of MIT C; `qoaudio` is a MIT/Apache Rust crate with no dependencies (the `qoa` crate is AGPL: avoid). Its known weakness is added noise on some material, audible on headphones at high volume. https://qoaformat.org
- Ogg Vorbis through `lewton` is 8 to 12× but smears transients and brings a larger decoder; right only for long ambience beds, and outside the core.
- [I] A hand-written QOA decoder (about 100 lines) in `endless-lofi-assets` keeps that crate dependency-free and lets the sample budget grow five times inside the same download. A/B quiet piano tails before committing.

### Learned generation, ranked for this project

1. **Sound-matched preset tables (do).** Fit the parameters of the existing FM and modal voices to recordings (NSynth, CC BY 4.0, 305,979 notes; our CC0 samples) with CMA-ES or gradients, on the CPU, and ship the result as a table of presets. No runtime cost; every track can get a plausible new timbre. `fcaspe/ddx7` (differentiable FM, Apache-2.0) is the reference to read. Realism is capped by the synth.
2. **A DDSP-style timbre model, or learned wavetables (prototype).** A 50k to 250k-parameter network at a 50–100 Hz control rate driving a harmonic-plus-noise synth; the cost is the oscillator bank. Neural Waveshaping reports real time on a CPU with 260k parameters; Shan et al. need "as little as 10 to 20 wavetables". Trains from minutes of audio on a small GPU. Good for monophonic leads (sax, flute, trumpet, strings), poor for piano attacks. Data: NSynth, TinySOL and GuitarSet (CC BY 4.0), VSCO-2 CE and VCSL (CC0). `magenta/ddsp` and `acids-ircam/ddsp_pytorch` are Apache-2.0.
3. **A groove and fill model on Groove MIDI (prototype, later).** GrooVAE-size, run once per bar.
4. **A VAE over drum hits, decoded at track start (prototype, with modest expectations).** Feasible: a convolutional decoder of 0.5 to 2 M parameters, an estimated 50 to 300 ms per hit in WebAssembly [I], so decoded before a track, never per sample. But waveform VAEs come out dull on hats and snares; a VAE over a *parametric* drum (noise-band envelopes plus a few decaying modes) is the better target, and layering and morphing the CC0 hits we have may give most of the gain. Data: our kits (a few thousand hits); the Freesound One-Shot Percussive set has per-file licences and must be filtered. DrumGAN and CRASH have no licence. Tiny Audio Diffusion's code is MIT but its weights came from restricted samples.
5. **Offline generation with big models (textures only).** Stable Audio Open Small and Stable Audio 3 Small (Community License, revocable; outputs yours), ACE-Step 1.5 (MIT; says it fits in 4 GB), Magenta RealTime 2 (weights CC BY 4.0, no claim on outputs). Outputs are usable but are not recordings with clear provenance; for instruments, CC0 multisamples are better. For rain or room-tone variants it is reasonable; record the model, prompt and seed.
6. **Neural tape or amp colour: no.** Feasible (a GRU of 8 to 20 units per sample), but it needs paired recordings of hardware, and hand DSP is cheaper and tunable.
7. **Real-time neural audio in the browser: no.** RAVE and BRAVE are CC BY-NC. Stable Audio 3 Small in the browser is 683 MB and wants a 16 GB machine.

**Not verified:** all inference timings are estimates; VSCO-2 CE's licence text; SM Drums' public-domain claim; whether the Rhodes pack covers all 73 keys; most Freesound candidates.

## 5. The screen

### What the loved examples do

- [S] **Lofi Girl:** one fixed composition, a warm room and a cool window, three or four tiny loops, a character who never looks at the viewer; the sky follows the time of day. One small change in the scene (a blinking light in a far window, April 2023) became news. Its first image was Ghibli footage and YouTube took the stream down for it (https://en.wikipedia.org/wiki/Lofi_Girl): stay well clear of a lookalike.
- [S] **Roku City:** a looping night city in two hues (magenta and blue), a foreground street, water, silhouettes behind; loved for its easter eggs (https://en.wikipedia.org/wiki/Roku_City). How it is built is not documented.
- [S] **1041uuu:** about 32 colours; loops whose lengths share no factor (multiples of 3 frames next to multiples of 4), so the whole never visibly repeats; a low frame rate; often the background moves and the character is still (https://www.pixivision.net/en/a/2686).
- [S] **Spirit City: Lofi Sessions** and [W] **Chill Corner:** ambience controls that change the picture and the sound together (rain, fireplace, weather), a companion, a timer.
- [W] lofi.cafe: keyboard shortcuts for everything; stations paired with pictures.

### Techniques

- [S] Pixel art on the web: a small canvas stretched with `image-rendering: pixelated`; a non-integer device pixel ratio gives uneven pixels, so scale by a whole number of device pixels and letterbox (https://developer.mozilla.org/en-US/docs/Games/Techniques/Crisp_pixel_art_look).
- [S] Only `transform` and `opacity` animate without layout and paint (https://web.dev/articles/animations-guide).
- [S] **Palette cycling** (Mark Ferrari; Joe Huckaby's Canvas Cycle, engine MIT, artwork not free): pixels hold palette indices and the animation rotates palette entries, so water, rain, neon, fire and aurora cost a few colour changes per frame (https://github.com/jhuckaby/canvascycle). With an indexed picture, day-to-night is a second palette.
- [S] `requestAnimationFrame` runs at the display rate and stops in background tabs. [I] Accumulate time and draw at 10 to 12 frames per second, only when something changed.
- [S] Android: `WebView.onPause()` pauses animations best-effort; `pauseTimers()` stops timers in every WebView, which would also stop a page that drives audio.
- [I] Parallax: each layer a strip that tiles, offset = scroll × factor (sky 0, far 0.1, mid 0.3, near 0.6, front 1.0), rounded to whole art pixels.
- [I] Procedural pieces from a seed: skylines as a random walk of widths and heights, mountains by midpoint displacement, palms from a curve and seeded fronds, a moon phase from the date, sky bands with Bayer dithering, rain as 40 to 80 streaks at two depths.

### Assets and fonts [S]

- Fonts: m5x7 and monogram are CC0; Pixelify Sans, Silkscreen and Press Start 2P are OFL.
- Palettes: PICO-8's is CC0. Sweetie 16, Endesga 32 and AAP-64 carry no licence statement. Generated palettes (a ramp per mood, shadows shifted toward blue, highlights toward yellow) fit the seed idea better.
- CC0 art (Kenney; OpenGameArt parallax packs) will clash with code-drawn art: use it as reference.
- AI-generated art cannot be meaningfully licensed (no author) and is rarely true pixel art. Use it for mood boards at most.

### Icons [S]

- Maskable icons keep their content inside the central 80% circle and ship separately from the plain icon (https://web.dev/articles/maskable-icon). Android adaptive icons are 108 dp layers with a 66 dp safe zone, and a monochrome layer for themed icons.
- [I] Headphones, vinyl discs, plain cassettes and a girl at a desk are worn out. A loop of tape as an infinity sign says both words of the name. Done in this round: `tools/icon.py`.

**Not verified:** Roku City's implementation; lofi.co's features (closed in 2024); whether `visibilitychange` fires reliably in a WebView; any power measurements.
