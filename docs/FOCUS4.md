# C2 Focus audition

The current station's 75–85 BPM development excerpts include a rubbery
electric-bass attack and prominent vibraphone in the seed-1 hook.
The [movement study](MOVEMENT4.md) isolated a bass slide near 50.28 s.
The 112 BPM [production study](PRODUCTION4.md) explored a steady house
kick, short offbeat bass notes and two subdued chord colours. This
audition compares decisions inside that house score before generalizing it.

## Matched arrangements

All three 32-bar arrangements use the same quarter-note kick, soft
shaker, Dm9 and G13 colours, and a Wurli stab that opens gradually
across the arrangement. The static study mix applies no beat-synced
ducking. No new recordings are used.

| Arrangement | Bass gate after the offbeat | Hats |
|---|---:|---|
| Held bass | 0.62 beats, ending 64 ms into the next beat | Every offbeat |
| Short bass | 0.28 beats, ending 118 ms before the next beat | Every offbeat |
| Thin hats | Same as short bass | Every other hat omitted in bars 17–24 |

During the first 50 ms of each kick, the held dry bass measured 0.9 dB
below its own offbeat reference and the short bass measured 16.1 dB
below. The reference is the 50 ms window beginning one tenth of a beat
after each bass note starts. The 15.2 dB difference describes the dry
bass at the kick. It does not measure how much bass remains audible
through the full mix. The three full arrangements are matched to
−18 LUFS. The highest true peak is −6.3 dBTP.

```fish
set root /mnt/data/scratch/endless-lofi/plan4-c2
mkdir -p $root
cargo xtask focus-study $root/study
```

The study writes the WAVs and `study.json`. The local blind index is
`listening/plan4/c2/packet/review.md`. Start with the bass pair. The two
hat pairs cover the reduction and the return. The packet also includes
an identical control. Use the complete arrangements to judge whether
the slow movement is enough to hold attention at a comfortable volume.

GPT-6.3 Astra passed the study for owner audition. It tied the bass pair
and the identical control, and its preference on the hats changed between
the thinning and return excerpts. Both bass gates kept the kick legible
in the mix. It heard the four full short pairs in 24 kHz mono. Stereo and
the complete 32-bar arc remain outside the listening coverage.

```fish
mkdir -p listening/plan4/c2/packet
python3 tools/listening/blind_pair.py $root/study/held-bass.wav \
    $root/study/short-bass.wav listening/plan4/c2/packet/bass-replay \
    --start 378000 --frames 756000
```

## Stock controls and holdout

Use the [A0 Focus controls](LISTENING4.md#a0-baseline-set), including seed
1 at 0:48–0:58, as the existing station reference. The full native bank
recaptures of seeds 1, 23, 47 and 83 passed the traced-versus-standard
renderer check. The local baseline index is
`listening/plan4/c2/baseline.md`.

The holdout seeds were chosen before auditioning these seeds. Save these
for a later generative Focus comparison after selecting the house score:
1704262489, 2405330274, 2278821414, 3375431224, 2755480280, 2914687044,
2843077928, 4083994850, 3267749580 and 448088929.

The owner agreed with Astra's tie on bass and mixed verdict on hats.
The longer audition keeps the short bass to reduce low-end overlap
and uses steady hats. This carries forward the measured bass separation
while leaving the hat change as an alternate study.

## Six-span form

The offline `focus-form` fixture uses 192 bars, divided into six 32-bar
spans. The seed picks the tempo between 108 and 116 BPM, the transposition
of the chord pair, and the beat for the occasional octave reply. The
station brief calls for a stable quarter-note kick and quiet offbeat
percussion across the spans.

| Bars | Foreground movement |
|---|---|
| 1–32 | Establish the short offbeat bass and filtered chord pair |
| 33–64 | Add a soft octave reply once every eight bars |
| 65–96 | Open the Wurli cutoff gradually from 1.15 to 2 kHz |
| 97–128 | Remove the bass reply |
| 129–160 | Return the bass reply |
| 161–192 | Remove the reply and fade the mix over the final eight bars |

The steady control uses the same tempo, key, chord pair, bass gate,
percussion and ending. Its cutoff remains at 1.15 kHz and it keeps
the root bass throughout. All audio stays in the development tool.

```fish
set root /mnt/data/scratch/endless-lofi/plan4-c2/form
mkdir -p $root
cargo xtask focus-form 1704262489 $root/focus-1704262489
cargo xtask focus-form 1704262489 $root/steady-1704262489 --steady
```

The exported `form.json` records tempo, section boundaries, levels
and dry-bass overlap. The local index is
`listening/plan4/c2/long-form/review.md`. The shipped Focus generator
remains in its existing replay version while this study is in audition.

All ten frozen seeds produced complete tracks at −18 LUFS. They lasted
6:41–7:03 with a highest true peak of −6.6 dBTP. Dry bass at the kick was
15.6–16.5 dB below its offbeat reference. Nine mixes were distinct.
Seeds 2278821414 and 2843077928 drew the same tempo, key and reply beat
and produced identical audio.

GPT-6.3 Astra passed the study for owner audition and tied all four
pairs, including the identical control. The kick stayed clear at the
bass replies. The brighter Wurli figure was noticeable in both versions
in the second pair. It heard the complete short windows in 24 kHz mono.
The owner found the gradual changes sufficient over the whole track.
The ending fade and stereo presentation remain open for independent
review.

## Playback preparation

The approved Focus score now lives in the dependency-free core under
the listening feature. It supplies the existing audition with its
tempo, transposition, chord notes, short bass gate, octave replies and
cutoff movement. The score uses musical time so the engine can schedule
the same plan at the device rate. The shipped renderer still uses the
existing Focus generator. The next playback candidate needs a new
replay version and an engine-scheduled render. Existing Focus links
and tapes keep their arrangement. New Work seeds still need the
version-2 Work form when the new replay version becomes current.
Compare the engine render with both the approved form and the stock
Focus station before selecting a default.

## Playback candidate

Replay version 3 selects the six-span plan in the regular Focus player.
The conductor schedules the short offbeat ladder bass, Wurli stabs,
Juno pad and quiet four-on-the-floor kit at the device rate. The
study's light plate and eight-bar fade carry forward with the player's
limiter, transport and manual ambience. A one-bar entrance fade softens
the return of the kick between tracks. The candidate uses the
synthesized voices, so instrument downloads leave its mix stable.

An explicit Focus link such as
`#mood=focus&seed=1704262489&v=3` selects the six-span form on a player
built with [#188](https://github.com/ImanolGo/endless-lofi/pull/188).
Existing links and tapes keep their arrangements.
Version 3 also carries forward the Work reprise from version 2. Version
2 remains the default. The owner approved the opt-in form on
20 December 2026. See the [listening and audit record](LOG4.md#20-december-2026--c2-focus-opt-in-playback).

```fish
set root /mnt/data/scratch/endless-lofi/plan4-c2/runtime
mkdir -p $root
env ENDLESS_LOFI_REPLAY_VERSION=3 cargo run --release --example render_wav -- focus 440 $root/focus-1704262489.wav 1704262489
cargo xtask audit 600 1 3
```

## Natural join audition

The default candidate review found the six-span form's natural track joins
could sound like playback stopping and restarting. The offline join study
keeps the existing quarter-note kick at 24% of its normal mix level
near the end of the fade and at the start of the next Focus track. The
ordinary entrance takes over as it rises. Chords, bass and the rest of the
kit follow the existing fade. The opt-in controls use the existing mix.

Build with
`cargo build --release -p endless-lofi-core --example render_wav --features listening`.
For each row, use replay version 7 with and without
`ENDLESS_LOFI_FOCUS_JOIN_STUDY=1` in
`target/release/examples/render_wav focus SECONDS OUT.wav SEED`.
Compare the 39-second window starting 15 seconds before the listed join at
the renderer's playback level.

| Seed | Render length | First natural join |
| --- | ---: | --- |
| 2 | 424 seconds | 6:40 |
| 3 | 435 seconds | 6:51 |

The study matched the previous Focus playback byte for byte up to
12 seconds before each join and from four seconds after each join. In the six seconds around the two
joins, the longest span below −45 dBFS went from 460 and 500 ms to zero
using 20 ms RMS windows. True peaks held at −5.5 and −5.6 dBTP.

Astra preferred the kick-floor version on both seeds with moderate
confidence. The exposed hits were soft and kept time through the gap.
The return of the full mix at roughly 0:16–0:18 in the clips was still
noticeable. Astra recommended carrying this level forward. It heard all
four 39-second clips in overlapping mono windows and replayed the joins
with stereo input. Stereo perception and long-session fatigue remain open.

## Opt-in handoff playback

The owner chose Astra's preferred handoff for a playback candidate.
Version 9 carries version 7 forward and adds the quiet kick floor at
natural Focus joins. To audition, open `#mood=focus&seed=2&v=9` and let
the track finish at 6:40. Seed 3 joins at 6:51. For the original fade,
play the same seed with `v=7`. The two sides use the same arrangement
and track length. The default version remains 2.

Both version-9 join renders match the offline audition byte for byte.
All five 180-second steady controls match version 7. Astra preferred the
handoff on both seeds and tied all five steady controls, using short mono
windows. The 600-second seed-1 audit moved only the Focus level standard
deviation, from 1.7 to 1.4 dB. The Focus crest remains 11.0 dB. The
default's separate crest and sustained listening decisions remain open.

The owner listened and approved opt-in playback in [#213](https://github.com/ImanolGo/endless-lofi/pull/213).
