# PLAN4 Work rhythm fixture

B1 fixes a two-bar score at 84 BPM. Each bar puts the kick on 1 and the & of 3, and the snare on 2 and 4. D2 enters 26 ms after each kick. A short C2 pickup starts an eighth before the second bar's first kick. Every bass gate releases 225 ms before the next bass onset or kick, whichever comes first. The last 18 ms taper to zero, including at the loop join.

```fish
mkdir -p listening/plan4
cargo xtask work-rhythm listening/plan4/b1
```

Choose a new output directory. Each version has an exact two-bar `loop.wav`, separate kick, snare and bass WAVs, and a four-repeat `preview.wav` with fades at the outer edges. The loop is 252,000 frames at 44.1 kHz. `rhythm.json` records every scheduled hit, bass onset and gate, the source bank SHA-256, and the shared render gain. All takes use the same Virtuosity kick and snare recordings, fixed to the first hard round robin. They use the existing Work sub-bass patch with a fixed seed and contain just the rhythm section.

| Version | Timing and accents |
|---|---|
| Straight | Grid timing and equal accents within each drum lane |
| Groove MIDI | The kick and snare cells at the score's four steps in `drummer3/session2/25`. Repeat the template for both bars. |
| Hand-played drums | Bars 9–10 of the 105 BPM source `drummer3/session1/7_rock_105_beat_4-4.mid` match the eight kick and snare events in the B1 score. Keep their measured offsets and relative velocities, scale timing to 84 BPM, and play them with the same Virtuosity samples. |

Both Groove MIDI sources are labelled drummer3. Each take's first kick defines frame zero. The raw take offsets are measured in ticks from the nearest 16th, at 480 ticks per quarter note. Each lane's velocities use its loudest selected hit as the reference. The bass follows the rendered kicks in all three versions. The bass pitches and relative velocities are programmed and shared. The original source includes other instruments. The B1 adaptation uses only the kick and snare, with the original MIDI left in the cached [Groove MIDI Dataset](ASSETS.md#data-groove-templates).

At low playback volume, compare how the first bass note follows the kick, whether the pickup helps the next bar land, and how the pocket feels across repeats. The listening packet has matched anonymous pairs under `listening/plan4/b1/pair-*/review/`. Keep the organizer keys outside the listening pass. Record a preference or tie before revealing the key. B2 adds harmony after a rhythm take earns the preference.

## Verification and listening result

Two independent fixture runs produced identical WAVs and timing reports. The cached MIDI's SHA-256 matches the manifest, and its selected bars contain the eight scored kick and snare hits. In all three renders, the bass is silent for each kick's first 1,000 output frames. The middle two repetitions in each preview are byte-identical to copies of its two-bar loop. All three pairings and an identical control are available in the local `review.md` listening packet. On 17 December the owner heard very little difference between the template and straight takes in a blind pair, with a tentative preference for the template. Carry `groove-midi` (`drummer3/session2/25`) into the first B2 prototype and retain `straight` as a timing control. This records a working offline choice from one comparison.

## B2 eight-bar comparison

Use the A2 Work seed 1 late-hook fixture, or recapture its source and render in a new directory.

```fish
cargo xtask fixture work 1 listening/plan4/work-score-source --bar 17 --bars 9 --bank render-wav --score
cargo xtask work-score listening/plan4/work-score-source listening/plan4/b2
```

The composer take uses the bass, keys and lead events from bars 17–24 of track 1
in the Work seed 1 hook. The ninth marker closes the source window. The fixture
keeps the original pitches, velocities and relative playing offsets, and scales
onsets and gates from the source window at 88 BPM to the 84 BPM playback grid.
Each variant uses the same fixed sub-bass and vibraphone patches. The comparison
reperforms the composer’s score and uses the B1 drums under both takes.

| Bars | Hand-written phrase |
|---|---|
| 1–2 | D2 pedal. Dm9 uses F3, A3, C4 and E4. G13/D uses F3, A3, B3 and E4. F3 and E4 sustain across the change. A4–C5–E5 answers before the second kick of bar 1. |
| 3–4 | Repeat the complete two-bar score, including the bass pickup and reply. |
| 5–6 | Play the two chords and bass without the reply. |
| 7–8 | Keep the reply out and end the C2 pickup 80 ms earlier. |

Both scores use the B1 hard Virtuosity kick and snare samples on the Groove
MIDI template. Add `--straight` to a separate run for the B1 timing control.
All four clips are stereo, 1,008,000 frames (22.857 s) at 44.1 kHz.
The production comparison adds a shared stereo plate to the keys and lead
(0.55 s decay, 12 ms predelay, 24% return) with a 25% parallel soft-clip blend
on those voices. These settings are provisional. The dry versions use the
same placements and gains before loudness matching. One constant gain per
clip matches all four to a shared −18 LUFS target or lower, if needed to
keep every clip below −1 dBTP. The manifest records the input hashes, scores,
production settings and measured levels.

Use [blind_pair.py](../tools/listening/blind_pair.py) to compare the writing
with both mixes dry and again with both produced. Compare dry and produced
within each score to hear whether the treatment helps the pocket and tail.
Bars 1–4 (0:00–0:11.4) carry the statement and repeat. Bars 5–8
(0:11.4–0:22.9) expose the space left by the answer and pickup. Reset playback
to 0:00 after the end to compare the return. Keep pair keys closed until
preferences or ties are recorded.

The local packet is at `listening/plan4/b2/review.md`. B2 supplies the
comparison. Choose the score and mix by ear before selecting the phrase for B3.

The Groove MIDI packet measured −18.00 LUFS for each of the four source WAVs.
The highest true peak was −5.05 dBTP. Normal 60-second seed 1 renders for all
five stations matched the B1 baseline byte for byte.

### Listening result

On 17 December the owner heard two distinct songs in the dry Pair 01 and
flagged occasional loud, glockenspiel-like strikes in B. Pair 01 A was the
hand-written phrase and B was the current composer. Use A as the working
score preference for B3. Both takes use the vibraphone patch for keys and
lead. In B, the lead reaches C6 at 8.67 s with its highest note velocity.
That gives a place to check the attack by ear.

On 17 December GPT-6.3 Astra gave the B2 fixture a **PASS** after a blind
review and unblinding. It heard all ten clips from all five pairs, with
overlapping excerpts covering each 22.86 s clip at 24 kHz. Stereo presentation
and long-session comfort remain unverified. The review covered Work seed 1,
baseline `1168224`, candidate `58d4c75` (merged as `8495a13`).

| Pair | Astra preference | What stood out |
|---|---|---|
| 01, dry scores | A, hand-written | The answer at 0.9–2.1 s and 6.6–7.8 s leaves room for the kick. The composer's high strikes dominate at 8.7–10.7 s and 20.1–22.1 s. |
| 02, produced scores | A, hand-written | The short tail connects the reply to its gap. The composer's upper notes still pull attention from the beat. |
| 03, composer mixes | A, produced, slight | The treatment softens the chime a little. The brightest notes still stand out. |
| 04, hand-written mixes | A, produced, slight | The note endings have a little space. The versions are nearly tied after 11.4 s, where the regular snare stands out. |
| 05, identical control | Tie | The rising figure, backbeat and decay match. |

Use the hand-written phrase with the produced mix as the B3 reference and
keep the dry mix as a control. Check the backbeat in the sparse second half
and the return from bar 8 into bar 1. In B4, compare the untreated composer
lead with a take that reduces its loudest high strikes by 2–3 dB. Start with
the C6 at 8.67 s, match overall loudness and check that quieter replies keep
their attack. A level-matched lead-bus compressor is a candidate for that
comparison. B2 auditioned the plate and saturation together.

## B3 live keys and phrase playback

The B3 fixture starts with the hand-written B2 score and its produced mix.
All takes share the 84 BPM Groove MIDI backing. The kick, snare, sub-bass and
vibraphone answer play from their scheduled events. Only the comping keys
change between live and phrase playback.

```fish
cargo xtask work-slice listening/plan4/b3
```

- `live.wav` plays the keys as separate notes over eight bars.
- `printed.wav` plays a 16-bit stereo print of the same two-bar keys phrasing
  four times. `keys-print.wav` contains the unprocessed PCM print and handles.
- `live-dry.wav` exposes the B2 production treatment at the live audition's
  gain. The matched B3 comparison uses the produced mixes.
- `recording-guide.wav` gives one bar of count-in, two bars of click and a
  quiet tail. `work-slice.json` records frame counts, peak and loudness
  measurements, PCM bytes, the live-to-print difference and the mono fold.

There are 252,000 musical frames at 44.1 kHz, with 5,292 pickup frames and
33,075 release frames retained in the print. Each retrigger blends the two
adjacent handles across 1,058 frames of the keys' rest at the downbeat.
The incoming and outgoing weights sum to one throughout the seam. The bench
uses the D pedal, Dm9 and G13/D at native tempo and pitch. Reperform the score
to audition another tempo. Choke behavior here is the replacement of the
outgoing keys phrase at the seam. The kick and sub keep their timing. Since
the print captures the exact performed notes, including their velocities
and overlapping releases, differences show up directly in the sample
comparison against the live keys.

The measured peak difference between the printed and live keys was
0.00001529 in full-scale units, within one PCM16 step. The printed keys'
mono fold-down was 0.04 dB quieter. The two full auditions measured −18.00
LUFS and peaked at −5.99 dBTP. The handled print adds 1,161,468 bytes of
uncompressed PCM. The live mix matches the preferred B2 WAV byte for byte.

### Live versus printed listening

GPT-6.3 Astra tied the live keys and printed keys in the matched Work
mix (`b3e59af`, reproduced byte for byte at `97ba888`). It also tied
the identical control, which uses the print on both sides. It heard no
click, cut-off tail, double hit or timing shift at the joins around
5.71, 11.43 and 17.14 seconds. The blind review covered the full 22.8-second
mix in overlapping 24 kHz mono excerpts. The live/print difference was
89.5 dB below the live mix by RMS. Within 100 ms of all three joins, the
peak difference stayed below 0.000009 in full-scale units.

The owner approved B3 with live keys as the Work reference. The print
reproduced the live take in this fixture and adds about 1.16 MB of
uncompressed PCM. An original played take was unavailable. The local review pairs are under
`listening/plan4/b3-seam-review/`.

### Record a take

Capture the comping keys only at 84 BPM with the click in headphones or on
a separate recording track. Retain the natural room, note overlap, pedal
and release. The click guide's first musical downbeat is frame 126,000.
If your recording starts with the guide at frame zero, use that number as
the alignment marker. Otherwise mark the first musical downbeat in the
exported WAV. Keep at least 120 ms before it and 750 ms after the two bars.
Export one mono or stereo WAV at 44.1 kHz.

| Time in phrase | Comping keys |
|---|---|
| Bar 1, & of beat 1 (0.357 s) | Play F3, A3, C4 and E4 together. Hold F3 and E4 through the chord change. |
| Bar 1, second sixteenth of beat 4 (2.321 s) | Release A3 and C4. |
| Bar 2, & of beat 1 (3.214 s) | Play A3 and B3 with the held F3 and E4. |
| Bar 2, second sixteenth of beat 4 (5.179 s) | Release the held notes and let the room ring. |

Save the raw take with the performer, instrument, source and permission
details under the local `listening/` directory. The supplied take stays
local. Any asset proposed for shipping needs credits and a compatible
license. Render the three-way comparison into another new directory.

```fish
cargo xtask work-slice listening/plan4/b3-with-take listening/plan4/work-keys-take.wav 126000
```

This adds `recorded.wav`. The tool matches the recording's keys level to the
live keys with one static gain before adding the shared backing, then matches
the full audition mixes. Listen across the retriggers at 5.71, 11.43 and
17.14 seconds, and across the end back to the start. Check whether the attack
and release survive the splice and whether the recording loses impact in
mono. A verdict on the recorded variant needs a real played take.

## B4 Work production and dynamics

B3's live and printed playbacks measure within one PCM16 step. An original
played take was unavailable. Use the approved live score for B4.

Use the A2 Work seed 1 late-hook fixture, or recapture its source and render in
a new directory.

```fish
cargo xtask fixture work 1 listening/plan4/work-production-source --bar 17 --bars 9 --bank render-wav --score
cargo xtask work-production listening/plan4/work-production-source listening/plan4/b4
```

All six Work production prints use the preferred D-minor phrase, common
kick, snare and sub-bass, and the same 84 BPM timeline. No extra noise bed
or ducking is applied. The production paths affect only the keys and lead.

| Print | Treatment |
|---|---|
| `work-dry` | Bypass |
| `work-b2` | The B2 shared plate and parallel saturation |
| `work-room` | One stereo plate with 0.55 s decay, 12 ms predelay and 24% return |
| `work-throw` | A single eighth-note repeat, band-limited to 350–3,200 Hz. The send opens only during the last two sixteenths of the keys gate in bars 4 and 8. |
| `work-saturation` | 25% parallel soft clipping of keys and lead, with a fixed loudness compensation on those stems |
| `work-combined` | Shared plate, ending throw and compensated saturation |

The native stock comparison sums the dry buses in the source capture and
compares that with the same capture's processed stereo mix. It preserves
stock track timing, samples, beds, compressor and limiter in the full arm.
It runs at 88 BPM and serves as a separate matched pair.

The dynamics comparison uses the imported composer score. Its bypass,
2.5 dB reduction on the strongest high individual hits, and lead-only
compressor share the same drum, bass and keys parts. The compressor uses
the existing adaptive peak detector at 2:1, with a 3 ms attack and 65 ms
release. Check the high pings at 8.67–10.7 and 20.10–22.1 seconds and the
quieter replies around 11.4–14 seconds. Match full mix loudness and
listen for quieter notes losing articulation or recoveries that distract
from the beat. The report lists each selected note onset and the actual
peak compressor reduction.

The [blind-pair tool](../tools/listening/blind_pair.py) can compare the
production alternatives against bypass and the B2 treatment. Listen to the
lead and keys endings at 1.8–2.7 and 7.5–8.4 seconds for space, then 10.9–11.4
and 22.3–22.9 seconds for the throw. Compare the dry control to the sum of
the treatments. The local listening index is at
`listening/plan4/b4/review.md`.

All eleven source clips measured −18.00 LUFS and peaked at or below
−4.75 dBTP. The saturation compensation was +0.32 dB. The individual
trim affected six strikes and the lead compressor reached 2.79 dB of
reduction. Each blind pair measured within 0.01 LU. The two matched
identical controls are byte-identical.

A repeat run reproduced the clip WAVs and manifest byte for byte. The
standalone B2 and B3 fixtures also reproduced their previous WAVs. The
five normal station renders matched the B3 baseline byte for byte.

### B4 listening result

GPT-6.3 Astra gave the offline comparison a **PASS** after a blind review
and unblinding of candidate `30ce800` against `b3e59af`. It heard short
24 kHz two-channel excerpts from both sides of all ten pairs. The
audition covers Work. Stereo presentation and long-session comfort
remain unverified.

| Pairs | Astra result |
|---|---|
| 01–05 | Ties. The room, throw and saturation produced no consistent preference. In Pair 05 the combined treatment and B2 had a similar backbeat and sustain through the bar 8 ending. |
| 06–08 | Ties. The high accents still stand out at 8.67–10.7 and 20.10–22.1 s. The trim and compressor preserve the quieter 11.4–14 s passage. |
| 09 | Preferred the dry stock capture. The full chain's hiss, pops and wavering texture compete with the groove around 3–5 and 11–14 s. This pair changes the whole chain. |
| 10 | Tie on the identical control. |

Keep the B2 mix as the Work reference for now. If the high attacks still
need attention, the next isolated comparison is a 4 dB trim on the same
six strikes against the unchanged composer.

On 17 December the owner preferred A in both Pair 01 and Pair 03. A was
the dry Work mix in both pairs, compared with the short room in 01 and
parallel saturation in 03. Keep the dry mix for subsequent Work
auditions. The owner has yet to select a full treatment or a dynamics
variant.

### Lead trim follow-up

Re-run `work-production` in a new directory to include
`composer-trim-4db.wav`. It applies a 4 dB gain reduction to the same six
high-velocity upper notes as the 2.5 dB version. Their pitches, attacks
and articulation use the same voice settings. Individual gain is applied
before the lead mixes with the other parts. All four dynamics clips share
a single loudness target after mixing.

The local packet is at `listening/plan4/b4-trim/review.md`. Pair 01 compares
4 dB with bypass, Pair 02 compares the two trims, and Pair 03 compares
4 dB with the lead compressor. Pair 04 is an identical control. Check the
bright notes at 8.67–10.7 and 20.10–22.1 s and the quieter line at
11.4–14 s.

The new mix measured −18.00 LUFS and peaked at −4.78 dBTP. Each blind
pair matched to 0.01 LU. With the final loudness gains removed, the 4 dB
trim's mix difference was about 15 dB below the bypass in the two bright
windows and 73 dB below it at 11.4–14 s. The eleven earlier B4 WAVs and all
five normal station renders reproduced byte for byte.

GPT-6.3 Astra reviewed both sides of all four pairs through 22.857 s
in overlapping 24 kHz two-channel excerpts. Candidate `73a2e2f`
against `e8d3b73` received a **PASS** for the offline comparison.
The listening preference remains exploratory.

| Pair | Blind result | Interpretation |
|---|---|---|
| 01 | B, moderate | Preferred 4 dB over bypass. The backbeat seemed easier to follow around 8.67 and 20.10 s. |
| 02 | B, low to moderate | Preferred 4 dB over 2.5 dB. The accents still lifted the phrase around 6.50 and 17.93 s. |
| 03 | Tie, slight A lean | Could not consistently distinguish the 4 dB trim from lead compression. |
| 04 | B, moderate to high | False positive. The two WAVs are byte-identical. This lowers confidence in the other preferences. |

The additional high pickup near 22 s remains prominent and is outside
the six selected notes. Keep the 4 dB trim available for owner audition.
The review covers the Work fixture. Stereo imaging and long-session
fatigue remain unverified.

### Stock Work noise bed

The earlier stock comparison bypassed the full chain. To test the
bed separately, replay the stock Work window on seeds 1 and 2, once
with the bed and once with the additive vinyl and ambience muted.
Their generators still run. The same drums, instruments, tape and
effect returns feed the mix. In both renders the glue compressor
and limiter act on the resulting signal.

```fish
mkdir -p listening/plan4/b4-bed
for seed in 1 2
    cargo xtask fixture work $seed listening/plan4/b4-bed/seed-$seed-stock --bar 17 --bars 9
    cargo xtask fixture work $seed listening/plan4/b4-bed/seed-$seed-muted --bar 17 --bars 9 --mute-bed
    python3 tools/listening/blind_pair.py listening/plan4/b4-bed/seed-$seed-stock/mix.wav listening/plan4/b4-bed/seed-$seed-muted/mix.wav listening/plan4/b4-bed/pair-0$seed
end
python3 tools/listening/blind_pair.py listening/plan4/b4-bed/seed-2-stock/mix.wav listening/plan4/b4-bed/seed-2-stock/mix.wav listening/plan4/b4-bed/pair-03
```

Both clips run through the same note schedule from track start. Compare
the pulse and the space between notes at 3–5 and 11–14 seconds, where
the first Work comparison exposed hiss and pops. Pair 03 is a level-matched
identical control. The local index is `listening/plan4/b4-bed/review.md`.

The default seed-1 fixture matched the earlier Work capture byte for
byte. For both seeds, the dry buses, sends, returns and note hash matched
between the two renders. The bed stem was silent when muted. The final
mix difference measured about 29 dB below stock by RMS in both windows.
All three pairs matched within 0.01 LU and peaked below −5.7 dBTP. The
identical pair matched byte for byte.

GPT-6.3 Astra gave the Work-only offline fixture a **PASS** at
`5ec763c` against `69f11f8`. It heard both sides of each pair in
overlapping 24 kHz mono excerpts through 24.55 s for seed 1 and 23.48 s
for seed 2 and the control.

| Pair | Result |
|---|---|
| 01 | Preferred the muted bed with medium confidence. Removing the ticks around 3–5 and 11–14 s made the low pulse and soft keys easier to follow. The gaps sounded drier. |
| 02 | Preferred the muted bed with high confidence. At 3–5, 11–14 and 20–23 s the high wash competed with the clipped chords and backbeat. The bright repeated chord remained prominent in both. |
| 03 | Tied the identical control with high confidence. |

The owner chose B in Pairs 01 and 02 and tied Pair 03. B muted the
additive vinyl and ambience in both seed comparisons. Pair 03 played
the identical stock control. Carry the muted bed forward for Work
auditions. The full release chain remains open. Astra’s review covered
short mono excerpts. Stereo, loop wraps and long-session fatigue remain
unverified.

### Work playback candidate

The playback candidate turns off Work's automatic ambience and vinyl.
The rain, tape hiss and room tone controls still play at a chosen level,
and returning a control to Auto fades it out. Work still uses the
existing tape, ambience routing and master processing.

The normal Work candidate reproduced the muted diagnostic mixes and
stems byte for byte on both seeds. The other four stations' seed-1
180-second mixes reproduced their original output. At 600 seconds
on seed 1, Work moved from −16.1 to −16.2 LUFS and from −2.4 to −2.6
dBTP. The loop correlation per track rose from 0.66 to 0.70. Above
2 kHz the side-to-mid ratio fell from −5.8 to −13.8 dB, so judge the
quieter bed with stereo playback if available. The average of the
six reported 300-second seed levels stayed within 0.04 LU of Work's
−16 LUFS goal. The output gain remains as calibrated.

The before/after renders, audits and matched listening pairs are
under `listening/plan4/b4-work-default/`. GPT-6.3 Astra gave the
playback candidate at `2522f37` against `4821277` a **PASS**. It
preferred the quieter arm of both Work pairs with high confidence,
particularly at 3–5 and 11–14 seconds, and tied the identical control
and all four other stations. The review used overlapping 24 kHz
two-channel excerpts through the end of each Work window and 12
seconds per other station. Stereo imaging and long-session fatigue
remain unverified. The bright Work seed-2 chords are still exposed
at 11–14 and 20–23.48 seconds.

The owner preferred both muted mixes in the earlier audition. The
playback change awaits release approval.
