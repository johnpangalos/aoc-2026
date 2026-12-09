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
  Day 7 part 2: example.txt has no X (the reference traps), so: `tools/check.sh 7 2 day_07/example2.txt day_07/input.txt`.
- Fuzz an opt: `node tools/fuzz.mjs D P [N=2000] [seed=1]` checks `part_P_opt.rs` against
  `part_P.rs` on the day's edge cases (empty, no final newline, CRLF, exactly 1 MiB, ...) plus
  N seeded random inputs: opt native (debug, overflow checks on) and opt wasm under the JS
  shim. Stops at the first mismatch and saves the input to `target/fuzz/repro-dD-pP.txt`.
  Skips (and counts) inputs the reference rejects and day 1 ties at 3rd place, where the
  reference's pick follows hash order. ~2000 inputs take 10-40 s per part.
- Board timing (authoritative): `sh tools/wasmtime-bench/ab.sh before.wasm after.wasm
  day_0D/input.txt [30]` runs the board's own runner (Wasmtime 51 AOT, built locally once:
  tools/wasmtime-bench/README.md) on both modules alternately. A/A noise ~±0.4 us, but load
  moves both numbers between runs: run both orders, several times each, and keep a change
  only if it wins beyond the noise in every run.
- x86 grader: push `bench/<name>` with `bench/candidates/*.wasm` (+ `bench/config`:
  `INPUT=`, `ROUNDS=`, `MODE=firecracker|bare|both`); `.github/workflows/board-bench.yml`
  times them in a 1-vCPU Firecracker microVM (bookworm-slim, like the board's container)
  and/or bare on the runner. Firecracker is the quieter table; neither reproduces every
  board point (calibration in tools/wasmtime-bench/README.md). The board itself varies ~2x
  between submissions of the same module (d1p1 old build 81.72 then 38.77 us, SIMD 90.56
  then 43.59 us), so one submission can't rank two builds: trust the grader for that.
- Timing: `node --expose-gc tools/wasm-run.mjs --shim wasm/X.wasm input.txt 300` (median
  total and `_start`). `--shim` is a minimal plain-JS WASI like Cloudflare Workers' (where
  the leaderboard used to run); plain node:wasi adds ~100 us per import that Workers doesn't
  have. Secondary now: the board runs Wasmtime (above).
- A/B (secondary): `node --expose-gc tools/ab.mjs before.wasm after.wasm day_0D/input.txt
  2000` (interleaved in one process, shim; noise floor ±2 us) or `tools/workerd-bench`
  (±1.4 us). Run both orders: workerd-bench has favoured whichever module runs first by
  4-5 us. Back-to-back wasm-run.mjs runs drift ±15% and can't show gains this small.
- x86 instruction count: `sh tools/wasmtime-bench/x86-insn/run.sh day_0D/input.txt a.wasm
  b.wasm ...` runs the board's runner, built for x86-64, under qemu-user in Docker and
  counts the instructions inside its timed windows (tools/wasmtime-bench/README.md).
  Exact for the module's own code; the host's share moves by a few hundred between runs
  (spreads of 407-547 measured), so the table gives `total`, the cheapest of 5 runs, and
  `hi`, the dearest. User-mode only, so it ranks builds
  with the same pages and WASI calls and says nothing about page faults.
  `x86-insn/less.sh input new.wasm old.wasm` fails unless new's `hi` is more than 600 (the
  noise margin) below old's `total`.
- Day 1 layout: `node tools/d1-layout.mjs` fails unless both day 1 opt builds touch one
  4 KiB page with at most 4 reads and 1 write on input.txt (1 wasm page, no data, no globals).
- Day 1 property test: `node tools/d1-prop.mjs P wasm/day_01_part_P_opt.wasm [old.wasm]
  [N=1000] [seed=1]` checks the wasm against a plain model (and an older build) on hostile
  inputs (counts past 255 and 65535, 1 MiB and 1 MiB + 1, CRLF, bad bytes) plus N random
  ones, with fd_read handing out whole buffers, 1 byte, and odd sizes. Ties included.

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

These predate the board's move to Wasmtime (next section); they hold for node and workerd.

- Initial memory size is the biggest cost in workerd (where the leaderboard ran), not in node:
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
- Bigger modules rarely paid under node/workerd: SIMD, unrolling and lookup tables gave a few
  us at best for 2x the size. SIMD is allowed (the user lifted the d1p1 hold), but it must
  win on the board's runner (below). Size breaks ties, so prefer small.
- Under the shim each fd_read costs ~0.5 us. Reading in 4 KiB chunks into one reused page
  (keeping only what the solve needs) can save pages on larger inputs (T20/T21 on the
  board branch `claude/opt-board`).

## Performance notes (the board's runner: Wasmtime 51)

The board no longer runs workerd: it runs its published runner (Wasmtime 51, AOT-compiled
with Cranelift, fresh instance per sample, stdin a `MemoryInputPipe`) and ranks by the
median thread-CPU time of instantiate + `_start`, WASI calls included. Time with
`tools/wasmtime-bench` (Checks). Lessons from d1p1 (local Apple Silicon, base ~19-20 us):

- Most of a small solution is fixed cost: an empty `_start` ~5.5 us, the first WASI call
  of any kind ~5 us more (wasmtime-wasi's p1 adapter builds its descriptor table lazily),
  each further call ~0.5-0.8 us. d1p1's read + EOF read + write floor is ~13 us of ~19.
- A short read doesn't prove EOF on a pipe, so the EOF fd_read stays (~0.6 us).
- Reading `/input.txt` (path_open + reads) costs ~16 us more than stdin. Don't.
- Each fresh memory page touched costs ~0.6-1.4 us here (16 KiB pages on macOS; the
  board's host likely has 4 KiB ones). Keep the touched data together: d1p1 dropped its
  shadow stack page by keeping all its data in statics and registers.
- Moving the input up against aoc.rs's state (no 4 KiB chunk buffer between them without
  `chunked`) saved a page on a 10 KB d1 input, but slowed d3p1 by ~0.8 us (likely: input no
  longer page-aligned): reverted.
- A `[T; N]` returned from a `#[target_feature]` function (or passed out of it) goes
  through the shadow stack, i.e. memory: keep results in registers or inline the consumer.
- Cranelift loops pay an interrupt (epoch) check per iteration and spill loop-invariant
  vector constants around it, reloading them every iteration: do more per iteration.
  d1p1's top-3 scan: 10 vectors per iteration in two independent sets 0.23 us, 2 per
  iteration 0.7 us, 25 per iteration worse again (spills).
- d1p1's parse is bound by its ~2000 count increments (load + add + store each, ~0.55 us);
  the SIMD decode and checks around them cost ~0.45 us and overlap little.
- Didn't pay for d1p1: 128/256-byte parse blocks (level end to end, +2-3 KiB), u64 lane
  extraction (LLVM folds it back), storing index vectors and reloading them as scalars
  (much slower), sub_sat/any_true checks instead of max/all_true (level), the count base
  in the load offset instead of a vector add (level), constants rebuilt each iteration so
  nothing spills (slower), separate tables per lane (level), a top-3 prefilter on group
  maxima (level end to end), a declared memory maximum (level), memory 0 pages + grow
  (slower). memory.fill of 4 KB is only ~0.05 us.
- Measure compute in isolation by looping the solve 100x inside a throwaway build (no
  output inside the loop): the runner's noise is bigger than most compute changes.
- Line loops: don't let the next load's address wait on this line's newline search (d4:
  "load 16 at line start, find '\n', jump past it" ran ~9 ns per line, slower than a
  branchless byte loop). Find newlines at a fixed stride (16 or 64 bytes) and iterate the
  bit mask; 64-byte groups paid for d4p1's line scan, not for d4p2's copying strip.
- Compacting in place with wide stores (d4p2 strips newlines into the read buffer): a
  store can overwrite bytes behind the read point, so read them before, or carry what is
  needed (the '\r' flag) instead of re-reading.
- Macs have 16 KiB pages, so two adjacent 4 KiB pages (aoc.rs's state at 16384 and the
  input right after it) time as one locally and as two on the board: count 4 KiB pages
  from the wat's addresses, don't trust the local number (d2p2 looked level with d2p1 here
  and scored 4 us worse there).
- A scan with no scalar tail (d2): read into a buffer with spare room, store a '\n' after
  the bytes read, run whole 16-byte blocks until one holds a terminator, then mask that
  block's lanes with `splat(ctz(bitmask)) > [0..16]`. 64 bytes per iteration ran the d2
  scans in ~60% of the time of 32 (60-80 ns for 1 KB); validating bytes in the same pass
  (xor against a second table lookup) was free.
- Cranelift 0.138 turns division by a constant into a multiply and `i8x16.shuffle` of
  adjacent lanes into one palignr on x86: neither needs working around.
- Read the x86 code the board will run, don't guess it: a 20-line program on the runner's
  Cargo.lock (wasmtime with `all-arch`, `Config::target("x86_64-unknown-linux-gnu")`,
  `epoch_interruption(true)`, `cranelift_flag_enable("has_avx")` etc., then
  `precompile_module`) writes an ELF that `objdump -d -M intel` disassembles. Count
  instructions per loop iteration: the arm64 code timed locally differs a lot (other
  lowerings, address arithmetic), so local timings hide x86-only costs. Still confirm on
  the x86 grader.
- What Cranelift's x86 code costs (from that disassembly, d1):
  - A loop back-edge is an epoch check (5 instructions) plus a store and a reload of every
    vector live across it, constants included (no callee-saved xmm registers): a
    two-vector top-3 loop spent 12 of its 33 instructions on spills. Do 4+ vectors per
    iteration and keep few vectors live. LLVM unrolls short fixed loops fully (d1's
    63-vector byte sum is straight-line code: bigger wasm, no loop cost).
  - A lane to a scalar index is 2 instructions (`pextrw` + `movzx`, or `pextrd` + `mov`),
    an 8- or 16-bit count increment 3 more (load, add, store). A 32- or 64-bit one is a
    single `add dword [mem], 1` (plus a dead `lea`), so d1 bumps its byte counts with an
    unaligned u32 add: 4 per line. A scalar index loaded from memory also costs 2
    (`movzx` + `mov`): a two-pass "store the numbers, then count them" parse was 6 per
    line against 5.
  - `u32x4_extadd_pairwise_u16x8` is 3 instructions with 3 constants; `i32x4_dot_i16x8`
    is one `pmaddwd`, `u16x8_extadd_pairwise_u8x16` one `pmaddubsw`. d1 decodes four
    "ddd\n" lines with one `pmullw` and one `pmaddwd` (was 7 instructions).
  - OR-ing 16 values into a flag inside a block runs out of scalar registers: they were
    spilled and reloaded. Check afterwards from memory instead (d1 sums the counts).
  - LLVM leaves `ptr.add(i + 16)` as an add, not a load offset: 3 `lea` per 4 loads.

**Local Mac timings did not predict the board** (d1p1 SIMD: 0.73x locally, 1.11x on the
board), so time on x86 Linux: push a `bench/<name>` branch with `bench/candidates/*.wasm`
and the `Board bench` workflow times them round-robin with our runner stand-in
(`tools/wasmtime-bench/runner`; the board's site refuses CI downloads). Compare only within
one run (hosts vary 2x), and always include the old build and a read+read+write floor
module. x86 costs (D01 on the `claude/d1-board` team board, EPYC, 40 rounds):

- fd_write of the answer ~10 us and having a memory ~3 us, both fixed; the first fd_read of
  an 8 KB input with its 2 fresh pages ~5.5 us; each further (or EOF) read ~0-0.5 us.
- Each fresh 4 KiB page written ~1.5-2 us; memory.grow(1) ~3-4 us even if untouched; any
  data segment ~7-9 us; reading `/input.txt` ~+25 us. Initial memory 1 vs 17 pages, read
  buffer size and iovec count: no effect.
- So pages beat compute: d1p1 reads stdin through a ~2 KiB buffer in the same 4 KiB page
  as its iovec, answer digits and u16 counts (4 reads, 1 page) and sits at the I/O floor.
  Smaller blocks (16/32 B) or a scalar parse cost 1-2.5 us; opt-level s used the shadow
  stack; a closure capturing references, passed into a `#[target_feature]` fn, or
  `black_box` in main, spills to the shadow stack (a fresh page, 2-6 us).
- d1p1/d1p2 since: byte counts (1000 B instead of 2000) leave a 3072-byte buffer in the
  same page, so an 8 KB input takes 3 reads + EOF instead of 4 + EOF (a data read is
  ~0.4 us locally; one page can't do fewer: two reads of 4 KB leave no room for any
  counts). A count wrapping past 255 (and, with the u32 add, carrying into the next
  count) is found by summing the counts once per read; those lines are then taken back
  in reverse and redone with u32 spill counts on the next page. Top/bottom 3 in two passes over the
  bytes (third highest count per lane, then only the numbers that reach it): ~1100 x86
  instructions against ~5600 for the u32 key network. Not measured on x86 yet.
- x86 instruction counts (tools/wasmtime-bench/x86-insn, d1 input, per sample): an empty
  `_start` 5.8k; each fd_read ~4.4k inside wasmtime-wasi whatever it reads; 3 reads + EOF
  + write with no compute 31.6k. d1p1 at 5f9d2dc was 49.6k, 17.9k of it its own code:
  13.3k the parse (107 a 64-byte block), 1.35k nine lines in `feed`'s byte loop at the
  end of the input (~140 a line), 1.4k the top 3, 0.9k three byte sums. Now 46.4k / 14.7k:
  - 128-byte parse blocks, two per loop round: 185 per 128 bytes (5.8 a line, 4 of them
    the count's `pextrw`, `movzx`, dead `lea` and `add`). Each loop round costs 15-19 of
    its own (epoch check, 3 constants stored and reloaded, compare and jumps), so halving
    the rounds twice saved 1.6k. (Timed on arm64 these blocks were level, above; the count
    says they are 9% of the module's code.)
  - A 16-byte block loop after the 128-byte one leaves the byte loop at most 3 lines.
  - The top-3 first pass as straight-line code with one set of lanes: 7.5 a vector
    against 12 as a loop of four.
- What didn't cut x86 instructions on d1 (Cranelift 0.138), so don't retry:
  - An index read back from memory costs what a lane does: `mov eax, [m]` + `mov ecx,
    eax`. Cranelift folds a load into a zero-extend only for 8- and 16-bit `load`s, which
    wasm's `load8_u`/`load16_u` aren't; a 32-bit value counts as zero-extended only out
    of add, sub, mul, and, or, xor and shifts. The `add [mem], 1` always brings a dead
    `lea` (the address has two uses, the load and the store).
  - `ptr.add(16 * k)`, a pointer loop, or `unchecked_add` on the address: LLVM's loop
    strength reduction rewrites them all to the same `i32.add`, never a load offset.
  - Cranelift keeps loads in program order and sinks pure ops down to their first use
    with a side effect. Straight-line code over N vectors therefore does all N loads
    first and spills all but ~14 (+2 each); a load is never folded into the op that uses
    it unless nothing else that can trap sits between them. A store in between breaks
    the group up (a volatile store of the running value every 4 vectors took the top-3
    pass from 566 to 487), which wasn't worth a hack. The byte sum (63 vectors, 304) is
    at that floor: `add_sat` chains keep LLVM's order and changed nothing.
  - `i16x8.extadd_pairwise_i8x16_s` reloads its constant for every use (2 instructions
    against the unsigned one's `pmaddubsw x, [const]`).
- The count is user-mode only. The 2-read, 3-page d1p1 (6be2a10) runs 39.5k, 7k fewer
  than the one-page build, all of it the two reads it saves; the two page faults it adds
  are kernel time the count can't see. Pages against reads is a timing question (the x86
  grader numbers above), compute within one layout is what the count decides.

## Standing criteria

- `just run`, `just example`, `just test` and `just wasm` keep working for every day.
- A solution's answer on the real input does not change.

## Reviewer checklist

- Answers match on native and wasm builds for each touched day/part.
- Day directories the user is working on are not touched.
- Unsafe code is sound (no aliasing of static buffers, no UB on short reads or empty input).
