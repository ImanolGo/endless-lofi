// `cargo xtask determinism`: the note hashes of engine.wasm (the web
// build, run by Node's V8), one line per line of the golden file, in its
// format. Usage: node determinism.mjs <engine.wasm> <notes.txt>
import fs from "node:fs";

const [wasmPath, goldenPath] = process.argv.slice(2);
const x = new WebAssembly.Instance(new WebAssembly.Module(fs.readFileSync(wasmPath)), {}).exports;
const MOODS = ["focus", "work", "energize", "relax", "sleep"];

const lines = fs.readFileSync(goldenPath, "utf8").split("\n").filter((l) => l.length);
const seconds = Number(/^# seconds (\d+)/.exec(lines[0])[1]);
console.log(lines[0]);
for (const line of lines.slice(1)) {
  const [mood, seedText] = line.trim().split(/\s+/);
  const seed = BigInt(seedText);
  const hi = Number(seed >> 32n);
  const lo = Number(seed & 0xffffffffn);
  const h = BigInt.asUintN(64, x.lofi_note_hash(hi, lo, MOODS.indexOf(mood), seconds));
  console.log(`${mood.padEnd(9)} ${seedText.padStart(20)} ${h.toString(16).padStart(16, "0")}`);
}

// With a third argument, also render `seconds` of each mood from seed 1
// with the drum kits loaded and write
// them as raw interleaved f32, `<out>/<mood>.f32`, for the native side to
// compare. Usage: node determinism.mjs <engine.wasm> <notes.txt> <out> <seconds>
const [outDir, renderSeconds] = process.argv.slice(4);
if (outDir) {
  const version = x.lofi_current_replay_version();
  for (const [i, mood] of MOODS.entries()) {
    const p = x.lofi_new_versioned(48000, 0, 1, i, version);
    const blocks = Math.round((Number(renderSeconds) * 48000) / 128);
    const all = new Float32Array(blocks * 256);
    for (let b = 0; b < blocks; b++) {
      x.lofi_render(p, 128);
      all.set(new Float32Array(x.memory.buffer, x.lofi_output(p), 256), b * 256);
    }
    x.lofi_free(p);
    fs.writeFileSync(`${outDir}/${mood}.f32`, Buffer.from(all.buffer));
  }
}
