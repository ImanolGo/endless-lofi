# Lead flute repair proposal

17 December 2026 · baseline `eda23fc`

**Start with the articulation.** Prototype a dependency-free lead patch that
gives phrase starts, connected notes and releases different shapes. Compare it
at matched loudness with the current flute and an acoustic sample prototype on
the same two hooks. The current lead already gives Relax space over the beat.
The recurring puff and uniform held notes are the strongest audible targets.
Keep the tape flute pad in its own comparison.

## Listening evidence

This session's audio tool omitted the WAV audio. GPT-6.3 Astra listened to
the rendered and recorded clips in 24 kHz mono. It knew the clip identities.
These are short diagnostic excerpts. They can support observations about
attacks, tone and note connections.

| Excerpt | Astra's listening notes |
|---|---|
| Dry lead flute, 0–4 s | An airy puff surrounds a rounded, whistle-like core. As the notes climb, the same onset and regular quiver recur. The held high note at about 2–3 s stays quite uniform. |
| Relax, seed 3, track 1 bars 5–8 | The flute gives the beat room. The held calls around clip 2.2 and 8.9 s have nearly the same bright tone. The 6–8 s turn sounds like a fresh puff on each note. The sax substitute has more body, and Astra slightly preferred the flute's lightness for Relax. |
| Work, seed 21, track 1 bars 5–8 | The opening 0–3.5 s reads as separate calls. The lower answer around 6–7.9 s has an exposed overlap as one pitch gives way to the next. The gap after it leaves room for the bass and drums. |
| VSCO-2 CE sustained and short recordings | The sustain has a small textured onset, then fills out and changes colour before an airy end. The short note has a more pronounced tongue sound and a quick release. The recordings demonstrate articulation on one pitch. |
| Dry tape flute, 4–7 s | The chord swells softly and blends. Its sustained movement serves a different role from the exposed lead. |

Astra heard regular movement and a stable pitch centre in these excerpts.
Relax spans MIDI 76–83 across 14 lead events in the four-bar hook. Three
gates are shorter than 250 ms and eight are at least 650 ms. Work spans
67–82 across six events, giving a second register and a sparse arrangement.
Keep both in the audition.

For a quick in-context listen, use the level-matched
`listening/plan4/flute-review/relax-3-aligned/review/` pair. It spans
13.71–25.71 s of the same Relax seed with the regular sample bank. One arm
omits the tenor sax so the synthesized flute plays the lead. The key stays
outside the review folder. The drums-only fixtures supply the isolated flute
and actual score trace. Their backing differs because the melodic bank is
absent.

## What the engine is doing

- **Tone.** The oscillator uses fixed relative harmonics of 1, 0.20 and
  0.08. The engine already varies brightness through a velocity-sensitive
  voice low-pass that closes during the note, plus the part filter. The
  oscillator itself has no equivalent of changing breath pressure.
- **Air.** The 3 kHz low-pass noise decays after the attack to 40% of its
  initial noise-envelope factor. At the nominal breath setting,
  the steady multiplier on the filtered noise is 0.128 before the shared
  amplitude envelope. The 40% figure describes the noise envelope.
- **Vibrato.** The oscillator's 5 Hz preset bends pitch by about ±7 cents
  at full depth. It starts to fade in at 250 ms and reaches full depth at
  650 ms. Rate, depth and breath level vary per track. Each note starts
  the same schedule within that track. This effect modulates pitch.
- **Envelope.** The patch uses a shared 60 ms amplitude ramp and an
  exponential release with a 150 ms time constant. Three time constants
  take about 450 ms and attenuate the release by 26 dB. The breath and tone
  share that envelope. The patch itself uses the same onset whether a note
  begins a phrase or follows another note.
- **Tape pad and sax.** `Inst::TapeFlute` is a separate tape-style pad
  with independently seeded slow wow for each held note. A shared-versus-
  independent-wobble chord test belongs with the A3 movement controls.
  The tenor sax is a sampled stand-in for some `Inst::Flute` assignments.
  Check the actual instrument and bank in every fixture before attributing
  a sound to the synth.

## Proposed first comparison

1. **Make a small articulation prototype.** Give an isolated onset a
   brief coloured air transient and let the pitched core grow into it.
   Use reduced air and a shorter onset for connected notes. Let the tone
   and air taper at the end of a phrase. Link harmonic balance and noise
   colour to one pressure envelope driven by register and velocity.
   Keep the first render focused on articulation. If a long note still
   feels static after that comparison, test shallow amplitude and colour
   movement with a little pitch movement as a separate switch.
2. **Use sampled flute as the acoustic challenger.** Start with a sparse
   mono bank of soft non-vibrato sustains in the demonstrated hook range.
   Add a short articulation in the offline test if it helps the repeated
   turn. Listen across adjacent roots, and through quiet attacks, held
   notes and releases. Reuse the current sampler where the chosen take
   fits. The primary source is VSCO-2 CE by Versilian Studios, recorded
   by Sam Gossner and Simon Dalzell and edited by Elan Hickler. The
   originals reviewed locally are at revision `4403009`. The library is
   CC0. [Source and credits](https://github.com/sgossner/VSCO-2-CE/tree/440300901dfe9275fd84e0b7763af1f8443ae62e) · [Pinned license](https://github.com/sgossner/VSCO-2-CE/blob/440300901dfe9275fd84e0b7763af1f8443ae62e/LICENSE)
3. **Map and price the bank before adopting it.** Use the published SFZ
   pitch centres and verify the decoded notes at playback. The files named
   `A4` and `A5` here map to MIDI 81 and 93. The reviewed sustains show
   fundamentals near 880 and 1760 Hz. Check tuning and velocity seams before
   trimming tails or adding loop points. Measure the actual gzip download
   with `cargo xtask budgets --check` against the 11 MB listener limit.
   The 10.58 MB result in PLAN3 is historical. Record the pinned originals,
   processing, author and license in ASSETS and CREDITS if the bank ships.
   [Pinned SFZ mapping](https://github.com/sgossner/VSCO-2-CE/blob/6dd651d55dde97fd4028699be9d4481f26917891/FluteSusNV.sfz)

Compare each candidate against the current synth in both the solo and the
full mix. Keep the note events, levels of the backing parts, and mix chain
fixed. Listen for one breath across the Relax turn and a clean handoff in
the Work answer. Judge the tail on a longer repeat if a short pair wins.
For a release change, retain a deterministic fallback for unloaded samples
and use the repository's full sound review with owner approval.

If the candidates still sound artificial, a temporary pool remap to an
existing lead is the smallest mitigation. Verify that it preserves composed
notes and other seeded draws. A Rust jet-waveguide prototype is an option if
the articulation patch and compact samples both miss the target. It earns a
separate test of stable pitch, register transitions and rendering cost.
[Cook and Scavone on real-time woodwind models](https://caml.music.mcgill.ca/lib/exe/fetch.php?media=publications:isma98_rtmodels.pdf) · [STK flute reference](https://github.com/thestk/stk/blob/master/src/Flute.cpp)

## Reproduce the baseline

```fish
cargo run --release --example instruments -- listening/plan4/flute-review/dry flute 'tape flute'
cargo xtask fixture relax 3 listening/plan4/flute-review/relax-3-flute --bar 5 --bars 4 --bank drums --score
cargo xtask fixture work 21 listening/plan4/flute-review/work-21-flute --bar 5 --bars 4 --bank drums --score
cargo run --release --example render_wav -- relax 32 listening/plan4/flute-review/relax-3-stock.wav 3
env 'ENDLESS_LOFI_DROP=tenor sax' cargo run --release --example render_wav -- relax 32 listening/plan4/flute-review/relax-3-no-sax.wav 3
python tools/listening/blind_pair.py listening/plan4/flute-review/relax-3-stock.wav listening/plan4/flute-review/relax-3-no-sax.wav listening/plan4/flute-review/relax-3-aligned --start 604800 --frames 529200
```

Use new output paths for another run. The downloaded VSCO source notes are
local under `training/plan4-vsco-flute/`.

## A4 comparison fixture

`cargo xtask flute-study FIXTURE SAMPLES OUT` replays the lead events from the
fixture trace. All three takes use its MIDI pitches, velocities, onset frames
and gates. The current take uses the fixed `Inst::Flute` preset. The prototype
gives a fresh phrase a brief coloured breath before the tone arrives. A note
starting within 100 ms of the previous gate's end gets a quicker onset with
less breath. Pressure derived from register, velocity and the note envelope
moves the harmonic balance. The prototype retains the nominal pitch vibrato
for this articulation comparison.

The sampled take uses the five soft non-vibrato VSCO sustains named below and
the core's existing sampled voice. The tool averages the stereo source to
mono and retains 10 ms before the detected onset where available. Root levels
are matched from the sustain and the voice uses the original captured gate.
This round auditions the five sustain roots before testing a short
articulation bank. An FFT check on a 0.6 s window starting at 0.25 s measured
all five fundamentals within one cent of the published SFZ pitch centres.

| Source filename suffix | MIDI root |
|---|---:|
| `A3_v1_1.wav` | 69 |
| `C4_v1_1.wav` | 72 |
| `E4_v1_1.wav` | 76 |
| `A4_v1_1.wav` | 81 |
| `C5_v1_1.wav` | 84 |

Fetch these files with prefix `LDFlute_susNV_` from the pinned
`Woodwinds/Flute/susNV` directory. The report hashes the source WAVs and the
fixture score. [Pinned sources](https://github.com/sgossner/VSCO-2-CE/tree/440300901dfe9275fd84e0b7763af1f8443ae62e/Woodwinds/Flute/susNV)

```fish
mkdir -p listening/plan4/a4
cargo xtask flute-study listening/plan4/flute-review/relax-3-flute training/plan4-vsco-flute listening/plan4/a4/relax
cargo xtask flute-study listening/plan4/flute-review/work-21-flute training/plan4-vsco-flute listening/plan4/a4/work
```

The same five dry backing buses play at their captured levels before the
final mix gain. Match each candidate lead to the captured lead level before
mixing, then match the full mix and solo groups independently. The six WAVs
per mood and `flute-study.json` are written locally. Both stations use dry
backing for this diagnostic. Use the normal stock chain in a subsequent
release comparison. The blind packet is at `listening/plan4/a4/review.md`.

An independent run reproduced all twelve WAVs and both manifests byte for
byte. The Work mixes and both solo groups measured −18.00 LUFS. The Relax
mixes shared −19.45 LUFS to keep true peaks below −1 dBTP. The anonymous
copies in all thirteen pairs matched within 0.01 LU and peaked at or
below −1.10 dBTP. The control WAVs match byte for byte, as do the
60-second seed 1 normal playback renders for all five stations.

### A4 listening result

GPT-6.3 Astra gave the offline fixture a **PASS** after listening to all 26
sides in full through overlapping mono 24 kHz excerpts. The candidate was
`41d2ee8` against `eda23fc`. It preferred the sampled flute in all eight
comparisons that included it, and the articulated synth in three of its
four comparisons with the current flute. The identical control was a tie.
The owner's choice and the production review remain open.

| Pair | Relax | Work |
|---|---|---|
| 01, current and articulated in the mix | Current, slight | Articulated |
| 02, current and sampled in the mix | Sampled, slight | Sampled |
| 03, articulated and sampled in the mix | Sampled | Sampled, slight |
| 04, current and articulated solo | Articulated | Articulated |
| 05, current and sampled solo | Sampled | Sampled |
| 06, articulated and sampled solo | Sampled | Sampled, slight |

The sampled flute connected the Relax turn at 6–8 s and added motion to
the Work reply at 6–7.9 s while leaving the bass and snare distinct. Astra
still heard a glassy chirp around 0.6, 2.2 and 8.9 s in the Relax solo.
The B5 attacks at 0.481, 2.170 and 8.844 s use the same MIDI 84 recording
shifted down a semitone. Its first stored sample is nonzero after the
onset trim. At the audition's level, that introduces a one-sample step at
about −58 to −55 dBFS on those attacks. An isolated B5 probe compared that
trigger with a 3 ms fade and a raw handle starting 30 ms earlier. The
fade eliminated the measured step. Astra tied both pairs and heard the
glassy edge in every arm, including the raw handle. This points to the
recorded attack. Compare an alternate soft B5 take at matched level,
first solo and then at the 8.9 s Relax entrance. Stereo presentation and
long-session fatigue require separate listening.

## Production-mix comparison

The additional B5 audition used the VSCO C5-file v2 sustain at the same
MIDI 84 root. The two takes measured 1046.45 Hz in the sustain window.
At matched level Astra preferred the alternate in solo and slightly
preferred it with backing around the 8.84 and 9.04 s entrances. Carry that
take into the full production mix. [Alternate take](https://github.com/sgossner/VSCO-2-CE/blob/440300901dfe9275fd84e0b7763af1f8443ae62e/Woodwinds/Flute/susNV/LDFlute_susNV_C5_v2_1.wav)

```fish
mkdir -p listening/plan4/a4-production
cargo xtask flute-production listening/plan4/flute-review/relax-3-flute training/plan4-vsco-flute listening/plan4/a4-production/relax
cargo xtask flute-production listening/plan4/flute-review/work-21-flute training/plan4-vsco-flute listening/plan4/a4-production/work
```

The command warms up the regular engine from track start and plays an
eight-bar comparison. Each arm uses the normal production path and
complete backing bank. The lead is the instrument selected with the
sax recording omitted, the shipping tenor sax replacement, or the
prototype concert flute in the sax audition slot. The two prototype
arms play the same preparation directly from PCM or through the asset
codec. A separate packed arm trims its lead by 2.3 dB before the mix to
match the synth's measured dry lead level. All five play the same note events,
including timing and velocity.
It lists the actual sample roots used and matches finished mix loudness.

The local five-root bank uses mono 22.05 kHz samples, retained for up to
3.2 s, with a 3 ms input fade and a 120 ms fade at the end of the buffer.
The loader uses the normal engine sampler, tuning, and level calibration.
The report gives the encoded and gzipped bank sizes. The downloaded
source audio and the prototype bank stay in the local test folders.

All six mixes measured −18.00 LUFS and peaked at or below −4.52 dBTP.
Relax played 30 lead events and Work played 12. The complete note traces
matched across all three versions per station. The prototype bank is
142,996 bytes encoded and 133,754 bytes gzipped. The current stock site
measured 10.58 MB gzipped per listener and passed `cargo xtask budgets
--check`. Adding the prototype as a separate after-start download would
put that estimate at about 10.71 MB against the 11 MB limit. A release
build would still need its own packaging and platform checks.

The first listening packet is at `listening/plan4/a4-production/review.md`.
All seven anonymous pairs matched to the 0.01 LU meter precision, and the
control files are byte-identical. Normal 60 s seed-1 playback reproduced
byte for byte for all five stations.

### Full-mix listening result

GPT-6.3 Astra heard both sides of all seven pairs end to end through
24 kHz mono excerpts. The offline fixture at `2f4319b` against
`c3e0ec2` received a **PASS**. The first six mixes compare the synth, sax
and packed prototype.

| Pair | Relax | Work |
|---|---|---|
| 01, synth and sample | Synth, slight | Synth, slight |
| 02, stock sax and sample | Stock sax | Sampled flute |
| 03, synth and stock sax | Stock sax | Synth |
| Identical Relax control | Tie | |

Both synth-over-sample preferences were low confidence. Relax's glassier
sample edge became noticeable through the hold around 19.8–22 s. The sax
left more space for the taps. In Work the sampled flute separated from
the bass reply around 6.7–8 s, and the synth sat back a little on the
upper turn. The dry-backing trial favoured the sample more consistently.
Keep the current lead policy for these two stations while the production
comparison is open. Stereo balance and extended listening remain open.

The packed and uncompressed sample mixes had dry lead levels within 0.002 LU
of each other. Their mix differences sat 52.6 dB below PCM in Relax and
57.7 dB below PCM in Work. Astra tied both codec pairs and heard the same
glassiness on both sides. The packed lead before trim was about 2.3 LU
louder than the synth in both stations. Finished mix matching alone left
that balance difference in place.

The 2.3 dB trim matched the synth's dry lead within 0.02 LU in both hooks.
Astra tied the two sampled lead levels. In both comparisons of the synth
against the lead-matched sample, Astra slightly preferred the synth,
with low confidence in Relax and low to medium confidence in Work. It
heard a rounder line in Relax at 20.5–25 s and smoother Work turns at
13.5–15.5 and 18.5–20 s. The sample still had a slightly glassy edge.
The level comparison is at `listening/plan4/a4-production-level/review.md`.

All ten mixes, both banks and both manifests reproduced byte for byte.
The original six mix WAVs reproduced after adding the codec and level
controls. All 13 blind pairs matched within 0.01 LU and peaked at or
below −4.43 dBTP. The next A4 comparison takes the Rust articulation
prototype through this production path with the same backing and
matched lead levels.

### Rust articulation through the full mix

```fish
mkdir -p listening/plan4/a4-native
cargo xtask flute-articulation listening/plan4/flute-review/relax-3-flute listening/plan4/a4-native/relax
cargo xtask flute-articulation listening/plan4/flute-review/work-21-flute listening/plan4/a4-native/work
```

The audition uses the original Rust articulation from the dry study in
the engine's lead voice, with the track's existing vibrato rate and depth.
The listening-only switch acts on synthesized lead flutes. Other
instruments, note timing, pitch, velocity, gates, backing and mix
follow the same engine path. The phrase state uses the scheduled gates
and resets on the next track. The report counts fresh and connected
attacks to verify which notes used the prototype.

The baseline and the articulated voice run from the same track start
through the same eight bars. The fixture measures the isolated dry lead,
re-renders the prototype with a fixed gain to match the synth, and
then matches the finished stereo mixes. It checks the complete
note-event trace and requires the lead levels to agree within 0.02 LU.
The acoustic samples are unnecessary for this comparison.

| Hook | Fresh attacks | Connected attacks | Prototype lead correction |
|---|---:|---:|---:|
| Relax seed 3 | 12 | 18 | −0.129 dB |
| Work seed 21 | 8 | 4 | −0.111 dB |

The complete 91-event Relax and 159-event Work score traces matched. All
four mixes measured −18.00 LUFS and peaked below −4.92 dBTP. Both leads
matched within 0.01 LU. A repeat run produced the same WAVs and manifests.
Both earlier dry and sampled production fixtures reproduced byte for
byte, as did newly rebuilt 60-second normal playback for all five
stations. The identical pair's WAVs are byte-identical. The packet is
at `listening/plan4/a4-native/review.md`.

GPT-6.3 Astra listened to both sides of all three pairs in full through
24 kHz mono excerpts. The offline fixture at `948a905` against
`93746b1` received a **PASS**. Both station pairs tied with medium
confidence. Astra heard the same regular high returns in Relax around
16 and 23 s and a clear bass reply in Work around 6–8 and 18–20 s.
The identical control tied with high confidence. The signal difference
was about −24 dB relative to the Relax mix and −30 dB relative to the
Work mix. The production audition established no audible preference.

The command also writes `solo-synth.wav` and `solo-articulated.wav`
from the dry lead taps in the exact same renders. Their solo loudness is
matched separately. These files let the short attacks and breath tails
be judged on the same timeline as the full mix.

The supplemental blind review also received a **PASS** from GPT-6.3
Astra. It preferred the articulation in both lead solos with medium
confidence. In Relax (mix 3.25–13.15 s), the turn around 6–8.5 s in the
mix connects with less sustained breath noise. The higher note around
9 s can sound too pure. In Work (mix 0–8.5 s), the attacks around 1.5
and 3 s are clearer, and the reply at 5.9–7.9 s sounds rounded through
its release. The mono solo excerpts matched within 0.02 LU and adding
the exports left all four reviewed full mixes byte-identical. The
packet is at `listening/plan4/a4-native-solos/review.md`.

The two short mono comparisons leave stereo and longer listening
open. The synth remains the default. A4's release decision is open.
