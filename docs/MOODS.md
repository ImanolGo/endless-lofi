# Moods

These are design heuristics, not clinical claims. Source of truth in code: `crates/endless-lofi-core/src/mood.rs`.

| Mood | Tempo (BPM) | Swing | Master LPF | Drums | Melody density | Chord rate | Pad | Progressions | Comping | Counter-melody | Solo |
|---|---|---|---|---|---|---|---|---|---|---|---|
| focus | 70–85 | 0.55–0.60 | 6.5–9 kHz | yes | low (0.30) | 1 bar | light | ii-V-I-vi, I-vi-ii-V, IV-iii-ii-I, IV-ivm-iii-vi, dorian vamp | held, charleston, broken, half notes, quarter arp | 50% of tracks | 30% of tracks |
| work | 80–92 | 0.54–0.60 | 8–11 kHz | yes | medium (0.45) | 1 bar | very light | major-key family | charleston, push, broken, 8th arp, off-beat stabs | 60% | 35% |
| energize | 90–106 | 0.52–0.57 | 10–14 kHz | busier hats | higher (0.55) | 1 bar | none | brighter + i-bVII-bVI-V | charleston, push, 8th arp, off-beat stabs | 70% | 50% |
| relax | 65–78 | 0.57–0.62 | 5–7.5 kHz | sparse | low (0.22) | 1 bar | strong | lush major, dorian, lydian | held, broken, half notes, quarter arp | 60% | 30% |
| sleep | 55–65 | 0.50–0.55 | 3–4.5 kHz | none | very low (0.10) | 2 bars | full, always on | dorian vamp, lydian float | held, half notes, quarter arp | 40% | never |

Melody density sets how many notes the track's motif has (about density × 13 per bar: 1–2 in sleep, 6–7 in energize). On its own the lead rests in some bars more often in calm moods; with a counter-melody playing, two thirds of phrases use a form with rests, so the counter can answer. A solo takes over section B or the last section: the counter steps aside and the lead plays for 8 bars.

Each track also picks an ensemble from the mood's instrument pools (`keys`, `leads`, `pads`, `basses` in `mood.rs`). The counter-melody comes from the lead pool but never repeats the lead instrument:

| Mood | Keys | Lead / counter | Pad | Bass |
|---|---|---|---|---|
| focus | e-piano (×2), vibraphone, organ, muted guitar | e-piano, nylon, vibraphone, flute, bells, harp | warm, string | round, sub, pluck |
| work | e-piano, vibraphone, organ, muted guitar | e-piano, nylon, vibraphone, flute, bells, harp | warm, string | round, pluck, sub |
| energize | e-piano, organ, muted guitar | nylon, bells, vibraphone, flute, e-piano | (none) | pluck, round |
| relax | e-piano (×2), vibraphone | flute, vibraphone, nylon, e-piano, harp | warm, string | sub, round |
| sleep | e-piano, vibraphone | vibraphone, flute, harp (no bells) | warm, string | sub |

Background textures are rolled per track. A texture that was playing carries on into the next track 70% of the time; otherwise it plays with the chance below. Textures fade in and out over about 4 s, and the music is identical with or without them. Rain sits around −30 dBFS, room tone around −40 and tape hiss around −44, against music at about −14.

| Mood | Rain | Tape hiss | Room tone |
|---|---|---|---|
| focus | 35% | 60% | 50% |
| work | 20% | 50% | 40% |
| energize | 10% | 40% | 20% |
| relax | 60% | 50% | 60% |
| sleep | 70% | 30% | 70% |

Muted guitar can't hold a chord for a bar, so a track that uses it for keys always gets a rhythmic comping style.

Every track also picks an arrangement template (`arrange.rs`) that decides which layers play in each 4-bar phrase. The mood filters it: no drums in sleep, no pad in energize, and the pad stays on throughout sleep.

## Principles

- **No lyrics and no vocal chops in focus or work.** Research consistently finds that lyrics hurt reading and verbal tasks, while instrumental background music is roughly neutral.
- **Tempo drives arousal.** Faster tempo fits energize; slow tempo and long chords fit relax and sleep.
- **Brightness is a mood control.** A darker master low-pass is calmer.
- **Predictability is calming.** Sleep changes chords every 2 bars and has no transients. Energize changes sections more audibly.
- **Sleep must never surprise.** No drums, no sudden events, and gradual loudness changes. A timer fades the session out (Phase 1).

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
