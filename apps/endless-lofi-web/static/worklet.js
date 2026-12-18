// endless-lofi's AudioWorklet. Platform glue only (AGENTS.md rule 1): it
// instantiates the engine (engine.wasm, built from crates/endless-lofi-wasm),
// pulls one block from it per callback, forwards the commands the UI posts
// (control::Words as five numbers), and posts the engine's status back as
// JSON bytes. It also loads the files the page fetches after the music
// starts (keys.lofikit, the sampled instruments, and beds/<name>.lofikit, a
// place's recorded bed), one after another: each copied into the engine's
// memory and loaded a recording at a time, one piece per block, so no block
// runs late. No musical logic lives here.

const BLOCK = 128; // frames per lofi_render call (endless_lofi_wasm::BLOCK_FRAMES)
const STATUS_EVERY = 25; // blocks between status posts: ~15 a second at 48 kHz
const STATUS_EVERY_HIDDEN = 750; // ~2 s while the page is hidden
const KEYS_COPY = 512 * 1024; // bytes of a .lofikit file copied in per block
// Blocks a scratch player renders in the constructor, before the music: the
// browser compiles each wasm function on its first call, which made the
// first real block take a whole block's time (docs/PLAN3.md R0).
const WARM_BLOCKS = 8;

class EndlessLofi extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const o = options.processorOptions;
    // Synchronous compile is allowed off the main thread.
    const module = new WebAssembly.Module(o.wasm);
    this.x = new WebAssembly.Instance(module, {}).exports;
    // Warm up on a scratch player of the same seed and mood, then free it:
    // the real one starts on compiled code, in the memory the scratch used.
    const create = this.x.lofi_new_versioned || this.x.lofi_new;
    const args = [sampleRate, o.seedHi >>> 0, o.seedLo >>> 0, o.mood >>> 0, o.version >>> 0];
    const scratch = create(...args);
    for (let i = 0; i < WARM_BLOCKS; i++) this.x.lofi_render(scratch, BLOCK);
    this.x.lofi_free(scratch);
    this.player = create(...args);
    this.every = STATUS_EVERY;
    // Files to load (the instruments, then places' beds), one at a time.
    this.queue = [];
    this.keys = null;
    this.count = 0;
    this.bind();
    this.port.onmessage = (e) => {
      const d = e.data;
      if (d && d.keys instanceof ArrayBuffer) {
        this.queue.push(new Uint8Array(d.keys));
        if (!this.keys) this.nextKeys();
      } else if (typeof d === "boolean") {
        this.every = d ? STATUS_EVERY_HIDDEN : STATUS_EVERY;
      } else if (d && d.length === 5) {
        this.x.lofi_apply(this.player, d[0] >>> 0, d[1] >>> 0, d[2] >>> 0, d[3], d[4]);
      }
    };
  }

  // Start loading the next file in the queue, if any.
  nextKeys() {
    this.keys = this.queue.shift() || null;
    if (!this.keys) return;
    this.keysAt = 0;
    this.keysPtr = this.x.lofi_keys_buffer(this.player, this.keys.length);
    if (this.x.memory.buffer !== this.memory) this.bind();
  }

  // One piece of loading the instruments: copy the next chunk of the file
  // in, or once it is all there, let the engine decode one recording.
  loadKeys() {
    if (this.keysAt < this.keys.length) {
      const end = Math.min(this.keysAt + KEYS_COPY, this.keys.length);
      new Uint8Array(this.x.memory.buffer, this.keysPtr + this.keysAt, end - this.keysAt).set(
        this.keys.subarray(this.keysAt, end),
      );
      this.keysAt = end;
      return;
    }
    const more = this.x.lofi_keys_step(this.player);
    if (this.x.memory.buffer !== this.memory) this.bind();
    if (more !== 1) {
      if (more < 0) console.warn("endless-lofi: a .lofikit file is not valid; keeping the synth voices");
      this.nextKeys();
    }
  }

  // A view of the engine's output buffer, rebuilt if wasm memory grows.
  bind() {
    this.memory = this.x.memory.buffer;
    this.out = new Float32Array(this.memory, this.x.lofi_output(this.player), 2 * BLOCK);
  }

  process(_inputs, outputs) {
    const channels = outputs[0];
    const left = channels[0];
    const right = channels.length > 1 ? channels[1] : null;
    for (let start = 0; start < left.length; start += BLOCK) {
      const n = Math.min(BLOCK, left.length - start);
      this.x.lofi_render(this.player, n);
      if (this.x.memory.buffer !== this.memory) this.bind();
      const out = this.out;
      for (let i = 0; i < n; i++) {
        if (right) {
          left[start + i] = out[2 * i];
          right[start + i] = out[2 * i + 1];
        } else {
          left[start + i] = 0.5 * (out[2 * i] + out[2 * i + 1]);
        }
      }
    }
    if (this.keys) this.loadKeys();
    if (++this.count >= this.every) {
      this.count = 0;
      const ptr = this.x.lofi_status(this.player);
      const len = this.x.lofi_status_len(this.player);
      if (this.x.memory.buffer !== this.memory) this.bind();
      // TextDecoder is not available in worklets: the UI decodes.
      this.port.postMessage(new Uint8Array(this.x.memory.buffer, ptr, len).slice());
    }
    return true;
  }
}

registerProcessor("endless-lofi", EndlessLofi);
