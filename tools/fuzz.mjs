// Usage: node tools/fuzz.mjs <day> <part> [N=2000] [seed=1]
// Differential fuzzing of day_NN/part_P_opt.rs against the reference
// day_NN/part_P.rs: the day's edge cases plus N seeded random inputs, each
// run through the reference (native, release), the opt (native, debug, so
// overflow checks are on) and the opt's wasm under a minimal JS WASI shim
// (like Cloudflare Workers'). Stops at the first mismatch and saves the input
// to target/fuzz/repro-dD-pP.txt. Same day, part, N and seed: same inputs.
// Inputs the reference rejects (it panics) are skipped and counted; so are
// day 1 inputs with a tie at 3rd place, where the reference's answer depends
// on FxHashMap iteration order. Inputs stay within the 1 MiB wasm cap.
import { spawnSync } from "node:child_process";
import { readFileSync, readdirSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// Each wasm instance reserves guard memory; without a GC after each one, node
// segfaults after a few dozen. Re-run with --expose-gc if it's missing.
if (!globalThis.gc) {
  const r = spawnSync(process.execPath, ["--expose-gc", "--no-warnings", ...process.argv.slice(1)], { stdio: "inherit" });
  process.exit(r.status ?? 1);
}

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const [D, P] = process.argv.slice(2, 4).map(Number);
const N = Number(process.argv[4] ?? 2000), seed = Number(process.argv[5] ?? 1);
if (![1, 2, 3, 4, 5, 6, 7].includes(D) || ![1, 2].includes(P) || !(N >= 0)) {
  console.error("usage: node tools/fuzz.mjs <day> <part> [N=2000] [seed=1]");
  process.exit(2);
}
const dd = `day_0${D}`, tag = `d${D}-p${P}`, out = join(root, "target/fuzz");
mkdirSync(out, { recursive: true });

// ---- builds
function sh(cmd, args, env = {}) {
  const r = spawnSync(cmd, args, { cwd: root, env: { ...process.env, ...env }, stdio: ["ignore", "ignore", "inherit"] });
  if (r.status !== 0) { console.error(`build failed: ${cmd} ${args.join(" ")}`); process.exit(2); }
}
function native(src, name, release) {
  const dir = join(out, name);
  sh("cargo", ["-Zscript", "-Zunstable-options", "build", "--quiet", ...(release ? ["--release"] : []),
    "--manifest-path", src, "--artifact-dir", dir], { CARGO_TARGET_DIR: join(out, `target-${name}`) });
  return join(dir, readdirSync(dir).find((f) => !f.endsWith(".d")));
}
console.error(`building ${dd} part ${P} (reference, opt native, opt wasm)...`);
const refBin = native(`${dd}/part_${P}.rs`, `ref-${tag}`, true);
const optBin = native(`${dd}/part_${P}_opt.rs`, `opt-${tag}`, false);
sh("./build-wasm.sh", [String(D), String(P), "_opt"]);
const mod = new WebAssembly.Module(readFileSync(join(root, `wasm/${dd}_part_${P}_opt.wasm`)));

// ---- runners: each returns "ok <stdout>" or a failure status
function runNative(bin, input) {
  const r = spawnSync(bin, { input, timeout: 120000, maxBuffer: 1 << 20 });
  if (r.error) return `ERROR ${r.error.code}`;
  return r.status === 0 ? `ok ${r.stdout.toString().trim()}` : `exit ${r.status ?? r.signal}`;
}
function runWasm(input) {
  let mem, pos = 0;
  const outp = [];
  const v = () => new DataView(mem.buffer);
  const io = (fn) => (fd, iovs, n, done) => {
    const d = v(); let t = 0;
    for (let i = 0; i < n; i++) {
      const p = d.getUint32(iovs + 8 * i, true), l = d.getUint32(iovs + 8 * i + 4, true);
      const k = fn(p, l); t += k; if (k < l) break;
    }
    d.setUint32(done, t, true); return 0;
  };
  const imp = { wasi_snapshot_preview1: {
    fd_read: io((p, l) => { const c = input.subarray(pos, pos + l); new Uint8Array(mem.buffer, p, c.length).set(c); pos += c.length; return c.length; }),
    fd_write: io((p, l) => { outp.push(Buffer.from(new Uint8Array(mem.buffer, p, l))); return l; }),
    proc_exit(c) { throw { exitCode: c }; },
  } };
  try {
    const inst = new WebAssembly.Instance(mod, imp);
    mem = inst.exports.memory;
    inst.exports._start();
    return `ok ${Buffer.concat(outp).toString().trim()}`;
  } catch (e) {
    return e?.exitCode !== undefined ? `exit ${e.exitCode}` : `TRAP ${e?.message ?? e}`;
  } finally { globalThis.gc(); }
}

// ---- seeded inputs (mulberry32)
let s = seed >>> 0;
const rnd = () => { s = (s + 0x6d2b79f5) >>> 0; let t = s; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32; };
const int = (a, b) => a + Math.floor(rnd() * (b - a + 1));
const pick = (a) => a[Math.floor(rnd() * a.length)];
const shuffle = (a) => { for (let i = a.length - 1; i > 0; i--) { const j = int(0, i); [a[i], a[j]] = [a[j], a[i]]; } return a; };
// Lines joined by "\n" or (15%) "\r\n", with (80%) or without a final one.
function lines(ls, crlf = rnd() < 0.15, trail = rnd() < 0.8) {
  const sep = crlf ? "\r\n" : "\n";
  return ls.join(sep) + (trail && ls.length ? sep : "");
}
const grid = (w, h, p) => Array.from({ length: h }, () => Array.from({ length: w }, () => (rnd() < p ? "#" : ".")).join(""));

const gen = {
  1: {
    edges() {
      const nums = shuffle([...Array(900).keys()].map((i) => i + 100));
      const cnt = new Map(nums.map((n) => [n, 280]));
      nums.slice(0, 3).forEach((n, i) => cnt.set(n, 1 + i));
      nums.slice(3, 6).forEach((n, i) => cnt.set(n, 1000 + i));
      let tot = 0; for (const c of cnt.values()) tot += c;
      cnt.set(nums[6], cnt.get(nums[6]) + 262144 - tot);
      const mib = shuffle([...cnt].flatMap(([n, c]) => Array(c).fill(n))).map((n) => `${n}\n`).join("");
      return [["empty", ""], ["newline only", "\n"], ["one line", "123\n"], ["one line, no newline", "123"],
        ["one line, CRLF", "123\r\n"], ["two numbers", "123\n456\n456\n"], ["exactly 1 MiB", mib],
        ["max count", "777\n".repeat(262140) + "100\n101\n101\n102\n"],
        ["short lines, max count", "1\n".repeat(500000) + "2\n3\n3\n"]];
    },
    random() {
      const kind = pick(["uniq", "uniq", "uniq", "uniq", "uniq", "uniq", "ties", "widths", "lead0"]);
      const [lo, hi] = kind === "widths" ? pick([[0, 9], [0, 99], [0, 999]]) : [100, 999];
      const pool = shuffle(Array.from({ length: hi - lo + 1 }, (_, i) => lo + i));
      const k = Math.min(pool.length, pick([1, 2, 3, 4, 5, 7, 20, 300, 900]));
      const nums = pool.slice(0, k);
      let cs;
      if (kind === "ties") cs = nums.map(() => int(1, 3));
      else if (k < 50) cs = shuffle(Array.from({ length: 3 * k + 9 }, (_, i) => i + 1)).slice(0, k);
      else { cs = nums.map(() => int(5, 8)); cs.splice(0, 3, 1, 2, 3); cs.splice(-3, 3, 10, 11, 12); }
      const ls = shuffle(nums.flatMap((n, i) => Array(cs[i]).fill(n)));
      return lines(ls.map((n) => (kind === "lead0" ? String(n).padStart(3, "0") : String(n))));
    },
  },
  2: {
    edges() {
      const line = (n) => Array.from({ length: n }, () => pick("roygbv")).join("");
      return [["empty", ""], ["newline only", "\n"], ["one colour", "r"], ["one colour, CRLF", "o\r\n"],
        ["1 MiB line", line(2 ** 20 - 1) + "\n"], ["1 MiB line, no newline", line(2 ** 20)],
        ["1 MiB of v", "v".repeat(2 ** 20)]];
    },
    random() {
      const n = pick([0, 1, 2, 3, 5, 10, 100, 1000, int(0, 3000)]);
      const alpha = shuffle([..."roygbv"]).slice(0, int(1, 6));
      const ls = [Array.from({ length: n }, () => pick(alpha)).join("")];
      if (rnd() < 0.3) ls.push(Array.from({ length: 5 }, () => pick("roygbv")).join(""));
      return lines(ls);
    },
  },
  3: {
    edges() {
      return [["empty", ""], ["newline only", "\n"], ["single '#'", "#"], ["1 wide", "#\n".repeat(500)],
        ["1 tall", "#".repeat(5000) + "\n"], ["1 tall, no newline", "#".repeat(5000)],
        ["150x150 all '#'", lines(grid(150, 150, 1), false, true)],
        ["150x150 all '#', CRLF, no final newline", lines(grid(150, 150, 1), true, false)],
        ["141x141 like the real input", lines(grid(141, 141, 0.075), false, true)],
        ["~1 MiB sparse grid", lines(grid(1023, 1024, 0.01), false, true)],
        ["ragged rows", "#.#\n#.#.#\n#.#\n"]];
    },
    random() {
      const w = pick([1, 2, 3, 5, 8, 9, 15, 16, 17, int(1, 70)]), h = pick([1, 2, 3, 5, 8, int(1, 70)]);
      return lines(grid(w, h, pick([0, 0.05, 0.1, 0.3, 0.5, 0.9, 1])));
    },
  },
  4: {
    edges() {
      const bar = (n, p, alpha = "roygbv") => Array.from({ length: n }, () => (rnd() < p ? "?" : pick(alpha))).join("");
      // A random pattern of period w, repeated to n with '?' holes.
      const periodic = (w, n, p) => { const pat = bar(w, 0); return Array.from({ length: n }, (_, i) => (rnd() < p ? "?" : pat[i % w])).join(""); };
      const split = (s, lo, hi) => { const ls = []; for (let i = 0; i < s.length;) { const k = int(lo, hi); ls.push(s.slice(i, i + k)); i += k; } return ls; };
      return [["empty", ""], ["newline only", "\n"], ["blank line between", "rg\n\nb\n"], ["one '?'", "?"],
        ["CR only line", "\r\n"], ["CR CR LF", "r\r\r\ng\n"], ["trailing CR, no LF", "rgr\r"], ["lone CR mid-line", "r\rg\r\n"],
        ["all '?'", "????????\n".repeat(100)],
        ["like the real input", lines(split(periodic(1965, 20000, 0.66), 6, 8))],
        ["like the real input, CRLF", lines(split(periodic(1965, 20000, 0.66), 6, 8), true)],
        ["long lines", lines(split(periodic(300, 30000, 0.5), 1, 200))],
        ["one 100k line", periodic(5000, 100000, 0.7) + "\n"],
        ["question chains", lines(split(periodic(37, 5000, 0.95), 1, 9))]];
    },
    random() {
      const alpha = shuffle([..."roygbv"]).slice(0, int(1, 6)).join("");
      const p = pick([0, 0.2, 0.5, 0.66, 0.8, 0.95, 1]);
      const sym = () => (rnd() < p ? "?" : pick(alpha));
      let s;
      if (rnd() < 0.5) {
        const n = pick([0, 1, 2, 3, 7, 8, 9, 15, 16, 17, 31, 33, int(0, 3000)]);
        s = Array.from({ length: n }, sym).join("");
      } else {
        const w = pick([1, 2, 3, 5, 8, 15, 16, 17, int(1, 200)]), n = int(w, 4000);
        const pat = Array.from({ length: w }, () => pick(alpha));
        const noise = rnd() < 0.5 ? 0 : 0.002;
        s = Array.from({ length: n }, (_, i) => (rnd() < p ? "?" : rnd() < noise ? pick(alpha) : pat[i % w])).join("");
      }
      const ls = []; for (let i = 0; i < s.length;) { const k = pick([1, 2, 6, 7, 8, 9, 16, int(0, 40)]); ls.push(s.slice(i, i + k)); i += Math.max(k, 1); }
      if (rnd() < 0.05) ls.splice(int(0, ls.length), 0, "");
      return lines(ls);
    },
  },
  5: {
    edges() {
      const all = "[oct] [1->9] [*9] [*5] [/3] [6] [bksp] [9] [0->2] [12->3] [->7] [5->] [*0] [/1] [007] [99999999999]";
      return [["empty", ""], ["newline only", "\n"], ["example", "[9] [*9] [/2] [1->9] [oct] [bksp]\n"],
        ["like the real input", "[oct] [1->9] [*9] [*5] [/3] [6] [bksp] [9] [0->2]\n"],
        ["one zero", "[0]"], ["leading zeros", "[007] [00] [*007] [/007] [01->002]\n"],
        ["to u64 max", "[1844674407] [370955161] [5] [/2]\n"], ["past u64", "[1844674407] [370955161] [6] [bksp] [oct]\n"],
        ["mul past u64", "[*1099511627776] [3] [7]\n"], ["mul by 2^64", "[*18446744073709551616] [3]\n"], ["mul to u64 edge", "[4294967296] [*4294967295] [*4294967296] [1->2]\n"],
        ["appends to 39 digits", "[1234567890123] [bksp]\n"],
        ["empty A", "[->5] [3]\n"], ["empty B", "[1->] [12] [/2]\n"], ["plus sign", "[*+5] [/+3] [3]\n"], ["plus append", "[+5]\n"], ["plus zero", "[+0] [/2] [00]\n"],
        ["oct only", "[oct] [7]\n"], ["bksp only", "[bksp]"], ["no brackets", "5 *3 oct\n"], ["double brackets", "[[5]] [[*3]]\n"],
        ["tabs, CRLF, lines", "[3]\t[*7]\r\n[oct]\n\n  [1->4]\r\n"], ["every kind, 16 buttons", all + "\n"],
        ["20 buttons", Array.from({ length: 20 }, (_, i) => `[${i}]`).join(" ")],
        ["multi-digit replaces", "[123] [*1001] [12->345] [3->] [45->6] [00->1] [bksp]\n"],
        ["big frontier past 10^8", "[99999] [*999] [1->2] [9->8] [oct]\n"]];
    },
    random() {
      const digs = (n) => Array.from({ length: n }, () => int(0, 9)).join("");
      const num = () => {
        const r = rnd();
        const n = r < 0.6 ? 1 : r < 0.8 ? int(2, 3) : r < 0.95 ? int(4, 10) : int(11, 25);
        let d = digs(n);
        if (n > 1 && rnd() < 0.7) d = int(1, 9) + d.slice(1);
        return d;
      };
      const btn = () => {
        const k = pick(["app", "app", "app", "mul", "mul", "div", "div", "rep", "rep", "rep", "oct", "bksp"]);
        if (k === "app") return num();
        if (k === "mul") return "*" + num();
        if (k === "div") { let d = num(); if (/^0+$/.test(d) && rnd() < 0.9) d = String(int(1, 9)); return "/" + d; }
        if (k === "rep") {
          const s = () => { const r = rnd(); return r < 0.75 ? String(int(0, 9)) : r < 0.95 ? digs(int(2, 3)) : r < 0.98 ? "" : digs(int(4, 8)); };
          return s() + "->" + s();
        }
        return k;
      };
      const n = pick([1, 2, 3, 5, 8, 9, 9, 10, 12, 15, int(1, 20)]);
      let bs = Array.from({ length: n }, btn);
      if (rnd() < 0.2) { const b = pick(bs); bs.splice(int(0, bs.length), 0, b); }
      bs = bs.map((b) => (rnd() < 0.97 ? `[${b}]` : b));
      if (rnd() < 0.8) return bs.join(" ") + (rnd() < 0.8 ? "\n" : "");
      const ls = []; for (let i = 0; i < bs.length;) { const k = int(1, 5); ls.push(bs.slice(i, i + k).join(pick([" ", "  ", "\t"]))); i += k; }
      return lines(ls);
    },
  },
  6: (() => {
    // n distinct IDs, drawn from 0..span (n <= span + 1).
    const distinct = (n, span) => {
      if (span < 4 * n) return shuffle(Array.from({ length: span + 1 }, (_, i) => i)).slice(0, n);
      const set = new Set(); while (set.size < n) set.add(int(0, span)); return shuffle([...set]);
    };
    // Lights labelled `ids` (row-major) on an s x s grid, as input lines: each
    // connection listed from one side or (pBoth) both, lines and lists
    // shuffled, (pSplit) a light's list sometimes over two lines, each ID
    // written with (pZero) leading zeros, 1-9 of them.
    const grid = (s, ids, { pBoth = 0, pSplit = 0, pZero = 0, crlf, trail } = {}) => {
      const lists = ids.map(() => []);
      const link = (a, b) => {
        const side = rnd() < pBoth ? 2 : int(0, 1);
        if (side !== 1) lists[a].push(b);
        if (side !== 0) lists[b].push(a);
      };
      for (let y = 0; y < s; y++) for (let x = 0; x < s; x++) {
        if (x + 1 < s) link(y * s + x, y * s + x + 1);
        if (y + 1 < s) link(y * s + x, (y + 1) * s + x);
      }
      const id = (i) => (rnd() < pZero ? "0".repeat(int(1, 9)) : "") + ids[i];
      const ls = [];
      lists.forEach((l, i) => {
        if (!l.length) return;
        shuffle(l);
        const cut = l.length > 1 && rnd() < pSplit ? int(1, l.length - 1) : l.length;
        for (const part of [l.slice(0, cut), l.slice(cut)]) if (part.length) ls.push(`${id(i)}-${part.map(id).join(",")}`);
      });
      return lines(shuffle(ls), crlf, trail);
    };
    const real = () => { const ids = shuffle(Array.from({ length: 1681 }, (_, i) => i + 1)); ids[ids.indexOf(1681)] = 2026; return ids; };
    return {
      edges() {
        return [["empty", ""], ["newline only", "\n"], ["1x1", "5-\n"],
          ["3x3", grid(3, distinct(9, 9))], ["3x3, 0 in the middle", grid(3, [1, 2, 3, 4, 0, 5, 6, 7, 8])],
          ["like the real input", grid(41, real(), { trail: true })],
          ["like the real input, CRLF, no final newline", grid(41, real(), { crlf: true, trail: false })],
          ["every connection twice", grid(41, real(), { pBoth: 1 })],
          ["IDs up to 65534", grid(61, distinct(3721, 65534))],
          ["65534 in the middle", grid(3, [1, 2, 3, 4, 65534, 5, 6, 7, 8])],
          ["65535 in the middle", grid(3, [1, 2, 3, 4, 65535, 5, 6, 7, 8])],
          ["65535 at a corner", grid(5, [65535, ...distinct(24, 100)])],
          ["u32::MAX", grid(7, [...distinct(48, 1000), 4294967295])],
          ["8-character IDs", grid(9, distinct(81, 99), { pZero: 0.5 })],
          ["one 65535 among 61x61", grid(61, [...distinct(3720, 9999), 65535])],
          ["201x201, IDs up to 65534", grid(201, distinct(40401, 65534), { trail: true })],
          ["141x141, large IDs", grid(141, distinct(19881, 4294967295), { trail: true })]];
      },
      random() {
        const s = pick([3, 3, 5, 7, 9, 11, 2 * int(1, 30) + 1]), n = s * s;
        const kind = pick(["dense", "dense", "gaps", "gaps", "wide", "huge"]);
        const span = { dense: n - 1, gaps: n * int(2, 10), wide: 65534, huge: 4294967295 }[kind];
        const ids = distinct(n, span);
        // A few IDs past the fast path's range.
        if (kind !== "huge" && rnd() < 0.15) for (let k = int(1, 3); k--;) ids[int(0, n - 1)] = int(65535, 70000) + k * 100000;
        return grid(s, ids, { pBoth: pick([0, 0, 0.1, 0.5, 1]), pSplit: pick([0, 0, 0.1]), pZero: pick([0, 0, 0, 0.05]) });
      },
    };
  })(),
  7: (() => {
    // Day 7: locations and linear statements ("at", "from", "between").
    // Random systems are built around planted coordinates (kept x4, so
    // halves and quarters are exact), so every statement holds: anchors,
    // floating locations, new locations from either side of a statement
    // (forwards, or backwards: "Q is d from L", "A is between L and B"),
    // then redundant ones between existing locations. The target is renamed
    // onto a location the system determines (rank mod a prime), more often
    // one that local propagation can't reach.
    const T = P === 1 ? "SHOVEL" : "X";
    const MODP = 1000003;
    const nameSet = new Set([T]);
    const freshName = (long) => {
      for (;;) {
        const n = long ? int(7, 14) : pick([1, 2, 2, 3, 3, 4, 4, 5, 6]);
        const s = Array.from({ length: n }, () => String.fromCharCode(65 + int(0, 25))).join("");
        if (!nameSet.has(s)) { nameSet.add(s); return s; }
      }
    };
    // Numbers: "at" as -?digits, "from" with a sign; zero padding sometimes.
    const pad = (s, z) => (z && rnd() < z ? "0".repeat(int(1, 3)) + s : s);
    const atNum = (v, z) => (v < 0n ? "-" + pad(String(-v), z) : pad(String(v), z));
    const sNum = (v, z) => (v < 0n ? "-" : "+") + pad(String(v < 0n ? -v : v), z);
    // Determined locations (rank mod a prime) and those local propagation
    // reaches. eqs: [[loc, coef], ...] lists.
    function analyse(n, eqs) {
      const md = (a) => ((a % MODP) + MODP) % MODP;
      const inv = (a) => { let r = 1, b = md(a), e = MODP - 2; while (e) { if (e & 1) r = Number(BigInt(r) * BigInt(b) % BigInt(MODP)); b = Number(BigInt(b) * BigInt(b) % BigInt(MODP)); e >>= 1; } return r; };
      const mul = (a, b) => Number(BigInt(a) * BigInt(b) % BigInt(MODP));
      const piv = new Map();
      for (const e of eqs) {
        let row = new Map();
        for (const [v, c] of e) row.set(v, md((row.get(v) ?? 0) + c));
        for (const [v, c] of [...row]) if (!c) row.delete(v);
        for (;;) {
          if (!row.size) break;
          const v = Math.min(...row.keys());
          const p = piv.get(v);
          if (!p) { const k = inv(row.get(v)); for (const [u, c] of row) row.set(u, mul(c, k)); piv.set(v, row); break; }
          const c = row.get(v);
          for (const [u, d] of p) { const x = md((row.get(u) ?? 0) - mul(c, d)); if (x) row.set(u, x); else row.delete(u); }
        }
      }
      const vs = [...piv.keys()].sort((a, b) => b - a);
      for (const v of vs) {
        const row = piv.get(v);
        for (const u of [...row.keys()]) {
          if (u === v || !piv.has(u) || !row.has(u)) continue;
          const c = row.get(u);
          for (const [w, d] of piv.get(u)) { const x = md((row.get(w) ?? 0) - mul(c, d)); if (x) row.set(w, x); else row.delete(w); }
        }
      }
      const det = new Set([...piv].filter(([, r]) => r.size === 1).map(([v]) => v));
      const known = new Set();
      for (let ch = true; ch;) {
        ch = false;
        for (const e of eqs) {
          const un = [...new Set(e.filter(([v, c]) => c && !known.has(v)).map(([v]) => v))];
          if (un.length === 1) { known.add(un[0]); ch = true; }
        }
      }
      return { det, known };
    }
    // A random system: n locations, roughly m statements.
    function system({ n = 20, anchors = 2, floating = 2, redundant = 0.3, scale = 1000n, frac = 0.3, back = 0.5, zero = 0, long = 0, tri = 0 } = {}) {
      const pos = []; // [x4, y4] BigInt
      const names = [];
      const st = []; // [text, eq]
      const eqs = [];
      const add = (text, eq) => { st.push(text); eqs.push(eq); };
      const rint = () => BigInt(int(-1e6, 1e6)) * scale / 1000000n;
      const newLoc = (p) => { pos.push(p); names.push(freshName(rnd() < long)); return pos.length - 1; };
      const isInt = (p) => p[0] % 4n === 0n && p[1] % 4n === 0n;
      const sameFrac = (p, q) => (p[0] - q[0]) % 4n === 0n && (p[1] - q[1]) % 4n === 0n;
      const N = (i) => () => names[i];
      for (let i = 0; i < anchors; i++) { const l = newLoc([4n * rint(), 4n * rint()]); add([N(l), " is at ", () => atNum(pos[l][0] / 4n, zero) + "," + atNum(pos[l][1] / 4n, zero)], [[l, 1]]); }
      for (let i = 0; i < floating; i++) {
        const f = () => 4n * rint() + (rnd() < frac ? BigInt(pick([1, 2, 3])) : 0n);
        newLoc([f(), f()]);
      }
      while (pos.length < n) {
        const k = pos.length ? pick(["at", "from", "from", "between", "between", "between"]) : "at";
        const any = () => int(0, pos.length - 1);
        if (k === "at") {
          const l = newLoc([4n * rint(), 4n * rint()]);
          add([N(l), " is at ", () => atNum(pos[l][0] / 4n, zero) + "," + atNum(pos[l][1] / 4n, zero)], [[l, 1]]);
        } else if (k === "from") {
          const q = any(), d = [4n * BigInt(int(-500, 500)), 4n * BigInt(int(-500, 500))];
          const l = newLoc([pos[q][0] + d[0], pos[q][1] + d[1]]);
          const ds = (s) => sNum(s * d[0] / 4n, zero) + "," + sNum(s * d[1] / 4n, zero);
          if (rnd() < back) add([N(q), " is " + ds(-1n) + " from ", N(l)], [[q, 1], [l, -1]]);
          else add([N(l), " is " + ds(1n) + " from ", N(q)], [[l, 1], [q, -1]]);
        } else {
          const a = any(), b = any();
          const role = rnd() < back ? pick(["A", "B"]) : "Z";
          let z, x, y;
          if (role === "Z") {
            const s = [pos[a][0] + pos[b][0], pos[a][1] + pos[b][1]];
            if (s[0] % 2n || s[1] % 2n) continue;
            z = newLoc([s[0] / 2n, s[1] / 2n]); [x, y] = [a, b];
          } else {
            // a is the midpoint of b and the new location.
            const l = newLoc([2n * pos[a][0] - pos[b][0], 2n * pos[a][1] - pos[b][1]]);
            z = a; [x, y] = role === "A" ? [l, b] : [b, l];
          }
          add([N(z), " is between ", N(x), " and ", N(y)], [[z, 2], [x, -1], [y, -1]]);
        }
      }
      // Gadgets only elimination solves: P = (Q + R) / 2 and Q' = (P' + R') / 2
      // with P' ~ P, R' ~ R, Q' ~ Q by "from" (2P - Q - R and 2Q - P - R on
      // the same three groups give P - Q / 3), Q often anchored.
      for (let g = 0; g < tri; g++) {
        const q = newLoc([4n * rint(), 4n * rint()]);
        const r = newLoc([pos[q][0] + 8n * BigInt(int(-150, 150)), pos[q][1] + 8n * BigInt(int(-150, 150))]);
        const pp = newLoc([(pos[q][0] + pos[r][0]) / 2n, (pos[q][1] + pos[r][1]) / 2n]);
        add([N(pp), " is between ", N(q), " and ", N(r)], [[pp, 2], [q, -1], [r, -1]]);
        const d = [4n * BigInt(int(-50, 50)), 4n * BigInt(int(-50, 50))], e = [4n * BigInt(int(-50, 50)), 4n * BigInt(int(-50, 50))];
        // All whole: P' + R' even.
        for (const k of [0, 1]) if ((pos[pp][k] + d[k] + pos[r][k] + e[k]) % 8n) e[k] += 4n;
        const p2 = newLoc([pos[pp][0] + d[0], pos[pp][1] + d[1]]), r2 = newLoc([pos[r][0] + e[0], pos[r][1] + e[1]]);
        add([N(p2), " is " + sNum(d[0] / 4n, zero) + "," + sNum(d[1] / 4n, zero) + " from ", N(pp)], [[p2, 1], [pp, -1]]);
        add([N(r), " is " + sNum(-e[0] / 4n, zero) + "," + sNum(-e[1] / 4n, zero) + " from ", N(r2)], [[r, 1], [r2, -1]]);
        const s2 = [pos[p2][0] + pos[r2][0], pos[p2][1] + pos[r2][1]];
        if (s2[0] % 2n || s2[1] % 2n) continue;
        const q2 = newLoc([s2[0] / 2n, s2[1] / 2n]);
        add([N(q2), " is between ", N(p2), " and ", N(r2)], [[q2, 2], [p2, -1], [r2, -1]]);
        if ((pos[q2][0] - pos[q][0]) % 4n === 0n && (pos[q2][1] - pos[q][1]) % 4n === 0n)
          add([N(q2), " is " + sNum((pos[q2][0] - pos[q][0]) / 4n, zero) + "," + sNum((pos[q2][1] - pos[q][1]) / 4n, zero) + " from ", N(q)], [[q2, 1], [q, -1]]);
        if (rnd() < 0.7) add([N(q), " is at ", () => atNum(pos[q][0] / 4n, zero) + "," + atNum(pos[q][1] / 4n, zero)], [[q, 1]]);
      }
      // Redundant statements between existing locations.
      const extra = Math.round(pos.length * redundant);
      for (let i = 0, tries = 0; i < extra && tries < 50 * extra; tries++) {
        const p = int(0, pos.length - 1), q = int(0, pos.length - 1);
        if (rnd() < 0.2 && isInt(pos[p])) { add([N(p), " is at ", () => atNum(pos[p][0] / 4n, zero) + "," + atNum(pos[p][1] / 4n, zero)], [[p, 1]]); i++; continue; }
        if (p === q || !sameFrac(pos[p], pos[q])) continue;
        const d = [(pos[p][0] - pos[q][0]) / 4n, (pos[p][1] - pos[q][1]) / 4n];
        add([N(p), " is " + sNum(d[0], zero) + "," + sNum(d[1], zero) + " from ", N(q)], [[p, 1], [q, -1]]);
        i++;
      }
      return { pos, names, st, eqs };
    }
    // Picks the target (determined, and with probability `far` one that
    // propagation doesn't reach), renames it, and renders the lines.
    function render(sys, { far = 0.6, integer = 0.9, blank = 0, crlf, trail } = {}) {
      const { pos, names, st, eqs } = sys;
      const { det, known } = analyse(pos.length, eqs);
      const isInt = (i) => pos[i][0] % 4n === 0n && pos[i][1] % 4n === 0n;
      let cands = [...det].filter((i) => (rnd() < integer ? isInt(i) : true));
      const farC = cands.filter((i) => !known.has(i));
      if (farC.length && rnd() < far) cands = farC;
      if (!cands.length) cands = [...Array(pos.length).keys()];
      const t = pick(cands);
      names[t] = T;
      const ls = shuffle(st.map((parts) => parts.map((p) => (typeof p === "function" ? p() : p)).join("")));
      for (let i = 0; i < ls.length; i++) if (rnd() < blank) ls.splice(i, 0, "");
      return lines(ls, crlf, trail);
    }
    const sys = (o, r) => render(system(o), r);
    const example = "A is at 10606,13707\nB is +17,-161 from A\nC is -91,+60 from D\nE is at 10379,13888\nG is +0,-0 from H\nSHOVEL is between F and C\nF is at 9960,13817\nD is between E and B\n";
    // Lines up to ~1 MiB: a long chain of "from" and "between" from an anchor.
    function big(lim, { longNames = false } = {}) {
      const out = [`${T} is at 1,2`];
      let len = out[0].length + 1, i = 0;
      const nm = (k) => (longNames ? "Q".repeat(3000) : "") + k.toString(26).toUpperCase().replace(/[0-9]/g, (d) => "QRSTUVWXYZ"[d]) + "P";
      let prev = T;
      while (len < lim) {
        const n = nm(i++);
        const s = rnd() < 0.5 ? `${n} is +${int(0, 9)},-${int(0, 9)} from ${prev}` : `${n} is between ${prev} and ${prev}`;
        if (len + s.length + 1 > lim) break;
        out.push(s); len += s.length + 1; prev = n;
      }
      return out.join("\n") + "\n";
    }
    return {
      edges() {
        const t = T;
        return [["empty", ""], ["newline only", "\n"], ["example", example], ["example, CRLF, no final newline", example.replace(/\n/g, "\r\n").slice(0, -2)],
          ["target at", `${t} is at 5,-7\n`], ["target at, no newline", `${t} is at 5,-7`], ["target missing", "A is at 1,2\n"],
          ["target floats", `${t} is +1,+2 from A\n`], ["target at a half", `A is at 1,2\nB is at 2,2\n${t} is between A and B\n`],
          ["inconsistent", `${t} is at 1,2\n${t} is at 1,3\n`], ["consistent twice", `${t} is at 1,2\n${t} is at 1,2\nA is +0,+0 from ${t}\n`],
          ["self from", `${t} is at 1,2\n${t} is +0,-0 from ${t}\n`], ["self between", `${t} is at 1,2\n${t} is between ${t} and ${t}\n`],
          ["midpoint of itself", `A is at 4,4\n${t} is between A and ${t}\n`], ["between twice", `A is at 0,0\nB is at 2,4\n${t} is between A and B\n${t} is between B and A\n`],
          ["leading zeros", `${t} is at 0007,-0003\n`], ["minus zero", `${t} is at -0,-00\n`], ["plus in at", `${t} is at +5,3\n`],
          ["no sign in from", `A is at 1,1\n${t} is 5,3 from A\n`], ["space", `${t} is at 1, 2\n`], ["tab", `${t} is at\t1,2\n`],
          ["lowercase", `${t} is at 1,2\nb is at 3,4\n`], ["blank lines", `\n\nA is at 1,2\n\r\n${t} is +1,+1 from A\n\n`],
          ["CR CR LF", `${t} is at 1,2\r\r\n`], ["bare CR", `A is at 1,2\r${t} is at 3,4\n`], ["no final newline, CR", `${t} is at 1,2\r`],
          ["i64 edges", `A is at 9223372036854775807,-9223372036854775808\n${t} is -9223372036854775807,+9223372036854775807 from A\n`],
          ["past i64", `${t} is at 9223372036854775808,1\n`], ["many digits", `${t} is at 000000000000000000000000000001,2\n`],
          ["2^28 edges", `A is at 268435455,-268435455\nB is at 268435456,0\n${t} is between A and B\n`],
          ["offsets past 2^30", `A is at 0,0\nB is +268435455,+268435455 from A\nC is +268435455,+268435455 from B\nD is +268435455,+268435455 from C\nE is +268435455,+268435455 from D\nF is +268435455,+268435455 from E\n${t} is between A and F\n`],
          ["quarters", `A is at 0,0\nB is at 1,1\nC is between A and B\nD is between A and C\nE is between D and C\nF is between A and D\n${t} is +3,+5 from F\nG is between ${t} and F\nH is at 12,4\nI is between G and H\n`],
          ["7-letter names", `ABCDEFG is at 1,2\n${t} is +1,+1 from ABCDEFG\n`], ["6 and 7 letters", `ABCDEF is at 1,2\nABCDEFG is at 3,4\n${t} is between ABCDEF and ABCDEFG\n`],
          ["4 KiB name", `${"A".repeat(5000)} is at 1,2\n${t} is -1,-2 from ${"A".repeat(5000)}\n`],
          ["pair rule", `K is at 10,20\nA is +1,+1 from P\nZ is between P and K\nW is +3,-3 from Z\n${t} is between A and W\nQ is +7,+7 from ${t}\nR is between W and Q\n`],
          ["three-way", sys({ n: 0, anchors: 1, floating: 0, redundant: 0, frac: 0, tri: 2 }, { far: 1 })],
          ["needs elimination", (() => { const s = system({ n: 40, anchors: 2, floating: 6, redundant: 0.4 }); return render(s, { far: 1 }); })()],
          ["2000 names", sys({ n: 2000, anchors: 3, floating: 3, redundant: 0.1 })],
          ["3000 statements", sys({ n: 2500, anchors: 30, floating: 0, redundant: 0.2, back: 0.3 })],
          ["~1 MiB chain", big(2 ** 20 - 64)], ["~1 MiB, long names", big(2 ** 20 - 3200, { longNames: true })],
          ["like the real input", sys({ n: 917, anchors: 100, floating: 60, redundant: 0.05, scale: 30000n }, { far: 1 })]];
      },
      random() {
        const kind = pick(["small", "small", "mid", "mid", "mid", "floaty", "floaty", "frac", "big", "huge", "long", "hostile", "tri", "tri"]);
        const o = {
          small: { n: int(1, 8), anchors: int(0, 2), floating: int(0, 2), redundant: pick([0, 0.3, 1]) },
          mid: { n: int(10, 60), anchors: int(1, 4), floating: int(0, 6), redundant: pick([0.1, 0.3, 0.6]) },
          floaty: { n: int(20, 120), anchors: int(1, 3), floating: int(3, 12), redundant: pick([0.2, 0.4, 0.8]), back: 0.7 },
          frac: { n: int(10, 80), anchors: int(1, 3), floating: int(1, 8), redundant: 0.3, frac: 0.8 },
          big: { n: int(200, 900), anchors: int(5, 60), floating: int(5, 50), redundant: pick([0.05, 0.1, 0.2]), scale: 30000n },
          huge: { n: int(5, 40), anchors: int(1, 3), floating: int(0, 4), redundant: 0.3, scale: pick([1n << 26n, 1n << 29n, 1n << 40n, 1n << 60n]) },
          long: { n: int(5, 60), anchors: int(1, 3), floating: int(0, 4), redundant: 0.3, long: pick([0.05, 0.3]) },
          hostile: { n: int(2, 30), anchors: int(0, 3), floating: int(0, 4), redundant: 0.5, zero: 0.3 },
          tri: { n: int(0, 30), anchors: int(0, 3), floating: int(0, 3), redundant: pick([0, 0.1, 0.3]), frac: 0, tri: int(1, 3) },
        }[kind];
        let text = render(system(o), { far: pick([0, 0.6, 1]), integer: pick([0.9, 1, 0.5]), blank: kind === "hostile" ? 0.05 : 0 });
        if (kind === "hostile" && rnd() < 0.5) {
          // One broken or odd line somewhere (most are rejected).
          const ls = text.split("\n");
          const i = int(0, Math.max(0, ls.length - 1));
          ls[i] = pick([(s) => s.replace(" is ", "  is "), (s) => s.replace(/\d/, "x"), (s) => s + " ", (s) => s.replace(/,/, ", "),
            (s) => s.toLowerCase(), (s) => s.replace("+", ""), (s) => s + "\r", (s) => "", (s) => s.replace(/[A-Z]+/, (m) => m + "AB")])(ls[i]);
          text = ls.join("\n");
        }
        return text;
      },
    };
  })(),
}[D];

// Day 1: is the reference's answer decided by hash order (tie at 3rd place)?
function tieAmbiguous(text) {
  if (D !== 1) return false;
  const ls = text.split("\n"); if (ls.at(-1) === "") ls.pop();
  const cnt = new Map();
  for (const l of ls) { const n = Number(l.replace(/\r$/, "")); cnt.set(n, (cnt.get(n) ?? 0) + 1); }
  const cs = [...cnt.values()].sort((a, b) => (P === 1 ? b - a : a - b));
  return cs.length > 3 && cs[2] === cs[3];
}

const stats = { pass: 0, refRejects: 0, ties: 0 };
const cases = gen.edges().map(([name, text]) => [`edge: ${name}`, text]);
for (let i = 0; i < N; i++) cases.push([`random #${i}`, gen.random()]);
console.error(`${cases.length} inputs (${cases.length - N} edge, ${N} random, seed ${seed})`);
for (const [name, text] of cases) {
  const input = Buffer.from(text);
  const ref = runNative(refBin, input);
  if (!ref.startsWith("ok ")) { stats.refRejects++; continue; }
  const got = { native: runNative(optBin, input), wasm: runWasm(input) };
  const bad = Object.entries(got).filter(([, r]) => r !== ref);
  if (!bad.length) { stats.pass++; continue; }
  if (tieAmbiguous(text)) { stats.ties++; continue; }
  const repro = join(out, `repro-d${D}-p${P}.txt`);
  writeFileSync(repro, input);
  console.log(`MISMATCH on ${name} (${input.length} B), saved to ${repro}`);
  console.log(`  reference: ${ref}`);
  for (const [k, r] of bad) console.log(`  opt ${k}: ${r.slice(0, 200)}`);
  console.log(`  re-check: tools/check.sh ${D} ${P} ${repro}`);
  process.exit(1);
}
console.log(`ok ${dd} part ${P}: ${stats.pass} pass, ${stats.refRejects} rejected by the reference, ${stats.ties} tie-ambiguous (seed ${seed}, N ${N})`);
