# What makes five stations sound different?

Listening and instrument notes for [PLAN4](PLAN4.md), 16 December 2026. Baseline `427a8e2`. Local WAVs in `listening/plan4/` are ignored by Git. These are exploratory listening notes. No shipped sound or asset bank changed.

The [lead flute repair proposal](FLUTE4.md) records the focused follow-up on the lead's attacks and connected notes.

## Listen first

The following two original sketches use the current Rust voices and plate with hand-written parts, envelopes and mixing in a local Rust harness (`studies.rs`). They bypass the song generator. They demonstrate a possible sound, without establishing how often the generator can achieve it.

- **focus-study.wav**, 26 seconds, 112 BPM, about −17 LUFS. A four-on-the-floor synthesized kit, ladder bass, Wurli stabs and Juno pad. Dm9 to G13 voicings keep three upper notes and move C to B. Bass releases before the kick. Short stereo repeats answer the stabs. The pulse is convincing to me. The snare needed turning down on the second pass. The loop needs a longer arc before it can carry a session.
- **sleep-study.wav**, 36 seconds, about −21 LUFS. Just Juno and vowel pads with six staggered notes on independent clocks, slow envelopes and a long plate. No drums, bells, samples or bed. I hear a more continuous space. The upper vowel still becomes conspicuous. Try a less voice-like texture on the next pass.

The Juno is in both. The difference comes from what it sustains, what surrounds it and what happens between attacks.

## What is actually in the player?

`Inst::ALL` lists 29 names, including alternatives and a retired bass. `Sound` has 14 pitched synthesis variants. The manifest adds eight sampled melodic instruments, five kits, six texture beds and four one-shots. Several recordings replace an existing role. These counts overstate the number of distinct ways the player can phrase a line.

`cargo xtask variety 30 1` advances the score, 30 minutes per mood. These are **assigned roles**, including parts that may be silent. Within each station it reported no repeated progression/groove/lead triple.

| Station | Tracks | Distinct keys / leads | Concentration worth checking |
|---|---:|---:|---|
| Focus | 14 | 7 / 8 | String pad 43% |
| Work | 9 | 5 / 6 | Vibraphone or harp lead on 5 of 9 |
| Energize | 13 | 5 / 5 | Nylon pluck or organ keys on 8 of 13 |
| Relax | 13 | 4 / 7 | Harp or nylon pluck keys on 9 of 13 |
| Sleep | 11 | 4 / 6 | Vibraphone, harp or nylon pluck keys on 9 of 11 |

The ear groups a harp and a nylon pluck much more closely than this report does. The dry `instruments` example makes that obvious. Both use noise-excited Karplus–Strong delay lines and two resonant body filters. The preset differences leave much the same bright metallic front edge. FM vibes and e-piano also converge on a rounded, hollow chime at low velocity. The ladder bass, Juno, vowel pad and Wurli are promising when written for their strengths. Tape strings and solo organ sound quite exposed on the test phrase. Do not rank all voices on that deliberately mechanical arpeggio.

## Where the MIDI quality enters

I tapped the five melodic buses and the drums after voice generation and before bus processing in a scratch copy. The first 60 seconds of stereo PCM matched the normal render byte for byte in all five moods. Each local `<mood>_<bus>.wav` starts at track time 0:40 and lasts 20 seconds. They are individually peak-normalized mono solos. Use the mix to judge level. The internal voice filter still applies.

- **Work** has two synthetic vibraphone parts. The chord ostinato and the high reply ring into one another. The conspicuous metallic tick is already on the drum bus. Compare with the separation between the snare, sustained backing and loose guitar phrase on Tomppabeats' *Monday Loop*. In *Far Away* the short, rough sound of the entire loop contributes its own rhythm. On Nujabes' *Aruarian Dance*, a connected foreground line is audible over a steady backbeat even at low level.
- **Energize** at 0:48 is particularly revealing. The wiry line is on **keys**. The lead has effectively died away. Changing lead patches would miss the problem. The keys voice needs alternation between ringing and stopped notes, less uniform note endings and a cue for the drummer to answer.
- **Focus** already has recorded electric bass. The sound has a rubbery onset in isolation. With the same random draws but the bass slide disabled, the bass waveform differs at 0:41.29–42.50, 0:43.16–44.27 and 0:50.28–51.50. The other five taps match throughout. The apparent movement near 0:52 follows silence and is identical in both. Compare `focus_bass.wav` and `straight_bass.wav`. Removing slides alone leaves much of the character.
- **Relax** exposes a hard synth harp chord beneath single high notes of actual nylon guitar. The gaps make every fresh attack conspicuous. **Sleep** has a useful sustained pad behind much more discrete keys. Against Eno's *An Ending (Ascent)* the starts of the engine's notes are easy to pick out.

I listened in 24 kHz mono excerpts. The reference excerpts were around 0:45, from the private listening collection. No commercial recording went into a render or training set. Stereo image, very high frequencies and long-session fatigue remain unjudged.

### Two controlled questions and one production experiment

Each reel uses 0:47–0:57 of track one, seed 1. Each ten-second segment has a short edge fade and fixed gain to −18.0 LUFS, verified with FFmpeg ebur128. Stereo 44.1 kHz. Order known, one listener, no blind winner.

| instrument-comparison.wav | Source order, ten seconds each | What I hear |
|---|---|---|
| 0:00–0:30 Work | Default, force sampled, jRhodes3d on keys | The sampled vibes add strike detail but keep the doubled bell pattern. Rhodes separates the registers a little. The high answer still dominates |
| 0:30–1:00 Energize | Default, force sampled, clean jazz guitar on keys | The recorded nylon takes away the metallic snap and loses some drive. Electric retains bite but the repeated fingering still feels automatic |
| 1:00–1:30 Focus | Default, force sampled, jRhodes3d on keys | Surprisingly similar. The prominent bass is the same recording throughout |
| 1:30–1:50 Relax | Default, jRhodes3d on keys | Most convincing change of chord attack. The low end becomes crowded |

The built-in `ENDLESS_LOFI_KEYS=sampled` switch forces every eligible role, including bass. The custom audition changes just the keys sample mapping, leaving the original score and role processing in place. Sample selection also activates the track's higher-zone resampling in Focus (5 semitones) and Relax (4). The jRhodes3d test used 46 mono files, ten roots from E2 through A5, five velocity groups with shared takes, 5 s maximum, 300 ms release, no factory effects. See [asset notes](ASSETS.md). Test native zones next.

**production-comparison.wav** pairs default then experiment at 0:00 Work, 0:20 Energize and 0:40 Relax. Together the trials switch to Gogodze, open the master filter, reduce ducking and percussion, lift snare and rim, and disable higher-zone resampling. Work uses Rhodes, less bass and a much quieter answer in only two bars out of eight. Energize uses electric guitar and shorter off-beat gates. Relax uses quieter Rhodes and nylon lead. The Work loop breathes, though the repeated bass is still obvious. Energize has a firmer pulse. The new snare interrupts Relax. Keep the softer chord treatment there and drop the kit change. Multiple changes make this a direction test, with no causal claim for any single knob.

### Tuning check

For each decoded bank zone I searched ±7.5% around its declared fundamental for the strongest spectral peak, with a Hann window, zero padding and parabolic interpolation of log magnitude. Compare 100–550 ms and 550–1000 ms. Skip weak fundamentals below 12% of the strongest peak or peaks on the search edge. A local second check used the autocorrelation peak near one nominal period over 150–850 ms. These are screening estimates. They do not measure final note intonation or establish a defect.

| Source | Zones passing both windows / inspected | Median absolute cents across retained windows | 90th percentile |
|---|---:|---:|---:|
| Electric bass | 28 / 34 | 4.8 | 13.3 |
| Upright bass | 24 / 28 | 9.6 | 17.4 |
| Jazz guitar | 19 / 19 | 2.0 | 6.9 |
| Nylon guitar | 13 / 15 | 3.4 | 9.7 |
| Upright piano | 28 / 32 | 5.0 | 15.1 |
| Vibraphone | 21 / 22 | 0.0 | 0.2 |
| Wurlitzer | 20 / 24 | 0.9 | 4.9 |
| Tenor sax | 14 / 15 | 0.2 | 0.7 |
| Trial Rhodes, source files | 46 / 46 | 3.8 | 6.4 |

Jazz guitar MIDI 45 was about 19–20 cents flat by spectrum and 16 flat by autocorrelation. Test its transpositions in an audible phrase. The extreme electric bass root 21 is below the normal bass floor of 31. Ignore unused zones when prioritizing. Preserve intentional piano stretch. Log the actual playback buffer, shift and velocity before editing any tuning.

## Produce families of tracks

Start with **three distinct arrangements per station**, each carrying one recognizable foreground colour, a rhythmic or textural anchor and one contrasting reply. The examples below are proposed experiments. Only the sketches and comparisons above were rendered. The house, psychedelic rock and Balearic references below come from production interviews.

| Station | Three starting arrangements | What holds the record together |
|---|---|---|
| Focus | Muted chord stabs over octave bass · sustained organ over syncopated sub · dub chords with brushed noise hats | A firm kick, bass decay timed to the gap, one slow filter or send ride. Leave the sequencer precise. [Larry Heard on making house](https://www.redbullmusicacademy.com/lectures/larry-heard-fingers-inc-lecture/) |
| Work | Printed Rhodes vamp · clipped jazz guitar duet · soft upright with an answering bass | Keep take-level timing inside a repeated phrase, offset the drums as a group, retain one bright snare against dark harmony. [Rhythmic placement in Dilla's production](https://mc2.dlib.nyu.edu/imr/content/lagging-erykah-badu-and-j-dillas-temporal-strategies%C2%A0) |
| Energize | Dry muted guitar and bass exchange · saturated organ riff · microtonal single-string answer to a drone | Record the first part, layer a second around its rests, accent the reunion of the cycles. Try a three-beat riff over four for exactly 12 beats. Give guitar and bass the same fret map. Keep drum time easy to follow. [Angine de Poitrine on looping](https://www.guitarworld.com/artists/guitarists/angine-de-poitrine-2026-interview) and [King Gizzard on modified instruments](https://newnoisemagazine.com/interviews/interview-king-gizzard-flying-banana/) |
| Relax | Fingerpicked nylon with a soft shaker · electric keys and fretless-like bass · distant strings fading into a beatless coda | Let the acoustic phrase move forward, let electronics answer in the distance. A sunset set can change pace and instrumentation significantly. [José Padilla on pacing](https://areweonair.com/awoa-interviews/jose-padilla) |
| Sleep | Staggered vowels · filtered bow noise through resonances · very slow reversed piano tails | Change internal colour while level stays gentle. Take independent cycles from [Eno's description of loops](https://www.worldradiohistory.com/Archive-All-Music/Musician/1980/1985/Musician-1985-09.pdf#page=68) and physical detail from [Frost's recordings](https://ethermachines.com/). Omit impacts, rhythmic ducking and sudden arrivals |

Within a family keep the players, room and tuning fixed for a track. Allow two or three well-chosen articulation states per exposed voice. Repeat the best take exactly, then change a response or release at a phrase boundary. Across tracks remember the last foreground sound, attack type, register, rhythmic placement and room. Prefer changing two of these audibly without changing the station's pulse. Do not let a change of scene substitute for musical variety.

**Measure perceived variety.** Render six seeds per family. Include identical repeats, same score with different instruments, and same instruments with different performances. Randomize level-matched pairs. Ask listeners which sound like the same record, which belong on the same station and which they want to keep. Report confusion by family, skipping and ties. Count only audible parts using active time and relative energy. If two families collapse together, change the playing or space before funding more samples. Keep one reserve family for the second half of an hour.

## What to build or port

1. **Keep the good synth voices.** For the first Focus track tune the ladder envelope to the bass gap. For Sleep phase in the two pads separately. For Work spend the first asset budget on a connected performance. Trial two alternate attacks at the most used velocities, release noise controlled by gate length and real short mutes. The bass and jazz guitar mappings currently discard alternate takes. Drum round robins already exist. For melody, select alternates from a deterministic phrase index so repeats can intentionally replay the same take. [SFZ sequencing](https://sfzformat.com/opcodes/seq_position/) and [Karoryfer's free libraries](https://shop.karoryfer.com/pages/free-samples) are starting points.
2. **One new synthesis capability at a time.** My first candidate is a harmonically evolving oscillator with a restrained brightness control, auditioned as a slow pad and a short dub chord. Compare one engine from [Plaits' MIT Rust port](https://github.com/sourcebox/mi-plaits-dsp-rs) with the current Juno. The port describes 24 engines and warns about differences away from 48 kHz. Check the actual module, support code, ROMs and tables. Compare 44.1 and 48 kHz, sustained pitches, aliasing, note starts, interpolation across 128-frame blocks, simultaneous voices, memory and deterministic replay. A macro oscillator still needs envelopes, modulation and playing rules.
3. **External sound design.** Use [Surge XT](https://surge-synthesizer.github.io/) as the Linux studio reference for subtractive and hybrid sounds and [Vital](https://vital.audio/) for wavetable movement. [FunDSP](https://github.com/SamiPerttu/fundsp) is a Rust reference for band-limited oscillators. Compare the same MIDI and velocity curves offline. Preset recordings, bundled waves and code each need their own rights review before distribution. None of those tools was installed or auditioned here.
4. **Porting policy.** Pin the source revision, identify every copied file and retain notices, including the [MIT notice](https://opensource.org/license/mit). The [Mutable Instruments repository](https://github.com/pichenettes/eurorack) distinguishes MIT STM32F code from GPL AVR code. [Surge's GPL-3.0 source](https://github.com/surge-synthesizer/surge/blob/main/LICENSE) is unsuitable for direct incorporation under the current permissive-only policy. Translation to Rust does not remove source terms. For independent development, specify input/output behaviour from authorized observation and published DSP, write original code and generate fresh tables and patches. [EU software directive, articles 5 and 6](https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:32009L0024) distinguishes observation from decompilation. No binary disassembly is needed for these candidates.
5. **Decide on evidence.** Test an isolated offline prototype first. Compare against the best existing patch at matched level and track the cost per voice on WASM and native. Keep the core dependency-free. Any proposed dependency needs discussion. Port only the winning subset, with preallocated state, engine-seeded randomness and sample-rate-derived coefficients. Keep PLAN3 budgets including the 11 MB listener download. If a studio patch only wins as a particular chord or tail, a small original phrase recording may serve better.
