A/B timing on the leaderboard's own runner, built and run locally (nothing is uploaded or sent anywhere). The board runs Wasmtime 51 with modules compiled ahead of time by Cranelift, a fresh instance per sample, stdin as an in-memory pipe and `/input.txt` preopened, and ranks by the median thread-CPU time of instantiate + `_start`, WASI calls included.

The runner's source isn't kept in this repo. Once per checkout, download its four files from https://run-my-wasm.jactor.dev/leaderboards/aoc-2026/benchmark into this directory: `Cargo.toml`, `Cargo.lock`, `main.rs` and `Containerfile.txt` (they are gitignored here). Then build it, from the repo root:

    CARGO_TARGET_DIR=tools/wasmtime-bench/target cargo +stable build --locked --release --manifest-path tools/wasmtime-bench/Cargo.toml

That gives `tools/wasmtime-bench/target/release/aoc-benchmark` (also gitignored). Run it on one module with `tools/wasmtime-bench/target/release/aoc-benchmark X.wasm < input.txt`, which prints the board's JSON (answer, `cpuMedianNs`, memory pages).

A/B two modules:

    sh tools/wasmtime-bench/ab.sh before.wasm after.wasm day_0D/input.txt [rounds=30]

It runs the runner on A and B alternately and prints the median of the per-run medians for each, plus both answers. A module against itself (A/A) agrees to about ±0.4 us at 30 rounds, but the machine's load moves both numbers between runs. Run both orders (A/B and B/A), several times each, and keep a change only if it wins beyond that noise in every run. Set `AOC_BENCH` to use a runner binary elsewhere.

`runner/` is our own stand-in for that runner, written from the board's description of its method, with the same Wasmtime 51 config: CI can't download the board's source (its site answers 403), so the x86 workflow (`.github/workflows/board-bench.yml`, run by pushing a `bench/<name>` branch with `bench/candidates/*.wasm`) builds this one. Locally it reads 0.5-1.7 us lower than the board's runner on every module, in the same order. `batch.sh input.txt rounds a.wasm b.wasm ...` times any number of modules round-robin; set `AOC_BENCH=tools/wasmtime-bench/target-runner/release/board-runner` to use it.

## Grader modes: bare and Firecracker

The board's runner runs in a Cloudflare Container (per Cloudflare's docs a Firecracker microVM; `standard-2` = 1 vCPU, 6 GiB), its image built from `rust:1.99.1-bookworm` and run on `debian:bookworm-slim` as uid 65534. The workflow has two modes, picked with `MODE=` in `bench/config` (default `both`); each prints its own table, so compare only within one table:

- `bare`: batch.sh straight on the GitHub runner (4 vCPU Azure VM).
- `firecracker`: `firecracker/run.sh` boots a 1-vCPU, 6 GiB Firecracker microVM (Firecracker v1.18.0, Firecracker CI guest kernel 6.1.155, both pinned by SHA-256 in the workflow) on the runner's KVM. Its root filesystem is `debian:bookworm-slim` (pinned by digest) exported to ext4 with the runner, batch.sh, the input and the candidates added; `firecracker/init.sh` is PID 1, runs batch.sh as uid 65534 and prints the table on the serial console. Knobs in `bench/config`: `FC_MEM_MIB`, `FC_HUGE` (None/Transparent/2M), `FC_BOOT_EXTRA` (guest kernel args, e.g. `mitigations=off`), `FC_BALLOON` (none/fpr/fph), `FC_CPU_MAX` (cgroup v2 `cpu.max` around the bench), `FC_CPU_TEMPLATE`. The guest's kernel, CPU flags and mitigations are printed above its table.

Both modes use one runner binary, built in the pinned `rust:1.99.1-bookworm` image. The Firecracker mode is the quieter one: median and min within ~3% (bare: 10-30%), and two runs on the same CPU model gave the same ratios to 0.01.

Calibration (G01, bench/G01-1..7, 40 rounds; median ratio to a_old959 in the same table; board = one submission each):

| run (host CPU) | mode | b_simd2881 | e3_2614 | n_one16 | z_rd2wr |
|---|---|---|---|---|---|
| board | | **1.11** | **0.68** | | |
| G01-1 (Xeon 8573C) | bare | 0.63 | 0.63 | 0.57 | 0.53 |
| G01-1 (Xeon 8573C) | firecracker | 0.66 | 0.61 | 0.61 | 0.50 |
| G01-2 (EPYC 9V45) | bare | 0.82 | 0.70 | 0.71 | 0.71 |
| G01-2 (EPYC 9V45) | firecracker | 0.74 | 0.70 | 0.68 | 0.57 |
| G01-6 (Xeon 6975P) | bare | 0.68 | 0.64 | 0.63 | 0.56 |
| G01-6 (Xeon 6975P) | firecracker | 0.67 | 0.64 | 0.64 | 0.50 |
| G01-7 (EPYC 9V74) | bare | 0.78 | 0.69 | 0.73 | 0.68 |
| G01-7 (EPYC 9V74) | firecracker | 0.81 | 0.67 | 0.67 | 0.68 |
| G01-3 (6975P) | fc, free page reporting at order 0 | 0.67 | 0.65 | 0.64 | 0.50 |
| G01-4 (9V45) | fc, cgroup cpu.max 1 CPU | 0.74 | 0.70 | 0.68 | 0.57 |
| G01-5 (Xeon 8370C) | fc, pti=on spectre_v2=on mds=full | 0.74 | 0.68 | 0.67 | 0.60 |

What it shows:

- Neither mode reproduces the board's b_simd2881 > a_old959. Both put e3_2614 at 0.61-0.70 of old, around the board's 0.68, and the order e3 ≈ n_one16 < b_simd < old.
- A fresh 4 KiB page costs ~0.6 us in the microVM and ~0.7 us bare (l09_rd2wr_t8 vs z_rd2wr, G01-6). Fitting the board's three points with "pages touched" (old ~4, SIMD ~5, e3 1) needs ~9 us per page and no compute cost at all; nothing tried here makes pages that expensive. 6 GiB guest, no huge pages and mitigations on are already the defaults; free page reporting, a 1-CPU cgroup quota and forced PTI/Spectre/MDS mitigations moved the ratios by ≤0.01 against the same CPU model. The host CPU model moves them most: b_simd 0.66 on new Intel, 0.74 on EPYC 9V45 and Ice Lake, 0.81 on the slow EPYC 9V74 host (G01-7, whose absolute times, 18-26 us in the microVM, are also the closest to the board's).
- gVisor (runsc, systrap) is ruled out as the board's sandbox: its thread-CPU clock read 0 for every sample (bench/G01-6), while the board reports microsecond values.
- The board's absolute times (55-91 us) are 4-8x the microVM's (6-24 us). With one submission per build, possibly on different machines, its noise is unknown; a ±15% spread between submissions would explain the b_simd point by itself. Treat the board's b_simd2881 number as unexplained, not as a page-cost law.

Use the Firecracker table for decisions (lowest noise, same OS and user as the board); confirm a close call in `bare` too.

## Floor costs

The board is now one dedicated Linux x86-64 VPS (Wasmtime 51, same runner).
macOS hides two of its costs: 16 KiB pages and cheap WASI calls. A closer
local stand-in is the board's own Containerfile built natively for arm64
Linux in Docker (4 KiB pages):

    docker build -f tools/wasmtime-bench/Containerfile.txt -t aoc-benchmark-arm tools/wasmtime-bench
    docker run --rm --cpus=1 --network=none -v "$PWD:/w" --entrypoint sh aoc-benchmark-arm \
      -c 'cd /w && AOC_BENCH=/usr/local/bin/aoc-benchmark sh tools/wasmtime-bench/batch.sh day_01/input.txt 30 a.wasm b.wasm'

Hand-written WAT probes measured that way (cpuMedianNs, 2026-12-06). These
are arm64 Linux container numbers, not the board's:

| what | cost |
|---|---|
| instantiate, memory of 0 / 1 wasm page | 5.3-5.7 / 6.4-7.0 us |
| first WASI call (wasmtime-wasi's lazy p1 init) plus one fd_write | +6 us |
| each further fd_read (data or EOF alike) | ~1.8 us |
| each fresh 4 KiB page touched | ~0.9 us |
| memory max, read size (4 KB vs 60 KB), grow vs initial page | no gain |

In this container a WASI call costs about two fresh pages. x86 says the
opposite: the x86 grader runs recorded in FEATURE_FLOW.md ("Performance
notes (the board's runner: Wasmtime 51)") price a fresh 4 KiB page at
~1.5-2 us and a further fd_read at ~0-0.5 us, so on the board a fresh page
costs more than a read. Lay memory out by the x86 numbers: keep what a run
touches in as few 4 KiB pages as it can, even when that takes another read
(day 1 reads through a 3072-byte buffer in the page that holds its counts:
3 reads and the EOF read, one page; `node tools/d1-layout.mjs` checks it).
Use this container for what carries over to the board: the fixed costs
and how many 4 KiB pages a module touches. A module doing read + EOF read
+ write of "0" is the floor (~17.4 us there); day 2 sits on it.

## x86 instruction counts

`x86-insn/run.sh input.txt a.wasm b.wasm ...` counts the x86-64
instructions each module costs inside the runner's timed windows
(instantiate and `_start`, WASI calls included). It builds the board's
runner for x86_64-unknown-linux-gnu in Docker and runs it under qemu-user
with a small TCG plugin (`x86-insn/insn_window.c`) that counts the main
thread's instructions between the runner's own CLOCK_THREAD_CPUTIME_ID
reads. Each module runs 5 times (`RUNS`) and each run counts as its
cheapest timed sample. The table's columns are `instantiate _start total
hi answer module`: `total` is the cheapest of the 5 runs (its instantiate
plus its `_start`) and `hi` the dearest. The module's own code repeats
exactly; the host's side moves by a few hundred (the cheapest sample of a
process spanned 407-547 over 100 processes on day 1's input). Modules are
copied in as 001.wasm, 002.wasm..., so two paths with one file name are
measured separately. `x86-insn/less.sh input.txt new.wasm old.wasm` says
ok only when the answers match and new's `hi` is more than 600 (its
`MARGIN`, the noise) below old's `total`, so the same bytes never pass
against themselves; `x86-insn/disas.sh a.wasm` prints the x86 code
Cranelift makes.
`RUNNER_SRC` names the directory with the runner's source if it isn't this
one.

    sh tools/wasmtime-bench/x86-insn/run.sh day_01/input.txt empty.wasm floor.wasm wasm/day_01_part_1_opt.wasm

The counts are user-mode instructions only. They rank two builds with the
same pages and WASI calls; they can't price a page fault (kernel time)
against a call. Day 1's input, 2026-12-06 (`x86-insn/empty.wat` and
`floor.wat`, assembled with `tools/node_modules/.bin/wasm-as`):

| module | instantiate | `_start` | total |
|---|---|---|---|
| empty `_start`, 1 page of memory | 5526 | 264 | 5790 |
| I/O floor: 3 reads + EOF read + write, no compute | 6006 | 25592 | 31598 |
| the same with 1 read + EOF read (8 KiB buffer, 3 pages) | 6006 | 16843 | 22849 |
| d1p1, one page, 64-byte blocks (5f9d2dc) | 6006 | 43327-43699 | 49333-49853 |
| d1p1, one page, 128-byte blocks | 6006 | 40283-40435 | 46289-46441 |
| d1p2, one page, 64-byte blocks (5f9d2dc) | 6006 | 43783-43930 | 49789-49936 |
| d1p2, one page, 128-byte blocks | 6006 | 40554-40582 | 46560-46588 |

So an fd_read is ~4400 instructions inside wasmtime-wasi, whatever it
reads, and day 1's own code is ~14700 of its ~46400 (it was ~17900).
