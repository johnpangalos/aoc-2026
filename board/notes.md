# Notes

Newest last. `<task id> <session_id>: finding`.

- lead: `wasm-run.mjs` needs `--expose-gc` for timing runs; without it node segfaults after a few dozen instances.
- lead: total time is ~400 us, but `_start` is only 20–100 us. Most of each run goes to instantiation, which is what T06 looks at.
- T03 session_01Q88F7KforuFwS1Uk5dfQsh: compare `_start` across variants only together with total. A module with a data segment at 1 MiB (e.g. a small lookup table, placed right before BUF) touches BUF's first page during instantiation, so that page fault is counted in instantiate. Drop the segment and the same fault moves into `_start` (d2p1: +6 us `_start`, -6 us instantiate, total unchanged). Bigger inputs (generate a 500 KB valid input) show the real loop cost when the real input is too small to measure it.
- T03 session_01Q88F7KforuFwS1Uk5dfQsh: noise is high while other helpers run. An in-process A/B that interleaves the modules round-robin (one node process, 1000+ rounds, median and p10) was much steadier than back-to-back wasm-run.mjs runs. Also, default node runs `_start` in Liftoff (baseline, no tier-up observed): `--liftoff-only` timings match the defaults, so per-op wasm instruction count matters more than clever codegen.
- T03 session_01Q88F7KforuFwS1Uk5dfQsh: small-alphabet lookups fit in a packed u32/u64 constant indexed by `byte & 31` (i32.shr_u masks the shift for free), so no data segment is needed. d2p1 uses `RANKS >> (b & 31) & 7`. Non-colour letters now give a wrong answer where they used to trap; valid input is unaffected.
