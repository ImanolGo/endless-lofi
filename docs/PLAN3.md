# Plan, round 3: from captivating to released

> December 16, 2026. [PLAN4](PLAN4.md) supersedes the earlier priorities and reopens composition and model evaluation. The original decisions below are historical.

Written 2026-12-13, to start once every step of [PLAN2.md](PLAN2.md) section 6 is done or deliberately dropped. **Started 2026-12-14:** PLAN2 is closed, and its one open step, V2, is carried over here (section 5, V). It is addressed to an agent (or person) who will implement it one PR at a time. Read `AGENTS.md` first: its hard rules and its workflow apply to every step here. Where this plan and PLAN2 disagree, this one wins for anything after PLAN2. PLAN.md and PLAN2.md stay as the record of rounds 1 and 2.

The evidence behind this round is an outside review of the project (December 2026): a survey of similar projects and products, the research on samples against synthesis, and a reading of another open-source Rust audio project, Suhina. Section 8 lists the sources. Claims are tagged as in RESEARCH2: [S] sourced, [I] inferred (a starting point to check), [M] to be measured in the step that needs it.

## 1. What this round is for

Round 1 made the music correct. Round 2 made it sound played, recorded and different every time. Round 3 makes it **a release**: one version that people who are not the owner can install on the web, a desktop and an Android phone, leave on for hours, and share. That needs four things the first two rounds did not measure:

1. **Proof with listeners.** Only the owner has judged the sound so far. The bar is free human-made lo-fi on YouTube and Spotify, not other generators.
2. **A deliberate sound policy.** Round 2 added many recordings. Each one costs download, memory, load time and licence work, and plays the same timbre forever. From now on, every sound has to earn its place.
3. **Proof on devices.** Round 2 added a lot of DSP: chorus, plate and FDN reverbs, tape, modal voices, pads. Nobody has measured its cost on a phone, on battery, or over eight hours.
4. **A way to be found and shared.** The seed is the only growth mechanism, and the app has no release builds yet.

## 2. What the review found

**Where the project stands** [S]:
- No other project combines open source, music made fully offline on the device, deterministic shareable seeds, and web + desktop + Android from one codebase.
- Endel runs on the device, but it is closed, needs a subscription, and arranges stems made by its sound team.
- Mubert arranges a large library of human-made loops.
- Brain.fm is composed music with patented amplitude modulation.
- Generative.fm is open source and sample-based, but it is web-only and makes ambient music, not lo-fi.
- The GitHub lo-fi generators are small Tone.js toys.
- AI generators are either cloud-bound or need strong hardware. Google's hosted Lyria RealTime API is scheduled to shut down on 15 December 2026, with no drop-in replacement. A project that depends on nobody's server cannot break that way.

**What successful products do** [S]: every one of them relies on sound made by people (stems, loops or recorded instruments) for acoustic timbres. None synthesizes them from scratch. Synthesis wins where a sound models well and benefits from varying per track.

**Samples against synthesis** [S, I]:
- *Synthesis is better* for e-piano tines, vibraphone and other mallets, bells, harp and plucks, synth and sub basses, pads, 808-style drums, and every texture.
- *Synthesis passes in a lo-fi mix* for the Wurlitzer reed, muted and nylon guitar, and upright bass in a dark mix.
- *Recordings win* for acoustic piano, an acoustic drum kit (snare wires, cymbals, room), brushes, upright bass played up close, and wind leads.
- *Lo-fi processing hides some gaps, not all.* Low-pass, saturation and wow hide missing highs and a static spectrum. They do not hide wrong attacks, wrong decay shapes, missing release noises, or identical repeated hits.
- *Commercial modelled instruments are excellent but took years to build.* Pianoteq is about 50 MB and Lounge Lizard EP-5 under 33 MB, and listeners still disagree about their realism.
- *Neural synthesis is not worth it here.* DDSP and RAVE add an inference runtime and need training data for every instrument, and RAVE's licence is non-commercial (PLAN2 section 5, L).

**Risks** [I]:
1. **Not good enough next to free human lo-fi.** If it sounds like MIDI, people go back to YouTube.
2. **Sample creep:** more download, more load time on the web, more memory on phones, more licence bookkeeping, and timbres that cannot drift per track.
3. **Too much change.** Constant changes of key, tempo, instruments and drummer can feel restless for focus and sleep. Too little change and too much both tire listeners.
4. **Attribution in every build.** CC BY needs credit in every app, and the Studio Rhodes LA's CC Sampling+ licence was not a free licence for app stores that check (F-Droid marks non-free assets); it was dropped on 15 December 2026.
5. **Scope.** Three platforms plus synthesis research is a lot for one owner.

**Two of the review's recommendations are out of date** [S, M]. Its first two, "raise the drum bus by 10–20 dB" and "make it more loop-like", came from early round-1 numbers.
- *Drum level is fine now.* The drum bus sits within about 4 dB of the music in RMS (SOUND.md). Don't raise it.
- *Loop-likeness has regressed during round 2* [M]. Loop corr from `cargo xtask audit 600 <seed>` on ee8c9d3:

  | Seed | Focus | Work | Energize | Relax | Sleep |
  |---|---|---|---|---|---|
  | 1 | 0.25 | 0.33 | 0.37 | 0.37 | 0.47 |
  | 2 | 0.40 | 0.62 | 0.41 | 0.56 | 0.34 |
  | 3 | 0.53 | 0.39 | 0.57 | 0.46 | 0.35 |
  | 4 | 0.44 | 0.34 | 0.34 | 0.44 | 0.26 |

  16 of 20 renders are below the ≥ 0.5 target. RESEARCH2 measured 0.52–0.53 before round 2. The 27 CC references have a median of 0.60 (20th–80th percentile 0.56–0.68). Section 5, K, measures it properly and wins it back.
- *Caveat:* the audit's window (150 s from 20 s) can contain a track change, which the references never do, so part of the drop may be the measurement. K1 measures per track.

**From reading Suhina** (a GPL-3.0 Rust DAW, so **read for ideas only; never copy or port its code**, which would make this project GPL):
- Its vinyl effect models two kinds of stylus distortion besides crackle: even harmonics from a stylus that doesn't trace the groove exactly, and odd harmonics in opposite phase between the channels from the groove's sideways motion.
- Its modal bank is a fixed-size set of decaying sine modes with no allocation, and its "Instrument" can play the modal body, a recording, or a mix of both.
- Every effect is tested against stored golden renders, and with its settings at zero each effect passes its input through unchanged.
- Its FM engine is a port of MSFA from Dexed. MSFA is Apache-2.0, so for anything FM, go to Dexed's source, not Suhina's.
- Every distortion runs oversampled: a linear-phase 2× oversampler, and a low-latency IIR one after Valenzuela and Constantinides (1983). endless-lofi oversamples nothing, so its tape clip, drive, one-sided drum clip, bass harmonics, pickup e-piano curve and ladder saturation all alias. The aliases fold down below the master low-pass, where it can't remove them.
- Filters that move are a topology-preserving state-variable filter, after Simper (Cytomic, 2013), which stays well-behaved while its frequency changes. endless-lofi moves cookbook biquads instead.
- Delay lines read between samples with cubic interpolation. endless-lofi's wow, chorus and azimuth read with linear interpolation, which adds a moving loss of highs.
- LFOs are pure functions of a position, and their "random" shape is a hash of the cycle number, so modulation is the same wherever playback started. FM phase is a 32-bit integer, so it is bit-identical on every target.

## 3. Principles for this round

| Principle | Means |
|---|---|
| **Listeners decide** | A blind panel (E1) judges the sound, not only the owner and the audit. A change that the panel can't hear is not worth its cost |
| **Every sound earns its place** | A recording stays only if it beats the best synthesized voice in a blind A/B through the full chain, fits the budget, and has a free licence. New recordings only for the "recordings win" list of section 2 |
| **Synthesis first where it can win** | A modelled voice gives every track its own instrument for no download. Improve the models before adding recordings |
| **Budgets are tests** | CPU, memory, download and loudness each have a number in CI. A PR that breaks one fails |
| **Same seed, same music, everywhere** | A link opened on a phone plays what it played on the desktop. Determinism is tested across targets, not assumed |
| **Honest claims** | Nothing in the app or the README promises health or focus effects. Experimental features say so, with their evidence |
| **Free means free** | The default build can be shipped by any free-software store. Anything with a restrictive licence stays optional and swappable |
| **Write it ourselves** | Learn from GPL or proprietary designs only from their public descriptions. Code comes from papers, permissive sources (with credit) or our own work |

**Not in round 3:**
- full physical modelling of the acoustic piano;
- neural synthesis (DDSP, RAVE);
- new platforms: an iOS app, and Windows or macOS signing beyond D3's unsigned builds;
- accounts, and anything server-side.

**If time runs short,** the release ships the web and Android first, and the desktop packages wait.

## 4. Targets

Add each target to CI in the step that introduces it. All numbers are [I] starting points; the owner may move them.

| Area | Target |
|---|---|
| **CPU, desktop** | Real-time factor ≥ 20 for every mood on one core of the CI runner (`cargo xtask bench`), worst block ≤ 25% of its duration |
| **CPU, web** | In the AudioWorklet, worst 128-frame block ≤ 50% of its 2.67 ms at 48 kHz on a mid-range laptop, with no dropouts in 30 minutes. Sample decoding stays under the block budget |
| **CPU, Android** | ≤ 15% of one core on a mid-range phone (a 2023 Snapdragon 6- or 7-series), measured with the screen off |
| **Battery** | One hour of playback with the screen off costs ≤ 4% on the same phone [M] |
| **Memory** | ≤ 80 MB resident on Android and in the browser tab with every instrument loaded |
| **Download, web** | ≤ 2.5 MB gzipped before the first sound; ≤ 11 MB for a listener: that, the instruments and the bed of the place playing (raised from 10 MB in all by the owner, 15 December 2026, once only the playing place's bed is fetched) |
| **Download, native** | ≤ 25 MB per app package |
| **Long runs** | 8 hours of each mood: finite, no denormal slowdown, loudness drift ≤ 1 LU per hour, no growing memory |
| **Determinism** | For seeds 1–20 and tracks 1–10 of each mood, the note-event hash is identical on native x86-64, native ARM64 and WASM. Audio identical per target; across targets within −90 dB of difference energy |
| **Listening panel** | Per mood, ≥ 70% of listeners would leave it on for 30 minutes; mean "sounds like people played it" ≥ 3.5 of 5; in blind pairs against Creative Commons lo-fi of the same mood, the engine picked ≥ 35% of the time |
| **Loop-likeness** | Per-track loop corr (K1) on seeds 1–4: focus and work ≥ 0.56, the references' 20th percentile (the references are beat music); energize ≥ 0.50, loop-like with more going on; relax ≥ 0.40 and sleep ≥ 0.27, nearer ambient, only held where they are (the owner's decision, 15 December 2026). It was ≥ 0.5 over the whole render (PLAN2 section 4) |
| **Variety without fatigue** | In a 90-minute session, no listener-reported "that again" moments in the panel; `cargo xtask variety` keeps PLAN2's V1 targets |
| **Licences** | The default build contains only CC0, public-domain, CC BY and the code's own licence. Everything else sits behind an option |

Unchanged from rounds 1 and 2: loudness (−16 LUFS, sleep −20, ≤ −1 dBTP), crest, envelope and the PLAN2 section 4 mix bands, except loop correlation, which K1 measures per track and raises (above).

## 5. The work

Every step that changes the sound follows AGENTS.md rule 6: renders before and after, the audit before and after, one PR, and **stop until the owner has listened**. Steps that don't change the sound can run while a sound PR waits. New random choices take their own stream.

### R. Readiness tools (no sound change)

**R0. Performance benchmark.**
- `cargo xtask bench [seconds]`: render each mood (seeds 1–5) without writing audio and print the real-time factor, the worst block, the 99th-percentile block, and time per stage (composer, voices by kind, buses, effects, limiter). Run a profiler (`perf`, or a manual timer per stage behind a feature flag) to find the stages that matter.
- The same measurement in the web build: a `?bench` page that runs the worklet's render offline for 60 s per mood and prints the numbers, and an Android debug screen that does the same on the phone.
- Record a baseline in the PR, then add the desktop budget to CI.
- Fix the worst offenders found, as sound-neutral PRs where possible (same output, bit-identical): denormal flushing, voice stealing for silent voices, reverb and chorus only when their send is non-zero, a cheaper sine where a test shows no audible difference.

**R1. Long-run test.** `cargo xtask soak <hours>`: render N hours per mood at high speed and check finiteness, block time over time, loudness per 10 minutes, and voice count. A shorter version (20 minutes per mood) goes into nightly CI.

**R2. Determinism across targets.**
- A test that hashes the composed note events (track, time, voice, pitch, velocity, length) for a grid of seeds, tracks and moods. Store the hashes in the repository.
- Run it on native x86-64, on ARM64 (a CI runner or QEMU), and in WASM (wasmtime or node).
- If WASM and native differ, the cause is usually a float function from a different maths library feeding a decision. Make composition decisions use integers or the core's own approximations, so they never depend on the platform's `sin` or `exp`.
- Audio may differ by rounding between targets; check that difference against the target.

**R3. Budgets in CI.** Fail the build when the web first-sound payload, the full asset size, a native package or the default build's licence list goes past section 4. `cargo xtask assets` prints the size and licence of each instrument.

**R4. Golden renders for effects.**
- For every effect in `fx` (tape, crunch, chorus, glue, plate, FDN, echo, vinyl), render short fixed inputs (an impulse, a sine sweep, noise, a drum loop) and store a hash or a small reference file.
- Test that each effect at zero amount passes its input through unchanged, delayed only by its stated latency.
- These protect sound-neutral refactors (R0's optimisations, R2's fixes).

### K. Keep the loop

Lo-fi is loop music: the groove comes back bar for bar, and changes land at section boundaries. Round 2's variations made the music less loop-like (section 2). Measure it per track first, then find what costs it, then take variation away where it costs the most.

**K1. Loop-likeness per track** (no sound change).
- Measure `loop_corr` per track on the engine's own track clock, the way `pump` already is (`xtask/src/audit.rs`), and average it over the tracks, so track changes don't count against it.
- Keep the old whole-render number next to it, for comparison with RESEARCH2 and the references.
- Raise the target from ≥ 0.5 to ≥ 0.56 [I]: section 4, and the band in `audit.rs`. Since K2, per mood (section 4, `audit::loop_track_min`).
- Test: a render whose tracks repeat one 4-bar loop unchanged scores ≥ 0.9.

**K2. What costs loop-likeness** (no sound change).
- For seeds 1–4 and every mood, render with each round-2 variation switched off in turn, and measure K1's per-track loop corr against the same render with everything on:
  - per-note detune and brightness drift;
  - 1/f timing drift;
  - phrase arches and laid-back hooks;
  - form templates, fills, hook chops;
  - percussion in B sections;
  - the counter-melody and doubling;
  - texture changes per track;
  - wow and tape age.
- Where a feature has no switch, add an `ENDLESS_LOFI_*` environment switch, like `ENDLESS_LOFI_PERC`. With every switch unset, renders stay bit-identical.
- Write a table to `docs/SOUND.md`: the per-track loop corr each feature costs, by mood.

**K3. Variation by subtraction.**
- From K2's table, cut or shrink the most expensive variations until every mood reaches K1's target on seeds 1–4. K2 says: start with the tempo's drift (`TEMPO_DRIFT`), which alone takes focus to 0.573; work (0.516) and energize (0.490) need a little more.
- Within a section, the loop repeats bar for bar: the same notes, the same voicings, the same velocities ±0.03.
- Changes land on 4- or 8-bar boundaries, as a layer out or in, a filter move or a fill.
- Per-note drift stays only where an A/B shows it's audible.
- Variety between tracks (key, tempo, instruments) stays as it is.
- Test: within a section, every repeat of the loop composes the same note events, velocities within ±0.03; and the audit's per-track loop corr is in band for every mood on seeds 1–4.
- **Listen for:** a groove you could nod to for a whole section; nothing that sounds frozen or copy-pasted.

### Q. DSP quality

These steps change no composition: every seed plays the same notes. They do change the audio a little, so each follows AGENTS.md rule 6 like any sound step, and adds R4's golden renders for what it touches. Write each from the papers named; Suhina only showed that the problems exist.

**Q1. Oversampling around every nonlinearity.**
- A 2× oversampler in `fx.rs`: upsample, run the curve, downsample, with a half-band filter each way. Two kinds:
  - *Polyphase IIR half-band* (two all-pass chains, after Valenzuela and Constantinides, 1983): a few samples of delay and little CPU. The default.
  - *Linear-phase FIR half-band*: only where phase matters, such as a parallel blend with a dry path, which must then be delayed by the same amount.
- Put it around: `Tape`'s asymmetric clip, `drive`, `one_sided` on the drums, `BassHarmonics`' saturation, the clip after `Glue`, the pickup e-piano's pickup curve, and the ladder bass's saturation in `synth.rs` (inside the voice, so 2× only for that voice).
- Not around `Crunch`: its aliasing is the point.
- Test: a 5 kHz sine at full drive through each stage. With oversampling, the strongest component that isn't a harmonic is at least 30 dB lower than without it [I].
- Measure the CPU cost with R0 before and after. If a stage costs too much for what it buys, keep it at 1× and note why.
- **Listen for:** the e-piano's bark and the ladder bass less gritty in a way that isn't musical; tape that thickens without fizz.

**Q2. A filter that can move.**
- A topology-preserving state-variable filter (`fx::Svf`, after Simper, Cytomic technical papers, 2013): low-pass, band-pass and high-pass from one structure, with the cutoff prewarped so it matches the cookbook biquad when standing still. Then a 12 and a 24 dB/octave multimode on it, with an optional soft drive in front.
- Use it wherever a cutoff moves while sound plays:
  - the section devices' filter close and open,
  - M1's per-voice filter that follows velocity and closes as the note decays,
  - M4's inner-groove drift of the master low-pass,
  - the filters inside `TapeEcho`'s feedback loop, if Q6 modulates them.
- Static filters stay biquads.
- Test: sweep the cutoff from 200 Hz to 8 kHz and back in 50 ms on white noise. The output stays finite and has no spike more than 1 dB above the static response's level [I]. At a fixed cutoff the response matches the biquad within 0.1 dB.

**Q3. Cubic reads from modulated delays.**
- A cubic (4-point Hermite) read in the delay lines that move: `WowFlutter`, `Chorus`, `Azimuth`, and `TapeEcho` when Q6 makes it move. Fixed delays keep integer reads.
- Test: a 6 kHz sine through `WowFlutter` at its deepest setting. Its level varies less than with the linear read (measure both and record them).
- **Listen for:** wow on long notes that bends the pitch without also darkening and brightening the note.

**Q4. Modulation from the position.**
- Every LFO and slow modulation source becomes a pure function of the sample position within the track (or of the bar and beat): chorus, auto-pan and stereo tremolo, wow and flutter, azimuth drift.
- Random shapes come from a hash of the seed, the track and the cycle number, so they are repeatable.
- The pink-noise drift of P1 may keep its state, as long as it can be computed for any position. Otherwise step it per eighth note from a hash, as now.
- This makes "save this track" (D2) and a jump to any point exact, and simplifies R2.
- Test: render seconds 60–70 of a track directly and as part of a full render. The two are bit-identical.

**Q5. Integer phase.**
- Oscillators that run for a long time keep their phase as a `u32` (one cycle = 2³²) and add an integer increment: the FM operators, the pad and Juno oscillators, the LFOs of Q4, and the motor of the vibraphone's tremolo.
- Sine lookups go through one table or one polynomial in the core, never the platform's `sin`.
- This removes the last float drift between targets for R2, and phase never loses precision over a long session.
- Test: after 8 hours (R1), an oscillator's phase still matches the expected phase exactly.

**Q6. Echo, crush and glue details.**
- `TapeEcho`: an LFO that moves the delay time and the band of its feedback filter together (tape wobble on the repeats, about 0.3–1 Hz, small); when the tempo changes between tracks, the delay time glides so the repeats bend in pitch like tape ("repitch") instead of clicking; a freeze, used rarely before a breakdown.
- Parallel drum crush: after the crush, put back part of the input's level changes (follow the dry drums' envelope and the crushed signal's, and apply the ratio of the two, partly), so the crush thickens without flattening the groove.
- `Glue`: check its gain computer and smoothing against Giannoulis, Massberg and Reiss (2012): soft knee, smoothing in decibels, the detector's high-pass. Fix any difference, and note it in `SOUND.md`.

**Q7. Optional: grains and slices.**
- A small granular player in the core (fixed grain pool, Hann windows, position and pitch from a hash per grain) as a second way to make I2's frozen pad. A/B it against the FFT freeze.
- A slicer for C6's chops that cuts the hook's rendered phrase at its note onsets (known from the composer) instead of at fixed half-bars.
- Keep either only if it wins its A/B.

### E. Evaluation

**E1. The listening panel.** The roadmap's blind panel, run properly.
- 10 to 20 people who don't know the project, on their own headphones and speakers. 30-minute sessions per mood, rendered from fixed seeds. Short questionnaires: would you leave it on (yes/no), sounds like people played it (1–5), anything that stood out (free text), and timestamps of anything that broke the mood.
- Blind pairs: a minute of the engine against a minute of Creative Commons lo-fi of the same mood from `listening/round2/refs` (never the commercial references), levels matched.
- A simple web page in `tools/panel/` that serves the clips and collects answers into a file, with no accounts and no tracking. Clips are rendered, not generated live, so everyone hears the same thing.
- Write the results to `docs/PANEL.md`: per mood, the numbers against section 4 and the three most common complaints. Every later sound step names the complaint it addresses.
- Run it once now, and again before the release (X1).

**E2. Instrument tournament.** For every role that has both a recording and a synthesized voice (e-piano: Wurlitzer, piano, pickup e-piano, FM; vibraphone: VCSL, modal, FM; nylon guitar: FreePats, plucked string; jazz guitar: FSBS, muted pluck; upright bass: Meatbass, plucked model; electric bass: Swagbass, plucked model with pickup; lead: tenor sax, flute):
- Render 30 s excerpts through the full chain, same seed, levels matched. Have the owner and three panel members choose blind, in random order.
- Record the winner and the margin per role and mood in `docs/SOUND.md`.
- Result: a table that decides S1.

**E3. A fatigue check.** In two 90-minute sessions per mood (the owner and two panel members), mark every moment that feels like "this again" or "too much change". Compare with `cargo xtask variety`. Tune PLAN2's V1 memory and V2 session shape from the marks, not by guessing.

### S. Sound policy and synthesis

**S0. The sound policy, written down.** A short section in `docs/SOUND.md` and `docs/ASSETS.md`:
- **Recordings only for:** acoustic piano, acoustic drum kits and brushes, hand percussion, upright and electric bass where the tournament says so, and the rare wind lead.
- **Synthesis for:** everything else, improved until it wins or comes within a clear margin.
- **To add a recording, a PR must show:** the tournament result; the size against the R3 budget; a licence in the default build's list.

**S1. Prune and load per mood.** From E2's table:
- Retire recorded instruments that lose to their synthesized voice. Keep them as `ENDLESS_LOFI_KEYS` options while the files exist, then remove them from the default kit file.
- On the web, split `keys.lofikit` per mood (or per instrument) and fetch only the current mood's instruments after the music starts, then the others when the mood changes or when idle. The first sound must not wait for any of them.
- Report the new sizes against section 4.
- Test: a track that starts before the recordings load, and gets them mid-track, keeps its current instrument until the next track starts. No instrument switches audibly mid-track, and loading never changes what is composed (as for the drums today).

**S2. Better models where they nearly win.** One instrument per PR, each with a blind A/B. Start with the roles E2 lost by the smallest margin:
- **Rhodes-style e-piano:** a modal tine (three to six modes with seeded inharmonicity) and a tonebar; a hammer-noise burst; a pickup curve with an offset, oversampled 2× so the bark doesn't alias; release thump and damper noise. The per-track draws (tine position, hammer hardness, pickup offset, decay) give every track its own instrument. The goal is to retire the Studio Rhodes LA exception (decision 3).
- **Wurlitzer:** a reed model (a clamped bar's modes, a stronger and asymmetric pickup, a faster decay) with a small preamp clip.
- **Vibraphone:** the modal bar from I1 with the motor tremolo as amplitude modulation applied *after* the modes and a soft-mallet excitation filtered by velocity.
- **Nylon guitar:** dispersion in the string loop (an all-pass chain) for the stiffer high strings, a separate attack noise, and the body as two to four resonators. Chords strummed as in P1.
- **Upright bass:** the plucked string with a finger excitation, a slap of fingerboard noise at low velocity, and a body resonance near 100 Hz.

Rules: no allocation in render; voices preallocated; coefficients computed at note-on; each model with a tuning test (±2 cents) and a level-matching test like the sampler's.

**S3. Vinyl stylus distortion.** Our own design, from the general description in section 2 and the literature (Suhina's code is GPL: do not read it while writing this):
- *Tracing:* a band (about 1–6 kHz) multiplied by a softly shaped copy of itself, which adds even harmonics. Only the difference is mixed in.
- *Pinch:* the same band through a symmetric soft clip, which adds odd harmonics. The added part goes in opposite phase to the two channels, so it widens like a real groove even from a mono source.
- Both at 2× oversampling, the amount drawn per track from the "tape age" draw of PLAN2 V1, and rising with M4's inner-groove drift.
- R4's golden renders; zero amount passes input through unchanged.
- **Listen for:** older, richer records, never fizz.

**S4. Brushes.** The last "recordings win" gap. A CC0 brush kit (swirls and taps), or brushes recorded for the project and released as CC0. A brush groove family for relax and late-night focus: swirl on 2 and 4, taps on the off-beats, from the existing groove machinery.

**S5. Optional: Faust physical models, as an experiment.** Faust compiles its `physmodels.lib` instruments to plain Rust with no runtime. Try one or two (nylon guitar, a modal bar) generated at build time by an xtask into `crates/endless-lofi-core/src/gen/`. Check each library file's licence first (most are permissive, some are LGPL; keep only permissive ones). Keep one only if it beats S2's own model in a blind A/B at a lower CPU cost. Otherwise record the result and drop it.

### V. Carried over from round 2

**V2. A session with a shape.** PLAN2's step, unchanged (its section 5, V2): a session state (energy, brightness, tape age, reverb size, swing, density) on slow pink noise with periods of 20 to 45 minutes; energy that rises over three or four tracks and resets; the next track's key related to the last and its tempo within 6% unless the mood changes. Deterministic from the seed and the track number, so `Command::SetTrack` (#94) still lands on the same music, and computable for track N without composing the tracks before it if that can be kept cheap. E3 retunes it and F2 builds on it, so it comes before both.

### F. A functional layer (experimental, opt-in)

**F1. Focus modulation.** The roadmap's "focus boost", as an experiment:
- Amplitude modulation of the music bus (not the textures) at a rate in the beta range (about 12–20 Hz), shallow, slowly faded in, opt-in in the drawer.
- Labelled "experimental".
- The README cites the one study behind it (Woods et al. 2024) and that its authors work for Brain.fm. No health claims.
- Off by default; R2's determinism and loudness targets still hold with it on.

**F2. Sleep that winds down.** When the sleep timer runs, the session drifts over its length: tempo down 5–10%, the master low-pass closing by an octave, density falling, the last track ending on a held chord before the fade. Uses PLAN2's V2 session state.

### D. Distribution and sharing

**D1. Credits everywhere.**
- An About screen in the shared UI, generated from `CREDITS.md` at build time, reachable in every app.
- The same text in the Android store listing and the desktop packages' metadata.
- The terminal player (`apps/endless-lofi-desktop`): a `--credits` flag that prints `CREDITS.md`'s table, and one line at start-up naming the CC BY instruments in use.
- A test that fails if an asset in the kit files has no credit line, in the About screen or in the terminal player.

**D2. Seeds that travel.**
- "Save this track" is done (#94: links and tapes carry `track=N`). Left: keep it exact once V2 adds session state, and when the session changed mood since the seed began.
- The cassette label (PLAN2 U7, #85) as a share card: mood, key, tempo, seed, and a small picture from the scene renderer, exported as a PNG.
- A daily seed: the same music for everyone today, from the date.
- Favourites: a list of saved seed and track links, stored on the device (localStorage on the web, a file in the app's data folder on desktop and Android), with no account and no server. Each can be opened or removed, and the list exported as a text list of links.
- None of it needs a server: everything lives in the link.

**D3. Release builds.**
- Web: test on Android Chrome and iOS Safari, including background play and lock-screen controls (the roadmap's open item), and fix what fails.
- Android: test on two real phones (a mid-range and a low-end one, Android 10+), then a signed release APK on GitHub, then F-Droid (decision 3 first), then optionally Google Play.
- Desktop: AppImage or Flatpak for Linux, an unsigned `.dmg` and `.zip` for macOS and Windows built in CI, with SMTC media keys on Windows if it's cheap.
- Versioning: `1.0.0` for the first release, a changelog, and a note that seeds play different music after sound changes (PLAN2 decision 1), so share links name the version (`#v=1&mood=…&seed=…`).

**D4. Privacy and offline statement.** One paragraph in the README and the About screen: no account, no analytics, no network after the app has loaded except fetching its own instruments. Check that it's true: a test of the web build with the network cut after load, and a review of every `fetch`.

**D5. The page people land on.** The README and the GitHub Pages site lead with the player itself, a 30-second video per mood, the three things nobody else does (offline, open source, same seed same music), and the panel's results once E1 has run.

### X. The release

**X1. Release 1.0.** When every row of section 4 passes and the second panel (E1) meets its target: tag, publish the builds of D3, update the ROADMAP's Phase 0 exit criterion as met, and write a short post on how it works.

## 6. Order of work

| # | Step | Sound change | Depends on | Why here | Status |
|---|---|---|---|---|---|
| UI | Espresso scenes and app icons | no | | Shared visuals across platforms | done |
| 0 | Update `docs/AGENT_PROMPT.md` for round 3 | no | | Hands over this plan | done (this PR, with the ROADMAP's Round 3 section) |
| 1 | R0 benchmark, R4 golden renders | no | | Round 2's DSP has never been measured on a device | R0 desktop bench and per-stage profile (#107); bit-identical fixes, denormals and cached coefficients, 1.3–1.7× faster (#108), `fract` and `floor` without library calls (#109), ring-buffer indices without division (#110), envelopes and tremolo as running products in the FM, Rhodes, pickup and modal voices (#111), `cargo xtask bench --web` in Node (#112), the worklet warmed up before the music (#113: every mood within the web budget from a cold start; an occasional V8 tier-up block is over), samples kept as 16-bit (#114: 124 → 72 MiB on the web, bit-identical); collection pauses told apart in the web bench (#115: worst 27–40% once they are); the other voices' envelopes tried and dropped (no gain); Android measured on a Pixel 9 Pro over adb: 2.9–31× real time by core, no underruns with the screen off (AAudio's normal path, 160 ms buffer); on battery, work with the screen off: 3.7% an hour (target 4%; the app's own share about 0.5%), no underruns. R0 done. R4: golden renders of 15 effects and the vinyl surface on four fixed inputs, compared on x86-64 Linux (the hashes depend on the maths library: R2 decides what may differ between targets), and each effect at zero amount passes its input through (#120). R2 next |
| 2 | R2 determinism across targets | no | | Share links must work on every platform before they are promoted | Note hashes (`Engine::note_hash`, `tests/determinism.rs`) the same on x86-64, WebAssembly and ARM64 (`cargo xtask determinism`); audio web against native 82–91 dB apart except sleep, where modal voices ended notes at a zero crossing (a bug: cut while still ringing), fixed in #122 by an amplitude test that ignores phase; now 82–91 dB in every mood, and over −60 dB fails. R2 done |
| 3 | R1 long runs, R3 budgets in CI | no | 1 | Cheap, and they guard everything after | done: `cargo xtask soak`: 8 hours of every mood: finite, peaks ≤ −1.5 dBFS, windows within 3 LU, drift ≤ 0.07 LU an hour, the heap flat; work reaches 96 voices in a dense track (pad tails, modal and sampled keys), fine while no stolen voice is above −60 dBFS. No slowdown: the last hour renders within 0.92–1.05× of the first (against a reference render, the owner's rule: only a slowdown that grows counts). `cargo xtask budgets`: without the Rhodes (#129), first sound 2.26 MB, a listener 10.58 MB (budget 11), the desktop window 24.0 MB stripped, all crates free; the Android APK 19.9 MB for arm64 (its entries: a debug APK rebuilt in place holds free space); `--check`: every budget met |
| 3a | K1 loop-likeness per track | no | | Round 2 made the music less loop-like (section 2); measure it without the track changes first | done: `audit::loop_corr_tracks`, target ≥ 0.56: seeds 1–4 at 600 s read 0.27–0.55 per track, every mood under it (sleep lowest, 0.27–0.34) |
| 3b | K2 what costs loop-likeness | no | 3a | Says what K3 cuts | done: `cargo xtask loopcost`, table in SOUND.md: the tempo's 1/f drift costs 0.04–0.06 in every mood but sleep; the form templates help (the classic form alone is 0.01–0.07 lower); everything else within ±0.01 |
| 3c | K3 variation by subtraction | yes | 3b | The panel should hear the loop back | done: tempo drift removed (#134); work and energize without two breakdowns or the classic B, work's tracks 1.6× as long: focus 0.573, work 0.588, energize 0.534, relax 0.490, sleep 0.302, every mood in target on seeds 1–4; the loop repeats bar for bar within a section (#138, test `the_loop_repeats_within_a_section`): focus 0.574, work 0.655, energize 0.594, relax 0.491, sleep 0.308 |
| 4 | E1 first listening panel | no | 3c, 15 | Tells which complaints matter most | after the composition and sound work (section 7, decision 9) |
| 5 | E2 instrument tournament | no | | Decides S1 and S2 | |
| 6 | S0 sound policy | no | 5 | Written before anything is removed | |
| 6a | Q4 modulation from the position, Q5 integer phase | yes (subtle) | 1, 2 | Makes R2 and D2 exact; do it before the sound work moves on | done: the bus LFOs and the wow's drift from the position, integer phase (`fx::phase_at`, `fx::drift_at`); the azimuth's read fixed (#140); the voices' oscillators on integer phases and one polynomial sine for every per-sample sine (`sine.rs`, #141) |
| 6b | Q1 oversampling | yes | 1 | The cleanest gain for every distortion; R0 says what it costs | done, no sound change: `fx::Oversample` (−37 dB of aliases on a driven sine), but no curve aliases measurably on the music, and 2× everywhere cost 20–27% of the real-time factor: every stage at 1× (SOUND.md) |
| 6c | Q2 moving filter, Q3 cubic reads | yes | | Small, one PR each | done: Q2 (#144): `fx::Svf` and `Multimode`; the master and noise-bed low-passes on it (76–82 dB from before, audit unchanged); Q3 (#146): Hermite reads in wow, chorus and azimuth (a 6 kHz sine's level swing 0.65 → 0.08 dB) |
| 6d | Q6 echo, crush and glue | yes | 6c | Detail after the basics | the echo done (#148): wobble, repitch, hold; the crush done (#150): `fx::Restore` gives back half the dry drums' moves; the glue checked against Giannoulis et al. (2012): no difference, no change. Q6 done |
| 7 | S1 prune, load per mood | yes | 5, 6 | Smaller download, less memory | |
| 8 | S2 models, one per PR | yes | 5 | Start with the closest loss; the Rhodes first if it's close | |
| 9 | S3 vinyl stylus distortion | yes | | Character, after balance | |
| 10 | S4 brushes | yes | | The last gap recordings fill | |
| 10a | V2 session shape (from PLAN2) | yes | | E3 and F2 build on it | |
| 11 | E3 fatigue check, then retune V1 and V2 | yes | 3c, 4, 10a | Uses the panel's marks | |
| 12 | F2 sleep that winds down | yes | 10a | Uses V2 | |
| 13 | F1 focus modulation | yes (opt-in) | 2 | Experimental, off by default | |
| 14 | S5 Faust experiment | maybe | 8 | Only if S2 stalls | |
| 15 | Q7 grains and slices | maybe | | Only if they win their A/B | |
| a | D1 credits everywhere | no | | Needed by any release | |
| b | D4 privacy statement and its test | no | | | |
| c | D2 seeds that travel | no | 10a | | save this track done (#94); share card, daily seed and favourites left |
| d | D3 release builds and phone tests | no | 1, 2, a | Phones decide the CPU work | |
| e | D5 landing page | no | 4 | Uses the panel's results | |
| X | X1 release 1.0 | no | all rows of section 4 | | |

Run 1 to 6 first (3a to 3c included): they decide what the sound work does. If R0 shows a phone can't keep up, performance comes before any new sound. If E1 says the music already passes, skip ahead to D and X, and do S2 and S3 after the release.

In the PR that makes each step real, update this table with its status and PR number, the matching checkbox in [ROADMAP.md](ROADMAP.md) (add a "Round 3" section in step 0), and the documents that describe the changed code (`ARCHITECTURE.md`, `SOUND.md`, `ASSETS.md`, `CREDITS.md`, `REFERENCES.md`, and the code map in `AGENTS.md`).

## 7. Decisions for the owner

Assumed below unless you say otherwise:

1. **The goal of this round is a 1.0 release,** not more features. Anything that doesn't serve section 4 waits for round 4.
2. **Recordings that lose their tournament are retired** from the default build. They stay downloadable through `cargo xtask assets` for anyone who wants them.
3. **The Studio Rhodes LA (CC Sampling+) is out of the default build** (the owner's decision, 15 December 2026): Sampling+ is not a free licence, F-Droid flags non-free assets, and it was the web download's largest instrument. A Rhodes comes back only as a synthesized voice (S-steps) or a CC0/CC BY recording that wins its A/B.
4. **The project stays non-commercial** (docs/ASSETS.md). If that ever changes, remove the NC and Sampling+ assets first.
5. **The panel's clips are rendered files,** stored outside the repository, and the panel collects no personal data beyond the answers.
6. **F1 ships off by default and labelled experimental,** with no health claims anywhere.
7. **Suhina and other GPL projects are read for ideas only.** No code is copied or translated from them. For FM, the source is Dexed's MSFA (Apache-2.0), credited.
8. **Version 1 seeds are frozen at release.** After 1.0, a sound change that changes what a seed plays bumps the link version, and old links keep working by naming theirs, if that can be kept cheap. If not, they land on new music, as before.
9. **The listening panel waits until the composition and the sound are finished** (the owner's decision, 15 December 2026). E1, the panel members' part of E2 and E3, and D5, which uses the panel's results, come after the K, Q, S and V work; the steps below that waited for E1 (Q1, Q2, Q3, S3) go ahead on the audit and the owner's listening, as every sound PR already does.

## 8. Sources

Add anything a step relies on to [REFERENCES.md](REFERENCES.md) in that step's PR.

- Landscape:
  - Endel (endelsound.net; TechCrunch, 2022-05-20, on its stem-based engine)
  - Mubert's blog on its contributor library
  - Brain.fm's blog on amplitude modulation
  - Generative.fm docs and its samples repository (github.com/generative-music/samples-alex-bainter)
  - Magenta's Lo-Fi Player (experiments.withgoogle.com/lofiplayer)
  - Magenta RealTime (github.com/magenta/magenta-realtime)
  - Google AI Studio's deprecations page, for the Lyria RealTime shutdown on 2026-12-15
- Evidence for focus modulation: Woods et al., "Rapid modulation in music supports attention in listeners with attentional difficulties", *Communications Biology* 7, 1376 (2024). Its authors include Brain.fm staff.
- Modelled instruments: Modartt's Pianoteq 9 page (size and CPU); AAS Lounge Lizard EP-5 on KVR (size); a Gearspace thread on EP-5 realism.
- Open models:
  - Faust physical modelling library: Michon et al., "The Faust Physical Modeling Library"; faust.grame.fr, "Powered by Faust", for the Rust backend
  - Mutable Instruments Rings documentation and open-source page (MIT)
  - STK, the Synthesis ToolKit
  - FunDSP (lib.rs/crates/fundsp)
- Neural synthesis, for reference only:
  - DDSP-VST (Magenta's blog)
  - Ganis et al., arXiv 2103.07220
  - Caillon & Esling, "RAVE", arXiv 2111.05011
- DSP quality (Q):
  - Valenzuela and Constantinides, "Digital signal processing schemes for efficient interpolation and decimation", IEE Proceedings G, 1983 (polyphase IIR half-band filters)
  - Andrew Simper, "Linear Trapezoidal Integrated SVF" and related technical papers, Cytomic, 2013 (cytomic.com)
  - Giannoulis, Massberg and Reiss, "Digital Dynamic Range Compressor Design — A Tutorial and Analysis", JAES 60(6), 2012
  - Robert Bristow-Johnson, *Audio EQ Cookbook* (the biquads already in use)
  - Fractional-delay interpolation (Lagrange and related cubic interpolators): Laakso, Välimäki, Karjalainen and Laine, "Splitting the Unit Delay", IEEE Signal Processing Magazine, 1996
- Codecs: Xiph, "Opus Recommended Settings" (wiki.xiph.org). The project already uses QOA (PLAN2 I3).
- Suhina (github.com/suhina-daw/suhina-daw, GPL-3.0): its specs `docs/spec/` and the descriptions at the top of `devices/vinyl-distortion`, `devices/saturator`, `devices/overdrive`, `devices/delay`, `devices/compressor` and the modules of `crates/dsp/src/` (`modal.rs`, `oversample.rs`, `iir_oversample.rs`, `svf.rs`, `delay.rs`, `lfo.rs`, `fm/`), read for ideas only. Its `ATTRIBUTION.md` names Dexed's MSFA (Apache-2.0) as the source of its FM engine.
- The full review, with every link, is the research report of 2026-12-13 in the owner's conversation. Copy the parts a step needs into `docs/RESEARCH3.md` in step 0.
