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
D02 B: branch claude/d1-D02, x86 runs bench/D02-1 (EPYC 9V74) and bench/D02-2 (9V45), 60 rounds,
median us run1/run2: a_old959 36.31/22.35, b_simd2881 30.36/19.34, rd2wr floor 26.95/17.28.
Scalar candidates (no stack, no data segment, all state in ST at 16384):
- c_d02a: whole input read after a 1-page ST holding u32 counts (3 pages, 2 reads) 31.94/20.45.
- c_d02b: chunked, u16 counts, 6152 B buffer over 2 pages (2 pages, 3 reads) 31.64/20.66.
- c_d02e: chunked, u8 counts, 7152 B buffer over 2 pages (2 pages, 3 reads) 32.94/20.08.
- c_d02d: chunked, u16 counts, 2060 B buffer, 1 page (5 reads) 30.80/19.84.
- c_d02c: chunked, u8 counts, 3060 B buffer, 1 page (4 reads) 30.75/18.95  <- shipped on claude/d1-D02.
So one page total beats 2-3 pages even at 4-5 reads (extra reads ~0.3 us each, as D01 found),
and a scalar one-page build ties b_simd2881 (4 pages). u8 counts wrap into a u16 `hi` array on
the next page, touched only when a count passes 255 (fuzz + 1 MiB "000\n" + mixed >65535 pass).
Next: SIMD compute inside the one-page layout (D07).
D04 A: top-3 on x86, bench/D04-1 + bench/D04-2 (runs 47430915450, 47430926936, both EPYC 7763,
40 rounds). Throwaway builds of b_simd2881 with the parse or the top-3 looped 101x
(gen: /tmp/claude-501/hA/gen04.py); per-iteration cost = (101x - 1x)/100, run1/run2:
- SIMD scan (current) 0.31/0.23 us. Pre-shifted counts (bump += 1024, scan skips the shl)
  0.31/0.17: within noise, not worth it.
- scalar min/max-network scan 2.05/2.04 us: 7x the SIMD scan.
- running top-3 kept during counting (replace n's old key or the 3rd, re-sort): parse goes from
  1.82/1.81 to 2.86/3.00 us, i.e. +1.1 us, 4x what the scan it removes costs. Dead end.
- whole SIMD parse of the 7972 B input: 1.8 us. So compute in b_simd2881 is ~2.1 us total;
  the scan is ~0.3 of it: leave top-3 as is (SIMD scan, 0.3 us) in D05/D07.
Side finding: core::hint::black_box on a slice in main spilled it to the shadow stack, and those
builds ran ~2-6 us slower end-to-end than b_simd2881 with the same code: one more fresh page
(stack), as D01 predicts. Watch for anything that makes main use the stack (wasm-dis: global.get
of the stack pointer).
D03 C: x86 code shape (Cranelift 51 x86-64 AOT, dumped with a throwaway precompile + objdump;
pass has_ssse3/sse41/avx/avx2 cranelift flags or the cross-compile has baseline SSE2 only and
lowers i32x4 shuffles to libcalls). b_simd2881's parse lowers sanely: per 16 lines 4 loads,
xor/pmaxub, pmullw x2 + psrlw + paddw + pxor/pmaddwd/paddd per vector, then vpextrd + `add
[mem], 1` x16. Waste: u8x16_lt+all_true = 7 ops (psubusb+ptest = 2), constants spilled to the
stack and re-stored every iteration, epoch check (2 loads) per backedge. Fixing all of these
(sat check; relaxed i16x8 dot = pmaddubsw+pmaddwd; base folded into the address; 128 B blocks)
gave nothing measurable: runs bench/D03-1/2/3 (EPYC 7763, Xeon 6975P, EPYC 9V45 100 rounds) all
within +-0.3 us of b_simd2881. The scatter/I-O dominates, not ALU. Scalar parse costs ~+1.5-3
us vs SIMD, scalar top-3 ~+1.5 us (agrees with D04). Relaxed SIMD would also need build-wasm.sh
to pass --enable-relaxed-simd to wasm-opt and the board to accept it: not worth it. SIMD +
chunked (2 pages, u32 counts) draft: /tmp/claude-501/c/v/m_chunk.rs (fuzzed, also at 100 B chunks).
D07 B: branch claude/d1-D07 = D02's one-page reader + SIMD. x86 bench/D07-1 (9V74) / D07-2 (9V45),
60 rounds, median us: a_old959 35.86/23.05, b_simd2881 30.88/20.43, c_d02c 30.77/19.60,
c_d07a (SIMD parse + SIMD top-3) 27.91/18.01, c_d07b (SIMD parse, scalar top-3) 28.40/18.25,
c_d07c (scalar parse, SIMD top-3) 30.30/19.15, rd2wr floor 27.37/17.85. c_d07a / a_old959 =
0.778 / 0.781 (board target 0.754). The SIMD parse is the win here (~2 us), top-3 ~0.3-0.5.
Layout: ST at 16384 = iov, nio, out[24], ovf, counts [u8; 1008] (8 spare zeros for 16-byte scan
steps; the slow path traps on n >= 1000 itself), buf 3048 B; hi [u16; 1008] on the next page,
touched only when a u8 count wraps. Gotcha: an increment closure that captures &mut counts and is
passed into the SIMD fn put its captures on the shadow stack (an extra page); a capture-free
closure using &raw mut ST fields fixed it. 3770 B: the 16 inlined wrap checks; size-trimming
(e.g. one wrap check per block) is a possible follow-up if it ties on time.
D05 C: combine = claude/d1-D05 (n_one16), D02's one-page layout + b_simd2881's SIMD, but u16
counts instead of u8: ST = iov, nio, out[24], since, counts [u16; 1000], buf 2056 B; hi [u32; 1000]
on the next page. Each chunk of n bytes completes at most n/2 + 1 lines, so before feeding a
chunk, if since + n/2 + 2 > 65535 the u16 counts are flushed into hi (touched only by a >65000-line
input). The SIMD scatter then needs no wrap checks at all (offsets 2*(100a+10b+c): i16 weights
200 / -14356 instead of 400 / -28712; base folded into the store address via ptr::byte_add), at
the price of 5 reads instead of 4 for the 7972 B input. Result: within ~0.3 us of the rd2wr floor,
0.2-0.35 us under c_d07a in 3/3 runs (within noise) and 3421 B vs 3770 B: a better starting point
for D08's size work. Verified: check.sh, fuzz 2000/1, fuzz with a 100-byte buffer (flushes every
~126 KB, so the big hostiles exercise the flush path), 1 MiB exact (3 numbers > 65535 each,
shuffled and in runs), > 1 MiB traps, CRLF / mixed widths / no final newline match b_simd2881
(the hostile files' reference diffs are hash-order ties, same as b). Also: SIMD + chunked with u32
counts over 2 pages (m_chunk) 41.54 vs n_one16 40.55 in D05-1: the second page costs ~1 us.
D08 B: size. Shipped claude/d1-D08 = C's n_one16 with three trims, 3421 -> 2614 B, same speed
(bench/D08-3/4, 7763: 40.22/40.57 vs n_one16 40.41/40.55, c_d07a 42.17/41.29):
- SIMD top-3 over one 8-count vector per iteration instead of 5 unrolled (-574 B; 125 iterations,
  no measurable cost).
- the scalar 4-byte `while let` fast path only natively; on wasm the 64-byte blocks cover it and
  the <16 lines before a chunk end go through the byte loop (-150 B).
- product(a, b, c) out of line with scalar args (no shadow stack) and a branchless min/max
  scalar top-3 for the flushed case (-83 B).
Dead ends: opt-level "s" made main use the shadow stack (global.get of the stack pointer);
volatile-loaded v128 constants (to stop LLVM repeating 18-byte v128.consts) also spilled to the
stack and grew the module; c_d07a-based trims with 16- or 32-byte parse blocks (2135/2402 B) were
~1-2.5 us slower on x86 (bench/D08-1/2): keep 64-byte blocks. Keeping the scalar fast path on wasm
costs 150 B (2764 B, over 2.7 KiB).
G01 G: grader fidelity. Branch claude/d1-G01 adds a Firecracker mode to the Board bench workflow:
bench/config `MODE=firecracker|bare|both` (default both, one table per mode, compare within a
table). The microVM: Firecracker v1.18.0, CI guest kernel 6.1.155, 1 vCPU, 6 GiB, no huge pages,
debian:bookworm-slim rootfs, runner (built in rust:1.99.1-bookworm, like the board's) as uid 65534;
knobs FC_MEM_MIB, FC_HUGE, FC_BOOT_EXTRA, FC_BALLOON, FC_CPU_MAX, FC_CPU_TEMPLATE
(tools/wasmtime-bench/README.md has the table). Ratios to a_old959, 40 rounds, b_simd2881 / e3_2614 /
n_one16 / z_rd2wr:
- G01-1 (Xeon 8573C): FC 0.66/0.61/0.61/0.50, bare 0.63/0.63/0.57/0.53
- G01-2 (EPYC 9V45):  FC 0.74/0.70/0.68/0.57, bare 0.82/0.70/0.71/0.71
- G01-6 (Xeon 6975P): FC 0.67/0.64/0.64/0.50, bare 0.68/0.64/0.63/0.56
- G01-7 (EPYC 9V74):  FC 0.81/0.67/0.67/0.68, bare 0.78/0.69/0.73/0.68
- board: 1.11 / 0.68.
Knobs, FC only: free page reporting at order 0 (G01-3), cgroup cpu.max 1 CPU (G01-4), pti=on
spectre_v2=on mds=full (G01-5): <= 0.01 change vs the same CPU model. A fresh page costs ~0.6 us in the
microVM, ~0.7 bare (l09_rd2wr_t8 vs z_rd2wr, G01-6). Fitting the board's 3 points with pages (old 4,
simd 5, e3 1) needs ~9 us/page and zero compute; nothing here makes pages that expensive. gVisor
(runsc systrap, bench/G01-6) is ruled out as the board's sandbox: its thread-CPU clock reads 0.00 for
every sample, the board reports us. Conclusion: e3's 0.68 is predicted by both modes; b_simd's 1.11 by
neither (closest: slow 9V74 host, 0.81). With one submission per build (maybe on different Cloudflare
machines) the board's noise is unknown; the b_simd point may be noise. Low confidence that any knob
"fixes" the grader; use the FC table (quietest, same OS/user as the board), confirm close calls bare.
Runs take ~5-14 min: bench branches can't share the runner cache, so each builds the runner (~4-10 min).
