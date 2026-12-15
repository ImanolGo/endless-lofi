# Roadmap

**This is the status page.** Every piece of work is a checkbox here. The current plan is [PLAN3.md](PLAN3.md) (round 3; its section 6 orders the steps). [PLAN2.md](PLAN2.md) and [PLAN.md](PLAN.md) are the record of rounds 2 and 1. Details of the sound work are in [SOUND.md](SOUND.md), and sources in [REFERENCES.md](REFERENCES.md).

**Where we are (14 December 2026):** rounds 1 and 2 are done. The engine composes, plays and mixes all five moods with the round-2 sound (dark keys, width, glue, tape, space, played chords, a hook that develops, many forms, recorded and modelled instruments, recorded textures). The same screen with the parametric scenes (U8) runs on the web, the desktop window and Android; the terminal player stays for scripts. Round 2 closed on 2026-12-14: V2 (the session shape) moves to round 3, and the learned steps (L1–L3), snaps and claps, and café and fire textures are dropped (PLAN2 section 6 says why).

**Now: round 3, from captivating to released** ([PLAN3.md](PLAN3.md)). The goal is a 1.0 that people other than the owner install, leave on for hours and share. Every sound PR still waits for the owner to listen (AGENTS.md, Workflow).

**In progress: Q6, echo, crush and glue details. The echo is done** (15 December 2026; #148, listened to and merged). `TapeEcho` now: a slow wobble (0.3–1 Hz, 0.4–1.2 ms, rolled per track from its own stream) moves the delay time and the feedback band together; a new time glides with a 0.3 s time constant, so the repeats on the tape bend in pitch when the tempo changes between tracks; it reads its line on the Hermite curve (Q3); `hold` freezes the loop (no input, unity, no filter), used on a quarter of tracks for the breakdown's first bar after the first throw, then let go to fade. The feedback band's filters are `Svf`s (Q2), since they move. Tests `the_echo_holds_and_lets_go`, `the_echo_bends_to_a_new_time`. Audit within 0.1 dB; benchmark within its noise. **Next:** the parallel drum crush, then the glue's check, one PR each.

**Done: Q3, cubic reads from the modulated delays** (15 December 2026; #146, listened to and merged). The delay lines that move (`WowFlutter`, both `Chorus`es, `Azimuth`) read between samples with a 4-point Hermite curve (`fx::hermite`) in place of a straight line; the azimuth's ring grew from 8 to 16 samples to hold the four points. Test `the_cubic_read_keeps_the_level`: a 6 kHz sine through the deepest wow swings 0.65 dB in level with the straight line (it dulls the highs by an amount that moves with the fraction), 0.08 dB with the cubic read. Renders: the audit moves by at most 0.1 dB (a touch brighter at 1–4 kHz); the benchmark within its noise. **Next:** Q6, the echo, crush and glue details (row 6d).

**Done: Q2, a filter that can move** (15 December 2026; #144, listened to and merged). `fx::Svf` is a topology-preserving state-variable filter (Simper, 2013): low-, band- and high-pass from one structure, the cutoff prewarped, so standing still it is the cookbook biquad (within 0.1 dB at every cutoff and Q tested), and its state stays meaningful when the cutoff moves. `fx::Multimode` puts a 12 or 24 dB/octave low-, band- or high-pass on it, with an optional drive in front. `fx::MovingLowpass` takes the place of the biquad in the two filters that move, the master low-pass (the sections' close and open, the inner groove) and the noise bed's; the filters set once a track stay biquads. Tests: `the_svf_standing_still_is_the_biquad`, `the_svf_sweeps_without_a_spike` (200 Hz to 8 kHz and back in 50 ms on noise, and a resonant one, Q 8, in 2 ms, where the old biquad overshoots by about 11 dB), `the_multimode_has_its_slopes`; a golden render of the moving low-pass. At the master filter's settings (Q 0.8, slow moves) the biquad never misbehaved: the renders differ from before by 76–82 dB under the signal and the audit doesn't move. The gain is room for fast and resonant moves (Q6, the multimode). **Next:** Q3, cubic reads from the modulated delays.

**Done: Q1, oversampling** (15 December 2026; no sound change). A 2× oversampler (`fx::Oversample`, a polyphase IIR half-band each way) lowers the strongest alias of a 5 kHz sine at full drive by 37 dB on every curve the engine has. On the music it buys nothing measurable: what each curve gets during a minute of every mood, run at 1×, 2× and 8×, has the same energy at 16–22 kHz at 1× as at 8×, within 0.1 dB (`oversampling_report`); the pickup e-pianos and the ladder bass read the same at 1× and 2× too. Running all of them at 2× cost 20–27% of the real-time factor, so every stage stays at 1× and the oversampler waits for a curve that needs it. Found on the way: the pickup's tink partial is born above Nyquist from C7. **Next:** Q2, a filter that can move (row 6c).

**Done: Q4 and Q5, modulation from the position and integer phase** (15 December 2026). First step (#140, listened to and merged): the bus LFOs (the keys' and pad's chorus, the keys' tremolo, the azimuth drift, wow and flutter, the worn tape's wobble) take their phase from the sample position in the track, a whole number of 2^-32 turns a sample times the position (`fx::phase_at`), so it is the same whether the track played up to there or not and never loses precision; the wow's slow drift is hashed value noise of the seed, the track and the position (`fx::drift_at`, at the RMS of the pink noise it replaces); delay lines split the delay into whole samples and a fraction, so a read doesn't depend on where the ring's write index is. That also fixed the azimuth's read, which weighed its two samples the wrong way round, a sample or two late between whole samples (side/mid above 2 kHz 0.7–1.4 dB lower in focus, energize and relax). Tests: `phases_come_from_the_position`, `modulation_effects_can_start_anywhere`. The LFOs start each track at phase 0; the track joins are as clean as before. Second step (#141, listened to and merged): Q5 for the voices. `sine.rs` holds the core's one sine: a phase is a `u32` (a turn is 2^32) stepped by a whole number each sample, its step computed in `f32` (`sine::inc`), and its sine one polynomial of degree 9, within 3.1e-7 (−130 dB) of the true one, never the platform's `sin`. The FM, Rhodes and pickup e-pianos, the pad and the Juno run on such phases, and so does the e-pianos' and vibraphone's tremolo (`Turn`, a rotated phasor before); every other sine a voice or an effect computes per sample goes through it too (filter coefficients, set once a note, still use the platform's). Tests: `the_sine_is_the_sine`, `eight_hours_in_the_phase_is_exact`. The audit moves by 0.1 dB in one row, the note hashes are unchanged, and the benchmark is within the machine's run-to-run noise (2–4%). Web against native is still 84–92 dB apart: what remains comes from the other maths functions (`exp`, `tanh`, `powf`). Q4's test is per effect (`modulation_effects_can_start_anywhere`), not a whole render: voices and reverb tails still carry state, so a jump into a track is exact only from its start, which is what "save this track" (D2) does. **Next:** Q1 oversampling (row 6b).

**Done: K3, variation by subtraction** (15 December 2026). First step (#134, listened to and merged): the tempo no longer drifts over a track (it drifted up to 1.5% on a 1/f curve, so a loop came back a little slower or faster and didn't line up with itself); the outro still slows. Per-track loop corr, `cargo xtask loopcost 600 4`: focus 0.523 → 0.573 (every seed ≥ 0.56), work 0.457 → 0.516, energize 0.451 → 0.490, relax 0.439 → 0.490, sleep unchanged (0.30). Work and energize's seed 1 are still under target, and the variations K2 measured add at most 0.035 more in work, so the rest of the gap is outside K2's list. Four more switches (`drummer`, `variants`, `perc`, `bass-vary`) cost at most 0.004 each, and everything off at once scores lower than as it plays (the classic form): subtraction has done what it can, and work's gap is in the form (SOUND.md). The owner chose to change work's forms (15 December 2026). Per template (65 tracks a mood, 20 minutes of seeds 1–8), the more sections a track has, the lower it scores (correlation −0.57 in work, −0.65 in energize): two breakdowns 0.43–0.45 and the classic form with a B section 0.33–0.44 there, while focus, at a slower tempo, handles both. Second step (a sound PR, waiting for the owner to listen): work and energize no longer use those two, and work's tracks run 1.6 times as long (`MoodParams::track_length`: 3.5 to 4.5 minutes), so its sections run longer between changes. Per-track loop corr: work 0.516 → 0.588 (every seed 0.56–0.64), energize 0.490 → 0.534 (0.51–0.56); focus, relax and sleep unchanged. Every mood meets its target on seeds 1–4 (#137, listened to and merged). Third step (#138, listened to and merged): the loop repeats bar for bar within a section. The bass's fills, ghosts, riff variations and walks, the tenth, the grace notes and scoops are drawn from the bar's place in the loop; the keys and pad voice each half bar of the section's first pass and play that again; the guitar strums by position; the ostinato restarts with each pass and builds at section boundaries; the borrowed colour and the reharmonised chord hold through their section; a section plays one version of the hook; the B section's slices sound on every pass; the breakdown keeps the hook's stronger half and its pedal bass all through. Velocity still varies per pass (the owner's decision). Test: `the_loop_repeats_within_a_section` (every mood with drums, seeds 1–4, a section's first beat and last bar left out; sleep's phrase loops run free by design). Per-track loop corr: focus 0.574, work 0.588 → 0.655, energize 0.534 → 0.594, relax 0.491, sleep 0.308. **Next:** Q4 and Q5 (PLAN3 row 6a), then Q1 to Q3; the listening panel (E1) and the tournament (E2) wait until the composition and sound work is done (the owner's decision).

**Done: K2, what costs loop-likeness** (15 December 2026). `Engine::new_without(sr, seed, mood, &[variation])` switches round-2 variations off from the first track (detune, drift, tempo, phrase, form, fills, chops, perc-b, counter, textures, tape; each draws its random numbers as before, and with none off the output is bit-identical), and `cargo xtask loopcost [seconds] [seeds] [variation ...]` measures the per-track loop corr with each off in turn (table in SOUND.md). The tempo's 1/f drift (up to 1.5% over a track) is nearly the whole loss: without it focus goes from 0.523 to 0.573, work 0.457 to 0.516, energize 0.451 to 0.490, relax 0.439 to 0.490; sleep doesn't move. The form templates help (the classic form alone scores 0.01–0.07 lower); everything else is within ±0.01. The targets are now per mood (the owner's decision, 15 December 2026): focus and work ≥ 0.56, energize ≥ 0.50, relax ≥ 0.40, sleep ≥ 0.27; relax and sleep already meet theirs. 

**Done: K1, loop-likeness per track** (15 December 2026). The audit measures `loop_corr` within each track on the engine's track clock (`audit::loop_corr_tracks`: tracks of 60 s or more, their first and last 2 s left out, averaged weighted by length), so a track change, which no loop survives, no longer counts against the music; the whole-render number stays beside it, without a band, for comparison with RESEARCH2 and the references. The target is now ≥ 0.56 per track (`audit::LOOP_TRACK_MIN`, PLAN3 section 4). `cargo xtask audit 600`, seeds 1–4, per track (focus, work, energize, relax, sleep): 0.49–0.55, 0.41–0.49, 0.34–0.51, 0.40–0.46 and 0.27–0.34, all under 0.56; the whole render reads 0.25–0.62. The owner's decision (15 December 2026): the listening panel (E1, and the panel's part of E2 and E3) waits until the composition and the sound are finished. 

**Done: R3, budgets** (15 December 2026). `cargo xtask budgets [--check] [--android]` measures PLAN3 section 4's budgets. Web: the site as `cargo xtask web` builds it, each file gzipped; before the first sound everything but `keys.lofikit` and `beds/`, fetched once the music plays; a listener's download is that, the instruments and the largest place bed (budget 11 MB, raised from 10 by the owner on 15 December 2026). Native: the release binaries of the terminal player and the desktop window, stripped as a package ships them, and with `--android` the arm64 part of the debug APK. Licences: every asset source against the default build's list (`kits::allowed`), and every crate in the apps (from `cargo metadata`, normal dependencies of the web, desktop, window and Android crates) against free licences that leave the apps under MIT or Apache-2.0: the permissive ones, plus MPL-2.0 (the web view's CSS parser and `option-ext`) and CDLA-Permissive-2.0 (`webpki-roots`); no GPL or LGPL. Now, without the Studio Rhodes LA (#129): before the first sound 2.26 MB (budget 2.5); a listener 10.58 MB; the whole site 12.71 MB; the terminal player 14.9 MB; the desktop window 24.0 MB; 646 crates, all free; no licence exception left. The Android APK, arm64: 19.9 MB. It first measured 26.8 MB, more than with the Rhodes in, although its engine library fell from 17.0 to 15.3 MB: Gradle rewrites a debug APK in place and leaves the space old entries held (6.8 MB of a 42.1 MB file), so the budget now counts the entries (compressed, with their headers) without the x86-64 library, not the file. `cargo xtask budgets --android --check`: every budget met. With the 20-minute soak (`cargo xtask soak 0.333 1 --check`), it is the nightly check once CI is back. **Next:** the first listening panel (E1).

**Done: the web fetches what it plays** (15 December 2026). The service worker fetched every file at install, the 12.9 MB of instruments and beds included, so every visitor downloaded the whole site. Now it leaves `keys.lofikit` and the places' beds out and keeps what the page fetches; `cargo xtask web` cuts each place's bed (crickets, train, ocean, city) into `beds/<name>.lofikit`, and the page fetches the one of the place playing, and another the first time a mood, seed or scene moves to it. A listener's download: 2.26 MB before the first sound, then 8.9 MB of instruments, rain, crackle and one-shots and 0.6–0.9 MB of bed (all gzipped), about 12 MB against 14.2 for the whole site. The Studio Rhodes LA is out (the owner's decision, 15 December 2026, a sound PR): it ended the only licence exception, `keys.lofikit` is 11.2 MB instead of 12.9, and a listener's download is 10.2–10.6 MB gzipped (2.26 before the first sound, 7.4 of instruments, rain, crackle and one-shots, 0.6–0.9 of bed), within the 11 MB budget (raised from 10 by the owner, 15 December 2026). It played on 61 of 391 tracks over 3 hours of seed 1 in every mood; the e-piano's stand-ins are now the Wurlitzer and the upright piano.

**Done: R1, long runs** (15 December 2026). `cargo xtask soak [hours] [seed] [--check]` plays every mood on its own thread with the instruments loaded and measures each 10-minute window: finiteness, peak, integrated loudness against the mood's target (±3 LU), the most voices against `Engine::MAX_VOICES` (96), the real-time factor from the thread's CPU time, and the heap the mood's thread holds (the xtask's allocator counts it per thread: the process's resident memory falls as the quicker moods finish, so it can't tell one mood's growth). Over two hours or more it also fits a line through the windows' loudness (at most 1 LU an hour of drift) and holds the heap after the first hour (at most 1 MB of growth). Eight hours of seed 1, every mood (188–219 tracks each, 78 minutes at once): every sample finite, peaks −1.5 dBFS at most, every window within its target band (−13.8 to −17.0 LUFS; sleep −17.1 to −21.1), loudness drift −0.07 to +0.02 LU an hour, the heap 58.2 MB per mood from start to end (+0.01 MB). Two findings, both in work, and the same cause: the voice limit is reached in two tracks (4:30, 5:50–6:00; 80 and 2 voices stolen, always pads), and the window at 2:10 (86 voices) renders 1.6× slower than the run's median. A voice ends when its release falls to 1e-4 (−80 dB); the string pad's release has a 1.8 s time constant, so each pad note sounds on for 16.6 s past its gate, and a slow progression piles up 40 of them, most 60–80 dB down. Nothing audible is stolen (the oldest go first, 12–16 s past the gate). Ending pads at −60 dB instead was tried: the audit is unchanged, and the busiest moment of that track still holds 92 voices (32 pads, 45 keys, 23 of them modal and 22 sampled, 11 FM leads), so the track is dense rather than leaking; it was not kept. The owner's decision (15 December 2026): reaching the limit is fine while what is stolen can't be heard. The engine now counts the voices it steals and keeps the loudest one's recent peak (`Engine::take_stolen`; each voice follows its own peak over 256 frames, bit-identical), and the soak flags a window only if a stolen voice was above −60 dBFS (`soak::AUDIBLE_STEAL`). Over 8 hours of every mood, the work mood reaches the limit in three windows (80, 1 and 1 voices stolen), and the loudest stolen voice was at −99 dBFS, so none is a problem now. The one window still flagged on an idle machine is work at 2:10, which renders 1.6× slower than the run's median (86 voices: a dense track, slow in every 8-hour run); the owner's decision (15 December 2026): only a slowdown that grows over the run counts. Each window now also times a reference render (a fresh engine's first 2 s, the same work every time) on the mood's thread, and over two hours or more the soak compares the last hour's median window with the first's, each against its reference, so the machine's own speed cancels out (it rises as the quicker moods finish: without the reference, the last hour of the earlier runs looked 1.2–1.8× faster than the first in four moods). More than 1.25× slower fails. Eight hours of seed 1 with the new check (79 minutes): no problems; the last hour against the first takes 0.92–0.94× the render time in focus, work, energize and relax and 1.05× in sleep, and work at 2:10 (86 voices, 3.8× real time against 5.2× at the start) is no longer flagged. **Next:** R3 budgets (#125, waiting for the owner's decisions), and the first listening panel (E1). **Done: R2, determinism across targets** (14 December 2026). `Engine::note_hash` hashes every note started (time, bus, pitch to a cent, velocity, gain and pan to a thousandth, delay, length); `tests/determinism.rs` keeps the hashes of 5 moods × 6 seeds × 15 minutes, composed without synthesis, in `tests/golden/notes.txt`, and `cargo xtask determinism` checks them natively, in WebAssembly (the web build in Node) and on ARM64 (an Android phone over adb): all three the same. While rendering, the notes stay the same too (sleep, seed 1, checked every second for a minute). The audio, web against native, is 82–91 dB apart in four moods, rounding only; in sleep it is 35 dB apart, from one bug: a modal voice (kalimba, celesta) decides a note is over when every resonator's *current sample* is under 1e-5, which happens at a zero crossing of the fundamental while it still rings 60 dB above that, so notes are cut 0.3–0.8 s in, at a crossing that rounding moves between targets. The fix (#122, a sound PR): a modal note is alive while any resonator's amplitude, whatever its phase (y₀² − k₀y₀y₁ − k₁y₁², which is (A sin ω)²), is over 1e-5; notes ring until they have died away (a marimba at 220 Hz ended 0.39 s in, 23 dB under its peak, before), and sleep's web audio is 85 dB from native, like the other moods. The audio comparison now fails above −60 dB. **Next:** R1 long runs, then R3 budgets in CI, and the first listening panel (E1). **Done: R4, golden renders for every effect** (14 December 2026): `tests/golden_fx.rs` hashes 15 effects and the vinyl surface on four fixed inputs (#120); a sound PR that changes an effect rewrites `tests/golden/fx.txt` with `GOLDEN=bless`. **Done: R0, performance** (14 December 2026). `cargo xtask bench` (#107) measures each mood; the desktop budget is a real-time factor of 20. It started at 9–12 and is at 13.5–18 after three bit-identical PRs: subnormals flushed and coefficients cached (#108), `fract`/`floor` without library calls (#109), ring-buffer indices without division (#110). What it learned: composing costs nothing; subnormal floats were the largest waste; on baseline x86-64 `fract`, `floor`, `round` and `trunc` are library calls. `perf` with call graphs (`kernel.perf_event_paranoid` ≤ 1, a sampling profile with DWARF unwinding) shows where the time goes; `xtask bench`'s per-voice split is skewed by its own clock reads, and an FM voice timed alone needs notes long enough to keep sounding. The library `sinf`, `expf` and `cosf` were about a third of work, most of it in the FM and Rhodes voices: an `exp` per envelope and a `cos` for the tremolo every sample. #111 (a sound PR, **waiting for the owner to listen**) replaces those with running products and a rotating phasor (`synth::Fall`, `synth::Turn`): FM 45 → 37 ns a sample, the Rhodes 81 → 72, focus and work about 5% faster, output within 77–84 dB of before. A polynomial sine gained nothing over glibc's `sinf` (about 4 ns), natively or in WebAssembly. `cargo xtask bench --web` (#112) runs engine.wasm in Node (V8, Chrome's engine) as the AudioWorklet does: a real-time factor of 7–10, about half of native; once the instruments are in, the worst block is 34–45%, inside the web budget of 50%. The very first block took a whole block's time, as V8 compiles each function on its first call; since #113 the worklet renders 8 blocks of a scratch player in its constructor, before the music (about 12 ms more of a start of about 45 ms, the output unchanged), and with every seed compiled afresh the worst block of every mood is 40–49%, inside the budget. Left over: now and then one block around 2 s into loading or 7 s in reaches about 150% (V8 swapping in optimised code, which a page cannot control: it disappears with `--no-wasm-dynamic-tiering`), and, until #114, memory: 124 MiB against 80 MB, as the instruments were kept as `f32`; the bank now keeps them as 16-bit (`sampler::Pcm`, read with the same division, bit-identical), 72 MiB. Loading takes 7 s at a step a block, each step under 0.6 ms. Worst blocks at 0.1 s (40–60%) were JavaScript garbage collections, not the engine: copying the instruments in costs 2–6% of a block at any chunk size, and a 3 ms pause showed up with nothing running; since #115 the bench marks blocks a collection overlapped and leaves them out, and the worst of every mood is 27–40%. The other voices' envelopes (bass, ladder, organ, flute, strings, drums, and the release every voice shares) were tried as running products too: a rounding-level change with no measurable gain, as a profile with call graphs predicted (1–2% at most); caching the ladder's `tanh` was bit-identical but slower per voice. Dropped. What is left of the library maths on the desktop: the oscillators' `sin` (glibc's is as fast as a polynomial here), `tanh` (16% of energize) and the glue compressor's `log10` and `powf` every sample (about 2.6%). **Android** (14 December 2026, the owner's Pixel 9 Pro, Tensor G4): a bench binary over adb renders at 21–31× real time unpinned, 13–19× on a mid core and 2.9–3.9× on a little core (worst blocks 220–267% there). The app itself, playing work with the screen off for 3 minutes (on AC power): no underruns. cpal without its `realtime` feature opens AAudio on the normal mixer path, with a 7,696-frame buffer (160 ms) and about 200 ms of latency, so a slow block on a little core is absorbed; the governor holds the cores at 0.6–0.8 GHz, where the audio thread takes 60–90% of one, and nothing else in the app runs. On battery (adb over Wi-Fi, work, screen off, one hour): 163 mAh, 3.7% of the battery (target: at most 4%), no underruns; Android puts 75 mAh on the audio hardware (amplifier and speaker, which any player pays) and 22 mAh on the app itself, about 0.5% an hour, so a faster engine would barely move the total. R0 closes there: the Node bench stands in for a `?bench` page, adb for an Android debug screen; a faster `tanh` (a sound PR at rounding level) waits until the desktop budget matters. **Next:** R2 determinism across targets, then R1 and R3, and the first listening panel (E1).

**Open from earlier rounds, now part of round 3:** the listening pass and the Phase 0 exit criterion (→ E1, X1), web on phones (→ D3), Android headset buttons and unplugging (→ D3), Windows media keys (→ D3), the blind panel (→ E1), the focus boost (→ F1), session drift (→ V2).

## Round 3: released ([PLAN3.md](PLAN3.md))

Steps that don't change the sound can run while a sound PR waits. The order is in PLAN3.md section 6.

**Readiness tools (no sound change):**
- [x] R0 performance benchmark: `cargo xtask bench`, a `?bench` page on the web, an Android debug screen; fix the worst offenders bit-identically (the desktop bench and a per-stage profile in #107; denormals flushed and coefficients cached, bit-identical, in #108; `fract` and `floor` without library calls in #109; ring-buffer indices without division in #110; voice envelopes in #111; `cargo xtask bench --web` in #112; the worklet warmed up before the music in #113; samples kept as 16-bit in #114; garbage-collection pauses told apart in #115; other voices' envelopes tried and dropped; Android measured over adb in #116 and on battery: 3.7% an hour, no underruns. The Node bench stands in for a `?bench` page and adb for an Android screen)
- [x] R1 long runs: `cargo xtask soak <hours>` (#123; drift and heap checks, 8 hours of every mood: no drift, no growth, finite; work reaches the voice limit in a dense track, and only steals above −60 dBFS count)
- [x] R2 determinism across targets: note-event hashes on x86-64, ARM64 and WASM (`cargo xtask determinism`, all the same, #121); the audio comparison found modal voices cut short at a zero crossing, fixed in #122, and now fails above −60 dB
- [x] R3 budgets: download, package size, licences (`cargo xtask budgets --check`, #125; every budget met since the Rhodes is out, #129, and the APK is counted by its entries, #131; the web budget raised to 11 MB for a listener); it joins the nightly checks once CI is back
- [x] R4 golden renders for every effect: 15 effects and the vinyl surface on four fixed inputs (impulse, sweep, noise, a drum loop), hashed in `tests/golden/fx.txt`; each effect at zero amount passes its input through, the limiter delayed by its lookahead (#120)

**Keep the loop:**

Loop-likeness regressed in round 2: 16 of 20 renders are below target ([PLAN3.md section 5, K](PLAN3.md#k-keep-the-loop)).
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
- [ ] Q6 echo, crush and glue details (in progress: the echo's wobble, repitch and hold done, #148; the crush and the glue next)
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
- [ ] D1 credits everywhere: an About screen from `CREDITS.md`, a test for missing credits
- [ ] D1 credits in the terminal player: `--credits` prints the table, and a start-up line names the CC BY instruments in use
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
