// Usage: node tools/wasm-run.mjs <file.wasm> <input.txt> [runs]
// Runs a WASI module with the input on stdin and prints its stdout.
// With [runs], also reports the median wall time of instantiate+_start
// to stderr (a rough stand-in for run-my-wasm's exec-time ranking).
// Run node with --expose-gc when timing: each instance reserves wasm guard
// memory, and without a GC between runs node segfaults after a few dozen.
import { readFileSync, openSync, closeSync } from "node:fs";
import { WASI } from "node:wasi";
const [wasmPath, inputPath, runsArg] = process.argv.slice(2);
const runs = Number(runsArg || 1);
const mod = await WebAssembly.compile(readFileSync(wasmPath));
const devnull = openSync("/dev/null", "w");
const times = [];
for (let i = 0; i < runs; i++) {
  const stdin = openSync(inputPath, "r");
  const wasi = new WASI({ version: "preview1", stdin, stdout: i === 0 ? 1 : devnull, returnOnExit: true });
  const t0 = process.hrtime.bigint();
  const inst = await WebAssembly.instantiate(mod, wasi.getImportObject());
  wasi.start(inst);
  times.push(Number(process.hrtime.bigint() - t0) / 1e3);
  closeSync(stdin);
  globalThis.gc?.();
}
if (runsArg) {
  times.sort((a, b) => a - b);
  console.error(`median ${times[times.length >> 1].toFixed(1)} us over ${runs} runs`);
}
