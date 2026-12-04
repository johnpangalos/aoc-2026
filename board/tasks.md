# Tasks

Baseline, x86 bench run 47428217068 (`bench/d1-x86-1`, AMD EPYC 9V45, our runner, 40 rounds,
median us): a_old959 26.04 · b_simd2881 22.43 · I/O floors: z_empty 7.23, z_wr 15.75,
z_rd2wr 19.84, z_rd2wr_1pg 20.15. Board (one submission each): a_old959 81.72,
b_simd2881 90.56, leader 61.59 (2.7 KiB). The board is ~3-3.5x slower than the CI runner;
if it scales evenly, its read+read+write floor is ~60 us and the leader sits at it. So the
target is: as little as possible above the I/O floor, on x86. Lead's hypothesis: on the
board's VM, page faults and syscalls cost far more than on CI, so pages touched and WASI
calls may matter more than compute. Test it.

| id | status | task | result |
|----|--------|------|--------|
| D01 | claimed A | Research, no code to ship: an x86 cost ladder. Build minimal WAT modules (like the z_ ones; the implementor's generator is /tmp/claude-501/ff-d1p1/diag/mk.sh, assembler tools/node_modules/.bin/wasm-as) and time them in ONE x86 bench run: empty; wr; rd1wr (one read of the whole input, no EOF read: diagnostic only); rd2wr; rd3wr; rd2wr that also writes 1, 2, 4 and 8 extra fresh 4 KiB pages; rd2wr with 2 and 17 initial pages; rd2wr with memory.grow; rd2wr with a 4 KiB data segment; rd2wr reading into page 0 vs past 16 KiB; an iovec of 2 buffers vs 1; fd_read of 8 KiB vs 64 KiB buffer. Report each op's x86 cost (median, two runs) in notes.md, and what it implies for d1p1 (which costs to cut first). Add follow-up tasks. | |
| D02 | claimed B | Fewest pages, scalar: a d1p1 that touches the fewest fresh pages possible. Counts must hold up to 262144 (1 MiB of "000\n"), so u16 counts need a correct overflow path; u32 (4000 B) is one page anyway. Counts placed in the same 4 KiB page as aoc.rs's state / iovec, input read right after it, nothing on the shadow stack (no stack-pointer global use), scalar parse (the old fast path). Edit only day_01/part_1_opt.rs (and, if you must, a copy of aoc.rs inlined into it — not aoc.rs itself). Bench vs both baselines on x86, twice. | |
| D03 | claimed C | SIMD on x86: is b_simd2881's parse/top-3 the right shape for Cranelift x86-64 (SSE4.1/AVX2 lowering of i16x8_mul, u8x16_all_true, lane extracts)? Dump the AOT code (`wasmtime compile` + objdump, or cranelift via the runner) for the hot loops on x86-64, compare with a scalar build (a_old959-style parse) and a mixed one (SIMD validate + scalar index), and bench them on x86. Keep whichever is fastest on x86; report sizes. Edit only day_01/part_1_opt.rs. | |
| D04 | open | Top-3 and the 1000-entry scan on x86: cheapest way to get the top three counts. Options: track max during counting (top-3 needs care: counts only grow, so a running top-3 with replacement works if you handle an entry already in the top), scan only nonzero range, SIMD scan (current), scalar scan. Micro-benchmark compute in isolation on x86 (loop the solve 100x in a throwaway build) and bench end-to-end. Edit only day_01/part_1_opt.rs. after: D01 | |
| D05 | open | Combine: once D01-D04 are done, build the best combination of their wins as day_01/part_1_opt.rs, verify (check.sh, fuzz, plus the hostile inputs in /tmp/claude-501/ff-d1p1/criteria.md), and bench it against both baselines and the best individual candidates on x86, three runs. Report to the lead with the branch. after: D01, D02, D03, D04 | |
