# Switches for A/B renders

Every switch keeps the composition the same unless its line says otherwise: each choice draws from its own random stream, so switching one thing off doesn't move the rest. Read the comment above each `env::var` in `crates/endless-lofi-core/examples/render_wav.rs` for the exact syntax. **That file is the source of truth:** if this list disagrees with it, the code wins, so fix this file.

## Environment variables for `render_wav`

| Variable | What it does | Typical use |
|---|---|---|
| `ENDLESS_LOFI_KIT=<kit>` | Plays one drum kit on every track (for example `virtuosity`) | Compare kits; the music is the same |
| `ENDLESS_LOFI_808=1` | The synthesized voices only: no samples at all (drums and keys) | Synthesized against sampled |
| `ENDLESS_LOFI_KEYS=synth\|sampled\|<name>` | Forces the e-piano part on every track: the synth, each track's sampled pick, or one named instrument (only that one loaded, such as `upright piano`) | Sample against synth (E2's tournament) |
| `ENDLESS_LOFI_RESAMPLE=<semitones>` | "Resamples" the sampled keys part by that many semitones on every track (0: never) | Hear the resample trick on its own |
| `ENDLESS_LOFI_PERC=off` or `=<part>` | No hand percussion, or one part on every track (such as `tumbao`) | Isolate percussion |
| `ENDLESS_LOFI_GROOVE=off` | The drums with the hand-written feel alone, without the drummers' templates | Hear what the templates add |
| `ENDLESS_LOFI_TEXTURES=rain=1,hiss=0.8` | Pins texture levels as the sliders do, on every track | Hear one texture alone, or none |
| `ENDLESS_LOFI_BEDS=off` | The synthesized beds instead of the recorded ones | Recorded against synthesized textures |
| `ENDLESS_LOFI_PLACE=room\|train\|beach\|rooftop` | The room tone of that place, as if the listener picked the scene (otherwise the mood's place) | Place beds |
| `ENDLESS_LOFI_DROP=<name>` | Leaves that sampled instrument out (such as `tenor sax`): its tracks play the synth it stands in for | Hear one recording's contribution |
| `ENDLESS_LOFI_AT="40:relax,80:skip,120:seed=7"` | Changes the mood, skips or takes a new seed at those seconds, as a listener would | Hear transitions and listener switches |

## Variations off, from the first track

`Engine::new_without(sr, seed, mood, &[variation])` switches round-2 variations off. `cargo xtask loopcost [seconds] [seeds] [variation ...]` measures per-track loop corr with each one off in turn. With none off, the output is bit-identical to `Engine::new`.

The variations (K2 and K3): `detune`, `drift`, `tempo`, `phrase`, `form`, `fills`, `chops`, `perc-b`, `counter`, `textures`, `tape`, `drummer`, `variants`, `perc`, `bass-vary`. What each one costs is in SOUND.md, "Loop-likeness: what each variation costs".

## Stems and tests

- `Engine::render_stems` gives the drum bus and the rest separately. The audit's drums/music row uses it. Use it to check masking or the balance of one bus.
- `cargo run --release --example instruments` renders instruments on their own (see the example's help).
- Golden files: `GOLDEN=bless cargo test -p endless-lofi-core --test golden_fx` (effects) and `--test determinism` (composed notes) rewrite them after an intended change. Their RMS and peak columns show what moved.

## Blind A/B for the owner

For a blind comparison, render both versions with the same seed and length, match their loudness (`cargo xtask loudness` on each, then adjust), name the files `A` and `B` in a random order, and record which is which in a `.txt` the owner reads only after answering. Never put the version names in the file names they listen to.
