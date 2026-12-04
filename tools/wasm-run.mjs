// Usage: node tools/wasm-run.mjs [--shim] <file.wasm> <input.txt> [runs]
// --shim: use a minimal plain-JS WASI (fd_read/fd_write/proc_exit) instead of
// node:wasi. Cloudflare Workers (where the leaderboard used to run; it now
// runs Wasmtime, timed with tools/wasmtime-bench) has a JS WASI shim like this
// one, so --shim timings are the closer stand-in for it; node:wasi adds
// ~100 us per import at instantiate (V8 Fast-API wrappers) that Workers
// doesn't have.
// Runs a WASI module with the input on stdin and prints its stdout.
// With [runs], also reports the median wall time of instantiate+_start, and
// of _start alone (the solve itself),
// to stderr (a rough stand-in for run-my-wasm's exec-time ranking).
// Run node with --expose-gc when timing: each instance reserves wasm guard
// memory, and without a GC between runs node segfaults after a few dozen.
import { readFileSync, openSync, closeSync } from "node:fs";
import { WASI } from "node:wasi";
const args = process.argv.slice(2);
const shim = args[0] === "--shim";
if (shim) args.shift();
const [wasmPath, inputPath, runsArg] = args;

// Minimal WASI preview1 in JS: stdin is the whole input file, stdout is
// collected and printed once. Enough for aoc.rs and std's startup.
function jsWasi(input, out) {
  let mem, pos = 0;
  const view = () => new DataView(mem.buffer);
  const imports = {
    fd_read(fd, iovs, n, nread) {
      const v = view(); let total = 0;
      for (let i = 0; i < n; i++) {
        const ptr = v.getUint32(iovs + 8 * i, true), len = v.getUint32(iovs + 8 * i + 4, true);
        const chunk = input.subarray(pos, pos + len);
        new Uint8Array(mem.buffer, ptr, chunk.length).set(chunk);
        pos += chunk.length; total += chunk.length;
        if (chunk.length < len) break;
      }
      v.setUint32(nread, total, true); return 0;
    },
    fd_write(fd, iovs, n, nwritten) {
      const v = view(); let total = 0;
      for (let i = 0; i < n; i++) {
        const ptr = v.getUint32(iovs + 8 * i, true), len = v.getUint32(iovs + 8 * i + 4, true);
        out.push(Buffer.from(new Uint8Array(mem.buffer, ptr, len))); total += len;
      }
      v.setUint32(nwritten, total, true); return 0;
    },
    proc_exit(code) { throw { exitCode: code }; },
  };
  return {
    importObject: { wasi_snapshot_preview1: new Proxy(imports, { get: (t, k) => t[k] ?? (() => 52) }) },
    start(inst) {
      mem = inst.exports.memory;
      try { inst.exports._start(); } catch (e) { if (e?.exitCode === undefined) throw e; }
    },
  };
}
const runs = Number(runsArg || 1);
const mod = await WebAssembly.compile(readFileSync(wasmPath));
const input = readFileSync(inputPath);
const devnull = openSync("/dev/null", "w");
const times = [], starts = [];
for (let i = 0; i < runs; i++) {
  const stdin = openSync(inputPath, "r");
  const out = [];
  const wasi = shim ? jsWasi(input, out) : new WASI({ version: "preview1", stdin, stdout: i === 0 ? 1 : devnull, returnOnExit: true });
  const imports = shim ? wasi.importObject : wasi.getImportObject();
  const t0 = process.hrtime.bigint();
  const inst = await WebAssembly.instantiate(mod, imports);
  const t1 = process.hrtime.bigint();
  wasi.start(inst);
  starts.push(Number(process.hrtime.bigint() - t1) / 1e3);
  times.push(Number(process.hrtime.bigint() - t0) / 1e3);
  closeSync(stdin);
  if (shim && i === 0) process.stdout.write(Buffer.concat(out));
  globalThis.gc?.();
}
if (runsArg) {
  const med = (a) => a.sort((x, y) => x - y)[a.length >> 1].toFixed(1);
  console.error(`median ${med(times)} us total, ${med(starts)} us in _start, over ${runs} runs`);
}
