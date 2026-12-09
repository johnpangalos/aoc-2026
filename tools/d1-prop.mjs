// Usage: node tools/d1-prop.mjs <part> <opt.wasm> [base.wasm] [N=1000] [seed=1]
// Property test for day 1's wasm builds: on hostile inputs plus N seeded
// random ones, each fed through fd_read in several ways (whole buffers, one
// byte at a time, odd sizes that split lines mid-number), the module must
// print exactly what a plain model of the puzzle gives, or trap where the
// model says it must (a byte that is no digit or line ending, a number of
// 1000 or more, input past 1 MiB). With base.wasm (an older build), that one
// must do the same on every run. Unlike tools/fuzz.mjs this needs no
// reference binary and decides ties like the opt does (part 1: the larger
// number wins, part 2: the smaller), so tied inputs are checked too.
// Prints the first failing input's name and saves it to
// target/fuzz/d1-prop-pP.txt.
import { spawnSync } from "node:child_process";
import { readFileSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// Each wasm instance reserves guard memory; without a GC after each one, node
// segfaults after a few dozen. Re-run with --expose-gc if it's missing.
if (!globalThis.gc) {
  const r = spawnSync(process.execPath, ["--expose-gc", "--no-warnings", ...process.argv.slice(1)], { stdio: "inherit" });
  process.exit(r.status ?? 1);
}

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const P = Number(args[0]);
const wasms = args.slice(1).filter((a) => a.endsWith(".wasm"));
const [N = 1000, seed = 1] = args.slice(1 + wasms.length).map(Number);
if (![1, 2].includes(P) || wasms.length < 1 || wasms.length > 2 || !(N >= 0)) {
  console.error("usage: node tools/d1-prop.mjs <part> <opt.wasm> [base.wasm] [N=1000] [seed=1]");
  process.exit(2);
}
const mods = wasms.map((w) => new WebAssembly.Module(readFileSync(w)));
const CAP = 2 ** 20;

// ---- the model: "ok <answer>" or "TRAP"
function model(input) {
  if (input.length > CAP) return "TRAP";
  const counts = new Uint32Array(1000);
  let n = 0, digits = false, bad = false;
  const end = () => { if (digits) { if (n >= 1000) bad = true; else counts[n]++; } n = 0; digits = false; };
  for (const b of input) {
    if (b >= 48 && b <= 57) { n = Math.min(n * 10 + b - 48, 1e6); digits = true; }
    else if (b === 10 || b === 13) end();
    else return "TRAP";
  }
  end();
  if (bad) return "TRAP";
  const seen = [...counts.keys()].filter((k) => counts[k]);
  seen.sort((a, b) => (P === 1 ? counts[b] - counts[a] || b - a : counts[a] - counts[b] || a - b));
  return `ok ${seen.slice(0, 3).reduce((p, k) => p * k, 1)}`;
}

// ---- one run; `limit()` is the most bytes the next fd_read hands out
function run(mod, input, limit) {
  let mem, pos = 0, out = "";
  const d = () => new DataView(mem.buffer);
  const imp = { wasi_snapshot_preview1: {
    fd_read(fd, iovs, n, nread) {
      const p = d().getUint32(iovs, true), l = Math.min(d().getUint32(iovs + 4, true), limit());
      const c = input.subarray(pos, pos + l);
      new Uint8Array(mem.buffer, p, c.length).set(c); pos += c.length;
      d().setUint32(nread, c.length, true); return 0;
    },
    fd_write(fd, iovs, n, nwritten) {
      const p = d().getUint32(iovs, true), l = d().getUint32(iovs + 4, true);
      out += Buffer.from(mem.buffer, p, l).toString("latin1");
      d().setUint32(nwritten, l, true); return 0;
    },
  } };
  try {
    const inst = new WebAssembly.Instance(mod, imp);
    mem = inst.exports.memory;
    inst.exports._start();
    if (pos !== input.length) return `stopped reading at ${pos}`;
    return out.endsWith("\n") ? `ok ${out.slice(0, -1)}` : `no newline: ${JSON.stringify(out)}`;
  } catch (e) {
    return e instanceof WebAssembly.RuntimeError ? "TRAP" : `ERROR ${e}`;
  } finally { globalThis.gc(); }
}

// ---- seeded inputs (mulberry32, as in fuzz.mjs)
let s = seed >>> 0;
const rnd = () => { s = (s + 0x6d2b79f5) >>> 0; let t = s; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32; };
const int = (a, b) => a + Math.floor(rnd() * (b - a + 1));
const pick = (a) => a[Math.floor(rnd() * a.length)];
const shuffle = (a) => { for (let i = a.length - 1; i > 0; i--) { const j = int(0, i); [a[i], a[j]] = [a[j], a[i]]; } return a; };
const rep = (n, c) => Array(c).fill(n);
const text = (ls, sep = "\n", trail = true) => ls.join(sep) + (trail && ls.length ? sep : "");

function hostile() {
  const three = [100, 101, 101, 102, 102, 102];
  const mib = shuffle([...rep(777, 70000), ...Array.from({ length: 262144 - 70000 }, () => int(100, 999))]);
  return [
    ["empty", ""], ["newline only", "\n"], ["one line", "123\n"], ["one line, no newline", "123"],
    ["one line, CRLF", "123\r\n"], ["CRLF, no final newline", "123\r\n456\r\n456"],
    ["no final newline", text([...three, 999], "\n", false)],
    ["255 lines of one number", text(shuffle([...rep(500, 255), ...three]))],
    ["256 lines of one number", text(shuffle([...rep(500, 256), ...three]))],
    ["257 lines of one number", text(shuffle([...rep(500, 257), ...three]))],
    ["256 lines each of two neighbours", text(shuffle([...rep(500, 256), ...rep(501, 256), ...three]))],
    ["300 lines of 999 and of 0", text(shuffle([...rep(999, 300), ...rep("000", 300), ...three]))],
    ["600 lines of four neighbours", text([...rep(997, 600), ...rep(998, 600), ...rep(999, 600), ...rep(996, 600), ...three])],
    ["256 lines, CRLF", text(shuffle([...rep(500, 256), ...three]), "\r\n")],
    ["256 short lines", text(shuffle([...rep(5, 256), ...rep(77, 300), 1, 2, 2]))],
    ["70000 lines of one number", text([...rep(777, 70000), ...three])],
    ["70000 lines of one number, shuffled in", text(shuffle([...rep(777, 70000), ...rep(778, 300), ...three]))],
    ["exactly 1 MiB", text(mib)], ["1 MiB + 1", text(mib) + "\n"], ["1 MiB + 1 digit", text(mib) + "1"],
    ["a letter", "123\n12a\n"], ["a space", "123 \n"], ["1000", "999\n1000\n"], ["1000, no newline", "999\n1000"],
    ["a long number", "123\n99999999999999999999\n"], ["a letter after 64 good lines", "123\n".repeat(64) + "x23\n"],
    ["blank lines", "\n\n123\n\n456\n456\n\n"],
  ];
}

// Random inputs: mostly 3-digit lines like the real one, with sizes near the
// block and buffer sizes, and now and then other widths, CRLF, a missing
// final newline or a few numbers on hundreds of lines.
function random() {
  const kind = pick(["plain", "plain", "plain", "ties", "widths", "lead0", "heavy", "heavy"]);
  const [lo, hi] = kind === "widths" ? pick([[0, 9], [0, 99], [0, 999]]) : [100, 999];
  const pool = shuffle(Array.from({ length: hi - lo + 1 }, (_, i) => lo + i)).slice(0, pick([1, 2, 3, 4, 7, 20, 300, 900]));
  const len = pick([int(0, 40), int(0, 300), 768 + int(-3, 3), 1536 + int(-20, 20), int(0, 3000), int(0, 12000)]);
  const ls = Array.from({ length: len }, () => pick(pool));
  if (kind === "ties") ls.length = Math.min(len, 3 * pool.length);
  if (kind === "heavy") for (let k = int(1, 3); k--;) ls.push(...rep(pick(pool), int(250, 700)));
  shuffle(ls);
  return text(ls.map((n) => (kind === "lead0" ? String(n).padStart(3, "0") : String(n))), rnd() < 0.15 ? "\r\n" : "\n", rnd() < 0.8);
}

// How fd_read hands the input out, as [name, make]: make() gives a function
// that says how many bytes the next call may return.
function readings(len) {
  const fixed = (k) => [`${k} at a time`, () => () => k];
  // An LCG of its own, so drawing sizes doesn't shift the input generator.
  const mixed = () => {
    let t = (seed ^ len) >>> 0;
    return () => { t = (Math.imul(t, 1664525) + 1013904223) >>> 0; return 1 + (t >>> 8) % [5, 70, 3100, 9000][t >>> 30]; };
  };
  // One byte at a time is a million calls on the largest inputs: those
  // only get the sizes near the buffer's.
  const small = len <= 20000 ? [1, 3, 7, 63, 65] : [];
  return [["whole buffers", () => () => 2 ** 30], ["mixed sizes", mixed], ...small.map(fixed), fixed(3071)];
}

const cases = hostile().map(([name, t]) => [`hostile: ${name}`, t]);
for (let i = 0; i < N; i++) cases.push([`random #${i}`, random()]);
let runs = 0;
for (const [name, t] of cases) {
  const input = Buffer.from(t);
  const want = model(input);
  // Hostile inputs get every reading; random ones rotate through them.
  const ways = readings(input.length);
  for (const [way, limit] of name.startsWith("hostile") ? ways : [ways[runs % ways.length]]) {
    const got = mods.map((m) => run(m, input, limit()));
    runs++;
    if (got.every((g) => g === want)) continue;
    mkdirSync(join(root, "target/fuzz"), { recursive: true });
    const repro = join(root, `target/fuzz/d1-prop-p${P}.txt`);
    writeFileSync(repro, input);
    console.log(`MISMATCH on ${name} (${input.length} B), read ${way}; saved to ${repro}`);
    console.log(`  model: ${want}`);
    got.forEach((g, k) => console.log(`  ${wasms[k]}: ${g.slice(0, 200)}`));
    process.exit(1);
  }
}
console.log(`ok day 1 part ${P}: ${cases.length} inputs (${cases.length - N} hostile, ${N} random, seed ${seed}), ${runs} runs, ${wasms.length} module(s)`);
