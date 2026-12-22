# The owner's verdicts

- **C6 transition baseline:** Owner confirmed Astra’s recommendation to audition a quiet pulse on arrivals into Work and keep the natural Sleep fade. See [the transition study](../../../../docs/TRANSITIONS4.md#work-arrival-audition).

What the owner has heard and decided about the sound, newest first. Read it before a sound change: don't reopen these decisions or repeat a rejected change without new evidence. **Append; never rewrite an old entry.** If a decision is reversed, add a new entry that says so.

Entry format:

```markdown
- **2026-12-22, #213 (Focus handoff):** Owner listened and followed Astra’s recommendation to keep the quiet kick at natural joins → approve opt-in V9 playback.
- **2026-12-21, #207 (C6):** Owner listened to and approved the opt-in version-7 Work arrivals after Astra passed the localized review → approve playback.
- **2026-12-21, #206 (C6):** Owner listened and confirmed the soft shaker study after Astra preferred it for Relax, Focus and Energize switches into Work → carry forward to opt-in playback.
- **YYYY-MM-DD, #PR (step):** what they listened to → what they heard, in their words where possible → decision.
```

This file was started on 2026-12-16 from what the docs and commit messages record. The PR threads hold more of the owner's comments: when you read one, add what it says here.

## Decisions

- **PLAN4 C5, #203.** The owner listened to and approved version-6 Energize playback as an opt-in.

- **PLAN4 C4, #199.** The owner listened to and approved version-5 Relax playback as an opt-in.

- **PLAN4 C3, #196.** The owner gave the go-ahead to merge the sixteen-minute Sleep playback as an opt-in.

- **2026-12-20, PLAN4 C3 long form:** the owner chose to keep the sixteen-minute Sleep wind-down. Use it as the reference for an opt-in playback candidate.

- **2026-12-20, #190 (PLAN4 C3):** the owner chose the warm pad and gradual darkening for the long-form Sleep audition.

- **2026-12-19, #186 (PLAN4 C2):** the owner found the six-span Focus form had enough gradual changes. Use this score as the reference for an engine playback candidate.

- **2026-12-19, #185 (PLAN4 C2):** the owner agreed with the tie on the Focus bass gates and the mixed result on thinning and restoring hats. Carry the shorter gate into the longer audition for its measured kick–bass separation. Keep steady hats for that audition.

- **2026-12-18, #180 (PLAN4 C1):** the owner approved the longer Work form after the audition. Carry the longer form forward for the playback candidate while keeping existing seed links on their original arrangement.

- **2026-12-18, #178 (PLAN4 C1):** the owner approved the alternate hook rests after the sparse Work audition. Use them for Work playback with Astra’s independent review in place of the four-person panel for this change. Keep the four- to six-minute form as a separate audition.

- **2026-12-18, #176 (PLAN4 B4):** the owner approved the Work release mix. Automatic vinyl and ambience are silent on Work, with manual rain, tape hiss and room tone still available. Keep this chain as the reference for C1.

- **2026-12-18, #174 (PLAN4 B4):** the owner chose B in Work Pairs 01 and 02 and tied Pair 03. B muted the additive vinyl and ambience on both seeds. Pair 03 was the identical stock control. Use the muted bed for subsequent Work auditions.

- **2026-12-17, #166 (PLAN4 B4):** the owner preferred A in Pairs 01 and 03. Both were the dry Work mix, compared with the short room and parallel saturation, respectively. Keep the dry mix for subsequent Work auditions.

- **2026-12-17, #163 (PLAN4 B2):** dry Pair 01 sounded like two different songs. The owner leaned toward A and heard occasional loud, glockenspiel-like attacks in B. A was the hand-written Work score. Use it as the working B3 score and carry the attack-level concern into B4.

- **2026-12-15 (K3):** work and energize no longer use the two-breakdown form or the classic form with a B section, and work's tracks run 3.5 to 4.5 minutes (`MoodParams::track_length`). The owner chose to change work's forms after K2 and K3 showed that subtraction alone couldn't reach the target.
- **2026-12-15 (K2):** loop-likeness targets are per mood: focus and work ≥ 0.56, energize ≥ 0.50, relax ≥ 0.40, sleep ≥ 0.27 (per track). Relax and sleep are nearer ambient, so they are held where they are, not pushed.
- **2026-12-15 (K1):** the listening panel (E1, and the panel's part of E2 and E3) waits until the composition and the sound are finished.
- **2026-12-15:** the Studio Rhodes LA (CC Sampling+) is out of the default build. A Rhodes comes back only as a synthesized voice or a CC0/CC BY recording. It had been accepted on 2026-12-12 as the one licence exception.
- **2026-12-15:** the web budget is ≤ 11 MB for a listener (raised from 10 MB), since only the playing place's bed is fetched.
- **Round 1:** the progressions are interesting; what was wrong was timbre, mix, feel and structure (PLAN.md section 3). Don't fix note choice when the complaint is about sound.

## Listened to and merged

- **2026-12-20, #193:** rain only as a brief shower (Focus 35% of tracks, Sleep 40%; 30–60 s from just before the breakdown, 8 s fades) and all rain 12 dB quieter, near the hiss; none automatic in Work, Energize or Relax → merged. The owner wants rain optional or brief and subtle, like the hiss or crackle: don't bring back whole-track rain or the old level.
- **2026-12-20, #192:** the vinyl scratches removed. They came round once a rotation (every 1–2 s) and the owner heard them as a constant click in every track; the crackle keeps its random dust and pops → merged. Don't bring back crackle locked to the rotation.
- **2026-12-20, #188 (PLAN4 C2):** the owner approved the six-span Focus form with its one-bar entrance as opt-in version 3. Version 2 stays the default.
- **2026-12-19, #182 (PLAN4 C1 fatigue follow-up):** the owner approved listening fatigue for the released Work form and asked to carry on to Focus. The release-wide listening trials remain in D.
- **2026-12-19, #182 (PLAN4 C1):** the owner had listened to the five-minute Work playback candidate and gave approval to proceed. Use the longer form for new Work seeds. Earlier seed links and tapes keep the shorter form.
- **2026-12-15, #150 (Q6):** the drums' parallel crush followed by `fx::Restore`, which puts back part of the dry drums' dynamics → merged.
- **2026-12-15, #148 (Q6):** the tape echo's wobble, time glide and freeze → merged.
- **2026-12-15, #146 (Q3):** Hermite reads in the moving delays (wow, chorus, azimuth) → merged.
- **2026-12-15, #144 (Q2):** `fx::Svf` for every filter that moves → merged.
- **2026-12-15, #140 and #141 (Q4, Q5):** modulation from the sample position, integer phase → merged.
- **2026-12-15, #134 and #138 (K3):** no tempo drift within a track (the outro still slows); work's and energize's forms and work's longer tracks → merged.

## Rejected or retired after listening

- **The pluck bass:** a saw through a one-pole filter, the same on every note. It sounded like a General MIDI synth bass, so it was retired. Tracks that draw it play the round or the finger bass instead (SOUND.md).
- **Round 1, issue #2:** tracks felt thin (drums, a piano always playing block chords, one simple melody). This led to the arranger, comping styles, the counter-melody and more instruments (#7 and the Arrangement section of ROADMAP.md).

## Measured and not adopted (engineering, for context)

- **Oversampling (Q1):** it cut aliases by 37 dB on test sines, but on the music the energy at 16–22 kHz was the same at 1× and 8×, and it cost 20–27% of the real-time factor. It's not used. The one real alias, the pickup's tink partial above C7, is born above Nyquist and needs dropping there instead (SOUND.md).
- **Drum crush on energize:** it narrowed the mix and cost crest, so energize has none.
