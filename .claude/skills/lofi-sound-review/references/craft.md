# What makes lo-fi convincing

Notes on the genre for this engine, and a map from what a listener says to where to look. They are starting points [I]: the owner's ears and the measurements decide.

## The genre in six lines

1. **The loop is the song.** A 4- or 8-bar loop that comes back unchanged is the point, not a weakness. Listeners leave it on for hours because nothing demands attention.
2. **Change by subtraction, on boundaries.** Take a layer out and bring it back (drums out for a breakdown, the hook out for four bars), move a filter, add a fill on the bar before a section. Change at 4 or 8 bars, never mid-phrase.
3. **Groove over notes.** Timing and velocity carry the feel: swung hats, a laid-back snare, a hook that sits behind the beat, accents and ghost notes from the drummer's template. Quantized, equal-velocity notes sound like MIDI even with great sounds.
4. **Worn, not broken.** Saturation, a dark ceiling, wow, crackle and hiss make it feel recorded. Too much makes it seasick, fizzy or noisy. The music should still be clear on a phone speaker.
5. **Warm low end, dark keys, present drums.** The bass is felt on headphones and still heard on small speakers (its harmonics). The keys sit dark and soft. The drums are present but rounded, never clicky.
6. **Variety between tracks, calm within them.** Key, tempo, kit and instruments change when the track changes. Within a track, the listener should be able to nod along to a whole section.

## Listener words to causes

Use this table to turn a listening comment into a diagnosis. Check the metric first, then switch the suspect off (`switches.md`) and listen to the difference.

| They say | Likely causes | Metric to check first | Where to look |
|---|---|---|---|
| **thin, empty** | Too few layers playing; no low-mid body; the pad missing; one simple melody | 125–500 Hz octaves, drums/music | `arrange.rs` layers per phrase, comping style, pad level, voicings |
| **MIDI-ish, stiff, robotic** | Equal velocities; grid timing; the same timbre on every note; a General MIDI–like synth voice | flux (low), env p95/p50 | Groove templates and humanize (PLAN2 P1), velocity → brightness, per-note detune and brightness drift, the instrument itself (A/B against a sampled one) |
| **restless, busy, never settles** | Too many section changes; tempo drift; too many fills or chops; key or tempo changes too often | loop corr per track (low), level std (high) | `cargo xtask loopcost`, form templates, `MoodParams::track_length`, fills, the session shape (V2) |
| **boring, static, flat** | The loop never changes; no breakdowns; nothing moves in the bar | loop corr (very high), flux (low), level std (low) | Form templates, layers in and out, filter moves, percussion in B sections |
| **harsh, piercing, tiring** | A build-up at 2–5 kHz; bright hats; snare crack; aliasing | 4 kHz octave (high), roll-off | Per-instrument low-passes (`Inst::tone_range`), hat level and tone, the master ceiling |
| **muddy, boomy, boxy** | Low voicings (intervals too close below C3); reverb lows; too much at 250–500 Hz | 250 and 500 Hz octaves, side/mid < 200 Hz | Voicing rules (no muddy low intervals), reverb send band-limits, bass and pad overlap |
| **dull, muffled** (not sleep) | The ceiling too low; too much tape; the keys' low-pass too dark | 8 kHz octave (very low), centroid (low) | `MoodParams::tone`, tape age and inner groove, the master low-pass |
| **fizzy, gritty, digital** | Aliasing from a partial above Nyquist; linear interpolation in a moving delay; bit-crush on the wrong bus | 16 kHz octave (high) | The pickup's tink above C7 (SOUND.md "Oversampling"), `fx::hermite` reads, `Crunch` only on drums |
| **seasick, wobbly, out of tune** | Wow too deep or too fast; detune drift too wide; a sample zone off pitch | none: listen to long notes | Wow and flutter depth by tape age, `set_detune` ranges, sampled zones' `tune` |
| **pumping, breathing** | Sidechain too deep; glue release too slow | pump (high) | `MoodParams::duck_db`, glue release |
| **drums buried / drums too loud** | Drum bus level; crush or clip; the kit's trim | drums/music, crest, env p95/p50 | Drum bus gain, `SAMPLED_KICK_TRIM_DB`, drum crush, kit choice |
| **too wide, phasey / too mono** | Chorus or doubling too strong / no width on any track | side/mid, L/R corr | Chorus mix, tremolo share, doubling, the narrow-track share |
| **noisy, hissy, crackly** | The noise bed too loud for the mood; bloom too strong | noise floor (low), 8 kHz octave | `MoodParams::texture_db`, bloom, crackle layers |
| **jumps in volume** between tracks or moods | `level_db` off for a mood; one kit or instrument much louder | LUFS per track | Recalibrate over seeds 1–6; level-matching on sample load |
| **cheap, toy-like** (an instrument) | A synth voice with a static spectrum; too few partials; no attack noise | none: A/B | Compare with the sampled alternative (`ENDLESS_LOFI_KEYS`), or the model's excitation and body (SOUND.md) |

## What not to do

- Don't fix a mix complaint by changing composition, or a composition complaint by changing the mix. Diagnose first.
- Don't add randomness to make something "more human". Use the structured sources the engine already has (drummer templates, 1/f drift shared across instruments, phrase shapes) and keep them small.
- Don't chase a band at the cost of the sound. Report it instead.
- Don't treat music theory rules as laws. Parallel fifths, a static chord or a clash can be the sound. Judge by ear, and say why in the PR.
