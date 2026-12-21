# C5 Energize modal audition

The stock seed-1 passage at 0:48 puts the wiry pluck in the foreground.
Seed 17 at 0:38 has a clearer backbeat and serves as a stock control.
The 112 BPM study keeps a steady kick and snare under dry muted guitar.
The guitar groups eighth notes as 3+3+2 and the bass answers in the gaps
with D and A.

The first pair compares D Dorian and D Phrygian dominant over the same
pedal, bass answers, drum pattern and guitar rhythm. The second keeps
Dorian and lowers just the E in every fourth bar's isolated guitar
reply by 50 cents. In the Phrygian dominant version the E-flat reply
resolves to D. The backing has no chord thirds. The study keeps the
tuning choice in a monophonic reply and leaves shared notes in equal
temperament.

```sh
cargo xtask energize-study 1 listening/plan4/c5/study-1
cargo xtask energize-study 17 listening/plan4/c5/study-17
```

The command exports three matched WAVs and writes tempo, tuning offset,
loudness and true peak to the manifest. The blind clips cover 0:06–0:20,
including the first two riff returns. Listen for guitar and bass taking
turns, enough space for the backbeat, and a passing note that sounds
intentional against the pedal. The next comparison can carry the
preferred score into a longer form.

## Longer modal trial

The owner chose Astra's recommendation to carry Phrygian dominant
into the longer trial with equal-tempered Dorian as the control.

The 128-bar form runs about 4:34 at 112 BPM. The first four bars
introduce the bass and backbeat. Bars 33–48 thin the shaker and
leave alternate bars to the backing. In bars 65–80 the guitar plays
only the reply. The main riff returns at bar 81. A four-bar fade
leaves the bass and drums to close the form.

Both versions use the same structure, levels, riff timing, and softer
first attack on each high reply. The modes change only the pitches.
Check the repeated reply in stereo and listen through the backing
breaks for whether the groove holds.

```sh
cargo xtask energize-study 1 listening/plan4/c5/form-1 --long
cargo xtask energize-study 17 listening/plan4/c5/form-17 --long
```

## Opt-in playback

The owner reviewed and approved the longer modal trial. The playback
candidate carries the Phrygian dominant score forward. An explicit link
such as `#mood=energize&seed=17&v=6` selects the 4:34 form. It runs on
the conductor's 112 BPM clock with the standard replay and transport
controls. The first bar fades in and the last four bars fade out.

```sh
ENDLESS_LOFI_REPLAY_VERSION=6 cargo run --release -p endless-lofi-core --example render_wav -- energize 290 energize.wav 17
```
