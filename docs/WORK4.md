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
