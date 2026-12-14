# Plan, round 2: from correct to captivating

Written 2026-12-11, after [PLAN.md](PLAN.md)'s sound steps S0–S5 were done. It is addressed to an agent (or person) who will implement it one PR at a time. Read `AGENTS.md` first: its hard rules and its workflow apply to every step here. The evidence (measurements against 40 reference tracks, a 90-minute variety count, and four research passes) is in [RESEARCH2.md](RESEARCH2.md); this document only says what to do about it.

Where this plan and PLAN.md disagree, this one wins for anything after S5. PLAN.md stays as the record of round 1.

> **Closed 2026-12-14.** Every step is done or deliberately dropped (section 6). V2, the session shape, moves to [PLAN3.md](PLAN3.md), which now wins for everything after this round. This document stays as the record of round 2.

## 1. What the project is for

endless-lofi should be something you put on and forget for hours: lo-fi hip hop for focus, work, energy, relaxing and sleep, composed on the device, never the same twice, and good enough that nobody asks whether a machine wrote it. Round 1 made it *correct*: the levels, the drums, the loop and the arrangement now measure like the genre. The owner's verdict after it: it still sounds like MIDI, procedural, and the same every time. Round 2 is about that. The aim is music that sounds played and recorded, that holds a listener without asking for attention, that keeps changing over an hour, and a screen worth leaving open.

## 2. Diagnosis

Measured on 600 s of each mood (seeds 1 and 7) against 27 Creative Commons and 13 commercial reference tracks. Full tables: [RESEARCH2.md](RESEARCH2.md#1-measurements).

| What | Engine | References | Reading |
|---|---|---|---|
| Stereo width (side/mid; L/R correlation) | −19 to −25 dB; 0.97–0.99 | −10 to −14 dB; 0.83–0.93 | Nearly mono |
| 16 kHz octave, moods with drums | −33 to −39 dB | −44 to −46 dB | A noise and partial shelf above 5 kHz |
| 16 kHz octave, sleep | −28 dB | −55 dB | Hiss is the brightest thing in sleep |
| Noise floor under the median level, relax and sleep | 14 to 17 dB | 22 to 35 dB | Textures too loud |
| Pump (harmonic level across the beat) | 1.6 to 2.8 dB | 3 to 5.7 dB | The beat does not breathe |
| Spectral flux | 0.034 to 0.043 (sleep 0.025) | 0.049 to 0.053 (sleep 0.041) | Timbre stands still |
| Sleep: centroid; 31.5 Hz octave | 347 Hz; −35 dB | 148 Hz; −9 dB | Sleep should be dark and deep |
| Song forms in 90 minutes | 1 (plus an optional B) | | Every track has the same shape |
| Most used keys instrument | vibraphone, 31 to 41% of tracks | | The same timbres keep returning |

Causes, in the code:

1. **Mono.** Static pans of at most ±0.3 and the reverb are the only stereo. No chorus, stereo tremolo or widening exists.
2. **Top end.** Vinyl and ambience are added after the master low-pass and the compressor, unfiltered, at a fixed level. Keys and leads are not band-limited per instrument, so their partials run to 8–10 kHz; in the references the keys stop between 1 and 3 kHz and only drums and crackle go higher.
3. **No glue.** The kick ducks the keys, but nothing compresses the beat as one, and the noise sits outside the compressor.
4. **Static timbre.** Every note of an instrument has the same brightness; nothing modulates; wow is a sine.
5. **Typed, not played.** Constant velocities with white noise on them, white timing jitter, chords struck as blocks rolled the same way every time, no phrase shape.
6. **A hook that never develops.** It repeats verbatim for two to three minutes; the answer is written once; nothing builds.
7. **One form, small pools.** One song form; two pads; three sleep leads; the instrument weights favour the same few sounds.
8. **Sleep is a slowed-down beat track without drums,** not its own kind of music.

What is good and stays: loudness, crest factor, drum level and punch, loop-likeness, mono lows, the harmony and voicing engine, the groove templates, the sampler.

## 3. Principles for this round

| Principle | Means |
|---|---|
| **The references set the targets** | Every mix step has a number to reach (section 4). Add the metric to `cargo xtask audit` first, then move it |
| **Dark keys, bright drums** | Band-limit each melodic bus where its instrument lives. Air belongs to hats, crackle and reverb tails |
| **Noise is part of the recording** | Hiss and crackle go *through* the tape and the compressor, are shaped like tape and vinyl noise, and breathe with the drums |
| **Movement everywhere, slowly** | Chorus, tremolo, drift and filter motion, driven by 1/f noise, not sines or white noise, and kept away from 4 Hz |
| **A player, not a sequencer** | Velocity and timing come from rules of performance: voicing a chord, shaping a phrase, leaning back, drifting together as a band |
| **Repeat, then change one thing** | A motif keeps its rhythm and changes one feature per pass. Never vary the harmony and the hook in the same pass |
| **Choose among written things** | Randomness picks forms, operators, instruments and presets from curated sets. It never writes raw notes |
| **A session has a shape** | Tracks follow each other like a DJ set: related keys, a drifting state, no repeats within memory |
| **Learned things ship as tables** | Models are trained offline in `tools/` and reach the core as constants or a tiny hand-written forward pass. No runtime dependency, nothing non-commercial |
| **The picture is generated too** | Scenes come from the seed and react to the music; they cost almost nothing when nothing moves |

## 4. Targets

Add these columns to `cargo xtask audit` in step T0, with the bands below. Bands come from the reference medians and 20th to 80th percentiles; they are starting points, and listening still decides.

| Metric | focus | work | energize | relax | sleep |
|---|---|---|---|---|---|
| Side/mid, dB | −9 to −15 | −9 to −15 | −10 to −16 | −8 to −14 | −4 to −12 |
| L/R correlation | 0.80–0.94 | 0.80–0.94 | 0.82–0.95 | 0.75–0.92 | 0.3–0.85 |
| Side/mid below 200 Hz, dB | ≤ −20 | ≤ −20 | ≤ −20 | ≤ −20 | ≤ −20 |
| Pump, dB (about ±1 dB, see RESEARCH2 reading 4) | 3–5 | 3–5 | 2.5–4.5 | 2.5–4.5 | — |
| Spectral flux | ≥ 0.047 | ≥ 0.047 | ≥ 0.050 | ≥ 0.044 | ≥ 0.036 |
| Noise floor under median, dB | 22–30 | 22–30 | 24–34 | 22–30 | 28–36 |
| 4 kHz octave, dB | −24 to −28 | −22 to −26 | −21 to −25 | −25 to −30 | −30 to −40 |
| 8 kHz octave, dB | ≤ −33 | ≤ −31 | ≤ −29 | ≤ −35 | ≤ −42 |
| 16 kHz octave, dB | ≤ −45 | ≤ −44 | ≤ −42 | ≤ −47 | ≤ −55 |
| 99% roll-off, Hz | ≤ 2000 | ≤ 2400 | ≤ 3000 | ≤ 1500 | ≤ 1200 |
| Centroid, Hz | 200–280 | 200–280 | 220–300 | 170–250 | 140–220 |
| 31.5 Hz octave, dB | −10 to −18 | −10 to −18 | −10 to −18 | −10 to −16 | −8 to −14 |

Unchanged from round 1: −16 LUFS (sleep −20), true peak ≤ −1 dBTP, crest 13 to 17 dB, envelope p95/p50 ≥ 6 dB on moods with drums (raise relax from 4.3), loop correlation ≥ 0.5.

About one track in eight may be deliberately mono and narrow (the "beat tape" colour of Tomppabeats and Kiefer); the width bands are for the average over 600 s.

## 5. The work

Every step that changes the sound follows AGENTS.md rule 6 and the listening workflow: renders before and after (`render_wav`, seed 1, 180 s per mood, in `listening/<topic>/`), the audit before and after, one PR, and **stop until the owner has listened**. Do not stack sound PRs. Recalibrate `MoodParams::level_db` whenever loudness moves. Real-time rules hold: preallocate every delay line and table in constructors. New random choices take their own stream (as the kit and the feel do), so adding one never changes what is composed.

Steps are grouped by kind here; the order to do them in is section 6.

### T. Tools (no sound change)

**T0. Audit and variety report.**
- Port the new metrics from `tools/analysis/deep.py` into `xtask/src/audit.rs`: side/mid overall, in 200 Hz–2 kHz and above 2 kHz; L/R correlation; pump (the mix's harmonic part, separated as deep.py does, on the engine's own beat clock, which is exact); spectral flux; noise floor (2nd percentile of 46 ms frames under the median); octave bands 31.5 Hz to 16 kHz; slope 100 Hz–5 kHz.
- Print each against its band from section 4 and mark what is outside. Extend `xtask/tests/mix.rs` with the bands only as each step lands (a failing target is not a failing test until its step is merged).
- `cargo xtask variety [minutes] [seed]`: play N minutes of each mood without rendering audio if possible (advance the composer only), and print the share of each instrument per role, kits, grooves, progressions, forms, hook forms, keys and tempos, the longest run of any repeated value, and the smallest gap between two identical (progression, groove, lead) triples.
- Record today's numbers in the PR as the round-2 baseline.

### M. Mix and tone

**M1. Dark keys, shaped noise.** The largest measured gap, and mostly filtering.
- Give the keys, lead, counter and pad a low-pass per instrument, per track, in `Inst::patch` (a range per instrument and mood in `mood.rs`): e-pianos and pianos 1.8–3.5 kHz, vibraphone and bells 2.5–4.5 kHz, guitars 2–3.5 kHz, pads 0.9–2 kHz, flute 2.5–4 kHz. 12 dB/octave is enough; a little resonance (Q 0.7 to 1.1) varies per track. The master low-pass stays as the mood's ceiling.
- Move vinyl and ambience before the master low-pass (the compressor comes in M3). Shape them as their sources: tape hiss rolled off above 6–8 kHz with a gentle rise at 2–4 kHz, crackle through a 1–3 kHz resonator, rain band-limited to about 400 Hz–7 kHz, room tone below 500 Hz.
- Lower the texture levels to the floor bands of section 4; sleep's bed drops the most (about 15 dB at the top).
- Velocity to brightness on every melodic voice, sampled ones included: a per-voice one-pole low-pass whose cutoff follows velocity (soft notes an octave darker) and closes a little as the note decays.
- Hats: low-pass by velocity (6 kHz soft, 11 kHz hard).
- **Targets:** the 4, 8 and 16 kHz octave bands, 99% roll-off, the noise floor.
- **Listen for:** darker and warmer, not dull. The drums should now sound brighter than the keys.

**M2. Width.**
- A Juno-style chorus (`fx::Chorus`): one delay line per channel, taps at 3.5 ms ± 1.5–2 ms with the two channels' LFOs in opposite phase, about 0.5 Hz (a second mode near 0.83 Hz), wet path low-passed at 8 kHz. On the pad always; on the keys on a share of tracks per mood.
- Stereo tremolo for e-pianos (`fx::AutoPan` on the keys bus, since it is one instrument): rounded triangle, 2 to 5 Hz or synced to eighths or triplets, depth 20 to 50%, per track. Optionally a 4-stage phaser on a small share of tracks.
- Wider placement: hook and answer on opposite sides (±0.25 to ±0.45, per track), hats and shaker off-centre (±0.15 to ±0.3), a doubled keys part on some tracks (the same notes on a second instrument, 10 to 20 ms apart, panned opposite).
- Reverb: decorrelate left and right properly (M5 replaces it).
- Azimuth drift on the keys bus: 0 to 100 µs between the channels, drifting.
- Keep kick, snare, bass and everything below 150 Hz centred. About one track in eight stays mono on purpose (a per-track flag in the feel stream).
- **Targets:** side/mid, L/R correlation, width per band; side/mid below 200 Hz must not move.
- **Listen for:** on headphones the keys should surround the centre; summed to mono nothing should thin out (check the mono sum's level).

**M3. Glue: one compressor for the whole beat.**
- A "vinyl sim" stage (`fx::Glue`) on the full mix with the noise inside: peak detector, ratio 4:1 to 8:1 with a soft knee, attack 5 to 15 ms, release 120 to 300 ms chosen from the tempo so it recovers just before the next kick, 3 to 6 dB of reduction on kicks (the amount per mood and track), a small bump near 1.4 kHz and a gentle clip after it. Mix it in parallel (50 to 80% wet) so transients keep their crest. Replace or retune the current 2:1 bus compressor; keep the limiter.
- Noise that follows the drums: a part of the hiss and crackle multiplied by an envelope of the drum bus (5 ms attack, 80 to 150 ms release), so each hit blooms.
- Parallel drum crush: the drum bus through 8:1 with 1 ms attack, blended under the dry drums.
- Sleep: no pump; the stage runs as a slow leveller only.
- **Targets:** pump 3 to 5 dB with crest still ≥ 13 dB and envelope p95/p50 ≥ 6 dB.
- **Listen for:** the pad and the crackle lifting between kicks. If it sounds like a dance record, halve it.

**M4. Tape and vinyl, properly.**
- Replace the per-bus `drive` on the music bus with the tape chain: pre-emphasis shelf (+4 to 6 dB above 3 kHz) → asymmetric soft clip (a small bias, DC removed) → the matching de-emphasis → head bump (+1.5 to 3 dB at 60–100 Hz, Q 1) → low-pass at 10 or 13 kHz. Drums keep a harder, one-sided clip before the crunch.
- Wow and flutter from three sources instead of one sine: 0.55 Hz rotation (or 0.5 to 1 Hz), 1/f noise below 3 Hz, a small 6 to 12 Hz component; nothing at 4 Hz. Depth per track ("tape age").
- Wear: slow gain wobble (0.5 to 1.5 dB) and rare short dropouts that also darken, on old-tape tracks only.
- Crackle in three layers (dense dust, sparse pops, one or two scratches that return every 1.8 s), locked to the rotation.
- Inner-groove drift: over each track the low-pass falls by up to 1 kHz and the drive rises a little.
- Track boundaries: sometimes a tape stop (pitch and low-pass ramp down over 0.6 to 1.2 s) and a needle drop with a crackle swell into the next intro.
- A bass harmonics generator for small speakers (band-pass 60–150 Hz → saturate → band-pass 150–600 Hz → mix at about −12 dB).
- **Listen for:** saturation that thickens the low mids without fizz; wow that is felt on long notes and never seasick.

**M5. Space.**
- Replace Freeverb with Dattorro's plate (pre-delay 15 to 40 ms, modulated tank, damping per mood). For sleep and relax pads, an 8-channel feedback delay network with a 3 to 8 s tail and highs that die twice as fast.
- Duck the reverb return 3 to 6 dB under the dry signal.
- A tape echo send for the lead and counter (a dotted eighth or a quarter; feedback path high-passed at 250 Hz, low-passed at 3 kHz, softly clipped), on a share of tracks, and as a throw on the last note before a breakdown.
- A short band-passed room on the snare and rim.
- **Listen for:** tails that are smooth, not metallic; the echo should answer the hook, not fill every gap.

### P. Performance

**P1. Played chords and phrases.** Small code, large effect; do it early.
- Chord voicing by velocity: top note 1.25 to 1.35 × the inner voices and 15 to 25 ms early; bass note 1.1 ×; inner voices spread ±5 to 10 ms. On about 10% of downbeats the lowest note anticipates by 30 to 60 ms.
- Rolls: 10 to 25 ms per note at phrase starts and after rests, tighter elsewhere; guitars alternate down-strokes and up-strokes (up-strokes softer, fewer strings).
- Phrase shape for the hook and the answer: a velocity arch of ±0.08 peaking at 60% of the phrase; the last note 0.1 softer and 30 to 40 ms late; +0.03 per four semitones of height; non-chord tones +0.05; a 15 to 30 ms breath before a leap larger than a fourth.
- Laid back: the hook's on-beat notes 15 to 35 ms late (per track), its off-beats with the hats; the melody swings a little less than the hats.
- Band drift (`rng::Pink`, Voss-McCartney): one shared generator and one per instrument, stepped per eighth note; timing offset = 0.6 × band + 0.4 × own with a deviation of 6 to 10 ms, plus 2 to 3 ms of white jitter; the same for velocity (deviation 0.04). Tempo drifts ±1.5% over a track, and the outro slows to 85–90% over its last two bars.
- Tests: the top note of a chord is its loudest and earliest; drift is correlated between instruments; timing stays centred on the grid over a track.
- **Listen for:** chords that bloom instead of clicking in; a hook that leans back; none of it should read as sloppy.

**P2. Articulation.**
- Lengths: legato melody overlapping 20 to 40 ms; comping stabs 50 to 70% of their value; bass 80 to 90% of the beat, 50% before a rest.
- Bass: a ghost note (velocity 0.2, 40 ms) on the sixteenth before beat 3 on 15% of bars; a slide from a semitone below over 50 to 70 ms into about one note in eight.
- Grace notes 30 to 50 ms before a long hook note at 0.6 × velocity (rare); a scoop of 30 to 50 cents over 40 to 80 ms on some notes longer than a beat.
- Vibrato on sustained voices (flute, leads): after 250 to 400 ms on notes over 600 ms, 5 to 5.5 Hz, ±10 to 15 cents.
- Per-note detune ±3 cents and cutoff ±5% from the pink generators. Release the "pedal" 30 to 60 ms after a chord change, not on it.

### C. Composition

**C1. A hook that develops.**
- Write the hook as before, then plan its passes for the whole track at `new_track`: a list of variants, one per 4-bar pass.
- Operators (in `melody.rs`, each a pure function on the motif, each with a test): diatonic sequence, rhythmic displacement by an eighth, one ornament, interval expansion, fragment, augmentation (outro, sleep). Realize every variant through `melody::realize` so it fits the chords, and reject one that leaves the range or breaks the hook rules of RESEARCH2 section 3.
- Budget: one operator per pass, on at most a quarter of the notes; the rhythm is kept in three of four statements; the exact original returns every third or fourth pass and always in the return section.
- Forms across 8 bars: sentence (idea, idea, half idea twice, liquidation) and period (open ending, closed ending), chosen per track.
- Build and take apart: in the intro reveal the hook one note per two bars, strongest metric position first; in the breakdown remove notes the same way.
- On the return only, sometimes a third or sixth below, or an octave doubling on a second instrument.
- Test: across a track at least three distinct variants play; every variant shares the original's rhythm or its contour; the return plays the original.
- **Listen for:** you should recognise the hook every time, and notice after a minute that it has been changing.

**C2. Counter-voices.**
- A filter for any second voice against the hook: consonant on beats 1 and 3, no consecutive fifths or octaves, at least half the motion contrary or oblique, at most a quarter of onsets together, no crossing, dissonance only on weak steps and resolved by step. Generate candidates and keep the first that passes.
- Three written sources of a second voice, one per track: the answer in the hook's rests (as now, through the filter), a guide-tone line (the 3rd or 7th of each chord, nearest to the last note, in half or whole notes, soft, an octave above the comping), or a line cliché over static harmony (8–7–♭7–6, a step per bar).
- The pad's top note moves only by step or holds, so it reads as a slow melody.
- The bass a tenth under the hook's long notes for one bar in eight.
- Density cap: at most two melodic foreground voices; when a second voice enters, the comping thins to shells.

**C3. Forms.**
- Six to eight form templates in `song.rs`, tagged by mood, instead of one: the current one; a cold open on the hook; no breakdown but a long filtered bridge; two short breakdowns; a build (one layer per 8 bars) with a late hook; an A–B–A with the B progression; a half-time section; a beat-tape form (90 s, one loop, a hard stop).
- Loop lengths 4, 8, and 6 with a 2-bar tag.
- Section devices to draw from: a one-beat drop, a filter close and open, a reverse swell into the downbeat, a tape stop, an echo throw, a pedal bass under the first half of a breakdown, drums that return with a fill or only a kick.

**C4. Harmony colour.**
- Voicing shapes: minor 11 (1 | ♭7 ♭3 5 11, and the stacked-fourths shape), major 9 and 6/9, 13sus as a triad over the root, a cluster with the 2nd beside the 3rd in an inner voice.
- Side-slip on about 15% of changes; planing for a bar under the hook; a backdoor ♭VII7 or a minor iv as the last-bar event, one per pass at most.
- On the last full pass reharmonise one chord (tritone substitute or borrowed iv), and return to the original for the outro. Never in the same pass as a hook variant.
- Add progressions the references use: royal-road variants (IVmaj7–V7–iii7–vi7 and with III7), tonic-avoiding loops (IVmaj7–iii7–vi7), two-chord vamps (ii9–V13 with a faster turnaround every fourth bar, after "Aruarian Dance"), and for sleep plain I–IV–V triads with slow attacks. Raise work, energize and sleep above 20 usable progressions each.
- Mode per mood as a weighting, not a rule: Dorian and major-seventh for focus, Dorian and Mixolydian for work, major with secondary dominants for energize, Lydian and 6/9 for relax, Lydian or pentatonic without a tritone for sleep.

**C5. Sleep as its own music.** Sleep stops being a slow beat track.
- Loops of unequal length, after *Music for Airports*: five to seven voices, each a single note or a phrase of two to four notes from one pentatonic or major-ninth set, with loop lengths in beats that share no factor (17, 19, 23, 29, 31), so the composite does not repeat within a track. Chords change slowly underneath or not at all.
- A real sub: a sine an octave under the root, 35 to 60 Hz, slow attack.
- Slow attacks everywhere (50 to 400 ms), no note louder than its neighbours by more than a little, nothing above 4 kHz but the faintest air.
- Pads from M5's long reverb, I2's frozen and vowel pads.
- **Targets:** the sleep column of section 4. **Listen for:** nothing should ever make you open your eyes.

**C6. Texture layers and chops.**
- A layer with its own length: a 3-bar bell or pluck figure against the 4-bar loop, or a 5-beat cell, on a share of tracks, very soft.
- Ostinato cells for work and energize (after GoGo Penguin): a 3- or 5-note piano cell over 4/4 with an accent on its first note, reset every 8 bars; the bass doubling it for four bars as an event; one layer added per 8 bars.
- Chop effects on the hook, rare: a stutter, a reverse swell, the half-bar slices replayed 1-3-2-4 in the B section.

### B. Bass

The bass has four sounds (round, sub and pluck synths, and the sampled Meatbass upright on a share of tracks) and nine one-bar patterns. In the references it carries much of the groove and the warmth, so it gets a sound step and a line step of its own.

**B1. A better bass sound.**
- A plucked electric bass model in place of the round sine bass where it wins a blind A/B. It is a string and a magnetic pickup, which suits a direct waveguide (Karplus-Strong with low loss and a fractional-delay tuning, as the plucks already have), read at a pickup position that cancels the harmonics with a node there. Add a finger pluck (a soft, low-passed excitation), a little fret and finger noise on the attack, and a slow loss of highs over the note. Variants: fingered (round), picked (brighter attack), and flatwound with a palm mute (short and thumpy, the lo-fi classic).
- A synth bass with a ladder-style low-pass (four one-poles with feedback, saturated) and a filter envelope for energize and work, in place of the pluck bass where it wins.
- Recorded electric basses, one per PR with a blind A/B, through the QOA format of I3: FreePats Bass Guitar YR (Yamaha RBX, clean, CC0) and Karoryfer Fashionbass, Growlybass or Swagbass (Jazz-bass types, CC0). Check each library's articulations first, since fingered is the one wanted. Meatbass stays for the upright.
- Mix: let the bass own 40–100 Hz under a round or upright bass and the kick's weight sit at 90–120 Hz, the reverse with a sub (RESEARCH2). Keep the M4 bass harmonics for small speakers.
- **Listen for:** a bass you can follow on laptop speakers, warm and never boomy; plucks with a finger, not a click.

**B2. Bass lines and grooves.**
- More patterns, from about 9 to about 25, per mood: dead notes (muted, pitchless, velocity 0.15), octave pops, anticipations of the next chord by an eighth, a two-bar shape (call in bar 1, answer in bar 2), and half-time lines for slow tracks.
- Lock to the drums: on a share of tracks the bass rhythm comes from the groove's kick lane (the notes land with the kick, with the root or fifth), or deliberately avoids it (fills the kick's gaps). Today the pattern and the groove are drawn apart.
- A walking-line generator for focus and work instead of a fixed walking pattern: chord tones on beats 1 and 3, scale or chromatic approach notes into the next chord, within a tenth, never the same line twice in a row.
- A bass riff per track: a one- or two-bar figure written like the hook (the motif operators of C1), repeated with small variations, so the bass has an identity of its own on some tracks. On a few work and energize tracks it doubles a keys ostinato (C6).
- Fills at phrase ends (bar 4 or 8): a run up to the next root, an octave drop, or a rest before the downbeat, from the bass's own stream.
- Drum grooves to go with them: review the groove table for kick patterns that leave the bass room, and add a few (a two-step kick, a half-time with a pushed kick) where the audit shows the beat too regular.
- **Targets:** the 63 and 125 Hz octaves of section 4 per mood, and the variety test (no pattern twice in a row). **Listen for:** a bass line you'd hum after the track ends.

### V. Variety over hours

**V1. Pools and memory.**
- Re-weight the instrument pools from the variety report so no instrument holds more than about 20% of a role in a mood. Vibraphone as keys falls from 31–41% to under 20%.
- No-repeat memory in the engine (fixed-size rings): progression 8 tracks, hook rhythm 6, groove 4, form 3, lead instrument 2, key 2. Reject a draw that repeats and draw again from the same stream.
- Per-track sound draws: tape age, reverb size, width (including the mono colour), echo or none, chorus or tremolo or neither, pad preset, the kit's tuning and decay.
- **Target:** in `cargo xtask variety 90`, no identical (progression, groove, lead) triple within 30 tracks, and no instrument above 25% of a role.

**V2. A session with a shape.**
- A session state (energy, brightness, tape age, reverb size, swing, density) driven by slow pink noise with periods of 20 to 45 minutes; each track draws its parameters near the current state.
- Energy as in a DJ set: three or four tracks rising, then a reset track at about −30% density.
- Keys: the next track's key from {same 0.15, relative 0.3, a fifth up 0.2, a fifth down 0.25, parallel 0.1}; tempo within 6% of the last track's unless the mood changes; the intro starts on a chord both keys share.
- Deterministic from the seed and the track number, so a share link still lands on the same music ("save this track" in the roadmap needs the state to be computable for track N without playing the tracks before it).

### I. Instruments and samples

**I1. Modal mallets and a pickup e-piano.**
- A modal voice (four resonators and a short excitation, after STK's ModalBar): marimba, a better vibraphone, kalimba, glockenspiel, celesta and music box as ratio tables, with stick hardness from velocity. Blind A/B the vibraphone against the FM one and the sampled one.
- A pickup e-piano to replace the FM one where it wins the A/B: two or three decaying modes (fundamental, an inharmonic tine partial, a 20 ms hammer tink) through a static pickup curve with an offset, differentiated and low-passed; velocity scales the input, so hard notes bark. The Wurlitzer variant uses a reed curve and a faster decay.

**I2. Pads.**
- A Juno-style pad: saw plus pulse with slow width modulation plus a sub, one low-pass, the M2 chorus. A tape-flute and tape-strings pad after the Mellotron: per-note wow, band-limit 150 Hz–6 kHz, note-gated hiss, a forced fade at 8 s.
- A vowel pad: saw and noise through two or three band-passes morphing between "oo" and "ah".
- A frozen pad for sleep and relax: at track start, smear a few seconds of the track's own chord (phases randomised per FFT frame, overlap-added) into a preallocated buffer and loop it with a crossfade. It needs a small hand-written FFT in the core, run outside `render` (at `new_track`, which must stay inside its time budget: spread the work over blocks as the sample loader does).
- Four to six pad presets per mood instead of two.

**I3. More recordings, in a smaller download.**
- A hand-written QOA decoder in `endless-lofi-assets` (about 100 lines, integer-only, no dependency) and a `LOFIKIT` version that stores QOA frames: five times more audio in the same bytes. A/B quiet piano tails for its noise before switching every instrument.
- Then, one instrument per PR with a blind A/B as in S5: a Rhodes Mark II (tim.kahn on Freesound, CC BY 4.0, credited; one velocity layer, so brightness comes from M1's velocity filter), a jazz guitar (FreePats FSBS Clean #2, CC0), a fingered electric bass (FreePats Bass Guitar YR, CC0), a kalimba (FreePats, CC0), the Pianet T (Greg Sullivan, CC BY 3.0, already downloaded), glockenspiel and marimba (VCSL, CC0) if the modal ones lose their A/B. The FreePats kalimba was skipped: it has eight tines, the highest C♯5, and the hook plays F4–D6, so most of it would be that tine pitched up as far as 13 semitones; the modelled kalimba (I1) stays. The tim.kahn pack turned out to have nothing recorded from F4 to C♯6, where the keys play; the Studio Rhodes LA (CC Sampling+ 1.0, stereo, six layers, the full range) took its place by the owner's decision, the one exception to the licence rules (docs/ASSETS.md).
- Drums: a fourth and fifth kit from Karoryfer Gogodze Phu Vol II (CC0, made to go from lo-fi to hi-fi) and Virtuosity Drums (CC0: side stick, snares off); percussion lanes from VCSL (shaker at last, tambourine, congas, cabasa) and body percussion (snaps, claps).
- A rare lead from recordings: tenor sax or muted trumpet or flute (VCSL, VSCO-2 CE after reading its licence), for one track in ten at most.
- Record every source in `assets/manifest.toml`, `CREDITS.md` and `docs/ASSETS.md` before the PR, as rule 5 says.

**I4. Recorded textures.**
- Replace or layer the synthesized beds with Freesound CC0 recordings (check each page): rain (584945 and others), vinyl crackle (637931), café (732984), fireplace, crickets, ocean at night, train interior, and one-shots (needle drop, page turn, cup). Loop with long crossfades; QOA or Vorbis outside the core; fetched after start on the web.
- New texture kinds become controls (`Texture` grows: café, fire, night, ocean, train), each tied to a scene (U).
- One-shots at random gaps of 8 to 30 s, 12 to 18 dB under the music's peaks. Done in #99 as a page turned and a cup set down every 45–150 s at the room tone's level; the needle drop stays synthesized.
- Rain and vinyl crackle done (#89): two Freesound CC0 recordings (833924, 637931), from their public high-quality previews, cut, filtered, looped with a baked-in crossfade by `cargo xtask assets` (`[[texture]]`) and carried in `keys.lofikit` as two-channel entries that replace `texture:rain` and `texture:crackle`, so the web fetch and the worklet's step-by-step loading take them with the instruments. The core plays each as `fx::Bed` at the level of its texture: rain replaces the synthesized rain, crackle joins the hiss. Loudness is unchanged in every mood (mean of seeds 1–3); the audits move in noise floor, flux and the 2–4 kHz octaves.
- The places done (#95): instead of a control for each new kind, the room tone is the sound of the place the picture shows, so the slider stays one and is named for it: crickets outside the room's window (Freesound 479041), the night train's rumble (648696), the sea on the beach (510236) and the city under the rooftop (426894), all CC0. The core has `fx::Place` and `Command::SetPlace`: by default each mood's place, the same as its scene (`Place::for_mood`, which `SceneKind::for_mood` now follows); a scene picked in the app sends its place. A change while the room tone plays crossfades over 2 s. Each plays at −38 dBFS at level 1, 2 dB over the synthesized room tone, which still plays until the recordings load. Café and fire wait for a café and a cabin scene.

### L. Learned, offline

Nothing here blocks anything above. Each ships as data, is trained with Python in `tools/train/` (allowed for tools), on clean data only, and must win a blind A/B to stay.

**L1. Sound-matched presets (do).** Fit the FM, modal and pad voices' parameters to recordings (NSynth, CC BY 4.0; our CC0 samples) by CMA-ES or gradients on the CPU. Ship 20 to 40 presets per voice as a `const` table; each track picks one and adds its drift. This is the cheapest way to make every track's timbre different and plausible.

**L2. A timbre model for leads (prototype).** A DDSP-style model: a small network (50k to 250k parameters) at a 50 to 100 Hz control rate mapping pitch, loudness and a timbre latent to harmonic amplitudes and noise bands, driving an additive voice in Rust; or the learned-wavetable variant (10 to 20 wavetables and their mix). Train on TinySOL, NSynth, VSCO-2 CE and VCSL on the GTX 1650. The forward pass is hand-written; weights come in with `include_bytes!`. Judge it on a sax, a flute and a muted trumpet line against the samples of I3.

**L3. A drum-hit generator (prototype, modest expectations).** The owner's question was whether a trained VAE can make samples on the fly. Yes, with limits: decode at track start, never per sample; a waveform VAE sounds dull on hats and snares. So model a *parametric* drum (noise-band envelopes plus a few decaying modes, which the core can already play) with a small VAE over our CC0 hits and licence-filtered Freesound one-shots, and sample its latent per track. First try the cheap baseline: layering and morphing two CC0 hits per lane with per-track tuning and decay. Keep the VAE only if it beats that in a blind A/B.

**Later:** a GrooVAE-size model for fills and humanisation, if the tables stop being enough. **Not planned:** neural audio at run time (RAVE is non-commercial; nothing else fits a phone or a worklet), neural tape or amp models (hand DSP is cheaper), big-model generation except for texture variants with the model, prompt and seed recorded.

### U. The screen

None of these change the sound. Follow the web workflow in AGENTS.md (try it in a browser, check the console), and keep every control reachable without the picture (real buttons, labels, reduced motion).

**U0. Icon (done in this round).** A loop of tape as an infinity sign, warm on one side and cool on the other. `tools/icon.py` writes the SVG, the favicon, the PNGs, a maskable icon, a monochrome one and the Android launcher icon. With the parametric scenes (U8) the owner picked a new picture from five: the radio, its meter lit, the one thing in every scene; the Android launcher icon is now adaptive (masked to a circle on a Pixel, and themed in one colour) (#106). The icon and the scene's radio then became one drawing, picked from four that serve both: a handle, a slanted antenna, a round speaker, a tuner over a meter (#118); on the Pixel the body fills the circle and the antenna's tip may be cut.

**U1. A renderer for scenes.**
- Draw scenes in Rust into a small indexed framebuffer (about 320 × 180; a taller crop for portrait) with a palette of up to 32 colours, in a new module of `endless-lofi-ui` that has no browser types, so scenes can be golden-tested natively.
- Present with one `<canvas>` and `putImageData`, scaled by a whole number of device pixels with `image-rendering: pixelated`. Tick at 10 to 12 frames per second from a time-accumulating `requestAnimationFrame`; draw only when something changed; stop when hidden, paused or under `prefers-reduced-motion` (one still frame, palette changes only).
- Layers are generated once per seed into strips; a frame is whole-pixel offset copies plus palette cycling. Mood and time of day are palettes, not redraws.
- Measure the cost on a mid-range phone before building more on it; the SVG room stays as the fallback until then.
- Done (#77): `crates/endless-lofi-ui/src/pixels.rs` (frames, palettes with cycling, strips blitted with wrap, a 12 fps ticker that rests between ticks) and `view.rs` (the view out of the window: hills, skyline and roofs drifting a pixel every 4, 2 and 1 s, windows twinkling by palette, the mood as the palette alone; golden hashes in the tests). The frame takes the shape of its area: 320 × 180 on a 16:9 screen, 180 pixels on its short side otherwise (180 × 232 above the panel on a phone held upright), at most 400 on its long side. It is drawn at `?pixels` only. In headless Chromium at a phone's size, the main thread spent 22 ms a second on the pixel scene against 63–134 ms on the SVG room with its CSS animations; with the CPU slowed 4×, 88 against 168–230. A real mid-range phone is still to measure.

**U2. The room, alive.** The first scene on the new renderer.
- The window gets depth: three seeded parallax layers (far hills or skyline, mid buildings with lit windows, near roofs) that drift slowly; the sky follows the real clock (dawn, day, dusk, night) and the mood's palette; a moon phase from the date.
- Controls made visible: rain streaks at two depths for the rain slider, the tape reels and a little grain for hiss, dust motes in the lamp light for room tone. Tapping the window, the tape deck or the lamp opens that slider.
- Loops whose lengths share no factor (steam 5 frames, plant 7, reels with the tempo), so the picture never visibly repeats. The lamp answers the kick by one palette step.
- The control panel must not cover the lamp and the desk as it does now: dock it, or let it fade (U3).
- Done (#80): `crates/endless-lofi-ui/src/room.rs` draws the room around the view: a window with a sill and a plant, a desk with a tape deck, a mug and a lamp, set right of the panel in landscape and under the window in portrait. The sky leans to the local clock (night, dawn, day, dusk; sleep stays night) and the moon shows its phase from the date; stars and moon only when it is dark. Rain falls on the glass at two depths, as much as the rain slider says; hiss is grain that moves every tick and the reels, which turn with the tempo; room tone is dust in the lamp's cone. Steam steps every 5 ticks, the plant every 7. The lamp glows up to two palette steps brighter with the output level (the status has the level, not the kick). A tap on the window, the deck or the lamp opens the sound drawer and focuses that texture's slider (`Host::reveal`). In headless Chromium at a phone's size, the main thread spent about 28 ms a second on it (56 with the CPU slowed 4×) against 80 (193) on the SVG room. Still at `?pixels` only, until it is tried on a phone.

**U3. Zen mode and keys.** Controls fade after 8 s without input and return on any; Space plays, 1–5 pick moods, N skips, R/H/T textures, S the scene, F fullscreen, Z zen. An optional clock in a pixel font (m5x7 or monogram, CC0). Fullscreen with a wake lock, opt-in.
- Done (#78): zen mode (Z, or the zen chip in the drawer, for touch screens) fades the panel after 8 s without input while the music plays; any key, touch or pointer move brings it back. R, H and T silence a texture that is heard, otherwise hand it back to the mood, or turn it up to 0.5 if the mood has it off. F (or the drawer's button) toggles full screen and holds a screen wake lock while in it, where the browser has one. S cycles the scenes (#87). The clock is done (#91): C or the drawer's "clock" chip shows the local time in the scene's top-right corner, in a 3 × 5 pixel font of our own (ten digits and a colon in `clock.rs`, so no font asset is needed), with a one-pixel shadow so it reads on any sky. Off by default; it follows the same local clock as the sky.

**U4–U6. More scenes,** one per PR, each from the seed, each with three to five small animations and its ties to the music:
- **Night train** (focus, sleep): stars, far hills, villages, poles that pass on the bar line, a window frame with a table and a cup; scroll speed from the tempo; a tunnel on a section change; diagonal rain.
- **Beach at night** (relax, sleep): stars and moon, horizon, palette-cycled wave bands, sand, palm silhouettes; foam that glows on kicks; fireflies; a far boat light; a rare shooting star.
- **Rooftop at dusk** (work, energize): gradient sky, far skyline, water tank and antennas, a radio on the parapet; windows that light up as the session ages; a blinking aircraft light.
- Then, as wanted: rainy café window, mountain cabin with a fire and aurora, greenhouse, space-station window.
- Night train done (#87): `train.rs`, a window seat with a curtain, a table and a cup. Stars and the moon by the clock, far hills, villages with lit windows, the near ground and a telegraph pole pass at speeds from the tempo (the pole once a bar); a tunnel for two and a half seconds on a section change, its lamps rushing past; rain runs diagonally. It shares the room's palette. `SceneKind::for_mood` picks it for focus and sleep and the room for the others; S (or the drawer's scene chip, shown with the pixel scene) cycles follow-the-mood, room, night train. A tap on the window opens the rain slider, on the table the room tone's.
- Beach done (#82): `beach.rs`, no window. Stars, the moon and a shooting star in one 20-second window in six (seeded), a far boat light blinking along the horizon, the sea in palette-cycled bands with the moon's glints, foam that brightens with the music's level, palms, fireflies as many as room tone asks, rain over everything. Relax shows it, and sleep on odd seeds (the train on even ones). Taps: the sky opens rain, the sea hiss, the sand room tone.
- Rooftop done (#83): `rooftop.rs`, standing on a roof across from the seed's skyline (the view's strips, still). A string of lights sags between two poles, its halos growing with the music's level; moths circle the bulbs for room tone; a radio on the ledge blinks on the beat; plants and a steaming mug; a plane's light crosses in one 40-second window in three. Energize shows it; work keeps the room. Taps: the radio opens hiss, the lights room tone, the sky rain.
- Scene picker done (#90): the sound drawer shows "auto" (the mood's scene) and a thumbnail of each scene, drawn by the same renderer for the seed and mood (the portrait layout, 180 × 232, painted once per seed or mood change with the new `Host::paint`). A tap picks one; S still cycles. Scenes and the new textures of I4 go together: the café scene with the café bed, the cabin with the fire.

**U7. Company and small surprises.** No person at a desk: that picture belongs to someone else. A small companion that appears in every scene in a different pose (a cat, or a little tape-headed robot) with two or three loops and a reaction on section changes. Rare events (a far window lighting, a shooting star, the cat moving to the sill), seeded so a link shows them again. The now-playing line as a cassette label (key, tempo, seed), which is also the share card; saved seeds as tapes on a shelf.

Companion done (#84): `companion.rs`, a small black cat drawn in the scene's darkest ink, its eyes catching the light at night. It sits on the room's desk by the mug, curls asleep on the train's table, sits on the beach with its back to us watching the sea, and sits on the rooftop's parapet. Its loops share no factor with the scenes' (tail 11 ticks a step, a blink every 53, breathing 13); on a section change it perks up for 2.5 s (ears, head, eyes). Rare seeded events so far: the cat moving to the room's sill in one two-minute window in four, the beach's shooting star, the rooftop's plane.

Cassette label and tapes done (#85): the now-playing line is a cassette in the panel, its label in hand-written weight (mood and track, then key, tempo and seed), two reels turning while it plays (still with reduced motion), the instruments and section under it. A share is titled with the same label. "keep" puts the mood, seed and textures on a shelf of up to eight tapes (newest first, one per mood and seed), each spine in its mood's colour; a tap plays it, × takes it off. Hosts keep the shelf in local storage (web, Android) or a `tapes` file next to the settings (desktop).

**U8. Parametric scenes.** The owner's brief (December 2026): every place should show any mood, so every mood can go through every palette; scenes simple, flat and easy to animate; the same elements in every place, at the same spot, sized as near the camera; no cat; and the whole picture adjustable from code, so it fits a desktop, a phone or a wide screen and the panel. A mock in the browser came first (the owner liked it), then the renderer.

Done (#100): `stage/`, replacing the room, the train, the beach, the rooftop and the cat. A scene is a **place** (the foreground: a bedroom with a curtained window, a train window, a rooftop parapet with a water tower and string lights, a driftwood plank on the beach, a mossy log in the forest) in front of a **view** generated column by column from the seed (city, hills with fields and poles, sea with islands, three rows of pines), which any frame width shows more of and the train scrolls past. Four props stand at the same spot in every place, right of the panel on a wide screen and above it on a phone, inside what the screen shows: a radio whose meter follows the music, a mug whose steam cools over a track, a plant upright and leaning to the sun by day and drooping at night, and a lamp that fits the place (desk lamp, table lamp, lantern) whose brightness is the bulb, two or three soft rings of light and short shadows. Clouds, rain (straight streaks at two depths, drops on the glass), wind (curtains, palms, pines, steam, the rain's slant), mist, birds by day and fireflies and moths at night are knobs too. `stage/auto.rs` sets every knob from the mood, the track (each its own weather), the clock, the rain texture and the music's level, easing each toward its target; `?debug` shows a panel that pins any knob, the view or the hour. The palette is 64 inks in four steps of lamplight (256 colours), built from the mood's seven colours by the clock, the clouds and the rain; a mood change fades the palette over 1.5 s, and a new place, view or seed crossfades from the picture on screen. To keep it light, the background (sky, view, mist, the place) is drawn at 6 frames a second and kept, the props, rain and light at 12 over a copy of it (the train's view, which passes fast, at 12), and the mist's noise is made once per band of rows: a frame costs 0.27–0.65 ms on a 2019 laptop core in release (`stage::tests::frame_cost`), under 0.8 % of the core at 12 frames a second (0.7–1.3 ms before those two). The scene picker shows the five places; the forest plays the room's crickets as its room tone.

The desktop window shows them too (#102): its host sends each frame to the webview as base64 through `document::eval` to a small script in the head, sizes the canvas from the window as the web does, and reads the local time from the page's UTC offset. Its `next_frame` gives real times (ms since start): without them (#102) the meter's level was NaN, so its bars never lit, and the fades never ran. On a wide screen the radio, mug, plant and the bedroom's window start right of the panel's card, closing up to the lamp where room is short. `ENDLESS_LOFI_SVG` brings back the SVG room, `ENDLESS_LOFI_DEBUG` the debug panel. On a headless X display (software rendering) the window takes the same CPU as with the SVG room, within the noise of the measurement.

The radio and the icon are one drawing (#117): the owner picked it from four that would serve both. A handle, a slanted antenna, a round speaker, and on the right a tuner over a five-bar meter. Each mood has a station on the tuner, from sleep at the left to energize at the right (`auto::station`), and on a change the needle glides there in about half a second, as the music changes; while the music plays it drifts a little. The bars and their falling peaks stay inside the meter's glass.

## 6. Order of work

Sound steps go one at a time, each waiting for the owner's ears. Screen and tool steps can proceed while a sound PR waits.

| # | Step | Sound change | Depends on | Why here | Status |
|---|---|---|---|---|---|
| 1 | T0 audit columns, variety report | no | | Everything after is measured with it | done (#49) |
| 2 | M1 dark keys, shaped noise | yes | 1 | The largest measured gap; mostly filters | done (#50) |
| 3 | P1 played chords and phrases | yes | | The largest "MIDI" tell; small code | done (#51) |
| 4 | M2 width | yes | 1 | The second measured gap | done (#52) |
| 5 | M3 glue and breathing noise | yes | 2 | Needs the noise moved first | done (#53) |
| 6 | V1 pools and memory | yes | 1 | Stops "the same every time" before adding more | done (#54) |
| 7 | C1 a hook that develops | yes | | The owner's main musical wish | done (#55) |
| 8 | C3 forms | yes | | One form is audible within three tracks | done (#56) |
| 9 | C2 counter-voices | yes | 7 | Builds on the developed hook | done (#57) |
| 10 | C5 sleep as its own music | yes | 2, 13 | Sleep is the furthest from its references | done (#61) |
| 11 | M4 tape and vinyl | yes | 5 | Character, after balance | done (#58) |
| 12 | P2 articulation | yes | 3 | Detail on top of P1 | done (#59) |
| 13 | M5 space | yes | 4 | Reverb and echo | done (#60) |
| 14 | I1 modal mallets, pickup e-piano | yes | 2 | New timbres, A/B each | done (#62) |
| 15 | I2 pads | yes | 4 | Needs the chorus | done (#64) |
| 15b | B2 bass lines and grooves | yes | | Code only; next after I2 | done (#65) |
| 15c | B1 a better bass sound | yes | 14 | Synth models first; recorded basses after I3 | done (#66, #70); pluck bass retired (#86) |
| 16 | C4 harmony colour, C6 layers and chops | yes | 7 | Colour and events | done (#71, #72) |
| 17 | I3 QOA, new instruments and kits | yes | | One instrument per PR | QOA done (#68); Rhodes (#73); jazz guitar (#74); kalimba skipped (eight tines, C♯5 at the top); two kits (#75); rare lead, a tenor sax (#76); percussion (#79); done; snaps and claps dropped (nothing a groove needs, no CC0 source found) |
| 18 | I4 recorded textures | yes | 17 | With the scenes that show them | rain and vinyl crackle (#89); the places' sounds as room tone (#95); a page turned and a cup set down as one-shots (#99): done. Café and fire dropped: U8 has no café or cabin, and the forest plays the crickets |
| 19 | V2 session shape | yes | 6 | Hours, not tracks | moved to PLAN3 (V2), with E3 and F2 that build on it |
| 20 | L1 sound-matched presets | yes | 14 | Variety inside each voice | dropped: PLAN3 S2 improves the models themselves, which the presets would have tuned |
| 21 | L2, L3 prototypes | maybe | 17 | Only if they win a blind A/B | dropped: PLAN3 section 2 finds neural synthesis not worth its cost here |
| a | U1 renderer | no | | Start any time | done (#77; the default since #88, `?svg` for the SVG room) |
| b | U2 the room, alive | no | a | | done (#80; the default since #88) |
| c | U3 zen mode and keys | no | | Independent of the renderer | done (#78; S in #87; the clock in #91) |
| d | U4–U6 scenes, scene picker | no | a | One scene per PR | done: night train (#87), beach (#82), rooftop (#83), picker (#90) |
| e | U7 companion, events, cassette label | no | b | | done: companion and events (#84), cassette label and tapes (#85); the companion and its events retired by U8 |
| f | U8 parametric scenes | no | a | The owner's brief: any mood in any place | done (#100; the desktop window, #102) |

After steps 2 to 9 the owner should hear the difference this round is about. If the first listening pass after step 5 says the music is now pleasant but samey, do 6 to 8 before anything else; if it says it still sounds synthetic, bring 14 and 17 forward.

In the PR that makes each step real, update this table with its status and PR number, the checkbox in [ROADMAP.md](ROADMAP.md), and the documents that describe the changed code (`ARCHITECTURE.md`, `SOUND.md`, `MOODS.md`, `ASSETS.md`, `CREDITS.md`, `REFERENCES.md`, and the code map in `AGENTS.md`). Remake the demo video (`tools/demo/make_demo.py`) once steps 2 to 5 are in and again when the first new scene lands.

## 7. Decisions for the owner

Assumed below unless you say otherwise:

1. **Seeds will play different music after each sound step.** That has been true of every sound PR; share links made before a step land on something new after it.
2. **CC BY samples with credit are fine** (PLAN decision 4), so the Rhodes Mark II and the Pianet T may ship. There is no CC0 Rhodes; recording one (SOUND.md) is still the way to have it.
3. **A hand-written QOA decoder in `endless-lofi-assets`,** keeping that crate without dependencies. Lossy: a little added noise, which the lo-fi treatment mostly hides.
4. **Scenes on a `<canvas>`,** drawn by Rust and presented with `putImageData` through `web-sys`: no new JavaScript, so rule 1 stands.
5. **Training tools in Python under `tools/train/`;** nothing trained ships except as tables or a small weight file read by hand-written Rust.
6. **No person in the scenes;** a small companion instead.
7. **Sleep keeps no drums** (MOODS.md), even though the Lofi Girl sleep references measured here all have soft percussion. A soft, slow pulse (a heartbeat-like sub, a brushed tick) is an option to A/B in C5.
8. **Some tracks are mono on purpose** (about one in eight), as on the beat tapes among the references.
9. **The commercial references are for measuring and listening only.** They live in `listening/refs-commercial/` (gitignored), are never committed and never used to train or fit anything. L1 to L3 fit only to CC0 and CC BY material.

## 8. Sources

All in [RESEARCH2.md](RESEARCH2.md), by section, with what could not be verified. Add anything a step relies on to [REFERENCES.md](REFERENCES.md) in that step's PR.
