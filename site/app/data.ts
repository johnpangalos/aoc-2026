export type Outcome = "merged" | "not merged" | "no gain" | "research" | "on hold" | "dropped";

export type Task = {
  id: string;
  title: string;
  outcome: Outcome;
  by?: string;
  note: string;
};

/** Final workerd numbers: main vs the PR branch, 3 rounds each, total µs per run. */
export const results = [
  { file: "d1p1", label: "Day 1 · part 1", before: [92, 101], after: [29, 32], size: [1084, 959] },
  { file: "d1p2", label: "Day 1 · part 2", before: [104, 105], after: [29, 34], size: [1088, 1201] },
  { file: "d2p1", label: "Day 2 · part 1", before: [78, 89], after: [18, 22], size: [666, 507] },
  { file: "d2p2", label: "Day 2 · part 2", before: [76, 83], after: [18, 22], size: [772, 593] },
  { file: "d3p1", label: "Day 3 · part 1", before: [138, 146], after: [67, 73], size: [1235, 1785] },
] as const;

export const mid = ([lo, hi]: readonly [number, number]) => (lo + hi) / 2;

export const tasks: Task[] = [
  { id: "T01", title: "d1p1 SIMD", outcome: "on hold", note: "−2 to −3 µs in workerd, size doubled (1084 → 2241 B). Left to you." },
  { id: "T02", title: "d1p2 SWAR, two lines at a time", outcome: "merged", note: "−3 µs in workerd; pair-wise count scan." },
  { id: "T03", title: "d2p1 packed rank lookup", outcome: "merged", note: "Telescoped total; 666 → 579 B." },
  { id: "T04", title: "d2p2 closed form", outcome: "merged", note: "The answer is 6·len − k; compute is now ~1 µs." },
  { id: "T05", title: "d3p1 branch-light # scan", outcome: "merged", note: "SWAR scan for '#'; −4 to −5 µs in workerd." },
  { id: "T06", title: "What drives instantiate cost?", outcome: "research", note: "node:wasi pays ~100 µs per import. Spawned T10." },
  { id: "T07", title: "aoc.rs: one State static", outcome: "merged", note: "Fewer fd_read calls, no buffer zeroing; all five smaller." },
  { id: "T08", title: "Compiler flags sweep", outcome: "merged", note: "No flag faster; added per-solution opt-level frontmatter." },
  { id: "T09", title: "Second pass on the slowest _start", outcome: "merged", note: "d3p1 unchecked pair lookups; −2 to −5 µs every round." },
  { id: "T10", title: "Mistype WASI imports to skip V8 Fast-API", outcome: "dropped", by: "T06", note: "338 → 67 µs in node, but the leaderboard runs a JS shim on Workers, where it doesn't apply." },
  { id: "T11", title: "opt-level z for day 2", outcome: "merged", by: "T08", note: "Same speed, 16–26 B smaller. d3p1 kept O3 (z was slower)." },
  { id: "T12", title: "Where do the other ~70 µs go?", outcome: "research", note: "Under the shim: ~34 µs per instance, +25 µs for a memory, ~2–3 µs per page touched." },
  { id: "T13", title: "d3p1 as row bitsets", outcome: "no gain", note: "Correct but 2.2× slower: 9.9k shifted popcounts." },
  { id: "T14", title: "wasm-opt -Oz pass", outcome: "merged", note: "binaryen 132 pinned; every module 9–14% smaller, time level." },
  { id: "T15", title: "Do gains hold in TurboFan?", outcome: "research", note: "No regression under --liftoff-only or --no-liftoff." },
  { id: "T16", title: "u16 count table for day 1", outcome: "no gain", note: "4000 B already fits one page; u16 touches the same page." },
  { id: "T17", title: "Adversarial audit of all five", outcome: "research", note: "5200+ inputs each. Found T23 and T24." },
  { id: "T18", title: "d3p1 Liftoff op count", outcome: "no gain", note: "34 → 30 ops per pair, −1.5 µs mean: inside the noise." },
  { id: "T19", title: "Speed-oriented wasm-opt passes", outcome: "no gain", note: "-O3/-O4/rereloop all within 1.5 µs of -Oz." },
  { id: "T20", title: "d3p1 chunked stdin + bit grid", outcome: "not merged", by: "T12", note: "−3 µs in node, +60 µs in workerd: initial memory 33 → 99 pages." },
  { id: "T21", title: "aoc.rs for_each_chunk API", outcome: "merged", by: "T12", note: "API merged behind a feature; the d1 users (−2 µs, +116–132 B) were not." },
  { id: "T22", title: "Map the pages each module touches", outcome: "research", note: "Layout already minimal for the algorithms." },
  { id: "T23", title: "d3p1: no cap on '#' count", outcome: "not merged", by: "T17", note: "+1.7 µs for grids no input reaches. Redone right in T34." },
  { id: "T24", title: "d1: numbers ≥ 1000 trap", outcome: "dropped", by: "T17", note: "The puzzle guarantees 3 digits." },
  { id: "T25", title: "Chunk API with free scratch", outcome: "dropped", by: "T22", note: "Duplicate of T20/T21; folded in." },
  { id: "T26", title: "Document the tooling", outcome: "merged", note: "FEATURE_FLOW.md: tools and performance notes." },
  { id: "T27", title: "Run every just recipe", outcome: "research", note: "41 runs; found a build collision in the references." },
  { id: "T28", title: "Per-script target dirs", outcome: "merged", by: "T27", note: "just run -d 2 -p 2 printed 1 instead of 5623. Fixed." },
  { id: "T29", title: "Read-before-write page audit", outcome: "research", note: "None found in any of the five." },
  { id: "T30", title: "Benchmark in local workerd", outcome: "merged", note: "tools/workerd-bench, ±1.4 µs. The turning point." },
  { id: "T31", title: "Reusable fuzzer", outcome: "merged", note: "tools/fuzz.mjs, seeded, saves a repro on mismatch." },
  { id: "T32", title: "16 KiB stack", outcome: "merged", note: "33 → 17 pages: −12 to −18 µs on every file." },
  { id: "T33", title: "Grow input memory on demand", outcome: "merged", note: "17 → 1 page: −30 µs on every file. Lead fixed a soundness bug." },
  { id: "T34", title: "d3p1 per-row '#' list", outcome: "merged", note: "5 → 1 page, no global cap; −10 to −13 µs." },
];
