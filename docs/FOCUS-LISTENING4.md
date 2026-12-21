# PLAN4 D Focus listening pilot

This pilot compares the opt-in Focus station with the current default on
two seeds set aside for the D round. The opt-in version is 7, which carries
forward Focus's version-3 form. Each pair uses a common seed. Start with a
short comparison, then use the same pairs for counterbalanced 30-minute
sessions on separate days. The pilot can gather time-stamped evidence for
track-to-track continuity, the Focus default decision and the later V2
session-shape work.

## Prepare the packet

The private key and ten reserved Focus seeds are listed in the [operator
notes](#operator-notes). Share only the neutral clips and response sheet with
listeners. Render 1,800 seconds of each assigned version and seed using
`ENDLESS_LOFI_REPLAY_VERSION=VERSION cargo run --release --example render_wav -- focus 1800 OUT.wav SEED`.
Keep the source timelines private. Keep audio stereo, and apply fixed
downward gain to match each pair within 0.2 LU with at least 1 dB true-peak
headroom. Verify duration and loudness after export.

For the short comparison, use 0:45–1:45 in both sides. For the long session,
use the same focus task, device and volume on different days. Alternate
starting sides across participants. Record whether each side was worth
leaving on, preference including ties, time of any early stop, and
timestamps of intrusive changes or obvious repetition. Close the collection
before revealing the key. Use separate counts for short and sustained
listening. PLAN4 specifies the panel and acceptance conditions for a default
promotion. This pilot prepares the comparison.

## Operator notes

| Pair | Seed | A | B |
| --- | ---: | --- | --- |
| 01 | 3678358482 | V2 | V7 |
| 02 | 4225202640 | V7 | V2 |

Eight additional reserved Focus seeds are 4200294133, 4099763455,
3623088951, 1342022165, 2983267428, 4214975497, 3164488013 and 3708572513.

## Astra pilot verdict

Astra listened blind and chose 01 B and 02 A with high confidence. Both were
the opt-in six-span form. It tied the identical third pair. The owner
approved carrying the choice into sustained listening.

In Pair 01, the opt-in mix kept its pulse through the spots where the stock
beat dropped away. The stock bells stood out at 0:17–0:23 in the short
excerpt. In Pair 02, the opt-in version left room for the bass. The stock
pluck and sliding reply competed at 0:17–0:23 and 0:28–0:34. The opt-in
chord figure and percussion remained recognizable in the late samples,
making repetition the main question for uninterrupted work sessions.

The review covered all six minute-long clips and the 0:00–0:12,
17:40–17:52 and 29:46–30:00 windows on each side of both long pairs.
Astra heard a 24 kHz mono downmix. Stereo, full-session fatigue and the
human panel's default decision remain open.
