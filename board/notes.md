# Notes (append-only, newest last)

lead: the board runs Wasmtime 51 AOT on x86-64 Linux (Cloudflare container, 1 vCPU). Our
runner stand-in is tools/wasmtime-bench/runner; push `bench/<name>` with
bench/candidates/*.wasm to time on x86 (see PROTOCOL.md). Locally (Apple Silicon) the SIMD
build was 0.71-0.75x the old one; on x86 CI 0.86x; on the board 1.11x (single submissions).
Local Mac timing is a hint only.
lead: correctness tools: `sh tools/check.sh 1 1`, `node tools/fuzz.mjs 1 1 2000 1` (export
CARGO_BUILD_BUILD_DIR=$PWD/target/build). Ties at 3rd place go to the larger number (base
behaviour); fuzz skips hash-order-ambiguous ties.
D01 A: x86 cost ladder, branches bench/D01-1 (run 47429472322, EPYC 7763, noisy) and bench/D01-2
(run 47429486987, EPYC 9V74), 40 rounds, medians us run1/run2. Modules: /tmp/claude-501/hA/mk.sh
(lad/*.wat). Both runs were slower hosts than d1-x86-1: a_old959 55.2/36.8, b_simd2881 44.8/33.1,
rd2wr floor ~40.5/26.6 (run1's own rd2wr row read 44.7, an outlier; rd1wr/rd3wr/p2/iov2/b8k all ~40).
- empty 1 page 20.0/10.9; no memory at all 13.1/7.8 (having a memory ~3 us, unavoidable).
- fd_write of the answer (+page 0) +12/+10.4: the biggest single cost, fixed.
- first fd_read of the whole input (incl. its 2 fresh pages) +5.5ish; the EOF read and any
  further empty read ~0-0.5 each (rd1wr 39.3/26.7, rd2wr ~40/26.6, rd3wr 40.4/26.8).
- each fresh 4 KiB page written: t1 +1.6/+1.9, t2 +3.5/+3.4, t4 +7.2/+5.2, t8 +15.8/+13.3:
  ~1.5-2 us per page. This is the main controllable cost.
- initial memory 1 vs 2 vs 17 wasm pages: no difference. memory.grow(1) +4/+3.2 even untouched
  (+5.2 with a store into it): never grow on the normal path.
- ANY data segment costs ~7-9 us: 16 B (d16) +8.9/+7.2, 4 KiB +9.6/+7.7, 4 KiB read once
  +13.8/+9.4. (Wasmtime builds a CoW memory image when there is data.) No rodata tables, no
  nonzero-initialised statics: check every candidate's wasm-dis for `(data`. a/b have none.
- where the input lands (page 0 vs past 16 KiB), 2 iovecs vs 1, 8 KiB vs 64 KiB buffer: no
  difference (all within ~1 us noise of rd2wr).
- reading the preopened /input.txt via path_open instead of stdin: +29/+24. Stick to stdin.
Implications for d1p1: b_simd2881 is floor + ~6.5 us (run2). It touches 4 fresh pages
(COUNTS at 16384, ST at 20384, input 24480..32452 = pages 4,5,6,7) vs the floor's 3; the rest is
compute. Cut first: fresh pages (~1.7 us each), then compute. Never add a data segment or grow.
A chunked reader (input read 4 KiB at a time into the ST page, as aoc.rs's `chunked` feature
does) costs ~1 extra fd_read (~0.5 us) but drops the 2 input pages: 2 pages total
(ST+buf, counts) vs 4, worth ~3 us on paper; added as D06.
