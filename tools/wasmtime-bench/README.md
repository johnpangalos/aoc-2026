A/B timing on the leaderboard's own runner, built and run locally (nothing is uploaded or sent anywhere). The board runs Wasmtime 51 with modules compiled ahead of time by Cranelift, a fresh instance per sample, stdin as an in-memory pipe and `/input.txt` preopened, and ranks by the median thread-CPU time of instantiate + `_start`, WASI calls included.

The runner's source isn't kept in this repo. Once per checkout, download its four files from https://run-my-wasm.jactor.dev/leaderboards/aoc-2026/benchmark into this directory: `Cargo.toml`, `Cargo.lock`, `main.rs` and `Containerfile.txt` (they are gitignored here). Then build it, from the repo root:

    CARGO_TARGET_DIR=tools/wasmtime-bench/target cargo +stable build --locked --release --manifest-path tools/wasmtime-bench/Cargo.toml

That gives `tools/wasmtime-bench/target/release/aoc-benchmark` (also gitignored). Run it on one module with `tools/wasmtime-bench/target/release/aoc-benchmark X.wasm < input.txt`, which prints the board's JSON (answer, `cpuMedianNs`, memory pages).

A/B two modules:

    sh tools/wasmtime-bench/ab.sh before.wasm after.wasm day_0D/input.txt [rounds=30]

It runs the runner on A and B alternately and prints the median of the per-run medians for each, plus both answers. A module against itself (A/A) agrees to about ±0.4 us at 30 rounds, but the machine's load moves both numbers between runs. Run both orders (A/B and B/A), several times each, and keep a change only if it wins beyond that noise in every run. Set `AOC_BENCH` to use a runner binary elsewhere.
