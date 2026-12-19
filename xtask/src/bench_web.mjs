// `cargo xtask bench --web`: engine.wasm in Node, driven as
// apps/endless-lofi-web/static/worklet.js drives it (docs/PLAN3.md R0).
//
// Node runs WebAssembly with V8, Chrome's engine. Per seed the module is
// compiled afresh, as on a page load, and set up as the worklet's
// constructor does (a scratch player renders WARM_BLOCKS and is freed;
// that time is reported as the start); then the player renders 128-frame
// blocks at 48 kHz. From the first block it loads keys.lofikit as
// the worklet does: 512 KiB copied in per block, then one `lofi_keys_step`
// per block. It reads the status every 25 blocks. Each callback (render,
// loading, status) is timed whole, as the audio thread would see it.
//
// Usage: node --expose-gc bench_web.mjs engine.wasm keys.lofikit seconds seeds
// Prints one line per mood: name, real-time factor, whether that is from
// the thread's CPU time, p99, p99.9 and worst callback as a share of the
// block, the seed and second of the worst, the longest loading step in
// ms, the number of loading steps, the worst callback once the
// instruments are in, the seconds loading took, and the engine's memory
// at the end in MiB (the most of any seed), the longest start in ms, and
// the blocks a garbage collection paused and the longest of them.
//
// The worst blocks leave out those a collection overlapped: Node reports
// each with its start and length, and the bench's own allocations (a
// module compiled per seed) cause most, where the worklet allocates a few
// bytes a status. They are counted on their own.

import fs from "node:fs";
import { PerformanceObserver } from "node:perf_hooks";

const [wasmPath, keysPath, secondsArg, seedsArg] = process.argv.slice(2);
const seconds = Number(secondsArg);
const seeds = Number(seedsArg);
const BLOCK = 128;
const SR = 48000;
const KEYS_COPY = 512 * 1024;
const STATUS_EVERY = 25;
const WARM_BLOCKS = 8; // as worklet.js
const MOODS = ["focus", "work", "energize", "relax", "sleep"];

const wasm = fs.readFileSync(wasmPath);
const keys = new Uint8Array(fs.readFileSync(keysPath));
const blockMs = (BLOCK / SR) * 1000;
const blocks = Math.ceil((seconds * SR) / BLOCK);
// CPU time of this thread where Node has it (23.9 and later), else wall.
const threadCpu = typeof process.threadCpuUsage === "function";
// Garbage collections, delivered between seeds.
const gcs = [];
new PerformanceObserver((list) => {
  for (const e of list.getEntries()) gcs.push([e.startTime, e.startTime + e.duration]);
}).observe({ entryTypes: ["gc"] });
const cpuNow = () => {
  if (threadCpu) {
    const u = process.threadCpuUsage();
    return (u.user + u.system) / 1000;
  }
  return performance.now();
};

for (let mood = 0; mood < MOODS.length; mood++) {
  const times = new Float64Array(blocks * seeds);
  let n = 0;
  let gcBlocks = 0;
  let gcWorst = 0;
  let work = 0;
  let worst = 0;
  let worstAt = [1, 0];
  let stepWorst = 0;
  let steps = 0;
  let steady = 0;
  let loadS = 0;
  let memory = 0;
  let start = 0;
  for (let seed = 1; seed <= seeds; seed++) {
    // The worklet has one player; here the last seed's, and its memory,
    // are garbage. Collect them now, not in a timed block (`--expose-gc`).
    if (globalThis.gc) globalThis.gc();
    const t0 = performance.now();
    const x = new WebAssembly.Instance(new WebAssembly.Module(wasm), {}).exports;
    const version = x.lofi_current_replay_version();
    const scratch = x.lofi_new_versioned(SR, 0, seed, mood, version);
    for (let i = 0; i < WARM_BLOCKS; i++) x.lofi_render(scratch, BLOCK);
    x.lofi_free(scratch);
    const p = x.lofi_new_versioned(SR, 0, seed, mood, version);
    start = Math.max(start, performance.now() - t0);
    let keysPtr = x.lofi_keys_buffer(p, keys.length);
    let keysAt = 0;
    let loading = true;
    let count = 0;
    const starts = new Float64Array(blocks);
    const own = new Float64Array(blocks);
    // Blocks once the instruments are in, from this one on.
    let loadedFrom = blocks;
    const cpu0 = cpuNow();
    for (let b = 0; b < blocks; b++) {
      const t = performance.now();
      starts[b] = t;
      x.lofi_render(p, BLOCK);
      if (loading) {
        if (keysAt < keys.length) {
          const end = Math.min(keysAt + KEYS_COPY, keys.length);
          new Uint8Array(x.memory.buffer, keysPtr + keysAt, end - keysAt).set(keys.subarray(keysAt, end));
          keysAt = end;
        } else {
          const s = performance.now();
          const more = x.lofi_keys_step(p);
          stepWorst = Math.max(stepWorst, performance.now() - s);
          steps++;
          if (more !== 1) {
            if (more < 0) throw new Error("keys.lofikit is not valid");
            loading = false;
            loadedFrom = b + 1;
            loadS = Math.max(loadS, ((b + 1) * BLOCK) / SR);
          }
        }
      }
      if (++count >= STATUS_EVERY) {
        count = 0;
        const ptr = x.lofi_status(p);
        const len = x.lofi_status_len(p);
        new Uint8Array(x.memory.buffer, ptr, len).slice();
      }
      const d = performance.now() - t;
      times[n++] = d;
      own[b] = d;
    }
    work += cpuNow() - cpu0;
    // Let the observer deliver this seed's collections, then score the
    // blocks none of them overlapped.
    await new Promise((resolve) => setImmediate(resolve));
    let g = 0;
    gcs.sort((a, b) => a[0] - b[0]);
    for (let b = 0; b < blocks; b++) {
      const [t0, t1] = [starts[b], starts[b] + own[b]];
      while (g < gcs.length && gcs[g][1] < t0) g++;
      if (g < gcs.length && gcs[g][0] <= t1) {
        gcBlocks++;
        gcWorst = Math.max(gcWorst, own[b]);
        continue;
      }
      if (b >= loadedFrom) steady = Math.max(steady, own[b]);
      if (own[b] > worst) {
        worst = own[b];
        worstAt = [seed, (b * BLOCK) / SR];
      }
    }
    gcs.length = 0;
    memory = Math.max(memory, x.memory.buffer.byteLength / 1048576);
    if (loading) throw new Error(`keys still loading after ${seconds} s`);
  }
  times.sort();
  const q = (f) => times[Math.min(n - 1, Math.floor(n * f))] / blockMs;
  const rtf = (seconds * seeds * 1000) / work;
  console.log(
    [MOODS[mood], rtf, threadCpu ? 1 : 0, q(0.99), q(0.999), worst / blockMs, worstAt[0], worstAt[1], stepWorst, steps, steady / blockMs, loadS, memory, start, gcBlocks, gcWorst / blockMs].join(" "),
  );
}
