# Notes (append-only, newest last)

lead: the board runs Wasmtime 51 AOT on x86-64 Linux (Cloudflare container, 1 vCPU). Our
runner stand-in is tools/wasmtime-bench/runner; push `bench/<name>` with
bench/candidates/*.wasm to time on x86 (see PROTOCOL.md). Locally (Apple Silicon) the SIMD
build was 0.71-0.75x the old one; on x86 CI 0.86x; on the board 1.11x (single submissions).
Local Mac timing is a hint only.
lead: correctness tools: `sh tools/check.sh 1 1`, `node tools/fuzz.mjs 1 1 2000 1` (export
CARGO_BUILD_BUILD_DIR=$PWD/target/build). Ties at 3rd place go to the larger number (base
behaviour); fuzz skips hash-order-ambiguous ties.
