# Round 4 — Five stations worth leaving on

16 December 2026 · Proposed direction · [Status](ROADMAP.md) · [Earlier evidence](LOG3.md)

Keep the local, seeded Rust radio. Change the unit of composition from a collection of compatible parts to **a performance worth hearing twice**. First make one excellent eight-bar Work record with the existing engine, selected by hand. Then ask the generator to make ten others as good. If the hand-built version fails, more combinations or a learned composer will multiply the problem.

The owner's report of artificial playing and sour pitch reopens both composition and production. Treat the assumptions in ML.md and ARCHITECTURE.md about note choice and model feasibility as hypotheses. This plan takes priority for future work. Preserve PLAN3's safety and delivery budgets and the existing sound review rules.

## What we have evidence for

At `427a8e2` I rendered each mood with `cargo run --release --example render_wav -- work 90 listening/plan4/work.wav 1` (substitute each mood) and ran `cargo xtask audit 90 1`. The WAVs, timelines and audit are local. The table contains measurements and score observations. A separate listening pass follows.

| Seed 1 | First track | LUFS | dBTP | Per-track loop correlation |
|---|---|---:|---:|---:|
| Focus | 80 BPM, ii9–V13, half-time push | −15.7 | −2.5 | .49 |
| Work | 88, ii9–V13, half-time push | −13.7 | −3.7 | .78 |
| Energize | 101, I–VI7–II7–V7, congas | −14.1 | −1.5 | .46 |
| Relax | 69, I–IV–V–IV, half-time push | −16.1 | −1.5 | .46 |
| Sleep | 58, I–vi–IV–I, no drums | −19.2 | −5.6 | .31 |

All five start in E♭. The four beat tracks share a kit and 58 Hz kick. Three share a drummer template. Focus and Work share an echo hook form. Work gives both chords and melody to vibraphone, enters the hook at 0:10 and stays there through 1:30. Sleep still has a groove section at 0:16 and a palette of vibraphone, celesta and kalimba. The same seed couples choices across stations. Check independent seeds before generalizing.

The audit reports 39 band misses on these short excerpts. Partial forms and single seeds make this unsuitable for judging K3 or recalibrating levels. Work shows the problem with optimizing one score. Its recurrence is strong even with little envelope contrast (p95/p50 4.1 dB). Mel-spectrum recurrence rewards a recurring texture even if the bass fights the hook. Golden notes and FX detect change, determinism detects platform drift, soak catches failures over time. All can preserve an unpleasant performance perfectly.

**A second probe.** For seconds 20–80, decode mono at 22,050 Hz, take consecutive 441-sample Hann windows, sum squared real FFT magnitudes. Report 10 log10 of energy from 4 kHz up divided by total, then the 99th percentile of successive frame energy changes in dB. Local script in `listening/plan4/probe.py`. References from [the existing collection](REFERENCE_TRACKS.md), measurement only.

| Clip | High band | Fast rise |
|---|---:|---:|
| Work | −32.1 dB | 6.1 dB |
| Tomppabeats, Monday Loop | −20.3 | 13.0 |
| Sleep | −48.5 | 4.1 |
| Brian Eno, An Ending (Ascent) | −45.4 | 3.4 |

Try recovering attack and air on Work **before** adding a brighter master shelf. The drum builder already softens attacks and reduces resolution, then the player filters, crushes and ducks. Solo the source, treated kit, bus and master at equal loudness. Relax's fast rise was 15.1 dB, so inspect its isolated attacks first. One comparison per style cannot define a target. Mono folding, arrangement, mastering and encoding all matter.

### First listening pass, 16 December

Short 24 kHz mono excerpts, unblinded. These impressions concern phrasing and tone. Recheck in full-band stereo before making mix decisions.

- **Work, seed 1, 0:02–0:16 and 0:48–0:58.** The opening has a pocket. The little metallic tick repeats conspicuously. Once the higher bells enter, their long ringing notes and the lower pitched pattern compete. Try leaving a full answer space by dropping the upper line every other pass. Seed 17 at 0:38–0:50 has more space, but the bright plucks still jump out over the sustained chords.
- **Focus, seed 1, 0:48–0:58.** A rubbery low voice bends into the foreground. The high chimes pull attention again near 0:55. Try a short steady bass under the same chords before replacing the harmony.
- **Energize, seed 1, 0:48–0:58.** The wiry plucked figure dominates. Similar attacks make the changing pitches sound sequenced. Seed 17 at 0:38–0:50 has a much clearer backbeat after the section change. Keep that pulse as a control.
- **Relax, seed 1, 0:48–0:58.** The broad wavering chord attacks stand apart like separate blocks. Test staggered releases and common tones across the joins.
- **Sleep, seed 1, 0:48–0:58.** The sustained cloud is the closest fit to the brief. Small dry ticks stand out in the gaps. Audition with the noise bed muted before changing the pad.

Several exposed pitches sound unsteady against their backing. These clips cannot distinguish wrong notes from tuning, modulation or overlapping tails. Start A0 with Work's hook entrance and Focus's low voice.

### Second pass — instruments and human production

[Production notes and audition results](PRODUCTION4.md) cover the isolated voices, instrument swaps, tuning measurements, controlled slide test, two new synth sketches, and the proposed porting policy. The 30-minute variety run found 60 tracks with no repeated progression/groove/lead triple within a station. Several nominally different voices nevertheless have nearly identical attacks. Test three arrangements per station and measure whether listeners hear distinct records. Start with the existing voices. A single Plaits oscillator is an optional challenger after the baseline wins.

## A — Locate the sour notes first

1. **A0, listening fixtures.** [The fixture guide](LISTENING4.md) records the station-level owner report, seed-1 diagnostic passages and three fresh seeds per station. The exporter saves commit, asset hashes, sample rate, seed, track index, commands, loaded bank, bar and time. It exports dry bass, keys, lead, counter, pad, drums, effect sends and returns, bed and full mix from one performance. The instrumented full mix must null with normal output. Solo and mute the exported audio to preserve RNG, note starts and sidechain triggers.
2. **A1, pitch bench.** [The pitch-bench guide](PITCH4.md) documents the decoded and dry-playback measurements at both rates, the signed SFZ sine controls, the confidence checks and the adjacent-key and velocity probes. Review sustained errors above 5 cents or jumps above 10 between zones in the exposed passages before changing any mapping. Allow for piano stretch, attacks and inharmonic bells.
3. **A2, score against sound.** [The score trace](SCORE4.md) records the final half-bar chords, dry activity during and after each gate, actual sample selections and loop joins. In `melody::realize` a strong or long note snaps locally within two semitones, with upward ties preferred. It can span a different chord. Rank the bass approaches, doubled thirds, low seconds, unresolved held notes, counterpoint and tails by duration, register and level. The staged mixes add melody and tails to bass and keys. The Work join comparison gives the original voicing, a common tone and a stepwise resolution. Keep intentional suspensions with a destination.
4. **A3, isolate movement.** The [movement bench](MOVEMENT4.md) compares straight tuning with individual sources restored and with one source removed from stock. It traces the applied voice ratios and the read positions of the moving taps. Use the same-pitch, aligned comparisons to distinguish independent offsets from a shared offset and shared bus modulation. Fix one demonstrated cause per PR, retain the failure as a regression fixture, and leave the tuning alone when the evidence points elsewhere.
5. **A4, lead flute articulation.** Prototype distinct attacks for phrase starts and connected notes, with breath and tone tapering together at the end. Compare the Rust prototype, the current lead flute and a compact acoustic sample prototype on the same Relax and Work hooks. Match loudness and keep note events, backing and mix fixed. Listen for a connected Relax turn and a clean handoff in the Work reply. Review the tape flute pad separately with the A3 movement controls. A4 can proceed alongside B. Apply the usual listening, licensing and budget checks before adopting a replacement. The [full-mix audition](FLUTE4.md#rust-articulation-through-the-full-mix) tied the Rust prototype and current synth in both stations. Astra preferred the prototype in the isolated leads. The owner approved closing the study with the current synth as the default.

## B — Produce the first record

**B1.** The [Work rhythm fixture](WORK4.md) prints a fixed two-bar score at 84 BPM in straight, Groove MIDI template and hand-played drum versions. It uses kick, snare and bass through the same sampled kit and synth patch. The bass gates follow each take's kicks and the pickup into bar 2. Listen at low volume before adding chords. A toe-tapping two-bar loop is the first acceptance test.

**B2.** Over a D minor pedal, alternate Dm9 and G13/D, omit low chord roots, let F and E connect the shapes. Make a short A–C–E answer in the gaps. Bars 1–2 state it, 3–4 repeat exactly, 5–6 drop the answer, 7–8 shorten the bass pickup and leave room for the return. Compare this with the current composer on the same dry instruments, then cross both scores with the new production. Four matched clips separate writing, sound and their interaction. Reject a production improvement that only makes the louder version win. The [B2 comparison guide](WORK4.md#b2-eight-bar-comparison) records the source phrase, runs and listening windows.

**B3.** Treat the best performance like material on a sampler. Compare live notes, a printed two-bar keys phrase and an original recorded phrase. Preserve finger noise, note overlap and the room within the phrase. Slice at musical rests, keep pickup and release handles, crossfade the seam, pair each slice with root, chord, tempo, allowable transposition and exact frame length. Start at native tempo. For another tempo reperform the symbolic phrase. Keep kick and sub live. Check articulation across velocity boundaries, repeated hits, choke groups and mono compatibility. Buy asset bytes first with a convincing release or alternate take on a frequently exposed voice. The [B3 fixture and recording guide](WORK4.md#b3-live-keys-and-phrase-playback) define the native-tempo comparison. The owner approved B3 after the live and printed mixes tied and kept live keys as the Work reference. The original played take was unavailable.

**B4.** Print one dry and one coloured version. A/B one short shared room, a filtered delay thrown only on the phrase ending, and parallel saturation with gain compensation. Keep a clean transient path. Duck only conflicting bands or parts. Compare against bypass and the current full chain. Silence is a valid noise bed. Pick a chain per station. Keep the existing effects available for older seeds where feasible. The [B4 Work comparison](WORK4.md#b4-work-production-and-dynamics) uses the verified live phrase while the B3 recording is pending. The [lead trim follow-up](WORK4.md#lead-trim-follow-up) tests a stronger per-note reduction on the original six high strikes. The [stock Work bed comparison](WORK4.md#stock-work-noise-bed) isolates vinyl and ambience on two seeds. The owner and Astra both preferred mute. The owner approved the Work release mix with automatic vinyl and ambience off and user-selected ambience available. Use this mix as the Work reference for C1. The [S0 policy](SOUND.md#recording-and-synthesis-policy-s0) states what recordings and effects need to contribute in each station.

**B5.** Only after the print wins, prepare upcoming phrases on a host worker from an immutable seed plan. Two stereo bars at 84 BPM and 48 kHz cost about 0.88 MB as i16. Cap slots and bytes, preallocate, transfer indices through bounded queues and reclaim off-thread. No allocation, waiting or I/O in render. A worker race must never choose the sound. Require a reproducible live equivalent or prepare before admitting the plan and pin its bank/version for replay. Test late assets, skip, offline web, memory and sample parity. If parity fails keep printing offline for asset authoring.

## C — Give each station its own musical rules

Proposed audition ranges and durations. Keep old presets as blind controls. Build in order Work, Focus, Sleep, Relax, Energize. Publish a track only after its sparse version works. The [C1 Work holdout](WORK-HOLDOUT4.md) freezes ten seeds and captures complete stock tracks for matched comparisons. The owner approved alternate hook rests for Work playback. The owner also approved the [five-minute Work playback form](WORK-HOLDOUT4.md#long-work-form) after listening, and Astra preferred it in both matched comparisons. New Work seeds use the longer form. Existing seed links and saved tapes keep the shorter form. The owner approved Work fatigue for C1. The release-wide listening trials in D remain open.

| Station | Repeating identity | What changes slowly | Failure to listen for |
|---|---|---|---|
| Work · 78–92 BPM · 4–6 min | Dusty hip-hop pocket, clipped keys sample, bass reply, mostly empty lead lane | Swap the last slice every fourth pass, bring the original back | Repeated mallet attacks, compulsory fills |
| Focus · 108–116 · 6–10 min | Soft four-on-floor deep house, offbeat bass, quiet shaker, one suspended chord pair | Open a filtered stab over 32 bars, thin hats for eight, restore without a drop | Heavy pumping, attention-grabbing toplines, festival builds |
| Sleep · free time · 12–20 min | Beatless overlapping swells, common-tone drone, soft bowed or air textures | Independent 37/53/71-second envelopes, crossfade one pitch at a time, gradually reduce brightness and event rate | Bell spikes, obvious resets, sudden bass, any drum or rhythmic duck |
| Relax · 72–88 · 5–8 min | Balearic chill-out, rounded bass, nylon harmonics or warm electric keys, quiet hand percussion | One long melodic breath followed by equal space, distant stereo replies | Busy hats, postcard sound effects, sharp plucks |
| Energize · 102–118 · 4–7 min | Interlocking dry guitar and bass vamp over steady 4/4, accents grouped 3+3+2 | Trade a short riff between voices, one modal or tuning surprise per return | Everyone playing odd accents or drifting out of tune together |

For C2 the owner found the [six-span Focus form](FOCUS4.md#six-span-form)
had enough gradual movement and approved the [opt-in playback](FOCUS4.md#playback-candidate).
Astra recommended preparing a Focus-only default candidate after the blind
pilot and join review. Version 8 is the candidate for fresh sessions and
carries the six-span Focus form. The other stations use version-2 rules.
The full release listening and fatigue trials remain open. For C3 the owner approved the [sixteen-minute Sleep
wind-down](SLEEP4.md#sixteen-minute-form) for an opt-in playback
candidate. Version 4 selects the [playback candidate](SLEEP4.md#opt-in-playback).
Existing Sleep links retain their arrangements. The owner approved opt-in playback and PR #196 merged. Default selection
still follows the sustained listening in D.

For Energize take the rhythmic interplay of Angine de Poitrine and King Gizzard as a brief. Try D Dorian against a D pedal first. Separately try D Phrygian dominant (D E♭ F♯ G A B♭ C), with E♭ resolving down. For a third version lower a designated passing degree by 50 cents on one monophonic reply. Encode degree offsets explicitly, share the map with samples, disable random detuning and avoid simultaneous conflicting thirds. Blind-test groove and intentionality against equal temperament. These experiments make no claim to reproduce a particular maqam. For Sleep take the gradual harmonic movement of Eno and the physical grain of Ben Frost, keeping the dynamics gentle.

**C6, stretch time.** Keep a fixed two-bar anchor, an eight-bar statement and a 32-bar arrangement. Example Focus at 112 BPM: 192 bars ≈ 6:51. Six 32-bar spans introduce pulse, add bass detail, open chord colour, remove detail, return, dissolve. Retain the kick across boundaries. Permit one foreground change per span and an explicit repeat unchanged. For Sleep bypass the section grid entirely. Match adjacent tracks by energy and tail compatibility. Test transitions and skips as carefully as the middle. Version seed links before changing the generator and document replay limits for saved tapes. The [transition baseline](TRANSITIONS4.md) captures joins, skips and mood switches on replay versions 2 and 6. The owner confirmed Astra’s finding that the Work arrivals lose their pulse and the natural Sleep joins feel intentional. The owner approved the offline Work arrival audition. The owner listened to and approved version-7 opt-in playback in #207. The shaker precedes the existing downbeat. Sustained listening and E3 still inform the V2 session shape.

## D — How to decide

- **Short comparisons each step.** Owner plus three listeners, randomized hidden keys, matched within 0.2 LU on the same passage with peak headroom, identical starts, permit ties. Include an identical pair. Ask separately which feels in tune, which moves, which sounds played and which should continue. Record time and reason before revealing. Advance a default on owner approval and at least three of four preferring it on two unseen seeds. Mixed results keep the old default and trigger diagnosis. This is a design gate with small numbers.
- **Generalization.** Freeze ten unheard seeds per mood. Compare per-seed outcomes and worst examples. Collect several licensed listening references per new station before replacing PLAN2 bands. Measure onset timing relative to kick, bass overlap, repeated identical attacks, decay cutoffs, section contrast and transient outliers. Compare recurrence at known bar periods with an envelope-only baseline. For Sleep report surprise peaks, exposed seams and change over minutes instead of rewarding bar correlation. Keep old audit columns for continuity.
- **Long use.** E1 stays after composition and sound. Run 10–20 listeners in counterbalanced 30–60 minute sessions on separate days, same task, same device. Log early stops, involuntary attention, sour timestamps, groove and desire to continue. Test Sleep quietly while awake first. Promote only if more listeners choose the new station than the old and early stops do not rise. Report ties, counts and device differences. E3 follows with multi-hour fatigue and boundary review.
- **Engineering.** One PR per step, split sound changes further as needed. Follow AGENTS.md including seed-1 180 s before/after WAVs and notes per mood, both 600 s audits, owner listening before merge, golden updates, six-seed loudness recalibration when needed and byte identity for unrelated changes. Add longer full-form renders. Run workspace tests, clippy, fmt, determinism, native/web bench, budgets and soak before rollout. Keep licensing records, no commercial reference training.

## Optional research after B

| Candidate | Experiment | Decision |
|---|---|---|
| [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) | Longer arrangement or variation sketches in an offline studio | Compare a short excerpt to the hand arrangement. Vendor GPU timings say little about phone startup |
| [Stable Audio Open Small](https://huggingface.co/stabilityai/stable-audio-open-small) | Up to 11 s stereo at 44.1 kHz. Generate isolated rustle, impact or room-like textures | Best first neural trial for short assets. Check periodicity, tails and pitch contamination. Review Community License and output rights |
| [Magenta RealTime 2](https://magenta.withgoogle.com/magenta-realtime-2) | Interactive continuation and timbre steering. The published MLX path targets Apple Silicon | Relevant for live performance research. No demonstrated common runtime here for Linux, Android and WASM |
| Symbolic ranking | Generate eight legal bass/comping answers, rank against a hand score for voice leading, rests and kick fit | Train only after human choices reveal recurring errors. Start with a small linear pairwise ranker exported as fixed Rust tables |

Use original or explicitly cleared inputs. Keep model work outside the build. Record checkpoint, terms, prompt, seed and output provenance. No generated asset ships without documented redistribution rights and project review. Compare 20 candidates per source against recording and procedural rendering by usable takes per hour, bytes, cold time, peak RAM and blinded preference. No runtime model unless offline, deterministic and within budgets on every target. A GPU wakeup per track is a material cost.

For composition collect preference pairs on original performances, split by composition and performer before augmentation, hold out whole progressions, compare against random and hand ranking on identical candidates. Require a repeatable blind win on unseen material without lower diversity or new clashes. If none of eight choices works, repair the generator. A ranker cannot invent the missing phrase.

**Skills.** Local Pixelcore covers visual loops. Symposium covers Rust practice and source lookup. Borrow the staged critique from [music-composition](https://www.skills.sh/sjy051/music-composition/music-composition) and stem quality checks from [a production skill](https://www.skills.sh/calesthio/generative-media-skills/audioshake-stem-separation). We already own the stems. After A0, capture a local review procedure with a score sheet, timestamps, blind key, ablation commands and a rule to distinguish heard evidence from inferred causes. No external upload or skill installation needed.

## Disposition of round 3

Keep R0–R4, K1–K3, Q1–Q6 and V1 as baselines. Replace the exhaustive E2 tournament with B's contextual comparisons, write S0 per station, keep S1 bank pinning and prune only proven losers. S2 and S4 need a demonstrated gap. Q7 slices enter B3, grains wait. Retire S3 stylus distortion, S5 Faust and F1 focus modulation from the release path. V2 and F2 move into C. D1 now embeds the same credits in the graphical About panel and terminal player. Store and package copy remain with distribution preparation. Keep D4 privacy open in parallel, D3 device checks mandatory, D2 extras and D5 marketing deferred. X1 waits for D, device evidence and release review. [Roadmap](ROADMAP.md) tracks execution.
