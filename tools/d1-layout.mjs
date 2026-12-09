// Usage: node tools/d1-layout.mjs [a.wasm...]
// Checks the memory layout day 1's opt builds are meant to have on the board
// (default: wasm/day_01_part_{1,2}_opt.wasm, on day_01/input.txt): one wasm
// page of memory, no data segment, no globals, and a run that leaves exactly
// one 4 KiB page non-zero with at most 4 fd_read calls and 1 fd_write. A
// fresh 4 KiB page costs more than a read on the board's x86 Wasmtime
// (FEATURE_FLOW.md), so a change that spills onto a second page must fail here.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const paths = process.argv.slice(2);
if (!paths.length) paths.push(...[1, 2].map((p) => join(root, `wasm/day_01_part_${p}_opt.wasm`)));
const input = readFileSync(join(root, "day_01/input.txt"));

// Section ids present in the binary, and the memory's initial size in pages.
function sections(bytes) {
  let i = 8;
  const leb = () => { let v = 0, s = 0, b; do { b = bytes[i++]; v |= (b & 127) << s; s += 7; } while (b & 128); return v >>> 0; };
  const ids = new Set();
  let memories = 0, initial;
  while (i < bytes.length) {
    const id = bytes[i++], size = leb(), end = i + size;
    ids.add(id);
    if (id === 5) { memories = leb(); i++; initial = leb(); }
    i = end;
  }
  return { ids, memories, initial };
}

// Runs the module on the input; counts WASI calls and non-zero 4 KiB pages.
function run(mod) {
  let mem, pos = 0, reads = 0, writes = 0;
  const io = (count, fn) => (fd, iovs, n, done) => {
    count();
    const d = new DataView(mem.buffer); let t = 0;
    for (let k = 0; k < n; k++) t += fn(d.getUint32(iovs + 8 * k, true), d.getUint32(iovs + 8 * k + 4, true));
    d.setUint32(done, t, true); return 0;
  };
  const inst = new WebAssembly.Instance(mod, { wasi_snapshot_preview1: {
    fd_read: io(() => reads++, (p, l) => { const c = input.subarray(pos, pos + l); new Uint8Array(mem.buffer, p, c.length).set(c); pos += c.length; return c.length; }),
    fd_write: io(() => writes++, (p, l) => l),
  } });
  mem = inst.exports.memory;
  inst.exports._start();
  const pages = new Set();
  new Uint8Array(mem.buffer).forEach((b, k) => { if (b) pages.add(k >> 12); });
  return { reads, writes, pages: pages.size };
}

let fail = 0;
for (const path of paths) {
  const bytes = readFileSync(path);
  const mod = new WebAssembly.Module(bytes);
  const { ids, memories, initial } = sections(bytes);
  const { reads, writes, pages } = run(mod);
  const bad = [];
  if (memories !== 1 || initial !== 1) bad.push(`memory: ${memories} declared, ${initial} initial pages (want 1 of 1 page)`);
  if (ids.has(11) || ids.has(12)) bad.push("has a data segment");
  if (ids.has(6) || [...WebAssembly.Module.imports(mod), ...WebAssembly.Module.exports(mod)].some((x) => x.kind === "global")) bad.push("has a global");
  if (pages !== 1) bad.push(`${pages} non-zero 4 KiB pages (want 1)`);
  if (reads > 4) bad.push(`${reads} fd_read calls (want at most 4)`);
  if (writes !== 1) bad.push(`${writes} fd_write calls (want 1)`);
  console.log(`${bad.length ? "FAIL" : "ok  "} ${path}: reads=${reads} writes=${writes} pages4k=${pages}${bad.map((b) => `\n     ${b}`).join("")}`);
  if (bad.length) fail = 1;
}
process.exit(fail);
