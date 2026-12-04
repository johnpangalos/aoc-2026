// Interleaved A/B of wasm modules inside workerd, with a minimal JS WASI like tools/ab.mjs.
// GET /?k=100&n=60 (a.wasm, b.wasm and input.bin are bundled by run.mjs)
// Times batches of k instances (workerd's clock ticks in 1 ms) and reports a 10%-trimmed
// mean per instance (instantiate + _start), A and B alternating batch by batch.
import A from "./a.wasm";
import B from "./b.wasm";
import inputBuf from "./input.bin";
function run(mod, input) {
  let mem, pos = 0;
  const v = () => new DataView(mem.buffer);
  const imp = { wasi_snapshot_preview1: {
    fd_read(fd, iovs, n, nr) { const d = v(); let t = 0; for (let i = 0; i < n; i++) { const p = d.getUint32(iovs + 8*i, true), l = d.getUint32(iovs + 8*i + 4, true); const c = input.subarray(pos, pos + l); new Uint8Array(mem.buffer, p, c.length).set(c); pos += c.length; t += c.length; if (c.length < l) break; } d.setUint32(nr, t, true); return 0; },
    fd_write(fd, iovs, n, nw) { const d = v(); let t = 0; for (let i = 0; i < n; i++) t += d.getUint32(iovs + 8*i + 4, true); d.setUint32(nw, t, true); return 0; },
    proc_exit() { throw 0; } } };
  const inst = new WebAssembly.Instance(mod, imp); mem = inst.exports.memory;
  try { inst.exports._start(); } catch (e) { if (e !== 0) throw e; }
}
function answer(mod, input) {
  let mem, pos = 0, out = "";
  const v = () => new DataView(mem.buffer);
  const imp = { wasi_snapshot_preview1: {
    fd_read(fd, iovs, n, nr) { const d = v(); const p = d.getUint32(iovs, true), l = d.getUint32(iovs + 4, true); const c = input.subarray(pos, pos + l); new Uint8Array(mem.buffer, p, c.length).set(c); pos += c.length; d.setUint32(nr, c.length, true); return 0; },
    fd_write(fd, iovs, n, nw) { const d = v(); const p = d.getUint32(iovs, true), l = d.getUint32(iovs + 4, true); out += new TextDecoder().decode(new Uint8Array(mem.buffer, p, l)); d.setUint32(nw, l, true); return 0; },
    proc_exit() { throw 0; } } };
  const inst = new WebAssembly.Instance(mod, imp); mem = inst.exports.memory;
  try { inst.exports._start(); } catch (e) { if (e !== 0) throw e; }
  return out.trim();
}
const tmean = a => { a.sort((x, y) => x - y); const c = Math.floor(a.length * 0.1); const b = a.slice(c, a.length - c); return b.reduce((s, x) => s + x, 0) / b.length; };
export default { async fetch(req) {
  const q = new URL(req.url).searchParams;
  const input = new Uint8Array(inputBuf);
  const k = +(q.get("k") || 100), n = +(q.get("n") || 60);
  const ansA = answer(A, input), ansB = answer(B, input);
  for (let i = 0; i < 20; i++) { run(A, input); run(B, input); }
  const t = [[], []];
  for (let r = 0; r < n; r++) for (const o of (r & 1 ? [1, 0] : [0, 1])) {
    const m = o ? B : A; const t0 = performance.now();
    for (let i = 0; i < k; i++) run(m, input);
    t[o].push((performance.now() - t0) * 1000 / k);
  }
  return new Response(`A ${tmean(t[0]).toFixed(1)} us  B ${tmean(t[1]).toFixed(1)} us  (answers ${ansA} / ${ansB})\n`);
} };
