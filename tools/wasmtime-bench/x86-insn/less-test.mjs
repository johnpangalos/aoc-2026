// Usage: node tools/wasmtime-bench/x86-insn/less-test.mjs [N=1000] [seed=1]
// Tests less.sh, run.sh and count.sh without Docker. A stub `docker` on PATH
// runs count.sh right here, and a stub `qemu-x86_64` plays back counts from
// fake module files: line 1 is the answer, each later line is one process's
// timed samples (instantiate + `_start` totals; instantiate is always 6006).
// First the fixed cases, then N seeded random pairs of modules: two modules
// whose runs differ only by noise (within less.sh's margin) must FAIL in both
// orders, and a pair is "ok" exactly when new's dearest run is more than the
// margin below old's cheapest. Prints the first failing case and keeps its
// files.
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const [N = 1000, seed = 1] = process.argv.slice(2).map(Number);
const MARGIN = 600; // less.sh's
const INST = 6006;

const dir = mkdtempSync(join(tmpdir(), "less-test-"));
const bin = join(dir, "bin");
const log = join(dir, "docker.log");
mkdirSync(bin);
// `docker build` does nothing; `docker run ... -v DIR:/w:ro aoc-x86-insn
// count.sh ARGS` logs ARGS and runs count.sh on them with /w/ mapped to DIR.
writeFileSync(join(bin, "docker"), `#!/bin/sh
[ "$1" = run ] || exit 0
while [ $# -gt 0 ]; do
  case $1 in
    -e) export "$2"; shift 2 ;;
    -v) vol=\${2%%:*}; shift 2 ;;
    aoc-x86-insn) shift 2; break ;;
    *) shift ;;
  esac
done
printf '%s\\n' "$@" > "$DOCKER_LOG"
for a do
  case $a in /w/*) a=$vol/\${a#/w/} ;; esac
  set -- "$@" "$a"; shift
done
exec sh "$COUNT_SH" "$@"
`, { mode: 0o755 });
// The runner under qemu: one JSON line on stdout, the plugin's windows on
// stderr (a warmup pair first). A module whose answer is BROKEN fails.
writeFileSync(join(bin, "qemu-x86_64"), `#!/bin/sh
for w do :; done
n=$(cat "$w.n" 2>/dev/null || echo 0)
echo $((n + 1)) > "$w.n"
ans=$(sed -n 1p "$w")
if [ "$ans" = BROKEN ]; then echo '{"runner":"stub","status":"error"}'; exit 0; fi
set -- $(sed -n "$((n + 2))p" "$w")
echo "insn-window 7809" >&2
echo "insn-window 109632" >&2
for t do
  echo "insn-window ${INST}" >&2
  echo "insn-window $((t - ${INST}))" >&2
done
printf '{"runner":"stub","status":"ok","stdout":"%s\\\\n","samples":%d,"warmups":1}\\n' "$ans" $#
`, { mode: 0o755 });
const input = join(dir, "input.txt");
writeFileSync(input, "1\n");
const env = { ...process.env, PATH: `${bin}:${process.env.PATH}`, COUNT_SH: join(here, "count.sh"), DOCKER_LOG: log };

let made = 0;
// runs: one array of sample totals per process.
function fake(answer, runs, name = `m${made++}.wasm`) {
  const path = join(dir, name);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, [answer, ...runs.map((r) => r.join(" "))].join("\n") + "\n");
  return path;
}
function sh(script, runs, ...args) {
  const r = spawnSync("sh", [join(here, script), input, ...args], { env: { ...env, RUNS: String(runs) }, encoding: "utf8" });
  const lines = r.stdout.trimEnd().split("\n");
  return { code: r.status, out: r.stdout, err: r.stderr, lines, last: lines[lines.length - 1] };
}
function fail(name, want, got) {
  console.log(`FAIL ${name}`);
  console.log(`  want: ${want}`);
  console.log(`  got:  exit ${got.code}\n${(got.out + got.err).replace(/^/gm, "    ")}`);
  console.log(`  files kept in ${dir}`);
  process.exit(1);
}
// less.sh must exit `code` with `last` as its last line.
function expect(name, got, code, last) {
  if (got.code !== code || got.last !== last) fail(name, `exit ${code}, last line "${last}"`, got);
}
const notFewer = (hi, lo) => `FAIL: not fewer by more than ${MARGIN} (new at most ${hi}, old at least ${lo})`;
const fewer = (hi, lo) => `ok: at least ${lo - hi} fewer (new at most ${hi}, old at least ${lo})`;

// ---- fixed cases
let fixed = 0;
function test(name, body) { body(name); fixed++; }

// What review measured on one module (46161-46630 over many processes): the
// same bytes under two names, each order drawing the luckier runs once.
test("identical modules, same runs", (name) => {
  const runs = [[46622, 47300], [46418], [46622], [46443], [46630]];
  const a = fake("485695285", runs), b = fake("485695285", runs);
  expect(name, sh("less.sh", 5, a, b), 1, notFewer(46630, 46418));
  expect(`${name}, swapped`, sh("less.sh", 5, b, a), 1, notFewer(46630, 46418));
});
test("identical modules, one side lucky", (name) => {
  const lucky = fake("485695285", [[46161], [46296], [46296], [46251], [46188]]);
  const dear = fake("485695285", [[46622], [46630], [46622], [46622], [46609]]);
  expect(name, sh("less.sh", 5, lucky, dear), 1, notFewer(46296, 46609));
  expect(`${name}, swapped`, sh("less.sh", 5, dear, lucky), 1, notFewer(46630, 46161));
});
test("a real gain is ok, and not the other way round", (name) => {
  const now = fake("485695285", [[46622], [46161], [46630]]);
  const old = fake("485695285", [[49853], [49938], [49391]]);
  expect(name, sh("less.sh", 3, now, old), 0, fewer(46630, 49391));
  expect(`${name}, swapped`, sh("less.sh", 3, old, now), 1, notFewer(49938, 46161));
});
test("the gain must exceed the margin", (name) => {
  const now = fake("7", [[40000], [40100]]);
  expect(name, sh("less.sh", 2, now, fake("7", [[40100 + MARGIN], [41000]])), 1, notFewer(40100, 40100 + MARGIN));
  expect(`${name}, one more`, sh("less.sh", 2, now, fake("7", [[40101 + MARGIN], [41000]])), 0, fewer(40100, 40101 + MARGIN));
});
test("different answers", (name) => {
  expect(name, sh("less.sh", 1, fake("485695285", [[46000]]), fake("485695286", [[49000]])), 1, "FAIL: answers differ");
});
test("a module that fails to run", (name) => {
  const broken = fake("BROKEN", [[46000]]);
  const got = sh("less.sh", 1, broken, fake("7", [[49000]]));
  const want = `FAIL ${broken}: {"runner":"stub","status":"error"}`;
  if (got.code !== 1 || got.last !== want) fail(name, `exit 1, last line "${want}"`, got);
});
test("same file name in two directories", (name) => {
  const now = fake("7", [[46321]], "new/wasm/day_01_part_1_opt.wasm");
  const old = fake("7", [[49674]], "old/wasm/day_01_part_1_opt.wasm");
  const got = sh("less.sh", 1, now, old);
  expect(name, got, 0, fewer(46321, 49674));
  const rows = got.lines.slice(1, 3).map((l) => l.trim().split(/\s+/));
  const want = [["6006", "40315", "46321", "46321", "7", now], ["6006", "43668", "49674", "49674", "7", old]];
  if (JSON.stringify(rows) !== JSON.stringify(want)) fail(name, `rows ${JSON.stringify(want)}`, got);
});
test("run.sh: cheapest sample, dearest run, path with a space", (name) => {
  const a = fake("123", [[46500, 46400, 46450], [46700, 46900]], "with space/a.wasm");
  const got = sh("run.sh", 2, a);
  const want = ["instantiate _start total hi answer module", "6006 40394 46400 46700 123"];
  const [head, row = ""] = got.lines;
  const ok = got.code === 0 && got.lines.length === 2 && head.trim().split(/\s+/).join(" ") === want[0] &&
    row.endsWith(` ${a}`) && row.slice(0, -a.length).trim().split(/\s+/).join(" ") === want[1];
  if (!ok) fail(name, `${want[0]} / ${want[1]} ${a}`, got);
});
// The runner's count moves with the length of the module's path, so inside
// the container every module gets a name of its own and of the same length.
test("run.sh: container paths differ and are equally long", (name) => {
  const mods = Array.from({ length: 11 }, (_, i) => fake("7", [[46000 + i]], `d${i}/m.wasm`));
  const got = sh("run.sh", 1, ...mods);
  const args = readFileSync(log, "utf8").trimEnd().split("\n").slice(1);
  const paths = args.filter((_, i) => i % 2 === 0), labels = args.filter((_, i) => i % 2 === 1);
  const ok = got.code === 0 && paths.length === 11 && new Set(paths).size === 11 &&
    paths.every((p) => /^\/w\/\d+\.wasm$/.test(p) && p.length === paths[0].length) &&
    JSON.stringify(labels) === JSON.stringify(mods) &&
    got.lines.slice(1).every((l, i) => l.trim().split(/\s+/)[2] === String(46000 + i));
  if (!ok) fail(name, "11 distinct /w/NN.wasm paths of one length, each row its own module's count", { ...got, out: got.out + args.join("\n") });
});

// ---- the property, on seeded random pairs
let s = seed >>> 0;
const rnd = () => { s = (s + 0x6d2b79f5) >>> 0; let t = Math.imul(s ^ (s >>> 15), 1 | s); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32; };
const int = (lo, hi) => lo + Math.floor(rnd() * (hi - lo + 1));
const pick = (a) => a[int(0, a.length - 1)];
// A process: its cheapest sample is `floor`, the others sit above it.
const proc = (floor) => { const r = Array.from({ length: int(0, 2) }, () => floor + int(0, 900)); r.splice(int(0, r.length), 0, floor); return r; };
const cheapest = (runs) => runs.map((r) => Math.min(...r));

let lessRuns = 0;
for (let i = 0; i < N; i++) {
  const name = `random #${i} (seed ${seed})`;
  const R = int(1, 4), base = int(7000, 90000), ans = String(int(0, 10 ** 9));
  // Noise as wide as the margin allows, and its worst case: one side all low.
  const noise = pick([() => int(0, MARGIN), () => int(0, 60), () => pick([0, MARGIN])]);
  const kind = pick(["noise", "noise", "split", "shift", "shift", "answer"]);
  const shift = kind === "shift" ? pick([int(0, 2 * MARGIN + 50), int(0, 6000), MARGIN, MARGIN + 1]) : kind === "answer" ? 5000 : 0;
  const nowRuns = Array.from({ length: R }, () => proc(base + (kind === "split" ? 0 : noise())));
  const oldRuns = Array.from({ length: R }, () => proc(base + shift + (kind === "split" ? MARGIN : noise())));
  const now = fake(ans, nowRuns), old = fake(kind === "answer" ? `${ans}1` : ans, oldRuns);
  const hi = Math.max(...cheapest(nowRuns)), lo = Math.min(...cheapest(oldRuns));
  const want = kind === "answer" ? [1, "FAIL: answers differ"] : lo - hi > MARGIN ? [0, fewer(hi, lo)] : [1, notFewer(hi, lo)];
  if (kind !== "shift" && kind !== "answer" && want[0] !== 1) throw new Error(`${name}: generator made a gain out of noise`);
  expect(`${name}, ${kind}`, sh("less.sh", R, now, old), ...want);
  lessRuns++;
  // Swapped, old is never fewer than new: every other case, and all noise.
  if (kind === "answer" || (kind === "shift" && i % 2)) continue;
  expect(`${name}, ${kind}, swapped`, sh("less.sh", R, old, now), 1, notFewer(Math.max(...cheapest(oldRuns)), Math.min(...cheapest(nowRuns))));
  lessRuns++;
}
rmSync(dir, { recursive: true, force: true });
console.log(`ok less.sh: ${fixed} fixed cases, ${N} random pairs (seed ${seed}), ${lessRuns} runs`);
