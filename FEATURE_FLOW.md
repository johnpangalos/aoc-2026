# Feature Flow: aoc-2026

## Kind

Advent of Code solutions in Rust: one `cargo -Zscript` single-file script per part
(`day_NN/part_P.rs`), nightly toolchain, also built for wasm32-wasip1 and submitted to the
run-my-wasm leaderboard (ranked by exec time, wasm size breaks ties).

## Checks

- Full: `sh target/ff/check.sh` (native `just run` + `just example` for every day/part, each
  wasm built with `build-wasm.sh` and run under node WASI, answers compared to the known ones).
  There is no CI; inputs (`day_NN/input.txt`) are gitignored and live in the main checkout.
- Targeted: `CARGO_BUILD_BUILD_DIR=$PWD/target/build ./build-wasm.sh D P && node target/scratch/run.mjs wasm/day_0D_part_P.wasm <input>`
- Run it: `just run -d D -p P` (native), `just wasm -d D -p P` (wasm into `wasm/`).
- Once per checkout: `npm ci --prefix tools` installs binaryen's wasm-opt (pinned, a wasm
  build, works offline afterwards). `build-wasm.sh` runs `wasm-opt -Oz` after linking
  (~10% smaller, same speed); without it the build skips the pass with a note.
- Opt solutions: `tools/check.sh D P [inputs...]` compares `part_P_opt.rs` with the
  reference `part_P.rs` on every input (default: the day's examples and input.txt), native,
  node:wasi and the JS shim, then prints wasm size and a shim timing.
- Fuzz an opt: `node tools/fuzz.mjs D P [N=2000] [seed=1]` checks `part_P_opt.rs` against
  `part_P.rs` on the day's edge cases (empty, no final newline, CRLF, exactly 1 MiB, ...) plus
  N seeded random inputs: opt native (debug, overflow checks on) and opt wasm under the JS
  shim. Stops at the first mismatch and saves the input to `target/fuzz/repro-dD-pP.txt`.
  Skips (and counts) inputs the reference rejects and day 1 ties at 3rd place, where the
  reference's pick follows hash order. ~2000 inputs take 10-40 s per part.
- Timing: `node --expose-gc tools/wasm-run.mjs --shim wasm/X.wasm input.txt 300` (median
  total and `_start`). `--shim` is a minimal plain-JS WASI like Cloudflare Workers', where
  the leaderboard runs; plain node:wasi adds ~100 us per import that Workers doesn't have.
- A/B: `node --expose-gc tools/ab.mjs before.wasm after.wasm day_0D/input.txt 2000`
  (interleaved in one process, shim). Noise floor ±2 us (a module against itself): run
  several rounds and keep a change only if it wins beyond that in every round. Back-to-back
  wasm-run.mjs runs drift ±15% and can't show gains this small.

## Conventions

- New day: `just new` / `new-day.sh` (template + `.zed/settings.json` linkedProjects).
- Solutions read the puzzle input from stdin and print only the answer.
- `day_NN/part_P.rs` is the user's own solution; keep it as written. Speed/size
  optimised versions go beside it as `day_NN/part_P_opt.rs` (aoc.rs opt-in, unique
  package `name = "day_NN_part_P"`), selected with `--opt` on every just recipe.
- Never upload or submit to run-my-wasm (or call its API); the user submits.
- A solution can pick its own opt-level in its frontmatter (`[profile.release]` /
  `opt-level = "z"`; build-wasm.sh defaults to 3). Measure per solution: z was level and
  smaller for d2p1/d2p2 but slower for d3p1.

## Performance notes (wasm, under the Workers-like shim)

- Initial memory size is the biggest cost in workerd (where the leaderboard runs), not in node:
  ~1.3 us per 64 KiB page at instantiation (1 page ~11 us, 33 pages ~50 us). So
  build-wasm.sh gives no_std builds a 16 KiB stack (frontmatter `[package.metadata.wasm]`
  `stack-size = N` for big frames), and aoc.rs has no static input buffer: the input goes
  past the statics and grows memory as it arrives. Never add big statics or stack arrays
  without timing them in `tools/workerd-bench` (T20 grew memory 33 -> 99 pages: +60 us).
- Always confirm a gain in `tools/workerd-bench` (local workerd), not only in node: workerd
  runs compute faster, so compute gains shrink there, and memory costs only show there.
- Pages touched dominate small solutions. The first 4 KiB page written costs ~10 us and each
  further one ~2-3 us, wherever it lands. Zeroed stack arrays touch pages (use
  `[MaybeUninit<T>; N]`; untouched pages are free). Statics past the 1 MiB input buffer
  land on fresh pages. aoc.rs keeps its scratch in front of the input so `_start` touches
  as few as possible.
- A data segment pre-faults its page during instantiate: `_start` looks faster but the
  total doesn't change. Compare totals, never `_start` alone.
- In node, `_start` runs in V8's baseline compiler (Liftoff; Workers' tiering is unknown,
  but every merged gain also held under TurboFan), so cost tracks wasm ops executed:
  fewer ops per iteration (bounds checks, branches) beats clever codegen, and LLVM/binaryen
  speed passes don't help. Loops near their op floor (d3p1's pair test) gain only ~1 us.
- Bigger modules haven't paid: SIMD, unrolling and lookup tables gave a few us at best for
  2x the size (d1p1 SIMD is on hold for the user). Size breaks ties, so prefer small.
- Under the shim each fd_read costs ~0.5 us. Reading in 4 KiB chunks into one reused page
  (keeping only what the solve needs) can save pages on larger inputs (T20/T21 on the
  board branch `claude/opt-board`).

## Standing criteria

- `just run`, `just example`, `just test` and `just wasm` keep working for every day.
- A solution's answer on the real input does not change.

## Reviewer checklist

- Answers match on native and wasm builds for each touched day/part.
- Day directories the user is working on are not touched.
- Unsafe code is sound (no aliasing of static buffers, no UB on short reads or empty input).
