# Assets and licensing policy

endless-lofi is a **non-commercial open-source project**. The code is MIT OR Apache-2.0. Assets (samples, recordings) and trained models are licensed separately, per file.

## Policy

| License | Allowed? | Notes |
|---|---|---|
| CC0 / public domain | ✅ preferred | No restrictions |
| CC BY 4.0 / 3.0 | ✅ | Credit in `CREDITS.md` and in the app's About screen |
| CC BY-SA | ✅ in `assets/` only | Modified versions of the asset must stay CC BY-SA |
| CC BY-NC / BY-NC-SA | ⚠️ allowed, but must be **swappable** | Keeps endless-lofi non-commercial. Each NC asset should have a CC0/BY alternative on the roadmap so forks can go fully free |
| Freesound "Sampling+" | ❌ | Unclear terms |
| Commercial sample packs, "royalty-free for productions" | ❌ | Their EULAs forbid redistributing raw samples, which is exactly what an app does |
| Ripped from songs, YouTube, Spotify | ❌ | Never |

**Every asset must be recorded in `CREDITS.md`** with title, author, source URL, license and any modifications (trimmed, resampled, normalized, re-encoded).

## Funding caveat

Ads, paid tiers or paid app-store listings can make use "commercial" under NC licenses. Donations are a gray area. If monetization ever comes up, remove or replace NC assets first.

## Candidate sources

Verify each license on the actual download page before adding anything.

### Instruments (multisampled)
- **Versilian VCSL**: CC0. Pianos, keys, misc instruments. https://versilian-studios.com/vcsl/
- **sfzinstruments.github.io**: SFZ collection with licenses listed per instrument.
  - Karoryfer *Gogodze Phu Vol II*: CC0 dampened 70s drum kit, great for lo-fi.
  - Karoryfer *Growlybass*, *Meatbass* (upright): CC0.
  - Karoryfer *Emilyguitar*: CC0 electric guitar.
  - *jRhodes3c / 3d* (1977 Rhodes): CC BY-NC(-SA). The best free Rhodes, but NC.
  - Salamander Grand Piano: CC BY 3.0. Large, so trim it heavily.
- **FreePats** (https://freepats.zenvoid.org): CC0 pads, synth percussion and small pianos.

### One-shots and textures
- **Freesound** (https://freesound.org): filter by license, using **CC0** first and **CC BY** second. Good for drum one-shots, vinyl crackle, tape hiss, rain, room tone and foley.
  - Prefer files at 44.1 kHz or higher with a clean tail.
  - Keep the Freesound URL and author name for `CREDITS.md`.

### Gaps
- No good CC0 Rhodes exists. Options: FM synthesis (current approach), jRhodes3 as an NC option, or record one (2 velocity layers, every minor third, about an afternoon).

## Size budget

| Item | Format | Target |
|---|---|---|
| Keys instrument | 2 velocity layers, every minor third, 3–5 s notes, mono 32 kHz Ogg/Opus | 2–3 MB each |
| Bass | 1–2 layers | ~1 MB |
| Drum kit | ~40 one-shots | 0.5–1 MB (now: three kits, 69 one-shots, 1.25 MB) |
| Texture loop | 30–60 s stereo | 0.5–1 MB |
| **Total (all kits)** | | **≤ 40 MB native, ≤ 8 MB initial web download** |

For lo-fi, compression artifacts are hidden by the low-pass filter and the noise, so aggressive Ogg/Opus is fine.

## In the app now

Three drum kits (kick, snare, rim, closed and open hat; 2 velocity layers for kick, snare and closed hat; 3 round robins each), from Karoryfer's CC0 kits Big Rusty, Swirly and Unruly: 1.25 MB in `crates/endless-lofi-assets/data/drums.lofikit`, embedded in the binary. Swirly has no side stick, so its rim, and every kit's shaker, stay synthesized.

- **Manifest:** `assets/manifest.toml` lists every source file, its source repository, author and licence, and the treatment. `cargo xtask assets` downloads the files into `training/data/samples/` (gitignored), rebuilds the kit file and prints the credits table. It refuses any licence other than CC0 or public domain.
- **Format:** a small in-house one (`LOFIKIT1`: a header, then 16-bit mono PCM per round robin), so `endless-lofi-assets` needs no decoder dependency. The source FLAC and WAV files are decoded only by the xtask (`claxon`, `hound`).
- **Treatment** (offline, in the xtask): mics mixed, pitched down 2 to 4 semitones by resampling, trimmed to the onset, low-passed at 5 to 6 kHz for hats, tape-saturated, a 1.5 ms softened attack, a fade-out, and quantized to 12 bits at 26.04 kHz (the SP-1200's rate).

Earlier candidates that were not used: Sonic Pi's bundled samples (CC0, from Freesound) are a good source of single hits, but have no round robins.

## Where the files are

```
assets/manifest.toml                    every sampled source file: repository, author, licence, treatment
crates/endless-lofi-assets/data/        the built kits, embedded in the binary (drums.lofikit)
training/data/samples/                  downloaded sources (gitignored; `cargo xtask assets` fills it)
```

Melodic instruments (PLAN.md S5) will follow the same path: listed in the manifest, built by the xtask, and loaded per mood on the web.

Sources for everything above: [REFERENCES.md](REFERENCES.md).
