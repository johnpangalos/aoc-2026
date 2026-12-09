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
if (![1, 2, 3, 4, 5, 6].includes(D) || ![1, 2].includes(P) || !(N >= 0)) {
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
  // Day 6 part 2: s x s grids (s >= 30, so lights 1-3 can sit on their
  // anchors (47,30), (29,59), (56,35)) in a random one of the 8
  // orientations, light 2026 anywhere else. Emitted as in part 1's block.
  "6.2": (() => {
    const A = [[47, 30], [29, 59], [56, 35]], SPECIAL = [1, 2, 3, 2026];
    // Orientation [swap, fx, fy] (grid offset -> frame offset), undone.
    const unturn = ([sw, fx, fy], [u, v]) => (sw ? [fy * v, fx * u] : [fx * u, fy * v]);
    const ORIENTS = [false, true].flatMap((sw) => [1, -1].flatMap((fx) => [1, -1].map((fy) => [sw, fx, fy])));
    // n distinct IDs from 0..span, none of `not`.
    const distinct = (n, span, not = SPECIAL) => {
      const no = new Set(not);
      if (span < 4 * n + 8) return shuffle(Array.from({ length: span + 1 }, (_, i) => i).filter((i) => !no.has(i))).slice(0, n);
      const set = new Set(); while (set.size < n) { const v = int(0, span); if (!no.has(v)) set.add(v); } return shuffle([...set]);
    };
    // Row-major IDs for an s x s grid: lights 1-3 where orientation o puts
    // them on their anchors (light 1 at g1, default random where they fit),
    // 2026 at cell `at` (default random), the rest from `pool` or 0..span.
    const layout = (s, { o = pick(ORIENTS), span = s * s * int(1, 3) + 4, g1, at, pool } = {}) => {
      const rel = A.map((a) => unturn(o, [a[0] - A[0][0], a[1] - A[0][1]]));
      const lo = [0, 1].map((k) => -Math.min(...rel.map((r) => r[k])));
      const hi = [0, 1].map((k) => s - 1 - Math.max(...rel.map((r) => r[k])));
      g1 ??= [int(lo[0], hi[0]), int(lo[1], hi[1])];
      const cells = rel.map((r) => (g1[1] + r[1]) * s + g1[0] + r[0]);
      if (at === undefined || cells.includes(at)) do at = int(0, s * s - 1); while (cells.includes(at));
      cells.push(at);
      const rest = pool ?? distinct(s * s - 4, span);
      let k = 0;
      return Array.from({ length: s * s }, (_, c) => (cells.includes(c) ? SPECIAL[cells.indexOf(c)] : rest[k++]));
    };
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
    // Like the real input: IDs 1..1680 and 2026.
    const real = (o, opts = {}) => layout(41, { o, pool: shuffle(Array.from({ length: 1677 }, (_, i) => i + 4)), ...opts });
    const corners = (s) => [0, s - 1, s * (s - 1), s * s - 1];
    return {
      edges() {
        const moved = real(ORIENTS[0]); const i2 = moved.indexOf(2), j = (i2 + 1) % moved.length; [moved[i2], moved[j]] = [moved[j], moved[i2]];
        return [["empty", ""], ["newline only", "\n"], ["3x3", grid(3, distinct(9, 9, []))],
          ...ORIENTS.map((o) => [`41x41 like the real input, orientation ${o}`, grid(41, real(o), { trail: true })]),
          ["like the real input, CRLF, no final newline", grid(41, real(), { crlf: true, trail: false })],
          ["every connection twice, lists split", grid(41, real(), { pBoth: 1, pSplit: 0.5 })],
          ...corners(41).map((c) => [`2026 at a corner (cell ${c})`, grid(41, real(undefined, { at: c }))]),
          ...ORIENTS.map((o) => [`30x30 (smallest), orientation ${o}`, grid(30, layout(30, { o }))]),
          ["31x31, lights 1 and 2 on the boundary", grid(31, layout(31, { o: [true, 1, 1], g1: [0, 18] }))],
          ["light 2 off its anchor", grid(41, moved)],
          ["no light 2026", grid(41, layout(41).map((v) => (v === 2026 ? 9999 : v)))],
          ["IDs up to 65534", grid(61, layout(61, { span: 65534 }))],
          ["one 65535", grid(41, real().map((v) => (v === 77 ? 65535 : v)))],
          ["u32::MAX", grid(45, layout(45).map((v) => (v === 100 ? 4294967295 : v)))],
          ["8-character IDs", grid(41, real(), { pZero: 0.5 })],
          ["201x201, IDs up to 65534", grid(201, layout(201, { span: 65534 }), { trail: true })],
          ["141x141, large IDs", grid(141, layout(141, { span: 4294967295 }), { trail: true })]];
      },
      random() {
        const s = pick([30, 31, 33, 41, 41, 45, int(30, 90)]), n = s * s;
        const kind = pick(["dense", "dense", "gaps", "gaps", "wide", "huge"]);
        const span = { dense: n + 3, gaps: n * int(2, 10), wide: 65534, huge: 4294967295 }[kind];
        const r = rnd();
        const ids = layout(s, { span, at: r < 0.1 ? pick(corners(s)) : r < 0.2 ? int(0, s - 1) : undefined });
        // A few IDs past the fast path's range.
        if (kind !== "huge" && rnd() < 0.15) for (let k = int(1, 3); k--;) { const c = int(0, n - 1); if (!SPECIAL.includes(ids[c])) ids[c] = int(65535, 70000) + k * 100000; }
        return grid(s, ids, { pBoth: pick([0, 0, 0.1, 0.5, 1]), pSplit: pick([0, 0, 0.1]), pZero: pick([0, 0, 0, 0.05]) });
      },
    };
  })(),
}[D === 6 && P === 2 ? "6.2" : D];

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
