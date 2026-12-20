# Assets and licensing policy

endless-lofi is a **non-commercial open-source project**. The code is MIT OR Apache-2.0. Assets (samples, recordings) and trained models are licensed separately, per file.

## Policy

| License | Allowed? | Notes |
|---|---|---|
| CC0 / public domain | ✅ preferred | No restrictions |
| CC BY 4.0 / 3.0 | ✅ | Credit in `CREDITS.md` and in the app's About screen |
| CC BY-SA | ✅ in `assets/` only | Modified versions of the asset must stay CC BY-SA |
| CC BY-NC / BY-NC-SA | ⚠️ allowed, but must be **swappable** | Keeps endless-lofi non-commercial. Each NC asset should have a CC0/BY alternative on the roadmap so forks can go fully free |
| Creative Commons "Sampling+" | ❌ | Retired by CC; allows commercial use of samples transformed, but sharing the work as it is only non-commercially. The Studio Rhodes LA was accepted under it by the owner's decision (2026-12-12) and dropped on 2026-12-15: it was the only asset outside the default build's licences, and the web download's largest instrument (1.7 MB). `kits::EXCEPTIONS` is empty |
| Commercial sample packs, "royalty-free for productions" | ❌ | Their EULAs forbid redistributing raw samples, which is exactly what an app does |
| Ripped from songs, YouTube, Spotify | ❌ | Never |

**Every asset must be recorded in `CREDITS.md`** with title, author, source URL, license and any modifications (trimmed, resampled, normalized, re-encoded).

## Default build

Follow the [recording and synthesis policy](SOUND.md#recording-and-synthesis-policy-s0).
When proposing a recording, compare it against the current voice in the
intended station at matched loudness. Include the measured download size
against the release budget, the decoded memory cost, and the redistribution
license with the corresponding credit. Start with the existing default
asset list and review each retirement before changing it.

## Funding caveat

Ads, paid tiers or paid app-store listings can make use "commercial" under NC licenses. Donations are a gray area. If monetization ever comes up, remove or replace NC assets first.

## Candidate sources

Verify each license on the actual download page before adding anything.

### Instruments (multisampled)
- **Versilian VCSL**: CC0. Pianos, keys, misc instruments. https://versilian-studios.com/vcsl/
- **sfzinstruments.github.io**: SFZ collection with licenses listed per instrument.
  - Karoryfer *Gogodze Phu Vol II*: CC0 dampened 70s drum kit, great for lo-fi (in use).
  - Versilian Studios and Karoryfer *Virtuosity Drums*: CC0 jazz kit with a "lofi" mic, snares-off articulations and a percussion set (in use: the kit and its shaker).
  - Karoryfer *Growlybass*, *Meatbass* (upright), *Swagbass* (electric, flatwound; in use): CC0.
  - Karoryfer *Emilyguitar*: CC0 electric guitar.
  - Jeffrey Learman's 1977 Rhodes Mark I Stage 73. Both [3c](https://raw.githubusercontent.com/sfzinstruments/jlearman.jRhodes3c/master/LICENSE) and [3d](https://github.com/sfzinstruments/jlearman.jRhodes3d/blob/4508215a0ec6613a2af19d6f4dc7b329e0e7bba0/LICENSE) state CC BY 4.0 for sample redistribution as checked 16 December 2026. The round-4 local audition used [jRhodes3d](https://github.com/sfzinstruments/jlearman.jRhodes3d/tree/4508215a0ec6613a2af19d6f4dc7b329e0e7bba0) only, mono E2–A5, truncated to 5 s and decoded at 44.1 kHz. The pinned LICENSE explicitly addresses applications. The SFZ header still mentions share-alike. Resolve that discrepancy with the author before packaging. No samples added to the app.
  - Salamander Grand Piano: CC BY 3.0. Large, so trim it heavily.
- **FreePats** (https://freepats.zenvoid.org): CC0 pads, synth percussion, small pianos and a Spanish classical (nylon) guitar. Sound banks come as 7z archives.

### One-shots and textures
- **Freesound** (https://freesound.org): filter by license, using **CC0** first and **CC BY** second. Good for drum one-shots, vinyl crackle, tape hiss, rain, room tone and foley.
  - Prefer files at 44.1 kHz or higher with a clean tail.
  - Keep the Freesound URL and author name for `CREDITS.md`.

### Gaps
- Compare jRhodes3d with the current Wurlitzer and FM voices and a purpose-recorded release layer. See [the round-4 audition](PRODUCTION4.md).

## Size budget

| Item | Format | Target |
|---|---|---|
| Keys instrument | 2 velocity layers, every minor third, 3–5 s notes, mono 32 kHz Ogg/Opus | 2–3 MB each |
| Bass | 1–2 layers | ~1 MB |
| Drum kit | ~40 one-shots | 0.5–1 MB (now: five kits, 191 one-shots, 2.3 MB) |
| Texture loop | 30–60 s stereo | 0.5–1 MB |
| **Total (all kits)** | | **≤ 40 MB native, ≤ 8 MB initial web download** |

For lo-fi, compression artifacts are hidden by the low-pass filter and the noise, so aggressive Ogg/Opus is fine.

## In the app now

Five drum kits (kick, snare, rim, closed and open hat; 2 velocity layers for kick, snare and closed hat; 3 or 4 round robins each), from the CC0 kits Big Rusty, Swirly and Unruly (Karoryfer), Gogodze Phu Vol II (Karoryfer, close mics mixed with its "retro" mic) and Virtuosity Drums (Versilian Studios and Karoryfer, close mics mixed with its "lofi" mic; kick and snare with the snares off, a dry, boxy backbeat; neighbouring velocities stand in for round robins on its snare and side stick, which have none): 2.7 MB in `crates/endless-lofi-assets/data/drums.lofikit`, embedded in the binary. Swirly has no side stick, so its rim stays synthesized; Virtuosity brings a recorded shaker, and the other kits' shaker stays synthesized. It also brings the hand percussion (PLAN2 I3) that every track with a percussion part plays, whatever its kit: a shaken tambourine (one layer, 4 round robins) and an open-tone conga and tumba (two layers, 3 round robins each), close mic, 0.35 MB. Its conga and tumba WAVs carry a 20-byte PCM fmt chunk that `hound` refuses, so the xtask reads plain PCM WAVs itself when `hound` fails. `ENDLESS_LOFI_KIT=<name>` makes `render_wav` play one kit on every track (`Engine::force_kit`), for A/B.

- **Manifest:** `assets/manifest.toml` lists every source file, its source repository, author and licence, and the treatment. `cargo xtask assets` downloads the files into `training/data/samples/` (gitignored), rebuilds the kit file and prints the credits table. It refuses any licence other than CC0, public domain or CC BY (3.0 or 4.0).
- **Format:** a small in-house one (`LOFIKIT1`: a header, then 16-bit mono PCM per round robin), so `endless-lofi-assets` needs no decoder dependency. The source FLAC and WAV files are decoded only by the xtask (`claxon`, `hound`).
- **Treatment** (offline, in the xtask): mics mixed, pitched down 2 to 4 semitones by resampling, trimmed to the onset, low-passed at 5 to 6 kHz for hats, tape-saturated, a 1.5 ms softened attack, a fade-out, and quantized to 12 bits at 26.04 kHz (the SP-1200's rate).

Eight sampled instruments (PLAN.md S5, steps 1 to 5; PLAN2 B1, I3; the Studio Rhodes LA was the ninth until 2026-12-15), 11.2 MB with the textures and one-shots in `crates/endless-lofi-assets/data/keys.lofikit` (13.8 MB for five as 16-bit PCM before PLAN2 I3): embedded in the native apps; on the web, fetched after the music starts (below). The Wurlitzer and the piano stand in for the synthesized e-piano on most tracks that use one (`MoodParams::sampled_keys`), each such track picking one of them; the upright bass stands in for the round bass and the electric bass for the finger bass (`MoodParams::sampled_bass`, rolled apart), the vibraphone and the nylon guitar for the synthesized vibraphone and nylon pluck, and the jazz guitar for the palm-muted synth guitar, on the keys' share, in whatever part the track gives them. The tenor sax is the rare lead: it stands in for the synthesized flute, for the hook or the counter-melody, on its own share (`MoodParams::sampled_lead`, rolled apart again, none on sleep), so that about one track in twelve names it (`the_rare_lead_is_rare`); it sounds on fewer, since the counter-melody plays on only some tracks. Its zones are mapped an octave above the recordings, so the hook (F4–D6) plays it an octave down, in its warm middle register; one soft layer, mostly kept as PCM (the breath is too noisy for QOA's 35 dB), 0.8 MB. `ENDLESS_LOFI_DROP=<name>` makes `render_wav` leave an instrument out, for A/B against the synth it stands in for.

- Greg Sullivan's **Wurlitzer EP200** (CC BY 3.0, SFZ mapping by kinwie): 24 zones, 24 kHz, 3.5 s notes, 2.2 MB.
- The FreePats **FSBS Electric Guitar Clean #2 (Jazz)** (CC0): a Fender recorded direct from its bridge pickup, then through an amplifier and effects rack for a warm jazz tone. Roots every 2 to 4 semitones from C2 to C♯6; only the soft layer is kept (it covers every key), the first of four round robins, 16 kHz, 2.5 s notes, 150 ms release, levels evened 80%. From F♯4 up the processed tone codes at only 20–30 dB in QOA, so those recordings stay 16-bit PCM; one layer instead of two halves them, 1.0 MB in all. It comps in place of the palm-muted synth guitar, so the engine still strums it up and down.
- The **Knight upright piano** from VCSL (CC0, recorded by Simon Dalzell): 32 zones, 22.05 kHz, 3 s notes, 4.1 MB. VCSL has no SFZ file for it, so the manifest maps it with a file-name pattern (note and velocity layer). Its recordings are 4–6 dB uneven from note to note; the xtask moves each 80% of the way to a straight line of level against key per layer (`even`), keeping the treble's natural fall.
- Karoryfer's **Meatbass** (CC0), pizzicato: zones every minor third, the middle two of its four velocity layers, the first of four round robins, 16 kHz, 2.5 s notes, 80 ms release, levels evened like the piano's (neighbours were up to 8 dB apart). 2.2 MB.
- Karoryfer's **Swagbass** (CC0), fingered: an Ibanez with old flatwound strings, neck pickup, recorded direct, the round, dull electric bass of soul and lo-fi records. Zones every minor third, the soft and middle of its three velocity layers, the first of four round robins, 16 kHz, 3 s notes, 80 ms release, levels evened 80%. The fret noises the SFZ maps above the notes are left out (the manifest's `skip`). 0.6 MB as QOA.
- The **vibraphone** from VCSL (CC0), soft mallets: zones every third from F3 to E6, its two velocity layers, 22.05 kHz, 3.5 s notes with a 1.2 s fade, 250 ms release, 3.4 MB. The soft recordings of the low bars are up to 20 dB quieter than the rest, so the levels are evened toward a flat line (`even_flat`) instead of a sloped one; two soft notes only exist as a second round robin (`files` in the manifest's pattern).
- The FreePats **Spanish classical guitar** (CC0, recorded 2008, noise-reduced by FreePats): one velocity layer, 15 zones about every minor third from E2 to C6 (C4 and G5 instead of B3, 18 cents sharp, and F#5, a late onset), 22.05 kHz, 3 s notes, 200 ms release, levels evened, 1.6 MB. It comes as a 7z archive: a manifest source can name an `archive` with its pinned `sha256`, which the xtask unpacks with `bsdtar`. (Karoryfer's Emilyguitar, once planned for this, is an electric guitar.)

- **Mapping:** the xtask reads the source's SFZ file (a subset: groups by `lovel`, regions with key range, key centre, `tune` and `volume`, `#define` and `default_path`), or builds zones from a file-name pattern, each recorded key playing up to halfway to its neighbours. For the Wurlitzer the mp and f layers are kept (24 zones, about every third to sixth key); velocities below the f layer play mp.
- **Format:** `LOFIINS3`, next to `LOFIKIT1`: the instrument, its layers with their level-matching gains, its mono recordings and its zones (key range, layer, root in cents, level). Since PLAN2 I3 each recording is coded with QOA (the Quite OK Audio format, 3.2 bits a sample, decoded with integers by a hand-written decoder in `qoa.rs`). A recording that comes back under 35 dB of SNR stays 16-bit PCM: 9 of 121, six of them the nylon guitar's bright, noisy attacks. Measured against the PCM file, the instruments come back at 43–50 dB of SNR, and the error on their quiet tails stays under −73 dBFS, below the mix's tape hiss and crackle. `LOFIINS2` files (all PCM) still load. The drum kits stay 16-bit PCM (`LOFIKIT1`): they are small, and their transients are QOA's hardest case. The gains are worked out by `cargo xtask assets` (`sampler::instrument_level`, which runs the synth), so loading only decodes; the test `stored_levels_match_the_synth` fails if the synth changes without a rebuild.
- **On the web:** `engine.wasm` embeds only the drums (3.1 MB with the five kits and the hand percussion; about 1.9 MB gzipped). Once the music plays, the page fetches `keys.lofikit` (the instruments, rain, crackle and the one-shots: 9.8 MB) and then the bed of the place playing (`beds/<name>.lofikit`, 0.6–0.9 MB; `cargo xtask web` cuts each place's bed out with `instruments::select`), and another place's bed the first time that place plays (a mood, a seed or a scene can change it). Each file goes to the AudioWorklet in turn, which copies it in 512 KB a block and then decodes two QOA frames (10,240 samples) a block (`lofi_keys_step`). In node the slowest step takes 0.26 ms against the block's 2.7 ms; PCM's took 0.31 ms. All of it takes about 1.9 s. Each instrument plays from the next track that starts after it is in, so no track changes sound halfway; the notes are the same either way. The service worker doesn't fetch these at install (it used to fetch all 12.9 MB for every visitor); it keeps each one the page fetches, for offline use.
- **Treatment:** resampled, trimmed to the onset, cut to length with a 1 s fade, scaled as a whole (so the layers keep their levels) and gently tape-saturated. Each recording is then stored at full scale with its zones turned down to match, so quiet layers keep all 16 bits.
- **Playback** (core): the zone nearest the key in the velocity's layer, repitched by resampling with up to ±4 cents of drift per note, a release (90 ms Wurlitzer, 150 ms piano, 80 ms bass, 250 ms vibraphone, 200 ms guitar), and one gain per velocity layer that matches notes at the layer's middle velocity to the synthesized instrument: around middle C over 300 ms, or for basses around E2 over a second (a plucked note decays where the synth sustains). Velocity sets the level as on the synth, and the layer the timbre.

Two recorded texture beds (PLAN2 I4), in the same `keys.lofikit` as two-channel "instruments" that replace `texture:rain` and `texture:crackle` (`[[texture]]` in the manifest, `xtask/src/textures.rs`):

- **Rain:** bassimat's *Rain on the House Roof Window #001* (Freesound 833924, CC0): 48 s from its steady, fuller stretch (50 s in, short-term loudness within 2.2 LU), high-passed twice at 180 Hz (the roof's rumble would muddy the bass) and low-passed at 11 kHz, 24 kHz, looped with a 4 s equal-power crossfade baked in.
- **Vinyl crackle:** kyles's *vinyl record crackle nice stereo* (Freesound 637931, CC0): 40 s from 2 s in, high-passed twice at 100 Hz, 32 kHz, a 3 s crossfade.
- **Source files:** Freesound's public high-quality previews (MP3, about 180 kb/s), since the originals need an account; decoded with ffmpeg in the xtask. The previews are far above what a bed 30 dB under the music needs.
- **The places' sounds** (PLAN2 I4, #95), played as the room tone of the place the picture shows (`fx::Place`), each 48 s from the steadiest stretch of its recording (1 s RMS within 3–5 dB), with a 4 s crossfade:
  - **Room, crickets:** felix.blume's *Crickets during the night, close to the beach in Mexico* (Freesound 479041, CC0), 241 s in, high-passed twice at 250 Hz (the surf under them out), 24 kHz.
  - **Night train:** ujonathan's *On board of a Frecciarossa train* (Freesound 648696, CC0), a 50-minute ride; 591 s in, a smooth high-speed rumble with no announcements, high-passed twice at 60 Hz, low-passed at 6 kHz, 16 kHz.
  - **Beach, the sea:** felix.blume's *Wave on the beach in Thailand, at 20 meters from the water, during the night* (Freesound 510236, CC0), from 2 s, waves about every 6 s, high-passed twice at 120 Hz, 24 kHz.
  - **Rooftop, the city:** danner's *Ambience_Berlin_Rooftop* (Freesound 426894, CC0), 243 s in, its calmest stretch, high-passed twice at 80 Hz, low-passed at 6 kHz, 16 kHz.
- **Coding:** QOA, accepted for beds at 12 dB SNR (they measure 17–40 dB) instead of the instruments' 35 dB: the error is noise shaped like the recording itself. 2 MB for rain and crackle, 3.1 MB for the four places.
- **Playback** (core, `fx::Bed`): looped with linear interpolation at the bed's own rate, at the level of the texture it plays under (rain at −42 dBFS RMS at level 1, as the synthesized rain is (−30 before December 2026); crackle at −47 dBFS, a little under the hiss it joins). A bed that is silent when a track starts jumps to another place in its loop, on its own random stream. Rain replaces the synthesized rain; crackle joins the synthesized hiss. Until a bed loads (on the web, after the instruments are fetched), the synthesized texture plays.

## Data: groove templates

58 groove templates (PLAN.md S2, second half) in `crates/endless-lofi-core/src/groove_table.rs`, measured by `cargo xtask groove` (`xtask/src/groove.rs`) from the **Groove MIDI Dataset** (Google Magenta, CC BY 4.0; credited in CREDITS.md). The xtask downloads the MIDI-only archive into `training/data/gmd` (gitignored; pinned SHA-256) and keeps the hip-hop, soul and funk beats in 4/4 at 60–100 bpm that last at least 8 bars (24 hip-hop, 10 soul, 24 funk; five drummers).

The developer-only [Work rhythm fixture](WORK4.md) also uses the timing and velocities of eight kick and snare hits from bars 9–10 of drummer3's `session1/7` take. It omits the other lanes, scales the timing from 105 to 84 BPM, aligns the first kick and plays the hits with Virtuosity samples. The original MIDI stays in the gitignored dataset cache. The fixture records its source digest and the extracted timing values.


- **Measured per performance:** times from the performance's own kick (its kicks' median offset from the click; the drummers play 10–40 ms ahead of it). For the kick, the snare (notes 38 and 40) and the hats (closed and open, or the ride where it plays more), each 16th step the drummer plays in at least a quarter of the bars gets its mean velocity, relative to the lane's loudest step, and its median timing, relative to the lane's median on steps of the same parity, capped at ±15 ms.
- **In the engine:** each track with drums picks one template by a hash of its seed, among the mood's styles (focus, work and relax: hip-hop and soul; energize: all three; sleep has no drums). `drums::Feel` keeps the mood's swing and snare lateness; the template sets each step's velocity ceiling (the kick's narrowed to 0.4–1) and adds its push. Steps the drummer seldom plays fall back to the hand-written rule. `ENDLESS_LOFI_GROOVE=off` in `render_wav` turns it off for A/B.

Earlier candidates that were not used: Sonic Pi's bundled samples (CC0, from Freesound) are a good source of single hits, but have no round robins.

## Where the files are

```
assets/manifest.toml                    every sampled source file: repository, author, licence, treatment
crates/endless-lofi-assets/data/        the built kits and instruments (drums.lofikit, keys.lofikit), embedded in native builds
training/data/samples/                  downloaded sources (gitignored; `cargo xtask assets` fills it)
```

Further melodic instruments (PLAN.md S5) follow the same path.

Sources for everything above: [REFERENCES.md](REFERENCES.md).
