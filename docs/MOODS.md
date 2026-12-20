# Moods

These are design heuristics, not clinical claims. Source of truth in code: `crates/endless-lofi-core/src/mood.rs`.

| Mood | Tempo (BPM) | Swing | Master LPF | Drums | Melody density | Chord rate | Pad | Progressions | Comping | Counter-melody |
|---|---|---|---|---|---|---|---|---|---|---|
| focus | 70–85 | 0.55–0.60 | 6.5–9 kHz | yes | low (0.30) | as written (⅔), slow (⅓) | light | 19 of 29 | held, charleston, broken, half notes, quarter arp | 50% of tracks |
| work | 80–92 | 0.54–0.60 | 8–11 kHz | yes | medium (0.45) | as written | very light | 17 of 29 | charleston, push, broken, 8th arp, off-beat stabs | 60% |
| energize | 90–106 | 0.52–0.57 | 8.5–11.5 kHz | busier hats | higher (0.55) | as written | none | 13 of 29 | charleston, push, 8th arp, off-beat stabs | 70% |
| relax | 65–78 | 0.57–0.62 | 5–7.5 kHz | sparse | low (0.22) | as written or slow | strong | 16 of 29 | held, broken, half notes, quarter arp | 60% |
| sleep | 55–65 | 0.50–0.55 | 4.5–6.5 kHz | none | very low (0.10) | slow | full, always on | 8 of 29 | held, half notes, quarter arp | 40% |

Loudness: every mood measures −16 LUFS integrated except sleep, which sits at −20. The output levels are set in `MoodParams::level_db`: focus −3.2 dB, work −4.5, energize −5.4, relax −2.3, sleep +0.9 (with the sampled drum kits loaded; recalibrated after each sound step, last for B1). See docs/SOUND.md and `cargo xtask loudness`.

Tone (docs/PLAN2.md M1): every melodic part has a low-pass rolled per track in its instrument's range (`Inst::tone_range`), scaled per mood by `MoodParams::tone`; the drum bus has a low-pass after the crunch (`drum_lpf_hz`); and the noise bed sits at `texture_db` against the music.

Width (M2): the keys of a share of tracks get a stereo tremolo (e-pianos, drawn first) or the chorus (`keys_tremolo`, `keys_chorus`); the pad always has the chorus.

Glue (M3): the reduction on the kicks and the wet share per track, the drums' parallel crush, and how much of the noise bed blooms with the drums. Sleep has a slow leveller instead.

| Mood | Tone scale | Drum low-pass | Noise bed | Keys tremolo | Keys chorus | Glue | Glue wet | Crush | Bloom |
|---|---|---|---|---|---|---|---|---|---|
| focus | 1.0 | 9–12 kHz | −6 dB | 35% | 55% | 3.5–5.5 dB | 55–75% | 0.25 | 0.3 |
| work | 1.05 | 9–12 kHz | +2 dB | 35% | 55% | 3.5–5.5 dB | 55–75% | 0.3 | 0.15 |
| energize | 1.1 | 6.5–9 kHz | +0.5 dB | 30% | 50% | 2–3 dB | 25–35% | — | 0.15 |
| relax | 0.7 | 6.5–9 kHz | −6 dB | 40% | 55% | 3–4.5 dB | 50–65% | 0.2 | 0.3 |
| sleep | 0.8 | — | −10 dB | 30% | 60% | leveller, 2 dB | 100% | — | — |

Progressions come from the library in `theory.rs` (47, each tagged with the moods that may use it; at least 21 each for work, energize and sleep): diatonic staples, secondary dominants, passing diminished chords, a tritone substitute, chords borrowed from the parallel minor, minor and modal vamps, 8-bar forms, and since PLAN2 C4 the royal road (IVmaj7–V7–iii7–vi7, and with III7), tonic-avoiding loops, a ii9–V13 vamp with a quicker turnaround in its fourth bar, and plain triads for sleep. Each mood picks them weighted by mode (`theory::mode_weight`), a leaning and not a rule: Dorian and major-seventh tonics for focus, Dorian and secondary dominants for work, major keys with secondary dominants for energize, Lydian and 6/9 for relax, Lydian and no dominant's tritone for sleep. Chords last a bar, half a bar or two bars as written; a "slow" track doubles every length (4-bar progressions only, so a loop never passes 8 bars). A track loops its progression (4 or 8 bars); the occasional B section (30% of tracks) plays a contrasting one. Each track may also reharmonise (focus 30%, work 40%, energize 35%, relax 30%, sleep never, each rolled separately): dominants that resolve down a fifth get tritone substitutes, and the half bar before each new section becomes the dominant of the chord that starts it.

Harmony colour (PLAN2 C4, its own random stream):
- **Side-slips:** on 15% of chord changes (10% in energize, none in sleep), the half bar before the change holds the next chord a half step above (70%) or below. They are written into the loop, so every pass plays them the same, and the hook is written over them.
- **Planing:** on 15% of tracks (20% in relax, 10% in energize), the loop's last bar slides into its first chord in parallel, a whole step and a half step above it, unless that bar is a closing dominant.
- **Last-bar events:** on a quarter of the 4-bar passes that end a loop before the tonic (a fifth in energize), the last half bar becomes a backdoor ♭VII9 or a borrowed iv, at most one per pass.
- **The last full pass:** on half the tracks (40% in energize), the last pass before the outro reharmonises one chord, a dominant into its tritone substitute or a major IV into the minor iv, and the outro returns to the original. Only on a pass that plays the hook as written, never a variant.

The events and the reharmonised chord are kept only where every hook note in that half bar fits the new chord (in its chord scale, and not a half step above a chord tone).

The keys voice chords in one style per track, and every chord takes the inversion and octave that moves least from the one before (voice leading). Pads always use the open spread voicing. Rootless voicings fall back to drop 2 while the bass is out. The colour style (C4) uses fixed shapes with the root in the bass: a minor chord in stacked fourths (1 4 ♭7 ♭3 5) or as 1 | ♭7 ♭3 5 11, a major chord with its 9th beside the 3rd in an inner voice (1 5 9 3 and the 6th or 7th), a dominant as 1 ♭7 3 13, and a 9sus as the triad a whole step below over the root (13sus).

| Mood | Keys voicing styles |
|---|---|
| focus | rootless, drop 2, close, shell, colour |
| work | rootless, drop 2, close, colour |
| energize | close, drop 2, shell |
| relax | spread, rootless, drop 2, colour |
| sleep | spread, close |

Layers and chops (PLAN2 C6, from their own random stream; never in sleep, whose loops already layer):
- **A figure with its own length:** on a share of tracks (focus 20%, work 15%, energize 10%, relax 25%), a bell or pluck (bells, glockenspiel, celesta, music box, kalimba or harp, never an instrument the track already plays) repeats a short figure of chord tones high up (D5 to E6), very soft, on the counter-melody's bus. It lasts 3 bars (3 or 4 notes) or 5 beats (2 or 3 notes), so it drifts against the 4-bar loop and lines up with it again every 12 bars or every 5 bars. It starts with each section and rests in the intro and outro.
- **Ostinato cells (work 25%, energize 30%):** the keys play a cell of 3 or 5 eighths instead of comping, through the chord's voicing, the cell's first note accented. Since the cell isn't 4 or 8 notes long, its accent moves across the bar, and it starts over every 8 bars of a section. The cell plays alone for the first 8 bars of a section, doubled an octave up for the next 8, and then over the voicing's bottom note held under each chord. On half of these tracks the bass doubles the cell for four bars (bars 5 to 8 of the first groove or hook section of 8 bars or more). It plays in the sections with the band, and the intro, breakdown and outro comp as before.
- **Chops on the hook, rare** (focus 10%, work 12%, energize 15%, relax 8%), one kind per track: a stutter (the longest note in the last bar of each hook section opens with three 16th repeats), a reverse swell (the hook's first note fades in over the half bar before each hook section), or, in two bars of the B section (which has no lead), an echo of the hook's first two bars with their half-bar slices replayed 1-3-2-4, only where every note fits the B section's chord it lands on.

The bass plays a pattern of chord degrees from `bassline.rs` while the kick is in, and long roots while it is out. Each track picks a pattern for its mood (the B section, when there is one, switches 60% of the time) and an approach style: a semitone below, a semitone above, or the next chord's dominant. Approach notes lead into chord changes. Sections end with a walk-up into the next one with the chance below.

Since B2 the patterns have dead notes (`x`, muted and nearly pitchless), octave pops (`o`), anticipations (`>`, the next chord's root an 8th or 16th early, ringing over the change) and two-bar shapes (a call in bar 1, an answer in bar 2). The bass stream (`Engine::roll_bass`) also gives each track a plan:
- **Locked to the kick (25% of tracks):** a note on each strong kick (root, fifth, root, octave in turn), no longer than a dotted 8th.
- **In the kick's gaps (15%):** the root on the downbeat and up to three notes on the 8th off-beats the kick leaves free.
- **A riff (30% of the other focus, work and energize tracks):** a two-bar figure for the A sections, repeated with one note changed on every fourth pass. The B section goes back to its pattern for contrast.
- **Walking bars:** the `walking` pattern is generated, not fixed. It has the root on beat 1, a scale step, the third, fifth, octave or seventh on beats 2 and 3, and an approach on beat 4. It never walks the same bar twice in a row.
- **Phrase-end fills (35% of every fourth bar inside a section):** a run up to the next root, an octave drop, or a rest before the downbeat.

The status line shows the plan in place of the pattern's name when there is one. Sleep's bass is the sub under its loops, so its patterns only wait.

| Mood | Bass patterns | Walk-ups |
|---|---|---|
| focus | held, pulse, two-feel, dotted, walking, dead notes, anticipate, call and answer, half-time, lazy fifth, boom, sevenths, tenth up, dotted dead, soul, two-bar walk | 50% |
| work | pulse, two-feel, dotted, walking, pushed, syncopated, dead notes, octave pop, anticipate, call and answer, boom, tenth up, dotted dead, soul, two-bar walk | 60% |
| energize | pulse, dotted, pushed, syncopated, octaves, dead notes, octave pop, boom, bounce, push and pop, soul | 50% |
| relax | held, breathing, pulse, two-feel, dotted, anticipate, late anticipation, half-time, lazy fifth, sevenths, tenth up, long answer | 40% |
| sleep | held, breathing, late anticipation, half-time, long answer | 20% |

Drums come from the groove library in `drums.rs`. Each track picks a groove tagged for its mood, and the B section switches to another 60% of the time. Which maybe-hits play, and which hats calmer moods leave out (relax plays about 75% of them), is decided once per track, so the beat loops. A section's last bar gets a snare fill (45%), a one-beat drop (25%) or a filter dip (30%).

| Mood | Grooves |
|---|---|
| focus | boom bap, lazy, push, half-time, rim shuffle, ride, bossa, shaker groove, half-time push |
| work | boom bap, push, rim shuffle, 16th hats, broken, ride, shaker groove, two-step, half-time push |
| energize | boom bap, push, four on the floor, 16th hats, broken |
| relax | lazy, half-time, rim shuffle, sparse, bossa, shaker groove, half-time push |
| sleep | (no drums) |

Melody density sets how many notes each bar of the track's hook has (about density × 13, at most 4: 1–2 in sleep, 3–4 in focus, 4 in work and energize). The hook is written once per track and then develops (PLAN2 C1, from its own random stream, so the rest of the music doesn't move): up to three variants, each one operator on one bar of the phrase (a diatonic sequence up or down, intervals widened by a step, an upper-neighbour grace before the longest note, displaced by an eighth, cut to its first half; in sleep half speed instead of the last two), realized over the same chords and dropped if it spans more than a ninth, leaps over a sixth or lands more than a fourth from the note it stands for. Each 4-bar pass plays one version: the hook as written on the first pass, every third or fourth pass, all through the B section (the harmony changes there) and the return; a variant otherwise, the ones that change the rhythm at most once in four passes. A keys-only intro reveals the hook on 60% of tracks, one note per two bars, strongest metric position first; a breakdown that carries the hook takes its notes away the same way. On 40% of tracks the return doubles the hook: a third or a sixth below on the lead, 0.15 softer, or an octave above on the counter-melody's instrument, 0.25 softer (only when the counter isn't playing). Without a counter-melody, calm moods more often pick a hook form with rests; a track with a counter-melody (the chance in the table) does so two times in three, and the counter's answers are written into those rests. Since PLAN2 C2, 40% of those tracks play a guide-tone line instead (from its own stream; the hook is written the same either way): on each chord its 3rd or 7th nearest the last note, held for the chord, soft (0.6), between C4 and E5, under the hook. A note is kept only if it is consonant with the hook on beats 1 and 3 (a 3rd, 6th, 5th or octave), stays below it, and makes no parallel fifth or octave; it enters on the first 8th where the hook doesn't start a note. If a chord has no tone that fits, the track keeps no second voice. While the guide tones play with the hook, the comping thins to shell voicings, so no more than two melodic voices are in front. On half the tracks, one bar in eight, the bass follows the hook's long notes a tenth below instead of its pattern.

Each track also picks an ensemble from the mood's instrument pools (`keys`, `leads`, `pads`, `basses` in `mood.rs`). The counter-melody comes from the lead pool but never repeats the lead instrument. Since PLAN2 V1 the pools are even (no doubled entries) and wide enough that, over 90 minutes, no keys, lead or counter instrument takes much more than a quarter of its role (`cargo xtask variety 90`); basses since B1 four to six:

| Mood | Keys | Lead / counter | Pad | Bass |
|---|---|---|---|---|
| focus | e-piano, vibraphone, organ, muted guitar, nylon, harp, wurlitzer | e-piano, nylon, vibraphone, flute, bells, harp, kalimba, marimba | warm, string, juno, tape strings, vowel | round, sub, pluck, finger, muted |
| work | e-piano, vibraphone, organ, muted guitar, nylon, wurlitzer | e-piano, nylon, vibraphone, flute, bells, harp, marimba, celesta | warm, string, juno, tape strings, tape flute | round, pluck, sub, finger, pick, ladder |
| energize | e-piano, organ, muted guitar, nylon, vibraphone | nylon, bells, vibraphone, flute, e-piano | warm, string, juno, tape strings | pluck, round, pick, ladder |
| relax | e-piano, vibraphone, nylon, harp | flute, vibraphone, nylon, e-piano, harp, kalimba, celesta | warm, string, juno, tape flute, vowel | sub, round, pluck, finger, muted |
| sleep | e-piano, vibraphone, harp, nylon | vibraphone, flute, harp, bells, e-piano, music box, celesta, kalimba | warm, string, vowel, tape flute | sub (synthesized) |

**No-repeat memory** (`Memory` in `engine.rs`, fixed-size rings): a draw that repeats a recent one is drawn again from the same stream (up to 8 times). It remembers the progression over 8 tracks, the hook's rhythm over 6, the groove over 4, the lead instrument and the key over 2, and the keys and counter instruments over 1, each holding at most half of the mood's pool so there is always something left to draw. The (progression, groove, lead) triple is kept for 30 tracks: if the redraws fail, the first lead in the pool that makes a new triple plays.

Tape hiss and room tone are rolled per track. A texture that was playing carries on into the next track 70% of the time; otherwise it plays with the chance below. Textures fade in and out over about 4 s, and the music is identical with or without them. Rain comes only as a passing shower (December 2026): in Focus (35% of tracks) and Sleep (40%), from just before the breakdown (or 30–60% into a track without one) for 30–60 s, at level 0.5–0.9, fading in and out over 8 s, on a random stream of its own; the other moods have no automatic rain. Rain sits around −42 dBFS (12 dB under its level before December 2026, so it stays in the background like the crackle), room tone around −40 and tape hiss around −44 at level 1, before the mood's `texture_db`, against music at about −14. Since M1 they are shaped like their sources (hiss rising into 2–4 kHz and rolled off above 7 kHz, rain 400 Hz–7 kHz, crackle rung through a 1–3 kHz resonance) and pass a low-pass at the track's master ceiling.

Listeners can override any texture with `Engine::set_texture` (0 = off, up to 1.5; automatic hiss and room tone pick 0.6–1.1, a shower 0.5–0.9), or hand it back to the mood. Work defaults to silence for automatic ambience and vinyl crackle. Its texture controls still play the selected ambience, and clearing those overrides fades it back to silence. The mood keeps rolling its choices on its own random stream underneath.

| Mood | Rain (a shower) | Tape hiss | Room tone |
|---|---|---|---|
| focus | 35% | 60% | 50% |
| work | Off | Off | Off |
| energize | Off | 40% | 20% |
| relax | Off | 50% | 60% |
| sleep | 40% | 30% | 70% |

Work gives the keys and bass a full loop without new lead attacks on
every other hook or return pass. Existing lead releases still ring.
Muted guitar can't hold a chord for a bar, so a track that uses it for keys always gets a rhythmic comping style.

Every track arranges its loop into sections (`song.rs`) on one of the form templates (`song::FORMS`, PLAN2 C3), never one of the last three tracks':

| Form | Sections | Moods |
|---|---|---|
| classic | intro · groove · hook · (B, 30%) · breakdown · return · outro | all |
| cold open | hook · groove · breakdown · return · outro: straight in, no intro | focus, work, energize |
| bridge | intro · groove · hook · a long filtered bridge over the pad (the master filter half closed, opening over its last bar) · return · outro: no breakdown | focus, work, relax, sleep |
| two breakdowns | intro · groove · hook · short breakdown · return · short breakdown with the other voice · return · outro | focus, work, energize |
| build | intro (keys) · keys and pad · + bass · + drums · hook, late · breakdown · return · outro: one layer per 8 bars | focus, energize, relax |
| A-B-A | intro · hook · B (the contrasting progression) · return · outro | all |
| beat tape | groove · hook · a one-bar outro: one loop, about half as long, a hard stop | focus, work, energize |

The intro is 4 bars (keys or the hook alone, filtered, fading in over the noise bed), the breakdown has no drums or bass, and the outro filters and fades out over 4 bars. Section devices: a breakdown may hold the tonic in the bass under its first half (a pedal, 40%), and a return may bring the drums back on the kick alone for its first bar (30%). Tracks last 130–170 s (a beat tape 60–100), shorter or longer by a loop at a time to fit the tempo; at slow tempos the classic form drops its B section and the build its middle stage first. The mood filters the layers: no drums in sleep, no pad in energize, and the pad stays on throughout sleep.

Work in replay version 2 extends these forms toward five minutes by adding
whole loops of groove and lead return before the original outro. Work in
version 1 keeps the original section lengths. See the [complete Work
captures](WORK-HOLDOUT4.md#long-work-form).

## Principles

- **No lyrics and no vocal chops in focus or work.** Research consistently finds that lyrics hurt reading and verbal tasks, while instrumental background music is roughly neutral.
- **Tempo drives arousal.** Faster tempo fits energize; slow tempo and long chords fit relax and sleep.
- **Brightness is a mood control.** A darker master low-pass is calmer.
- **Predictability is calming.** Sleep changes chords every 2 bars and has no transients. Energize changes sections more audibly.
- **Sleep must never surprise.** No drums, no sudden events, and gradual loudness changes. The sleep timer (`Command::SleepTimer`) fades the session out.

## Sleep's own music (PLAN2 C5)

The [version-4 Sleep audition](SLEEP4.md#opt-in-playback) plays
sixteen minutes of overlapping pad swells in free time. It keeps a
common-tone drone and gradually darkens and spaces out the entrances.

Sleep is not a slow beat track. The hook, counter-melody, comping and bass line give way to loops of unequal length, after Eno's *Music for Airports* (`MoodParams::loops`, from the loops stream; `Engine::roll_loops`).

- **Loop voices:** five to seven, each a phrase of one to four notes, two to six beats long and one to three beats apart. The notes come from one set per track: the key's pentatonic or its ninth chord, major or minor with the progression's scale, between C4 and A5 (lower notes would widen the plate's tail below 250 Hz).
- **Loop lengths:** each voice repeats on its own length, drawn from 17, 19, 23, 29, 31, 37 and 41 beats. No two lengths share a factor, so the whole does not repeat within a track.
- **Instruments and placement:** the voices take turns on the keys, lead and counter instruments. They sit evenly across ±0.6, at velocities 0.22–0.3, with low notes drawn toward the centre, and every note fades in over 50–400 ms.
- **Sections:** voices enter one by one through the intro, half of them drop out in a breakdown, and they leave through the outro.
- **Under the loops:** the pad keeps its slow chords (two bars each) with the long tail of M5. The bass is a synthesized sine sub an octave under the root, 35–60 Hz, held for the chord and faded in over 0.5 s.
- **Frozen pad (I2):** half the sleep tracks (and 35% of relax tracks, `MoodParams::freeze`) hold a frozen pad under the chords: the key's root and fifth, smeared into a still 4 s loop.

## Evidence (short)

- Souza & Barbosa (2023), *Journal of Cognition*, "Should We Turn off the Music?": lyrical music hurt memory and reading. Instrumental lo-fi hip hop neither hurt nor helped performance.
- Vasilev, Kirkby & Angele (2018, meta-analysis of 65 studies): background sound slightly hurts reading, and music with lyrics is very likely more distracting than instrumental music.
- Kämpfe et al. (2011, meta-analysis): little overall effect on performance. Tempo influences the pace of activity, and music helps mood.
- Woods et al. (2024), *Communications Biology*: music with rapid (~16 Hz) amplitude modulation increased attention-network activity, most clearly in people with higher ADHD-symptom scores. The study is industry-affiliated (Brain.fm), so treat it as experimental. It's planned as an optional "focus boost".

## Adding a mood

1. Add the variant to `Mood` and `Mood::ALL`, and add its `name()`.
2. Add a `MoodParams` entry, including its comping styles, counter-melody chance, instrument pools and texture chances.
3. Add a row to the table above, with your reasoning.
4. Render 3 seeds × 2 minutes and listen before opening a PR.

Sources for everything above: [REFERENCES.md](REFERENCES.md).
