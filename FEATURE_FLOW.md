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

## Conventions

- New day: `just new` / `new-day.sh` (template + `.zed/settings.json` linkedProjects).
- Solutions read the puzzle input from stdin and print only the answer.
- `day_NN/part_P.rs` is the user's own solution; keep it as written. Speed/size
  optimised versions go beside it as `day_NN/part_P_opt.rs` (aoc.rs opt-in, unique
  package `name = "day_NN_part_P"`), selected with `--opt` on every just recipe.
- Never upload or submit to run-my-wasm (or call its API); the user submits.

## Standing criteria

- `just run`, `just example`, `just test` and `just wasm` keep working for every day.
- A solution's answer on the real input does not change.

## Reviewer checklist

- Answers match on native and wasm builds for each touched day/part.
- Day directories the user is working on are not touched.
- Unsafe code is sound (no aliasing of static buffers, no UB on short reads or empty input).
