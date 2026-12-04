// Interleaved A/B of two wasm modules under a minimal JS WASI (like Cloudflare Workers').
// The board runs Wasmtime: for board timing use tools/wasmtime-bench/ab.sh.
// Usage: node --expose-gc tools/ab.mjs a.wasm b.wasm input.txt rounds   (prints median total per module)
import { readFileSync } from "node:fs";
const [A, B, inp, R] = process.argv.slice(2);
const input = readFileSync(inp);
const mods = [await WebAssembly.compile(readFileSync(A)), await WebAssembly.compile(readFileSync(B))];
function run(mod) {
  let mem, pos = 0;
  const v = () => new DataView(mem.buffer);
  const imp = { wasi_snapshot_preview1: {
    fd_read(fd, iovs, n, nr) { const d = v(); let t = 0; for (let i = 0; i < n; i++) { const p = d.getUint32(iovs + 8*i, true), l = d.getUint32(iovs + 8*i + 4, true); const c = input.subarray(pos, pos + l); new Uint8Array(mem.buffer, p, c.length).set(c); pos += c.length; t += c.length; if (c.length < l) break; } d.setUint32(nr, t, true); return 0; },
    fd_write(fd, iovs, n, nw) { const d = v(); let t = 0; for (let i = 0; i < n; i++) t += d.getUint32(iovs + 8*i + 4, true); d.setUint32(nw, t, true); return 0; },
    proc_exit() { throw 0; } } };
  const t0 = process.hrtime.bigint();
  const inst = new WebAssembly.Instance(mod, imp); mem = inst.exports.memory;
  try { inst.exports._start(); } catch (e) { if (e !== 0) throw e; }
  return Number(process.hrtime.bigint() - t0) / 1e3;
}
const t = [[], []];
for (let r = 0; r < +R; r++) { const o = r & 1; t[o].push(run(mods[o])); t[1-o].push(run(mods[1-o])); globalThis.gc(); }
const med = a => a.sort((x, y) => x - y)[a.length >> 1].toFixed(1);
console.log(`A ${med(t[0])} us  B ${med(t[1])} us`);
