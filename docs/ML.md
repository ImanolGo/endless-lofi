# ML plan (Phase 3, optional)

The rule-based composer is the baseline. An ML model ships only if listeners prefer it in a blind A/B test.

## Scope

- **ML does:** chord progressions and melodies, conditioned on mood and attribute tokens.
- **ML does not:** structure, arrangement, drums, mixing or audio. Those stay procedural. Deep symbolic models are known to be weak at long-term structure, and on-device audio models are far too heavy for endless playback.

## Model

- A small decoder-only transformer, 5–20M parameters (or a GRU as a first baseline).
- **Tokens:** control tokens (`<MOOD_focus> <TEMPO_bin> <MODE_dorian> <DENSITY_bin> <COMPLEX_bin>`), then bar and position tokens, chord symbols as single tokens (root × quality), and melody as pitch relative to the chord root plus duration.
- Attribute tokens are computed automatically from the data (density, chord-extension ratio, mode), so few human mood labels are needed.
- Augment by transposing into all 12 keys.

## Data

| Dataset | Content | License | Use |
|---|---|---|---|
| Hooktheory (via SheetSage release) | ~20k chord+melody segments | CC BY-NC-SA 3.0 | Main source. **Weights trained on it are released as CC BY-NC-SA.** |
| POP909 | Pop piano arrangements, chords, melody | Research use | Extra harmony |
| Lakh MIDI | 176k MIDI files | Collection CC BY 4.0, many files are transcriptions | General pretraining (optional) |
| EMOPIA | 1,087 clips with emotion quadrant labels | CC BY 4.0 (transcriptions) | Mood fine-tuning |
| Rule engine output | Unlimited | Ours | Synthetic data, filtered by human ratings |
| Own / community-written progressions | Small | Ours (CC0) | Lo-fi specificity |

Raw datasets are never committed. Put them in `training/data/` (gitignored) and document download steps in `training/README.md`.

## Training

- PyTorch, with MidiTok or a custom tokenizer.
- Prototype on Kaggle or Colab (free), or a local GPU.
- Real runs on one rented RTX 4090 (RunPod or Vast.ai, about $0.15–0.75/h). Expect a few hours per run, so tens of dollars in total including experiments.
- Track experiments with W&B or TensorBoard. Checkpoint to persistent storage.

## Export to Rust

1. `torch.onnx.export` (static shapes, opset 17+).
2. Simplify with `onnxsim`, then int8 dynamic quantization.
3. Load in Rust with **tract** (pure Rust, works on WASM). Verify op coverage with a dummy model in week 1.
4. Alternative for tiny models: save `.safetensors` and hand-write the forward pass in Rust (zero dependencies).

## Runtime integration

- A composer thread (native) or Web Worker (web) generates 8–16 bars ahead.
- Events go to the audio thread through a lock-free SPSC ring buffer.
- The rule engine stays as the fallback if the model is unavailable or too slow.

## Evaluation

- Objective: chord n-gram diversity, unique-progression ratio per hour, and the share of melody notes in scale and on chord tones.
- Subjective: a blind panel compares 30-minute sessions of rules vs ML. Ship only if ML wins clearly.

Sources for everything above: [REFERENCES.md](REFERENCES.md).
