# PLAN4 score and sound trace

A2 compares the final half-bar chords with the notes that actually make sound. A voice can ring past its gate or cross a chord change even when its attack was a chord tone. The trace measures these overlaps on the dry voice output and keeps the source recording and the scheduled performance beside them.

```fish
mkdir -p listening/plan4/a2
cargo xtask fixture work 1 listening/plan4/a2/work-1-late --bar 17 --score
python3 tools/listening/score.py listening/plan4/a2/work-1-late/score.json --top 5
cargo xtask score-join listening/plan4/a2/work-join
```

Use a new fixture directory for each replay. To regenerate the original excerpts, use the bar and seed table in [LISTENING4.md](LISTENING4.md) and add `--score`.

## Read a trace

- `score.json` includes the lead-in from frame zero. `clip_first_frame` and `clip_end_frame` mark the WAV window. Chords contain the actual pitch classes, including substitutions and one-half-bar events. `grid_frame` is the conductor's scheduling point. `frame` is the same boundary shifted by the nominal 30 ms performance lookahead. Played offsets can fall on either side. The bar and half start at 1. `loop_bar` distinguishes a repeat inside a section from a section reset.
- Each pitched note has its scheduled frame, bus, MIDI note, post-performance velocity, delay, and gate. For a sampled note the trace records the instrument, selected zone and buffer, root, source key and transposition before pitch modulation. The zone number refers to the same instrument-local row as the [pitch bench](PITCH4.md).
- Activity spans report the first and last samples over −60 dBFS and their count and peak after voice panning. A span is split at the nominal half-bar boundary. Held and release spans are recorded separately. Delays, track switches, voice stealing and short recordings can shorten a span. The algebra of the note's scheduled frame and gate alone cannot determine its audible length.
- The ranker screens carryover into another chord, bass notes outside the chord, close notes in the low register, doubled thirds and semitone classes involving a melody part. Priority weights duration, the weaker peak in a pair and the lower register. Quiet gaps can occur within the reported bounds. The estimated overlap is an upper bound and the analysis uses nominal MIDI pitch classes. A `same_part_followup` is the next audible attack on that bus and can come from another voice. A suspension with a clear stepwise destination can be intentional.

The file `01-bass-keys.wav` gives the dry rhythm section without drums. `02-add-melody.wav` adds lead and counter-melody. `03-add-pad-and-returns.wav` adds the dry pad and the tapped pad tail, plate and echo at their original insertion levels. All three share one static gain. Use `mix.wav` to hear the actual output with bus and master processing. The null in `fixture.json` compares the traced mix and note hash against the regular renderer through the closing frame.

## Work loop-join comparison

The Work seed-1 hook wraps from B♭13 at bar 16 to Fm9 at bar 17. The last ostinato D4 reaches the bar in release at about 43.666 s, with roughly 1.29 s above the dry trace floor in the first half-bar. It repeats at about 54.575 s. D4 is a third of the outgoing chord. The note's nominal class is outside the incoming Fm9, and the incoming lead plays E♭5.

`score-join` makes three short, controlled re-performances at 88 BPM. The local-voicing control strikes D4 before the join, the common-tone version plays C4 at the same onset and gate, and the stepwise version answers D4 with E♭4 one 16th into Fm9. The backing is identical across renders. The stepwise version deliberately adds an attack. A unit test confirms that the current melody snapping rule can similarly leave a locally valid note sounding into the next half-bar. These clips isolate the pitch decision with simple backing. Use the original staged fixture to judge how much it matters in the track.
