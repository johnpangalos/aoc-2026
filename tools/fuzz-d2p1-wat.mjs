import { readFileSync } from "node:fs";
const mod = new WebAssembly.Module(readFileSync(process.argv[2]));
function run(input, chunk) {
  let pos = 0, out = "", mem;
  const dv = () => new DataView(mem.buffer);
  const imp = { wasi_snapshot_preview1: {
    fd_read(fd, iovs, n, nr) { const b = dv().getUint32(iovs, true), l = dv().getUint32(iovs + 4, true); const k = Math.min(l, chunk, input.length - pos); new Uint8Array(mem.buffer, b, k).set(input.subarray(pos, pos + k)); pos += k; dv().setUint32(nr, k, true); return 0; },
    fd_write(fd, iovs, n, nw) { const b = dv().getUint32(iovs, true), l = dv().getUint32(iovs + 4, true); const k = Math.max(1, Math.min(l, chunk)); out += Buffer.from(mem.buffer, b, k).toString(); dv().setUint32(nw, k, true); return 0; } } };
  const inst = new WebAssembly.Instance(mod, imp); mem = inst.exports.memory;
  try { inst.exports._start(); } catch (e) { return "TRAP"; }
  if (pos !== input.length) return "DIDNT_READ_ALL";
  return out;
}
// The reference: first line of input.lines(), "roygbv".find(c).unwrap().
function ref(s) {
  if (s.length === 0) return "TRAP";
  let nl = s.indexOf("\n"); let line = nl < 0 ? s : s.slice(0, nl);
  if (nl >= 0 && line.endsWith("\r")) line = line.slice(0, -1);
  let pos = 0, total = 0;
  for (const c of line) { const q = "roygbv".indexOf(c); if (q < 0) return "TRAP"; total += q === pos ? 6 : q > pos ? q - pos : q - pos + 6; pos = total % 6; }
  return total + "\n";
}
let seed = 1; const rnd = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
const pick = a => a[Math.floor(rnd() * a.length)];
let pass = 0, trap = 0;
for (let t = 0; t < 20000; t++) {
  const L = pick([0, 1, 2, 15, 16, 17, 31, 32, 33, 63, 64, 65, Math.floor(rnd() * 3000), Math.floor(rnd() * 200000)]);
  let s = ""; for (let i = 0; i < L; i++) s += pick("roygbv");
  if (rnd() < 0.05 && L) { const i = Math.floor(rnd() * L); s = s.slice(0, i) + pick(["x", "\r", "R", "\0", "\xff", " ", "a"]) + s.slice(i + 1); }
  const tail = pick(["", "\n", "\r\n", "\n\n", "\nroygbv\n", "\r", "\nxyz"]); s += tail;
  const input = Buffer.from(s, "latin1");
  const want = ref(input.toString("latin1")); const got = run(input, pick([1 << 30, 1, 7, 4096, 65536]));
  if (want !== got) { console.log("MISMATCH", JSON.stringify(s.slice(0, 80)), "len", s.length, "want", JSON.stringify(want), "got", JSON.stringify(got)); process.exit(1); }
  if (want === "TRAP") trap++; else pass++;
}
// The 1 MiB cap: exactly 1 MiB works, one byte more traps.
const big = Buffer.alloc(1 << 20, "r".charCodeAt(0)); big[big.length - 1] = 10;
console.log("1MiB", JSON.stringify(run(big, 1 << 30)), "1MiB+1", run(Buffer.concat([big, Buffer.from("\n")]), 1 << 30));
console.log(`ok: ${pass} pass, ${trap} trap as the reference panics`);
