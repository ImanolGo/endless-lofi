# Sound plan: synths, instruments and samples

The composer decides *what* plays. This document is about *how it sounds*, which is where most of the perceived quality comes from. All sources are listed in [REFERENCES.md](REFERENCES.md).

## Strategy: hybrid, per instrument

Synthesize what synthesis does well (drums, bass, pads, plucks, FM keys). Sample what it does poorly (acoustic piano, a real Rhodes, maybe guitar). Synthesis keeps the app small and lets every track get a slightly different instrument. Samples add realism where the ear is most sensitive.

| Instrument | Now | v2 synth target | Sample option | Sample source → license |
|---|---|---|---|---|
| Electric piano | Sampled Wurlitzer EP200 or upright piano on 60–80% of tracks (`MoodParams::sampled_keys`); otherwise 3 FM operator pairs (body, tine, detuned), velocity → brightness, key scaling, tremolo, bark | — | **Done (S5 step 1)** | Greg Sullivan E-Pianos → CC BY 3.0 (in use) · own recording → CC0 · [jRhodes3d](ASSETS.md) → local comparison only |
| Vibraphone, bells | FM presets: vibes (partials 1 : 4, motor tremolo), bells (inharmonic 3.5 ratio); sampled VCSL vibraphone (soft mallets) stands in for the vibes on the keys' share of tracks | — | **Vibes done (S5 step 4)** | VCSL → CC0 |
| Organ, flute | Organ: 3 drawbar sines + percussion + slow tremolo. Flute: sine harmonics + breath noise + delayed vibrato; a sampled tenor sax stands in for it on about one track in twelve (the rare lead, PLAN2 I3), an octave down | — | Optional | VCSL tenor sax → CC0 |
| Acoustic piano | Sampled Knight upright, as a second stand-in for the e-piano | — (hard to synthesize well) | **Done (S5 step 2)** | VCSL Knight upright → CC0 (in use) · Salamander (trimmed) → CC BY 3.0 · FreePats small piano → CC0 |
| Bass | Round (sine + 2nd harmonic), sub (near-pure sine), pluck (polyBLEP saw through a closing filter; retired, its tracks play the round or finger bass); a sampled upright stands in for the round bass, and a sampled flatwound electric (Swagbass) for the finger bass, on 40–70% of tracks | — | **Done (S5 step 3)** | Karoryfer Meatbass (upright, pizzicato), Swagbass (electric, fingered) → CC0 (in use) / Growlybass → CC0 |
| Pad | 3 polyBLEP saws + LPF with slow LFO: warm pad, brighter string pad | chorus, pan LFOs | No | — |
| Pluck / guitar | Karplus-Strong with tuning all-pass, pick-position comb and two body resonators: nylon, muted guitar, harp; a sampled nylon guitar stands in for the nylon pluck, and a sampled clean jazz electric for the muted guitar, on the keys' share of tracks | Dispersion for stiffer strings | **Nylon done (S5 step 5); jazz guitar (I3)** | FreePats Spanish Classical Guitar, FSBS Electric Guitar Clean #2 (Jazz) → CC0 |
| Kick | **Sampled** (S3), from five CC0 kits; the 808-style voice (sine with a fast pitch drop to the key's root or fifth, click, drive) is the alternative | — | Done | Karoryfer Big Rusty, Swirly, Unruly, Gogodze Phu Vol II; Virtuosity Drums (Versilian, Karoryfer) → CC0 |
| Snare / rim | **Sampled** (S3); the 808-style snare (two tuned head modes + band-passed snappy noise) is the alternative. Rimshot: sampled side stick, or click + two wooden tones where a kit has none | Brush variant | Done | Karoryfer → CC0 |
| Hats | **Sampled** (S3), open hat choked by the closed one; the 808-style hats (six square oscillators, 205–800 Hz, with noise) are the alternative. Shaker: recorded on the Virtuosity kit, band-passed noise on the others. Hand percussion (PLAN2 I3): a tambourine, a conga and a tumba, recorded (Virtuosity), with synthesized stand-ins (bright noise and three jingle tones; a falling sine head and a noise slap) | — | Done | Karoryfer → CC0 |
| Textures | Vinyl hiss and crackle in two layers (dust, pops rung through a 1–3 kHz resonance), both at random; rain, recorded (a 48 s loop from Freesound, CC0; PLAN2 I4) or, until it loads, synthesized (400 Hz–7 kHz noise, gusts, droplets), tape hiss with a recorded vinyl crackle under it (rising into 2–4 kHz, rolled off above 7 kHz), room tone (the place the picture shows: crickets in the room, the night train, the sea on the beach, the city on the rooftop, recorded; PLAN2 I4; synthesized until they load), chosen per track and faded over ~4 s, under a low-pass at the track's ceiling and at a level per mood (`MoodParams::texture_db`) | Crackle with dust-density control | **Yes** | Freesound CC0: vinyl, tape, rain, room tone |

## Recording and synthesis policy (S0)

Use synthesis for parts where it comes close in a matched mix or offers
useful variation across tracks. Start with recordings for acoustic piano,
acoustic drums and brushes, and hand percussion. Audition upright and
electric bass, rare wind leads, and other exposed roles against the synth
in the intended station. Review existing recordings before removing them.
Keep the lead, kick and bass clear. A station can use a quiet or silent
bed if added texture obscures the groove or makes repeated listening tiring.
Work starts with a silent bed. Listeners can still turn on rain, tape
hiss or room tone. The tape treatment on the music remains part of Work's mix.

A recording proposed for the default build needs a matched listening
comparison, a measured download and memory cost, and a compatible
documented license. See [asset policy](ASSETS.md#default-build).

Use the station's purpose to decide what a recording needs to add.

| Station | What to listen for |
|---|---|
| Focus | A dependable kick and bass relationship under gradual changes. Keep foreground attacks out of the way. |
| Work | A played drum and keys pocket. Compare each added layer against the live, dry reference. |
| Energize | Interlocking riff attacks and clear modal intervals. Keep enough space to hear both parts. |
| Relax | Exposed acoustic detail and spacious replies with soft transitions. |
| Sleep | Gradual swells and quiet acoustic texture without audible pulses or startling attacks. |

## Synth work (v2)

**FM electric piano (v2, done)**
- Three operator pairs in the spirit of the DX7 "E.PIANO 1" algorithm (`RhodesPatch`): a 1:1 body pair, a tine pair whose 14× modulator gives the metallic attack and decays fast, and a pair detuned by a few cents for slow beating warmth.
- Velocity sets the body index by velocity squared, so hard notes are much brighter than soft ones (test `epiano_is_brighter_when_played_harder`), and drives a little even-harmonic "bark".
- Key scaling: above middle C the index and the decay time shrink, so high notes are darker and shorter (test `epiano_high_notes_fade_sooner`). It follows the note's own pitch, not its bend or vibrato.
- Suitcase-style amplitude tremolo (about 4 Hz, varied per track). Stereo auto-pan would need per-sample panning in the mixer; not done.
- Reference: Chowning (1973).

**Pluck: pick position and body (done)**
- The noise burst goes through a comb, x[i] − x[i − d] with d = pick × N, which cancels the harmonics that have a node at the pick point (Jaffe & Smith 1983). Nylon is plucked at 0.18 of the string, the muted guitar near the bridge at 0.12, and the harp near the middle at 0.45, which is round and a little hollow. The test `pick_position_cancels_harmonics_with_a_node_there` checks it.
- Two resonant band-passes (state-variable, Q ≈ 3) add the body: around 105 and 215 Hz for the nylon guitar, 180 and 360 Hz for the harp's soundbox.

**Pluck: tuning (fixed)**
- v1 averaged two delay-line samples in place, which made the loop N − 0.5 samples long with N rounded down. Every note was sharp, and the error grew with pitch: about +27 cents at C6 (44.1 kHz) and up to +139 cents at C7 (48 kHz).
- Now the loop is an N-sample delay line, a two-point average (0.5 samples) and a first-order all-pass for the remaining fraction Δ ∈ [0.1, 1.1), as in Jaffe & Smith (1983). The all-pass coefficient gives exactly Δ samples of phase delay at the fundamental. The test `pluck_is_in_tune` checks the fundamental (±1 cent) and 2nd harmonic (±2 cents) from C2 to C7 at 44.1 and 48 kHz.

**Oscillators (done)**
- Pads and the pluck bass use polyBLEP saws (Välimäki & Huovilainen 2007), which removes the aliasing of naive saws when filters open on brighter moods.

**Drums (808-style, done)**
- Kick, snare and hats follow the TR-808's circuits in spirit (Werner, Abel & Smith, DAFx 2014): a sine whose pitch falls fast to its note, two tuned snare head modes with band-passed noise, and hats built from the 808's six square oscillators at 205.3, 304.4, 369.6, 522.7, 540 and 800 Hz.
- Each track rolls a kit (`DrumKit::roll`): kick pitch on the key's root or fifth between F1 and B1, pitch sweep, decay, click and drive; snare head tuning and snappy level; hat tuning, metal against noise, and decay times. The kit has its own random stream, so a seed's music doesn't change with it.
- Levels of the default kit match the noise drums it replaced (100 ms RMS of each voice).

**Crunch (done)**
- The drum bus goes through a sampler-style crunch (`fx::Crunch`): sample-and-hold at 18–30 kHz, with its aliasing, and 10–12.5 bits, mixed in per track. The amount comes from the mood: focus 0.3–0.7, work 0.2–0.6, energize 0.1–0.5, relax 0.4–0.8.

**Per-track timbre drift (done)**
- Each track rolls small random offsets for FM index, filter cutoff, envelope times and detune within safe ranges (`Inst::patch`). Only timbre varies, never pitch. This is cheap variety that samples can't give.

**Basses (docs/PLAN2.md B1, synthesized part done)**
- **String bass** (`Sound::String`): a plucked electric bass string read by a magnetic pickup, as up to 32 decaying partials (modal synthesis, as IK's MODO Bass does). It doesn't use a waveguide: a waveguide needs a delay line longer than 1024 samples per voice for E1. Each partial k:
  - sits where the stiff string puts it, at `k f √(1 + B k²)`;
  - takes the plucked shape `sin(πk·pluck)/k²`;
  - goes through the finger or pick, a low-pass whose corner follows velocity steeply (1.23× the patch's at full velocity, a third of it at 0.3);
  - is multiplied by the pickup's comb `|sin(πk·pickup)|` and by k, because the coil senses the string's velocity.

  Higher partials decay faster (`t60 / (1 + damp·(f/1 kHz)²)`, and shorter up the neck). A hard note starts up to 10 cents sharp and settles over 40 ms, as a stretched string does. A 4 ms thump (finger) or click (pick) marks the attack, and a two-pole tone control follows. The partials start in phase, so the waveform is spiky, as a real pickup's is.
- **Presets:**
  - finger bass: plucked at 0.25, pickup at 0.18, round;
  - pick bass: plucked near the bridge, brighter, with a click;
  - muted bass: flatwounds under a palm mute, a 0.45 s T60 with highs gone fast, thumpy.
- **Ladder bass** (`Sound::Ladder`): a saw, some square and a sine sub through four saturated one-pole stages with feedback (up to 3.6, just under self-oscillation) and gain compensation. The filter envelope opens with velocity and closes over 120 ms.
- **Tests:** `string_basses_are_in_tune_brighten_when_hard_and_mute_short`, `ladder_bass_opens_and_closes`. All four basses are balanced against the round bass in `presets_are_balanced`.
- **Pools:**
  - finger bass in focus, work and relax;
  - muted bass in focus and relax;
  - pick and ladder basses in work and energize.

  They join the round, sub and pluck basses rather than replacing them, until the A/B decides.
- **The pluck bass is retired** (after listening: a saw through a one-pole filter, the same on every note, it sounded like a General MIDI synth bass). The moods still list it, so no other pick moves; a track that draws it plays the round or the finger bass instead (hashed, half each), and so a recording on many of them (`RETIRED_BASS`, `the_pluck_bass_is_retired`).
- **A/B:** `cargo run --release --example instruments -- <dir>` now also renders the basses on a soft-to-hard line.
- **Not done:** the recorded electric basses (FreePats Yamaha RBX, Karoryfer's Jazz-bass types), which come with I3's compressed sample format.

**Pads (docs/PLAN2.md I2, done)**
- **Juno pad** (`Sound::Juno`): a saw and a pulse whose width swings at 0.3–0.6 Hz, a square sub an octave down, through one two-pole low-pass that opens with the 1.2 s attack. The pad bus adds the chorus that makes it a Juno.
- **Tape flute and tape strings** (`Sound::Tron`, after the Mellotron): sines (1, 0.3, 0.1) or three saws ±0.4% apart, each note with its own wow (0.4–1 Hz, 5–12 cents), band-limited to 150 Hz–6 kHz, a little hiss while the note sounds, and the tape running out at 8 s (fading from 7 s).
- **Vowel pad** (`Sound::Vowel`): a saw and some noise through three state-variable band-passes at the first three formants, morphing between "oo" (300, 870, 2240 Hz) and "ah" (730, 1090, 2440 Hz) over 10–25 s.
- **Frozen pad** (`fx::Freeze`, on half the sleep tracks and 35% of relax tracks): the spectrum of the key's root and fifth in two octaves (saw partials to 1.5 kHz), given a new random phase in each 4096-point FFT frame and overlap-added (Hann, hop 1024) around a 4 s loop that wraps, so it has no seam. The right channel reads the loop half a turn on. The FFT (`fft.rs`) is a hand-written radix-2 one. The loop is built a frame per 256 samples, so about one second after the track starts, with nothing allocated after `Engine::new`, and then fades in over two seconds. Tests: `transforms_and_inverts`, `freeze_builds_a_loop_of_the_chord`.
- **Balance:** pads are balanced by their sustain (2 to 3 s in) in `presets_are_balanced`.
- **Pools:** four or five pads per mood instead of two (energize has no pad layer, so its pool only waits).

**Modal mallets and a pickup e-piano (docs/PLAN2.md I1, done)**
- `Sound::Modal` (after STK's ModalBar): four two-pole resonators at a ratio table, each with its level and decay (shorter higher up the keyboard), struck by a raised-cosine pulse with unit area. The pulse is `hardness` ms wide at full velocity and wider when soft, so soft strokes ring with fewer high modes. The test `modal_voices_ring_at_their_ratios_and_brighten_when_hard` covers it.
  - Presets: marimba 1 : 3.99 : 10.65 : 18; vibraphone 1 : 4 : 10 : 15.6 with a 5.2 Hz motor; kalimba 1 : 5.6 : 15.1 : 27; glockenspiel 1 : 2.32 : 4.25 : 6.63; celesta 1 : 3 : 6.12 : 9.5; music box 1 : 6.27 : 17.55 : 34.4 (a cantilever's modes).
- `Sound::Pickup`: a tine's fundamental, an inharmonic tine partial (×7.2; ×3.9 on the reed) and a 20 ms hammer tink at ×13, scaled by velocity into a static pickup curve with an offset. The Rhodes curve is u / (1 + u²); the Wurlitzer's reed is tanh(u), with a faster decay. The result is differentiated (the coil's voltage follows the change of flux) and low-passed at 5 or 4 kHz. Hard notes push further along the curve and bark; the test `pickup_epiano_is_in_tune_and_barks_when_hard` covers it.
- All are balanced against the e-piano (`presets_are_balanced`).
- In the pools: Wurlitzer keys in focus and work; marimba, kalimba and celesta leads in focus, work and relax; music box, celesta and kalimba among sleep's loop voices.
- Waiting for the A/B (`cargo run --release --example instruments -- <dir>` renders the same phrase on every instrument): the modal vibraphone against the FM and sampled ones, and the pickup e-piano against the FM one. Both stay out of the pools until they win. Energize's pools are unchanged, because adding these instruments tipped its crest under 13 dB. The glockenspiel is in no pool yet.

**Articulation (docs/PLAN2.md P2, done)**
- From its own stream in `Performance` (`art`), so the timing draws don't move. Each track draws its lengths; every note gets a little more.
- Lengths:
  - the hook overlaps its next note by 20–40 ms;
  - comping stabs (hits shorter than a beat) last 50–70% of the gap to the next hit, at most a beat;
  - bass pattern notes last 80–90% of their room, half of it before a rest (more than a beat);
  - held chords release 30–60 ms after the chord change, not on it.
- Bass: a ghost note (velocity 0.2, 40 ms) on the 16th before beat 3 on 15% of bars, where the pattern rests; about one note in eight slides up from a semitone below over 50–70 ms.
- Hook notes a beat or longer: a grace note a scale step above, 30–50 ms early at 0.6 of the velocity (6%), or a scoop of 30–50 cents over 40–80 ms (25%).
- Vibrato on organ leads and counters over 0.6 s: from 250–400 ms in, 5–5.5 Hz, ±10–15 cents, fading in over 0.3 s. The flute keeps its own.
- Every pitched note: detune of up to ±3 cents and brightness ±5%, from pink generators, so neighbouring notes drift together.
- Pitch moves through `Voice::set_bend`, `set_vibrato` and `set_detune` (synth and sampled voices; the Karplus-Strong plucks keep their tuning).

**Preset balance**
- Each preset has an output gain so that the first 200 ms of a note matches the reference preset of its role (e-piano, warm pad, round bass) within 3 dB. The test `presets_are_balanced` enforces it. Plucks need large gains (≈3–6×), because a Karplus-Strong burst is quiet for its peaks, and their peaks run 2–3× higher than the e-piano's. The bus saturators and the output limiter absorb them.

## Sampler

**Drums (done, docs/PLAN.md S3).** `sampler::SampleBank` holds 16-bit buffers (`sampler::Pcm`, read as −1..1 with `sampler::pcm`) by kit, lane and velocity layer (soft below 0.6, hard above), and plays round robins in turn. Apps hand it over with `Engine::load_samples` before playback; `endless-lofi-assets` builds it from the embedded kits (`drum_bank()`). A `Kind::Sample` voice reads its buffer with linear interpolation at the buffer's rate times the track's tuning (±1 semitone), and a closed hat chokes an open one as before. On load, each buffer gets a gain that matches it to the synthesized voice of its lane over 200 ms (the kick over 400 ms, plus `SAMPLED_KICK_TRIM_DB`), so the mix works with either. Each track picks a kit; energize plays the 808 voices on 35% of its tracks (`MoodParams::kit_808`). Lanes a kit lacks (the shaker on every kit but Virtuosity, Swirly's rim) fall back to the synthesized voice. The choice comes from the kit's random stream, so loading samples never changes what is composed. `ENDLESS_LOFI_808=1 cargo run --example render_wav …` renders with the 808 voices only, for A/B.

**Hand percussion (PLAN2 I3).** On a share of tracks per mood (`MoodParams::percussion`: focus 25%, work 30%, energize 35%, relax 30%, none on sleep) a part from `drums::PERCUSSION` plays over the groove: a tambourine on the backbeat or the off-beats, a tumbao on the conga, congas and tumba answering the kick, or both. Eight parts, sparse on purpose, with no chance hits. It plays wherever the hats play; on half of those tracks only in the B sections, so it arrives with the contrast. It swings with the hats and follows the drummer's template on the hats' row. The tambourine sits on the shaker's side, the conga and tumba either side of the middle. The recordings come from whichever kit brought them (Virtuosity's close mic, played at the track's kit tuning) whatever kit the track plays; without samples, synthesized voices stand in. The part, its sections and its timing jitter are hashed from the seed and the hit, so the rest of the music is the same with or without it: `ENDLESS_LOFI_PERC=off` renders a seed without it, and `ENDLESS_LOFI_PERC=<part>` plays that part on every track.

**Crate boundary (AGENTS.md hard rule 2):** `endless-lofi-core` stays dependency-free and has no threads or I/O. File reading and decoding live in `endless-lofi-assets` or the apps. The core only receives already-decoded `f32` sample buffers, handed over before playback, and plays them back without allocating.

**Melodic instruments (S5).** Steps 1 to 5 are in: a sampled Wurlitzer and a sampled upright piano, both standing in for the e-piano (a second hash of seed and track picks one per track), a sampled vibraphone and a sampled nylon guitar for the synthesized vibraphone and nylon pluck (on the keys' share, in any part), and a sampled upright bass for the round bass and a sampled electric bass for the finger bass, rolled apart from the keys with its own share (`MoodParams::sampled_bass`) (see [ASSETS.md](ASSETS.md#in-the-app-now)). `SampleBank` holds instruments of zones (key range, velocity layer, root with tuning, level); `Engine::play` swaps the synthesized voice for a sample voice when the track's instrument has a sampled stand-in. The choice per track is a hash of the seed and track number, and the synth's random draws happen either way, so a seed's music is identical with or without samples: `ENDLESS_LOFI_KEYS=synth` renders bit-identical to a build without them (checked), which makes the blind A/B exact. Each note gets up to ±4 cents of drift and a damper release; one gain per velocity layer matches the layer's notes, at the layer's middle velocity, to the synthesized instrument (around middle C over 300 ms; for basses around E2 over a second, since a plucked note decays where the synth sustains), so velocity sets the level as on the synth and the layer only the timbre. `ENDLESS_LOFI_KEYS` takes `synth`, `sampled` or an instrument's name for A/B renders. On the web they are fetched after the music starts and loaded between blocks; tracks use them from the next one on ([ASSETS.md](ASSETS.md#in-the-app-now)). The "resample" trick: on a share of tracks (`MoodParams::resample`, 0.2 in energize to 0.5 in sleep) the sampled keys part plays each note from the recording 2 to 5 semitones higher, slowed down to its pitch, as when a bounced keys part is pitched down: the same notes, with a longer decay, a softer attack and a higher note's overtones (`SampleBank::pick_note_from`; `ENDLESS_LOFI_RESAMPLE=<semitones>` forces it for A/B).

The plan for the rest: extend our own `SampleBank` rather than adopt a SoundFont player: pitched zones every minor third, two velocity layers, 3–5 s notes with a release fade at 22–32 kHz mono, an amplitude envelope with release, per-voice pitch drift and the "resample" trick (the whole keys part pitched down a few semitones) as lo-fi options. One instrument per PR, each as a blind A/B against its synth with the same seed (PLAN.md S5). Budget: 8–20 MB in total, loaded per mood on the web.

- **Format and decoding:** the in-house `LOFIKIT1` format (16-bit PCM) keeps `endless-lofi-assets` free of dependencies, but melodic sets are 10× larger than the drums. If they need compression, `lewton` (pure-Rust Ogg Vorbis, MIT/Apache) in `endless-lofi-assets` is the candidate; discuss it as rule 2 asks. Decode at load time, never in the audio callback. `symphonia` is an alternative but is MPL-2.0.
- **Mapping:** SFZ (sfzformat.com) is the reference for zone and velocity mapping (`lokey`/`hikey`, `pitch_keycenter`, `lovel`/`hivel`, round robins). The earlier idea of playing SF2/SF3 through `rustysynth` is dropped: our own sampler already has the round robins, level matching and lo-fi treatment.

The [PLAN4 pitch bench](PITCH4.md) checks tagged source tuning separately from unmodulated sampler playback, including selection across key and velocity boundaries.

## Asset pipeline

A Rust `xtask` (`cargo xtask assets`), run offline, not shipped. It is done for drums (see [ASSETS.md](ASSETS.md#in-the-app-now)):

1. Read `assets/manifest.toml` (source repository, author, licence, files), download the files into `training/data/samples/`, refuse any licence but CC0, public domain or CC BY.
2. Mix the microphones, pitch down by resampling, trim to the onset, low-pass hats, saturate, soften the attack, fade out, quantize to 12 bits at 26.04 kHz.
3. Write `crates/endless-lofi-assets/data/drums.lofikit` (16-bit mono PCM) and print the `CREDITS.md` table, so licensing can't drift from the files.

For melodic instruments (S5) it reads the source's SFZ mapping (a subset), keeps the chosen velocity layers, resamples to 22–32 kHz, trims each note to its onset and to 3–5 s with a fade, scales the instrument as a whole and saturates it, works out each layer's level against the synth, and writes `keys.lofikit` (`LOFIINS3`: QOA-coded recordings, PCM where QOA would fall under 35 dB of SNR).

Size targets are in [ASSETS.md](ASSETS.md#size-budget): **≤ 40 MB native, ≤ 8 MB initial web download.**

## Optional recording session for a CC0 Rhodes

- 2 velocity layers (soft and medium-hard), every minor third from E1 to C6 (about 24 zones).
- 4–5 s per note with natural release. Record DI plus a mic if possible.
- Capture dampers, soft repetitions and several short comping phrases in the same room. Compare them with [the jRhodes3d audition](PRODUCTION4.md) before packing a bank.

## Oversampling (Q1): measured, not used

`fx::Oversample` runs a curve at twice the rate: a polyphase IIR half-band each way (eight all-pass coefficients designed as HIIR does, flat to 22 kHz at 48 kHz, about 100 dB down above 26 kHz, about 3.6 samples of delay). On a 5 kHz sine at full scale it lowers the strongest alias by 37 dB on every curve the engine has (`oversampling_cuts_the_aliases`; the bell pickup's from −21.7 to −58.6 dB, tape's from −27.5 to −64.4).

The music is another matter. `oversampling_report` records what each bus curve gets during a minute of every mood and runs it at 1×, 2× and 8×. Aliases fold into the top of the band, where this music has little of its own, and the energy at 16–22 kHz is the same at 1× as at 8× for every curve, within 0.1 dB (sleep's quiet bass 0.8): the tape's input peaks at 1.2–1.5 but its curve's output has nothing above 16 kHz (−86 to −123 dB under the signal), the glue's clip −67 to −82 dB, the bass drive and the drums' clip and drive barely bend (inputs peak at 0.3–0.7). In the voices (a one-off measurement, notes across their range at full velocity, in #143's first commit) the pickup e-pianos and the ladder bass read the same at 1× and 2× too: the pickup's low-pass (4–5 kHz) and the ladder's own filter bury whatever folds. Running all of them at 2× cost 20–27% of the real-time factor (focus 11.6 → 9.0, energize 13.1 → 9.5). So every stage stays at 1×, and the oversampler waits, tested, for a curve that needs it (S3's stylus distortion, Q6's echo).

What does alias: the pickup's "tink" partial is a sine at 13 times the note, above Nyquist from C7 (27 kHz at 48 kHz), and folds down. Oversampling the curve can't help a partial that is born above Nyquist; it wants dropping where it would. The keys rarely play that high.

## Filters that move (Q2)

The master low-pass (the intro's opening, the outro's closing, the filtered bridge, the inner groove's slow fall) and the noise bed's are state-variable filters (`fx::Svf`, `MovingLowpass`; Simper, 2013), not direct-form biquads: standing still they are the same filter, within 0.1 dB, but a biquad's state means nothing once its coefficients change, and moved fast and resonant it overshoots (Q 8 swept from 200 Hz to 8 kHz in 2 ms: about 11 dB over its static level, where the SVF stays under it). At the master's settings (Q 0.8, cutoff smoothed over 0.3 s) the two sound the same. `fx::Multimode` (12 or 24 dB/octave, low-, band- or high-pass, a drive in front) is there for what moves fast. Filters set once a track stay biquads.

## Reads from delays that move (Q3)

`WowFlutter`, `Chorus` and `Azimuth` read their delay lines between samples with a 4-point Hermite (Catmull-Rom) curve. A straight line between two samples is a low-pass whose depth moves with the fraction: through the deepest wow (2 ms of wow, 1.2 of drift, 0.1 of flutter) a 6 kHz sine's level swung 0.65 dB (−0.69 to −0.04); with the cubic read it swings 0.08 dB (`the_cubic_read_keeps_the_level`). So the wow bends the pitch of a long note without also darkening and brightening it. Fixed delays (the echo, the reverbs' taps) keep whole-sample reads.

## The tape echo's tape (Q6)

The echo on the lead behaves like a tape loop. Its delay time wobbles slowly (0.3–1 Hz, 0.4–1.2 ms, a few cents at most), and its feedback band (250 Hz–3 kHz) moves with it, down 15% as the tape lengthens. A new time (a new track's tempo) glides with a 0.3 s time constant, so repeats already on the tape bend in pitch instead of jumping. On a quarter of tracks the first throw before a breakdown is held through the breakdown's first bar (no new input, the loop at unity with no filter, about 1.5 dB lost over 4 s to the interpolation), then let go to fade with the track's feedback.

## The drums' parallel crush (Q6)

In focus, work and relax, a heavily compressed copy of the drums (8:1, 1 ms attack, 60 ms release, 10 dB off the hits) is blended under the dry drums (0.25, 0.3, 0.2). Before blending, `fx::Restore` gives that copy back half of the dry drums' level changes: it follows both envelopes (1 ms in, 20 ms out) and turns the copy by half their difference in dB, at most 12 dB either way. The copy still lifts the hits' tails and the room between them, but the hits stand about 5 dB over the tails instead of being flattened to them, so the groove keeps its shape. There is no drive or clip in it.

## The glue, checked (Q6)

The glue (and the drums' parallel crush, the same compressor) follows Giannoulis, Massberg and Reiss, "Digital Dynamic Range Compressor Design: A Tutorial and Analysis" (JAES, 2012):
- **Gain computer:** their soft knee (eq. 4), 6 dB wide. Below the knee, no reduction; above it, (1 − 1/R) of the overshoot; between, the quadratic that meets both with the same slope. It matches their formula within 1e-4 dB at ratios 2, 4 and 8.
- **Smoothing:** in dB, after the gain computer, with their smooth branching peak detector (eq. 17) and one-pole coefficients 1 − exp(−1/(τ·fs)). Measured, a step up reaches 63% in 11.2 ms for a 10 ms attack, and a step down 63% back in 204 ms for 200 ms. The extra is the level detector in front, an instant peak with a 10 ms fall.
- **Detector:** the key is the mono sum, high-passed at 30 Hz, so sub-bass doesn't pump the mix.

The one thing that isn't theirs is the threshold, by design: it follows the loudest recent peaks, so a track's peaks always lose `target_db` whatever its level.

## Mixing and loudness

- Target **−16 LUFS integrated** for background listening, with a true-peak ceiling of −1 dBTP (done). Measured with `ebur128` (pure Rust, MIT) in `xtask`, so the core keeps zero dependencies: `cargo xtask loudness [seconds] [seed]` prints every mood, and `xtask/tests/loudness.rs` checks 180 s of each from seed 1 (±1.5 LU).
- Each mood has an output level (`MoodParams::level_db`, −2.9 to −6 dB; sleep −5.3 dB for −20 LUFS; measured with the sampled kits loaded, as the app plays), applied after the glue and before the limiter, gliding over ~2 s on a mood change. Since M3 they are set from the average over seeds 1 to 3 at 600 s; songs differ by about ±1 LU, and true peaks sit between −1.4 and −3 dBTP (sleep about −6).
- **Buses** (`Engine::next_frame`, constants at the top of `engine.rs`). Keys and pad (ducked) plus lead and counter-melody share a bus: reverb send, the tape chain, then wow and flutter. The bass is ducked and driven a little, and gets its overtones added for small speakers. The drums go through a one-sided clip, the crunch, then the hardest drive (they bend from about 0.3 of full scale).
- **Tape** (docs/PLAN2.md M4, from the tape stream; `roll_tape`). Each track draws a tape age (0 to 1).
  - The chain on the music bus (`fx::Tape`): pre-emphasis (+4 to 6 dB above 3 kHz), then an asymmetric soft clip (a small bias with its DC taken out) driven 1 to 2.2 by age, then the matching de-emphasis, a head bump (+1.5 to 3 dB at 60–100 Hz, Q 1) and a low-pass at 10 or 13 kHz. The emphasis pair is flat for quiet signals, so the clip bends the highs first.
  - Wow and flutter from three sources: the rotation (0.5–1 Hz, 0.6–2 ms by age), 1/f drift smoothed below about 2 Hz (0.3–1.2 ms), and flutter at 6–12 Hz (0.03–0.1 ms). Nothing sits at 4 Hz.
  - Worn tape (age above 0.7, `fx::Wear`): a slow gain wobble (0.5–1.5 dB at 0.1–0.3 Hz), and a dropout about every 25 s (50–150 ms, −7 dB, darkened to about 2 kHz).
  - Inner groove: over the track the ceiling falls by up to 1 kHz and the tape drive rises by up to 30%.
  - A listener's switch (a mood change, a skip, a new seed) doesn't wait for the track: the music fades out over 0.6 s (most of the drop early), the voices still ringing are dropped, and the next track starts on its first step, its intro coming up from silence over 0.2 s. The textures carry on under it. Tracks that end by themselves keep their outro and transition bar.
  - Track ends: a tape stop (`fx::TapeStop`, pitch and brightness falling with the speed over 0.6–1.2 s) ends 60% of beat tapes and 12% of other tracks. The next track then starts on a needle drop (a pop, then crackle that swells and settles over about 1.5 s), and so do 30% of the others.
  - Bass harmonics (`fx::BassHarmonics`): the bass between 60 and 150 Hz, saturated, with the overtones between 150 and 600 Hz mixed back at about −12 dB.
- **Crackle in two layers** (`fx::Vinyl`): dense dust (about 40 tiny clicks a second, unfiltered) and pops (3–8 a second per track, each rung through its own 1–3 kHz resonance), both at random. Scratches at fixed places on the record, which came round once a rotation, were removed: they ticked every 1–2 s like a clock and were heard as a constant click (December 2026). Drums and bass are delayed by the wow line's 8 ms centre so the keys stay in time. Since the sampled kits and the loop-first composer, the drum bus sits between about 4 dB below and 3 dB above the music in RMS, depending on the mood (`cargo xtask audit`).
- **Dark keys, bright drums** (docs/PLAN2.md M1). Keys, pad, lead and counter-melody each go through their own 12 dB/octave low-pass (Q 0.7 to 1.1), rolled per track from the tone stream in the instrument's range (`Inst::tone_range`: e-pianos and organ 1.8–3.5 kHz, vibraphone and bells 2.5–4.5, guitars and harp 2–3.5, flute 2.5–4, pads 0.9–2), scaled per mood (`MoodParams::tone`). On top of that every melodic voice, sampled ones included, has a one-pole of its own (`Voice::set_tone`): at twice the part's cutoff at full velocity, 1.5 octaves lower at none, closing by 0.7 octaves over the note's first 1.5 s (pads hold theirs). Hats get a one-pole from 6 kHz (soft) to 11 kHz (hard). The drum bus has a low-pass after the crunch and the drive (`MoodParams::drum_lpf_hz`), as a sampler's output filter: without it the sampler's images and the drive's fizz made the drums flat to 16 kHz. The master low-pass stays as the mood's ceiling.
- **Width** (docs/PLAN2.md M2), drawn per track from the width stream. The pad always runs through a Juno-style chorus (`fx::Chorus`: one delay line, two taps at 3.5 ms ± 1.5–2 ms in opposite phase on a triangle at 0.5 or 0.83 Hz, wet path between 250 Hz and 8 kHz, mixed 0.55–0.8). The keys get a stereo tremolo (`fx::AutoPan`, e-pianos only, a rounded triangle at 2–5 Hz or on eighths or triplets, depth 20–50%) or the chorus on a share of tracks per mood (`MoodParams::keys_tremolo`, `keys_chorus`), and an azimuth drift (`fx::Azimuth`, the right channel 0–100 µs behind, wandering). Every one of these LFOs, and the tape's wow, flutter, drift and wobble, takes its phase from the sample position in the track (Q4: `fx::phase_at`, `fx::drift_at`), starting each track at phase 0. The voices' long-running oscillators (FM, Rhodes and pickup e-pianos, pad, Juno, the tremolo) keep their phase as a `u32` stepped by a whole number (Q5), and every per-sample sine in the core is one polynomial (`sine::sine`, within 3.1e-7), the same on every target. A chord's notes spread across ±0.45 low to high, drawn to the centre below G3. The hook sits at ±0.25–0.45 and its answers on the other side; hats and shaker at ±0.15–0.3 on opposite sides. One track in five doubles its chords on the counter-melody's instrument (when it is a keys-like one), half as loud, 10–20 ms later, on the other side. About one track in eight is narrow on purpose: no chorus, tremolo or doubling, the side channel at 0.2. Kick, snare, bass and everything below 150 Hz stay centred. The plate's taps decorrelate its two channels (M5).
- **Sidechain** (`fx::Ducker`): the kick ducks keys, pad and bass, not the melody, by 4 to 8 dB per track (by mood, `MoodParams::duck_db`) with a 5 ms attack and a 150 to 250 ms release, timed to when the kick sounds rather than to the grid.
- **Glue** (`fx::Glue`, docs/PLAN2.md M3; it replaces the 2:1 bus compressor): a "vinyl sim" stage on the whole mix with the noise bed inside it. A peak detector; ratio 4:1 to 8:1 with a 6 dB soft knee; attack 5–15 ms; release 0.3 of a beat (0.12–0.3 s), so it recovers just before the next kick. The threshold follows a peak hold falling 1.5 dB/s, set so the kicks lose `MoodParams::glue_db` (2–5.5 dB per track), whatever the track's level. The wet path has +1 dB at 1.4 kHz and a gentle clip, and is mixed in parallel (`glue_wet`, 25–75%) so transients keep their crest. Without drums (sleep) it is a slow leveller instead: 2:1, 80 ms attack, 2 s release, 2 dB.
- **Drum crush:** the drum bus also runs through 8:1 with a 1 ms attack and 10 dB on the hits, blended under the dry drums (`drum_crush`, 0–0.3; none on energize, where it narrowed the mix and cost crest).
- **Bloom:** a share of the noise bed (`bloom`, 0.15–0.3) follows the drum bus's envelope (5 ms attack, 80–150 ms release) against its own 2 s mean, so the crackle and hiss lift with each hit and settle between them.
- **Mono lows:** the side channel is high-passed twice at 150 Hz after the textures are added. The wide lows of relax and sleep came from the reverb; its send is band-limited to 250 Hz to 5 kHz.
- **Space** (docs/PLAN2.md M5, from the space stream; `roll_space`):
  - **Plate** (`fx::Plate`, Dattorro 1997, replacing Freeverb). A three-quarter-size plate: a 15–40 ms pre-delay per track, four input diffusers, and a figure-eight tank with two modulated all-passes (about 0.5 ms at 0.9 Hz), read at fourteen taps. Decay per track from the mood (`MoodParams::reverb_decay`): 0.4 to 0.8 s on moods with drums, 1.0 to 1.4 s for sleep. Damping per mood (`reverb_damp`): energize 0.45, work 0.4, focus 0.35, relax 0.3, sleep 0.25. The send stays band-limited to 250 Hz–5 kHz.
  - **Ducked return:** the return dips 3–6 dB (per track) under a loud dry signal: the dry envelope (10 ms in, 300 ms out) against twice its 2 s mean.
  - **Pad tail** (`fx::Fdn<8>`, Jot and Chaigne 1991; relax and sleep, `MoodParams::pad_tail`): the pads through an 8-line Hadamard feedback delay network (30–73 ms lines), with a 3–5 s tail for relax and 5–8 s for sleep. Above 2.5 kHz it decays twice as fast.
  - **Tape echo** (`fx::TapeEcho`) on the lead and counter, on 35% of tracks: a dotted eighth or a quarter, feedback 0.3–0.45 through 250 Hz–3 kHz and a soft clip, send 0.15–0.3. The repeats feed the plate. On every track with a lead it is thrown over the last half bar before a breakdown (send 0.6, feedback 0.55).
  - **Snare room** (`fx::Fdn<4>`): snare and rim (`Bus::Snare`) band-passed 400 Hz–4 kHz into four 7–14 ms lines with a 0.3 s decay, mixed at 0.3.
- **Limiter** (`fx::Limiter`): 1.5 ms lookahead, ceiling −1.5 dBFS sample peak so the true peak stays under −1 dBTP. It touches the ceiling in under 0.01% of 10 ms blocks.
- `xtask/tests/mix.rs` checks the mix on 600 s of each mood from seed 1 (three to five tracks: intros, breakdowns and outros drop the drums, and since the form templates of PLAN2 C3 a shorter window measures the forms more than the mix): side/mid below 200 Hz ≤ −15 dB, and on moods with drums crest ≥ 12.5 dB and envelope p95/p50 ≥ 5 dB.

## Loop-likeness: what each variation costs (K2)

`cargo xtask loopcost [seconds] [seeds] [variation ...]` renders every mood on seeds 1 to `seeds` with everything on, then with each round-2 variation switched off in turn (`Engine::new_without`; each still draws its random numbers, so only what depends on it moves), and measures the per-track loop corr (K1, `audit::loop_corr_tracks`). The cost is the score with the variation off minus the score with everything on, averaged over the seeds: positive means the music is more loop-like without it. 600 s, seeds 1–4 (15 December 2026):

| Off | focus | work | energize | relax | sleep |
|---|---|---|---|---|---|
| everything on (target) | 0.523 (≥ 0.56) | 0.457 (≥ 0.56) | 0.451 (≥ 0.50) | 0.439 (≥ 0.40) | 0.305 (≥ 0.27) |
| `tempo`: the tempo's 1/f drift over a track (up to 1.5%) | **+0.050** | **+0.059** | **+0.039** | **+0.052** | −0.002 |
| `drift`: the band's 1/f timing and velocity drift | +0.005 | +0.008 | +0.004 | +0.005 | −0.003 |
| `detune`: per-note detune and brightness | +0.001 | +0.001 | 0.000 | 0.000 | +0.010 |
| `phrase`: phrase arches, the laid-back hook | +0.001 | 0.000 | 0.000 | +0.001 | 0.000 |
| `form`: every track on the classic template | −0.072 | −0.053 | −0.018 | −0.010 | −0.004 |
| `fills`: drum and bass fills | +0.009 | +0.007 | +0.001 | +0.006 | 0.000 |
| `chops`: the hook's stutter, swell and slices | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| `perc-b`: percussion in the B sections | 0.000 | 0.000 | 0.000 | −0.001 | 0.000 |
| `counter`: the counter-melody and doubling | 0.000 | −0.001 | −0.003 | −0.001 | 0.000 |
| `textures`: textures held at the first track's | +0.004 | +0.010 | +0.002 | −0.001 | +0.008 |
| `tape`: wow and tape age | +0.001 | +0.004 | 0.000 | +0.002 | +0.008 |

Nearly the whole loss is the tempo's drift: a loop that comes back 1% slower doesn't line up with itself, which is what the measure, and a listener nodding along, hears. Without it focus reaches 0.573, work 0.516, energize 0.490 and relax 0.490. The form templates make the music *more* loop-like than the classic form (their sections repeat the loop more plainly), so they stay. Everything else is within ±0.01. Sleep, with no drums and slow chords, moves with none of them. K3's first step removed the tempo's drift (`TEMPO_DRIFT`, and its switch). After it, with the others off in turn: work's largest is `drift` at +0.012, then `textures` +0.008, `tape` +0.007 and `fills` +0.006; everything else is under 0.005. The `drift` and `tempo` rows come from a second run of those two alone (the first run's `drift` switched both off: +0.046 to +0.071).

After the first K3 step (the tempo holds), four more switches for what K2's list left out, 600 s, seeds 1–4: `drummer` (no drummer's template), `variants` (the hook as written on every pass), `perc` (no hand percussion) and `bass-vary` (the riff unvaried, a walking bass on one walk). None costs more than 0.004 in any mood. Every switch off at once scores *lower* (work 0.46–0.52 against 0.49–0.54 as it plays, focus 0.49–0.55 against 0.56–0.60), mostly the classic form's doing: subtraction has done what it can. What keeps work under 0.56 is the form itself, how often layers come and go and how long the sections run.

By form template instead (65 tracks per mood, 20 minutes of seeds 1–8; per-track loop corr, track count in brackets):

| Template | work | energize | focus |
|---|---|---|---|
| beat tape (3 sections) | 0.65 (7) | 0.67 (9) | 0.71 (6) |
| bridge (6) | 0.56 (13) | | 0.56 (9) |
| cold open (5) | 0.53 (10) | 0.57 (10) | 0.57 (10) |
| A–B–A (5) | 0.53 (13) | 0.52 (14) | 0.54 (8) |
| classic (6) | 0.49 (8) | 0.49 (5) | 0.49 (10) |
| two breakdowns (8) | 0.43 (10) | 0.45 (12) | 0.55 (12) |
| classic with a B section (7) | 0.33 (4) | 0.44 (5) | 0.57 (2) |

Each section change brings layers in or out, and the loop doesn't line up across it; at work's tempo an 8-bar section lasts about 22 s, under the measure's longest lag (40 s). So work and energize leave out the two breakdowns and the classic B, and work's tracks run 1.6 times as long (`MoodParams::track_length`). Leaving out the classic form from work as well gained nothing (0.516); changing a mood's forms reshuffles its tracks, which moves a 4-seed mean by about ±0.02 on its own.

Then the loop repeats bar for bar within a section (K3's third step). What varied from pass to pass was drawn from a random stream that moves on; now it is drawn from the bar's place in the loop (`Engine::pass_rng`), or decided once in the section's first pass and played again: the bass's fills, ghosts, riff variations and walks; the keys' and pad's voicings (voiced afresh each pass, they drifted into other inversions); the guitar's strokes (down on the 8ths of the beat, up between); the lead's grace notes and scoops; the hook's variant (one per section); the borrowed colour and the reharmonised chord; the B section's slices; the breakdown's thinning and its pedal bass, which now hold all through. The ostinato restarts each pass and its build (octave, held bass) steps at section boundaries. Velocity still varies per pass, and a section's first beat and last bar (fills, walk-ups, the closing line) may differ. Test: `the_loop_repeats_within_a_section`. Per-track loop corr (600 s, seeds 1–4): focus 0.573 → 0.574, work 0.588 → 0.655, energize 0.534 → 0.594, relax 0.490 → 0.491, sleep 0.302 → 0.308.

## How we judge sound

Use the [PLAN4 score trace](SCORE4.md) to compare a note's dry release with the harmony at half-bar and loop joins, and to identify the recording that actually played.

The [movement bench](MOVEMENT4.md) can isolate these pitch controls in an aligned offline render while preserving the original score.

For PLAN4 diagnosis, [the listening fixture guide](LISTENING4.md) documents bar-aligned stereo exports and blind pairs. The offline taps capture dry buses, effect inputs and returns, ambience and the unaltered full mix from one performance.

- **Reference set:** each contributor keeps 5–10 commercial lo-fi tracks as *private* listening references. Never commit them, never train on them.
- **Per-instrument blind A/B:** synth v1 vs synth v2 vs sample, rendered with the same seed. The winner becomes the default and the others stay as alternate kits.
- **Audit:** `cargo xtask audit [seconds] [seed]` measures every mood: drum-to-music ratio (from `Engine::render_stems`), crest factor, envelope p95/p50, level spread over 3 s, side/mid below 200 Hz, 99% roll-off, centroid, LUFS and loop self-similarity. Put it before and after in every sound PR. The numbers catch regressions; listening still decides.
- **Checklist for every sound PR:** in tune across the range, no clicks or aliasing, no harsh 2–5 kHz buildup, balanced against the other instruments, and fine on phone speakers *and* headphones.
