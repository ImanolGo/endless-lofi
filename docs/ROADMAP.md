# Roadmap

## Round 4 — production and composition · 16 December 2026

For a fresh session, point the agent to [AGENT_PROMPT.md](AGENT_PROMPT.md). [PLAN4](PLAN4.md) sets the order. [LOG4](LOG4.md) records Round 4 decisions and [LOG3](LOG3.md) records the engineering baseline. Release 1.0 remains open.

- [x] [Instrument review](PRODUCTION4.md) — local seed-1 solos, sample tuning screen, matched comparisons and two synth studies. These are exploratory results.

**A3 approved on 17 December.** The [movement guide](MOVEMENT4.md) records the verified comparisons. **B1 fixture verified and auditioned.** The owner heard very little difference between the straight and template takes, with a tentative preference for the template. **B2 auditioned.** The [owner and Astra listening notes](WORK4.md#listening-result) identify the hand-written score for B3. Use the produced mix as the working reference and retain the dry control. **B3 approved.** Live keys carry forward after the tie with printed playback. An original played take was unavailable. The [B4 production fixture](WORK4.md#b4-work-production-and-dynamics) carries the live Work score forward.

- [x] A0 — reproducible listening fixtures, hidden keys and aligned exports
- [x] A1 — measured decoded sample tuning and playback across zone boundaries. Listening to the flagged cases remains open before any retune.
- [x] A2 — trace sounding notes across chord changes and loop joins, and render the diagnostic comparisons
- [x] A3 — isolated pitch movement and rendered matched comparisons. Choose any repair after listening.
- [x] A4 — [lead flute articulation](FLUTE4.md#rust-articulation-through-the-full-mix). Owner approved the audition and moved on to B3. Astra preferred the Rust prototype in isolation and tied both voices in the full Work and Relax mixes. The current synth stays the default.
- [x] B1 — straight, template and hand-played drum fixtures verified. Carry the tentatively preferred Groove MIDI take into B2.
- [x] B2 — render and audition the four eight-bar score and production comparisons
- [x] B3 — owner approved the live keys after the live and printed comparison (E2, Q7 slices). The original played take was unavailable.
- [x] B4 — Work release mix approved. Automatic vinyl and ambience are off in Work. Manual texture controls are available. The [4 dB lead trim](WORK4.md#lead-trim-follow-up) remains exploratory.
  - [x] Document the [S0 recording and synthesis policy](SOUND.md#recording-and-synthesis-policy-s0).
  - [x] Choose the [Work noise bed](WORK4.md#stock-work-noise-bed). The owner and Astra preferred the muted bed on both seeds. The owner also preferred dry over room and saturation in isolation.
- [ ] B5 — pin assets and test deterministic preparation (S1). Deferred while live keys are the reference.
- [x] C1 — generalize Work to unseen seeds and audition the four- to six-minute form.
  - [x] Verify the [ten-seed Work control set](WORK-HOLDOUT4.md).
  - [x] Carry the approved [alternate hook rests](WORK-HOLDOUT4.md#playback-candidate) into Work playback.
  - [x] Capture the [long Work form](WORK-HOLDOUT4.md#long-work-form) on all ten seeds.
  - [x] Promote the approved five-minute form to new Work playback in [#182](https://github.com/ImanolGo/endless-lofi/pull/182). Existing saved seeds use the shorter form.
  - [x] Record the owner's [Work fatigue approval](LOG4.md#19-december-2026--work-fatigue-approval). The release-wide D trials remain open.
- [x] C2 — calm deep house for Focus
  - [x] Prepare the [112 BPM Focus audition](FOCUS4.md) and freeze ten holdout seeds.
  - [x] Record the bass tie and the mixed result on hat movement. Carry the shorter gate and steady hats into the longer audition.
  - [x] Approve the gradual changes in the six-span Focus form.
  - [x] Move the approved score into the core and verify the audition renders.
  - [x] Merge the approved [opt-in Focus playback](FOCUS4.md#playback-candidate) with seed replay compatibility.
- [x] C3 — beatless Sleep and gradual wind-down (F2)
  - [x] Prepare the [beatless pad and wind-down audition](SLEEP4.md) and freeze ten holdout seeds.
  - [x] Carry the approved warm pad and gradual darkening into the long form.
  - [x] Audition and approve the [sixteen-minute Sleep form](SLEEP4.md#sixteen-minute-form).
  - [x] Build the [version-4 Sleep playback candidate](SLEEP4.md#opt-in-playback) with seed replay compatibility.
  - [x] Approve and merge opt-in playback in #196.
- [x] C4 — Balearic Relax
  - [x] Prepare the [matched arrangement audition](RELAX4.md).
  - [x] Select the spaced Wurlitzer and quiet reply for the 6:24 form.
  - [x] Build the [version-5 Relax playback candidate](RELAX4.md#opt-in-playback).
  - [x] Approve and merge opt-in playback in #199.
- [x] C5 — modal Energize and controlled microtonal comparison
  - [x] Prepare the [matched modal and tuning audition](ENERGIZE4.md).
  - [x] Carry Phrygian dominant and the Dorian control into the longer form.
  - [x] Approve the Phrygian dominant form for playback development.
  - [x] Build the [version-6 Energize playback candidate](ENERGIZE4.md#opt-in-playback).
  - [x] Approve and merge opt-in playback in #203.
- [ ] Compare three arrangements per station in blind pairs and measure perceived variety. Trial a new oscillator only against an identified gap.
- [ ] C6 — longer forms, transitions, replay compatibility and V2
  - [x] Add [replay versions to seed links and saved tapes](ARCHITECTURE.md#seed-replay-versions) before enabling the longer Work generator.
  - [x] Build the [transition capture and measurement tool](TRANSITIONS4.md).
  - [x] Review the baseline joins, skips and mood switches. The owner confirmed Astra’s Work arrival finding and the natural Sleep fade.
  - [x] Owner approved the [Work arrival audition](TRANSITIONS4.md#work-arrival-audition).
  - [x] Build the [version-7 playback candidate](TRANSITIONS4.md#opt-in-playback).
  - [x] Owner listened to and approved version-7 opt-in playback in #207.
  - [ ] Use sustained listening and E3 timestamps to evaluate track-to-track energy and the V2 session shape.
- [ ] D — run short comparisons throughout, then E1 and E3 before release
  - [x] Astra preferred the opt-in Focus form on both blind pilot seeds. The owner approved carrying it forward.
  - [x] Build the [opt-in Focus handoff playback candidate](FOCUS4.md#opt-in-handoff-playback).
  - [x] Owner listened to and approved opt-in version 9 in #213.
  - [ ] Collect the [sustained Focus results](FOCUS-LISTENING4.md) before the default decision.
- [ ] In parallel — D1 credits and D4 privacy
  - [x] Show the shared About credits in the graphical apps and expose `--credits` in the terminal player.
  - [ ] Carry the credits into Android store and desktop package metadata when preparing the listings.
  - [x] D4 privacy and offline behavior documented and exercised in desktop Chromium.
- [ ] Release — D3 device and distribution checks, then X1 review

Model experiments are optional after B. See PLAN4's final section for deferred and retired items. Follow AGENTS.md sound review and PR rules. Update this list with evidence at each merge.

## Round 3 record ([PLAN3.md](PLAN3.md))

The remaining round-3 checkboxes below record the handoff. Their original order and dependencies are superseded by PLAN4. Unchecked items include retired proposals.

- [x] Espresso scenes and radio icons for web, desktop and Android (16 December 2026).

**Done in round 3** (details in [LOG3.md](LOG3.md)):
- **Readiness (R0–R4):** the benchmark (`cargo xtask bench`, `--web`), long runs (`cargo xtask soak`), determinism across x86-64, ARM64 and WASM (`cargo xtask determinism`), budgets (`cargo xtask budgets --check`: every budget met), golden renders of every effect.
- **Keep the loop (K1–K3):** loop-likeness measured per track, what costs it measured, and the loop now repeats bar for bar within a section. Every mood meets its per-track target (focus and work ≥ 0.56, energize ≥ 0.50, relax ≥ 0.40, sleep ≥ 0.27).
- **DSP quality (Q1–Q6):** oversampling measured and left at 1×, a state-variable filter for the cutoffs that move, cubic reads from the delays that move, modulation from the sample position, integer phase with one polynomial sine, and the echo's wobble, repitch and hold, the drum crush's restore and the glue checked against the literature.

**Readiness tools (no sound change):**
- [x] R0 performance benchmark: `cargo xtask bench`, a `?bench` page on the web, an Android debug screen; fix the worst offenders bit-identically (the desktop bench and a per-stage profile in #107; denormals flushed and coefficients cached, bit-identical, in #108; `fract` and `floor` without library calls in #109; ring-buffer indices without division in #110; voice envelopes in #111; `cargo xtask bench --web` in #112; the worklet warmed up before the music in #113; samples kept as 16-bit in #114; garbage-collection pauses told apart in #115; other voices' envelopes tried and dropped; Android measured over adb in #116 and on battery: 3.7% an hour, no underruns. The Node bench stands in for a `?bench` page and adb for an Android screen)
- [x] R1 long runs: `cargo xtask soak <hours>` (#123; drift and heap checks, 8 hours of every mood: no drift, no growth, finite; work reaches the voice limit in a dense track, and only steals above −60 dBFS count)
- [x] R2 determinism across targets: note-event hashes on x86-64, ARM64 and WASM (`cargo xtask determinism`, all the same, #121); the audio comparison found modal voices cut short at a zero crossing, fixed in #122, and now fails above −60 dB
- [x] R3 budgets: download, package size, licences (`cargo xtask budgets --check`, #125; every budget met since the Rhodes is out, #129, and the APK is counted by its entries, #131; the web budget raised to 11 MB for a listener); it joins the nightly checks once CI is back
- [x] R4 golden renders for every effect: 15 effects and the vinyl surface on four fixed inputs (impulse, sweep, noise, a drum loop), hashed in `tests/golden/fx.txt`; each effect at zero amount passes its input through, the limiter delayed by its lookahead (#120)

**Keep the loop:**

Loop-likeness regressed in round 2 ([PLAN3.md section 5, K](PLAN3.md#k-keep-the-loop)); since K3 every mood meets its per-track target.
- [x] K1 loop-likeness per track, on the engine's track clock (#132); targets per mood since K2: focus and work ≥ 0.56, energize ≥ 0.50, relax ≥ 0.40, sleep ≥ 0.27
- [x] K2 what costs loop-likeness: each round-2 variation switched off in turn, a table in `SOUND.md` (`cargo xtask loopcost`, #133): the tempo's drift was nearly the whole loss
- [x] K3 variation by subtraction: the loop repeats bar for bar within a section, changes on 4- or 8-bar boundaries (the tempo holds, #134; work's forms, #137; the loop repeats within a section, #138: every mood in target)

**Evaluation:**
- [ ] E1 the listening panel (10–20 listeners, `tools/panel/`, results in `docs/PANEL.md`); after the composition and sound work (the owner's decision, 15 December 2026), and once more before the release
- [ ] E2 instrument tournament: every recorded instrument against its synthesized voice, blind
- [ ] E3 fatigue check, then retune V1 and V2

**DSP quality** (sound changes, small):
- [x] Q1 oversampling around every nonlinearity: measured, not used: `fx::Oversample` cuts the aliases of a driven 5 kHz sine by 37 dB, but on the music no curve aliases measurably at 1×, and 2× everywhere cost 20–27% of the real-time factor; every stage stays at 1× (SOUND.md)
- [x] Q2 a state-variable filter for cutoffs that move: `fx::Svf`, `Multimode`; the master and noise-bed low-passes on it (#144)
- [x] Q3 cubic reads from modulated delays: wow, chorus and azimuth read with a 4-point Hermite (#146)
- [x] Q4 modulation from the position: the bus LFOs and the wow's drift from the sample position in the track, the azimuth's read fixed (#140)
- [x] Q5 integer phase: the voices' long-running oscillators on whole-number phase steps, one polynomial sine for every per-sample sine (`sine.rs`, #141)
- [x] Q6 echo, crush and glue details: the echo's wobble, repitch and hold (#148), the crush's restore (#150), the glue checked against Giannoulis et al. (2012), no difference
- [ ] Q7 grains and slices (optional, only if they win their A/B)

**Sound policy and synthesis:**
- [ ] S0 the sound policy, written down
- [ ] S1 prune the recordings that lose; load instruments per mood on the web
- [ ] S1 test: recordings that load mid-track change no instrument until the next track, and never what is composed
- [ ] S2 better models, one per PR (Rhodes-style e-piano first if it's close)
- [ ] S3 vinyl stylus distortion
- [ ] S4 brushes
- [ ] S5 Faust physical models (experiment, only if S2 stalls)

**Variety and function:**
- [ ] V2 a session with a shape (from PLAN2): a drifting state, an energy arc, related keys between tracks
- [ ] F1 focus modulation (opt-in, experimental)
- [ ] F2 sleep that winds down

**Distribution:**
- [x] D1 in-app credits: a shared About panel from `CREDITS.md` and an embedded-asset coverage test
- [x] D1 credits in the terminal player: `--credits` prints the table, and a start-up line names the CC BY instruments in use
- [ ] D2 seeds that travel: save this track (done, #94), a share card from the cassette label, a daily seed
- [ ] D2 favourites: saved seed and track links on the device (no account, no server); open, remove, export as a list of links
- [ ] D3 release builds and phone tests: web on Android Chrome and iOS Safari, Android on two phones and a signed APK (then F-Droid), desktop packages, versioned links
- [ ] D4 privacy and offline statement, with its test
- [ ] D5 the landing page
- [ ] X1 release 1.0

## Phase 0: sound and core (desktop)

**Core:**
- [x] Workspace, CI, docs
- [x] Dependency-free core: theory, progressions, voicing
- [x] Conductor: tracks, sections, transitions, mood switching
- [x] Desktop terminal player (cpal) and WAV renderer
- [x] Terminal player for scripts and plugins (#38): `--json` (commands on stdin, status JSON lines on stdout, start-up flags for mood, seed, volume, textures, sleep and paused)

**Arrangement** (from the listening feedback in issue #2):
- [x] Layers enter and leave per 4-bar phrase: arrangement templates adapted to the mood (replaced by the song form in S4)
- [x] Comping styles for the keys: held, charleston, push, broken, half notes, 8th/quarter arpeggios, off-beat stabs
- [x] Counter-melody layer on the other melodic voice, answering the lead's rests (since S4: answers written once into the hook's rests)
- [x] More instruments and several sounds per instrument: vibraphone, bells, organ, muted guitar, harp, flute, string pad, sub and pluck basses; an ensemble per track from per-mood pools
- [x] Texture layers: rain, tape hiss, room tone (synthesized; CC0 samples later)
- [x] Solo sections (removed in S4: the hook repeats instead)
- [x] Bigger progression library (29: secondary dominants, tritone subs, borrowed chords, passing diminished, 8-bar forms) tagged by mood, with half-bar and two-bar chords, a slow harmonic rhythm per track, a contrasting progression for the B section, and per-track reharmonisation (tritone subs, approach chords)
- [x] Melodies follow altered chords (chord scales)

**Composition:**
- [x] Drum pattern library: 12 grooves tagged by mood with accents, ghost notes and maybe-hits, open hats choked by the closed hat, rimshots, shaker, five section-end fills, and a second groove for the B section
- [x] Melody motifs developed through phrase forms (sentence, period, call and response, echo, breathing); since S4 one form per track, written once as the hook
- [x] Chord voicing variety: close, drop 2, rootless, shell and spread voicings per track, voice leading, no muddy low intervals; pads always spread
- [x] Bass lines: 9 patterns of chord degrees tagged by mood, approach notes into chord changes, walk-ups into new sections

**Sound, synth v1 → v2:**
- [x] Synth voices v1: FM e-piano, pluck, pad, bass, kick, snare, hat
- [x] FX v1: saturation, wow and flutter, master LPF, reverb, vinyl, sidechain
- [x] Pluck tuning (all-pass fractional delay), pick-position comb and body filter (Jaffe & Smith 1983)
- [x] FM e-piano v2: 3 operator pairs, velocity → brightness, key scaling, tremolo, bark
- [x] polyBLEP oscillators for pads (Välimäki & Huovilainen 2007)
- [x] 808-style drum voices, a kit varied per track (now the alternative to the sampled kits)
- [x] Per-track timbre drift (small random offsets on FM index, cutoff, envelopes)
- [x] Bit/sample-rate reduction ("crunch") on the drum bus, amount per mood
- [x] Loudness test with `ebur128` (in `xtask`): −16 LUFS integrated (sleep −20), ≤ −1 dBTP; `cargo xtask loudness`

**The plan's sound steps** ([PLAN.md](PLAN.md) section 4):
- [x] S0 audit tool (#21): `Engine::render_stems` and `cargo xtask audit`, the measurements of RESEARCH.md per mood
- [x] S1 mix and dynamics (#22): buses saturated separately, kick sidechain timed to the hit, 2:1 bus compressor with a detector high-pass, mono lows, band-limited reverb, wow on the keys only, lookahead limiter
- [x] S2 groove, first half (#23): per-track `Feel` (kick on the grid, hats swung with their own offset, snare fixed late or early, bass behind the kick, ±2 ms jitter, hat accents); pitched jitter centred
- [x] S2 groove, second half (#43): per-instrument timing and velocity tables from the Groove MIDI Dataset (`cargo xtask groove`; PLAN order #12): 58 drummers' templates; each track with drums plays one, on top of the mood's swing and lateness
- [x] S3 sampler and drum kits (#24): `SampleBank` in the core (velocity layers, round robins, level-matched to the synth voices); `endless-lofi-assets` with three embedded CC0 kits from Karoryfer (1.25 MB); `cargo xtask assets`; the 808 kit stays for energize and A/B
- [x] S4 loop-first composer (#25): one 4- or 8-bar loop per track with a hook written once, arranged as intro → groove → hook → (B) → breakdown → return → outro over 130–170 s; fades, filter moves, fills and drops at section ends
- [x] S5 melodic samples, one instrument per PR with a blind A/B against its synth: electric piano (sampled Wurlitzer, #30), upright piano (VCSL, #31), upright bass (Meatbass, #32), vibraphone (VCSL, #34), nylon guitar (FreePats, #35), and the "resample" trick (#36) (PLAN order #8). On the web they load after the music starts (first download about 1.2 MB)
- ~~S6 harmony tables from Chordonomicon~~: dropped, the dataset is CC BY-NC 4.0 (PLAN decision 4)
- [ ] Listening pass on every mood; tune levels and timbres (→ round 3, E1)

**Exit criterion:** 30 minutes of any mood that friends would leave on while working. Round 3 measures it with the panel (E1) and closes it at the release (X1).

## Phase 1: apps ([PLAN.md](PLAN.md) section 5)

- [x] Control layer (#26): `Command` and `Engine::apply` for play, pause (fade), mood, textures, skip, seed, sleep timer (in the engine) and volume; `Status` with seed, elapsed time, sleep time left and output RMS; the desktop player uses `rtrb` queues both ways
- [x] Web (#29): `endless-lofi-wasm` (C ABI, no imports), a hand-written AudioWorklet, the Dioxus UI, a PWA (manifest, offline service worker), `cargo xtask web`, and a workflow that publishes `main` to GitHub Pages
- [ ] Web on phones (→ round 3, D3): try the media-element route, lock-screen controls and background play on Android Chrome and iOS Safari (tested so far on desktop Chrome)
- [x] "Save this track": return to a track, not only to a seed's first track (#94: links and tapes carry `track=N`; `Command::SetTrack` composes the seed's tracks up to it, silent, two steps a frame, about 0.2 s for 20 tracks; exact when the session kept one mood since the seed began, otherwise the seed's start is saved)
- [x] One screen on every platform: play button, five mood chips, texture drawer, sleep timer (15, 30, 60 minutes with a 45 s fade), seed and share link, now-playing line, a small animated scene (web #29 and desktop #39 share `crates/endless-lofi-ui`; Android shows the same screen in its WebView, with the pixel scenes since #88)
- [x] Desktop app (#9): the same screen in a window (#39), tray icon and media keys (#40: MPRIS on Linux, Now Playing on macOS; SMTC on Windows not done). No packages: install with `cargo install --locked --path apps/endless-lofi-gui` (and `apps/endless-lofi-desktop` for the terminal player)
- [ ] Android (#10; the rest → round 3, D3): thin Kotlin shell with a Media3 session service, Rust through cargo-ndk, AAudio through cpal. The shared screen in a WebView and the engine on AAudio; a Media3 session service for background play, the notification, lock-screen and headset controls, audio focus and becoming-noisy. Tested on a real phone (#96): music on in the background and with the screen locked, audio focus held, pause, play and next from the lock screen; the lock-screen card now follows the tracks with the screen off. Left: headset buttons and unplugging
- [x] README rewrite with a web demo link and a short video (#11, PLAN section 6): demo links per mood, a 27 s video of four moods with a GIF fallback (`tools/demo/make_demo.py` remakes both), platform table, library quick start, review by listening

## Round 2: sound depth, variety and scenes ([PLAN2.md](PLAN2.md)), closed 2026-12-14

Everything here is done or dropped; V2 moved to round 3.

**Tools:**
- [x] T0 (#49): the round-2 columns in `cargo xtask audit` (width per band, pump, flux, noise floor, octave bands) with target bands per mood, and `cargo xtask variety`

**Mix and tone:**
- [x] M1 dark keys, shaped noise (#50): a low-pass per melodic instrument, textures filtered like tape and vinyl and under the track's ceiling, velocity to brightness, a low-pass on the drum bus
- [x] M2 width (#52): chorus, stereo tremolo, wider placement, azimuth drift; lows stay mono
- [x] M3 glue (#53): one compressor for the whole beat with the noise inside, noise that follows the drums, parallel drum crush
- [x] M4 tape and vinyl (#58): emphasis around an asymmetric clip, head bump, 1/f wow, wear, three-layer crackle, tape stops and needle drops, bass harmonics
- [x] M5 space (#60): a plate reverb, a long diffuse one for sleep, a tape echo send, a snare room

**Performance:**
- [x] P1 played chords and phrases (#51): voiced velocities, the melody ahead of the chord, rolls, phrase arches, a laid-back hook, 1/f drift shared by the band
- [x] P2 articulation (#59): note lengths, bass ghosts and slides, grace notes, scoops, vibrato

**Composition:**
- [x] C1 a hook that develops (#55): variation operators, sentence and period forms, one change per pass, note-by-note build and take-down
- [x] C2 counter-voices (#57): a counterpoint filter, guide-tone lines (line clichés and a pad top line still open)
- [x] C3 forms (#56): six to eight song forms, loop lengths of 4, 6+2 and 8 bars, section devices
- [x] C4 (#71) harmony colour: neo-soul voicings, side-slips, a reharmonised last pass, royal-road and vamp progressions
- [x] C5 sleep as its own music (#61): loops of unequal length, a real sub, slow attacks, long reverb
- [x] C6 (#72) texture layers and chops: a 3-bar or 5-beat layer, ostinato cells, stutters and reverse swells

**Variety:**
- [x] V1 pools and memory (#54): re-weighted instrument pools, a no-repeat memory, per-track sound draws (replaces "a longer no-repeat memory" below)
- ~~V2 a session with a shape~~: moved to round 3 (V2)

**Instruments and samples:**
- [x] I1 (#62) modal mallets (marimba, kalimba, glockenspiel, celesta, music box) and a pickup e-piano
- [x] I2 (#64) pads: Juno-style, tape flutes and strings, a vowel pad, a frozen pad
- [x] B1 (#66, #70) bass sound: a plucked electric bass model with a pickup, a ladder-filter synth bass, recorded CC0 electric basses (FreePats Yamaha RBX, Karoryfer Fashionbass, Growlybass or Swagbass); the recorded one is Swagbass; the synthesized pluck bass retired in #86
- [x] B2 (#65) bass lines and grooves: about 25 patterns, lines locked to the kick, a walking-line generator, a riff per track, phrase-end fills, grooves that leave the bass room
- [x] I3 QOA-compressed kits, then a Rhodes Mark II, a jazz guitar, an electric bass, a kalimba, two more drum kits, percussion, a rare sax or trumpet lead (QOA instruments, 13.8 to 3.5 MB, in #68; the electric bass in #70; a Rhodes, the Studio Rhodes LA, in #73; a jazz guitar in #74; the kalimba skipped; the Gogodze Phu Vol II and Virtuosity Drums kits in #75; a rare tenor sax lead in #76; tambourine and congas in #79)
- [x] I4 recorded textures from Freesound CC0: rain and vinyl crackle (#89); the places' sounds as room tone, crickets, train, sea and city (#95); a page turned and a cup set down (#99). Café and fire dropped: no scene shows them

**Learned, offline (optional; each must win a blind A/B):**
- ~~L1 sound-matched preset tables~~: dropped; round 3's S2 improves the models themselves
- ~~L2 a DDSP-style timbre model, L3 a drum-hit generator~~: dropped; PLAN3 section 2 finds neural synthesis not worth its cost here

**The screen:**
- [x] U0 a new icon: a loop of tape as an infinity sign (`tools/icon.py`), with maskable, monochrome and favicon versions; later a cassette, and since the parametric scenes the radio with its meter lit, with an adaptive Android icon (#106), the same drawing as the scene's radio (#118)
- [x] U1 a scene renderer: an indexed framebuffer in Rust on one canvas, 10 to 12 frames per second, palette cycling (#77: `pixels.rs` and the first scene on it, the view out of the window, behind `?pixels` until it is measured on a phone; the SVG room stays the default)
- [x] U2 the room, alive: window parallax, sky by the clock, the texture sliders made visible (#80: `room.rs`; the default on the web and Android since #88, `?svg` for the earlier SVG room)
- [x] U3 zen mode and keyboard shortcuts (#78: Z or the drawer's zen chip fades the controls after 8 s without input while the music plays; R/H/T toggle the textures, F full screen with a wake lock; S cycles the scenes since #87; C shows a pixel clock in the scene, #91)
- [x] U4–U6 scenes: night train, beach at night, rooftop at dusk; a scene picker (the night train in #87, for focus and sleep, with S and a drawer chip to pick a scene; the beach in #82, for relax and half the sleep seeds; the rooftop in #83, for energize; the picker with thumbnails in #90)
- [x] U7 a companion, rare events, the now-playing line as a cassette label (the cat and the seeded events in #84; the cassette label, the share title and the tape shelf in #85)
- [x] U8 parametric scenes: five places in front of generated views, any mood on any of them, the radio, lamp, mug and plant at the same spot in every place, the weather and the light set by the mood, the track, the clock and the music; `?debug` pins any of it; moods fade, scenes crossfade (#100; the cat retired); in the desktop window too (#102); the radio redrawn to match the icon, its tuner gliding to each mood's station (#117)

## Phase 2: samples, variety and polish (folded into rounds 2 and 3)

**Samples:**
- [x] Asset pipeline for drums (S3): `assets/manifest.toml` → download → lo-fi treatment → `drums.lofikit`, and the `CREDITS.md` table
- [x] Drum one-shots from CC0 sources (S3: Karoryfer Big Rusty, Swirly, Unruly)
- [x] Melodic instruments: see S5 above
- [x] Texture library from Freesound CC0: done as I4 above
- ~~Record a CC0 Rhodes (2 layers, every minor third; SOUND.md)~~: not needed, the Studio Rhodes LA (CC Sampling+ 1.0) played from #73 until it was dropped on 2026-12-15

**Variety and polish:**
- [x] Level sliders for the ambience layers: `Engine::set_texture` (desktop: `rain 0.8`, `hiss +`, `room off`, `rain auto`; GUI sliders come with the apps)
- [x] A quick switch: a mood change, skip or new seed fades out in 0.6 s and starts the next track at once, instead of after a transition bar (2–6 s)
- [x] A longer no-repeat memory: V1 (#54); session-level drift → round 3, V2
- [x] Repetition metrics: `cargo xtask variety` (T0, #49) reports shares, runs and repeats over a long session
- [ ] Blind listening panel (10–20 people, 30-minute sessions) → round 3, E1
- [ ] Optional amplitude-modulation "focus boost" (experimental; Woods et al. 2024) → round 3, F1

## Ideas parking lot

Not planned in any round. Pick one up only with a reason from the panel or the owner.

- A small GrooVAE-style humaniser, if the groove tables stop being enough ([ML.md](ML.md))
- A melody model, only if it beats the rules in a blind A/B ([ML.md](ML.md))
- Per-user "more like this" steering
- Export a session to WAV/OGG
- MIDI out for musicians
