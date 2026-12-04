# Tasks

Baselines on the real input (node WASI, median of 300 runs): total / _start / size.
d1p1 419 us / 38 us / 1084 B · d1p2 440 / 43 / 1088 · d2p1 434 / 22 / 666 ·
d2p2 436 / 21 / 772 · d3p1 526 / 100 / 1235

| id | status | task | result |
|----|--------|------|--------|
| T01 | claimed session_01Q88F7L83BzqvySc6ybw6nC | Speed up day_01/part_1_opt.rs (only that file). Assigned before the board existed; it pushes to `claude/opt-d1p1`. | |
| T02 | claimed session_01Q88F7Kcu12uwi2EhAusNdh | Speed up day_01/part_2_opt.rs (only that file). | |
| T03 | done | Speed up day_02/part_1_opt.rs (only that file). Already small, so smaller wasm also counts. | claude/opt-T03: total 310 -> 309 us (same within noise) / _start 14 -> 20 us (page-fault shift, see notes) / 666 -> 579 B; loop ~30% faster on a 500 KB line |
| T04 | done | Speed up day_02/part_2_opt.rs (only that file). Already small, so smaller wasm also counts. | claude/opt-T04: total unchanged (in-process A/B 88.4 vs 89.2 us; wasm-run ~350 both) / _start 18 -> 27 us (only the BUF page fault moving out of instantiate, no data segment now; compute is ~1 us) / 772 -> 697 B |
| T05 | claimed session_01Q88F7GragDuSCeiBrXWweZ | Speed up day_03/part_1_opt.rs (only that file). Slowest _start (100 us), so the most room here. | |
| T06 | claimed session_01Q88F7KforuFwS1Uk5dfQsh | Research, no code to merge: what drives the ~400 us instantiate cost (memory pages, data segments, imports, module size)? Measure with variants of one module and write the findings in notes.md, plus follow-up tasks for anything worth trying. | |
| T07 | claimed session_01Q88F7HEfj4tmKtsdE95r7h | aoc.rs input()/_start/answer(): cheaper stdin reads (fewer fd_read calls, no needless buffer zeroing), less code. Must keep all five correct; report the effect on each. | |
| T08 | open | build-wasm.sh flags: opt-level 3 vs s/z, target features (simd128, bulk-memory), linker args such as a smaller stack or initial memory. Report the effect on all five. after: T06 | |
| T09 | open | Second pass on whichever of d1p1/d1p2/d2p1/d2p2/d3p1 has the slowest _start once T01–T05 are done, using what notes.md has learned. after: T01, T02, T03, T04, T05 | |
