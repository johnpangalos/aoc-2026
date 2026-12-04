# Tasks

Baselines on the real input (node WASI, median of 300 runs): total / _start / size.
RE-BASELINED (lead): the leaderboard runs on Cloudflare Workers (JS WASI shim). Use `wasm-run.mjs --shim`.
Shim totals: d1p1 113 us · d1p2 126 · d2p1 112 · d2p2 115 · d3p1 193 (_start 41 / 52 / 32 / 39 / 111).
d1p1 419 us / 38 us / 1084 B · d1p2 440 / 43 / 1088 · d2p1 434 / 22 / 666 ·
d2p2 436 / 21 / 772 · d3p1 526 / 100 / 1235

| id | status | task | result |
|----|--------|------|--------|
| T01 | done | Speed up day_01/part_1_opt.rs (only that file). Assigned before the board existed; it pushes to `claude/opt-d1p1`. | on hold (lead): claude/opt-d1p1 (4fafc53), SIMD. Interleaved --shim A/B: total -1 to -3 us in 3/4 rounds (+2 us in 1), ~2%; _start -4 to -5 us; size 1084 -> 2241 B. Marginal against doubled size and unknown compile cost on Workers; left to the user |
| T02 | done | Speed up day_01/part_2_opt.rs (only that file). | claude/opt-T02: interleaved A/B median of 2000: total 397 -> 388 us / _start 33.7 -> 28.5 us (read-only stub 24.4) / 1088 -> 1325 B |
| T03 | done | Speed up day_02/part_1_opt.rs (only that file). Already small, so smaller wasm also counts. | claude/opt-T03: total 310 -> 309 us (same within noise) / _start 14 -> 20 us (page-fault shift, see notes) / 666 -> 579 B; loop ~30% faster on a 500 KB line |
| T04 | done | Speed up day_02/part_2_opt.rs (only that file). Already small, so smaller wasm also counts. | claude/opt-T04: total unchanged (in-process A/B 88.4 vs 89.2 us; wasm-run ~350 both) / _start 18 -> 27 us (only the BUF page fault moving out of instantiate, no data segment now; compute is ~1 us) / 772 -> 697 B |
| T05 | claimed session_01Q88F7GragDuSCeiBrXWweZ | Speed up day_03/part_1_opt.rs (only that file). Slowest _start (100 us), so the most room here. | |
| T06 | done | Research, no code to merge: what drives the ~400 us instantiate cost (memory pages, data segments, imports, module size)? Measure with variants of one module and write the findings in notes.md, plus follow-up tasks for anything worth trying. | findings in notes.md: in node, each WASI import costs ~100 us at instantiate (V8 Fast-API wrapper compile), more than everything else combined. See T10. |
| T07 | claimed session_01Q88F7HEfj4tmKtsdE95r7h | aoc.rs input()/_start/answer(): cheaper stdin reads (fewer fd_read calls, no needless buffer zeroing), less code. Must keep all five correct; report the effect on each. | |
| T08 | done | build-wasm.sh flags: opt-level 3 vs s/z, target features (simd128, bulk-memory), linker args such as a smaller stack or initial memory. Report the effect on all five. after: T06 | claude/opt-T08: no flag is faster (O2=O3 byte-identical; Os/Oz/simd128 same total on all five). Branch adds a per-solution `opt-level` in frontmatter; default builds byte-identical. Oz would be d2p1 579->561, d2p2 697->684, d3p1 1235->1210 B, same speed; d1 bigger. Re-measured under the JS shim: same conclusions. See T11. |
| T09 | open | Second pass on whichever of d1p1/d1p2/d2p1/d2p2/d3p1 has the slowest _start once T01–T05 are done, using what notes.md has learned. after: T01, T02, T03, T04, T05 | |
| T10 | dropped | aoc.rs: declare the WASI imports with a signature V8 cannot fast-call (e.g. `-> f64` result compared with `!= 0.0`, or no result), so node skips the ~100 us per-import Fast-API wrapper compile. Measured d2p1 total 338 -> 67 us in node. GATE: the lead must first confirm the leaderboard runs a JS/V8 WASI (node:wasi or a JS shim). wasmtime/wasmer type-check imports and are expected to refuse the module, which would be a total loss. Report all five plus size. added by T06. after: T07 | | no gain expected: the user says the leaderboard runs on Cloudflare Workers, whose WASI is a JS shim, and the node:wasi cost T06 found does not apply there. See notes. |
| T11 | open | Opt d2p1, d2p2 and d3p1 into `[profile.release]` `opt-level = "z"` in their frontmatter (uses the claude/opt-T08 build-wasm.sh change, so the lead merges T08 first). Measured same total, 13-25 B smaller each. Re-measure d3p1 on top of T05 and keep O3 for any solution where z is slower. added by T08. after: T05, T08 | |
