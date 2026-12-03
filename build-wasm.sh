#!/bin/sh
# Usage: ./build-wasm.sh <day> <part>
# Builds day_NN/part_P.rs for wasm32-wasip1 and writes wasm/day_NN_part_P.wasm,
# ready to upload to https://run-my-wasm.jactor.dev/leaderboards/aoc-2026.
# Solutions read the puzzle input from stdin and print only the answer.
set -eu
cd "$(dirname "$0")"

if [ $# -ne 2 ]; then
  echo "usage: $0 <day> <part>" >&2
  exit 1
fi
name=$(printf 'day_%02d_part_%d' "$1" "$2")
src=$(printf 'day_%02d/part_%d.rs' "$1" "$2")

# The binary is named after the script's package (`part_P` unless the
# frontmatter sets a name), so collect it from a fresh artifact dir.
out="target/wasm-artifacts/$name"
rm -rf "$out"

# no_std solutions (the aoc.rs opt-in) bring their own `_start`, so they
# link without libc's self-contained startup objects; std ones need them.
flags=
if grep -q '^#!\[.*no_std' "$src"; then
  flags="-C link-self-contained=no"
fi

# Leaderboard ranks by exec time, then wasm size: optimise for speed, then
# trim everything else (no unwinding, one LTO'd codegen unit, no symbols).
CARGO_TARGET_DIR=target \
CARGO_PROFILE_RELEASE_OPT_LEVEL=3 \
CARGO_PROFILE_RELEASE_LTO=true \
CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
CARGO_PROFILE_RELEASE_PANIC=abort \
CARGO_PROFILE_RELEASE_STRIP=true \
RUSTFLAGS="${RUSTFLAGS:-} $flags" \
  cargo -Zscript -Zunstable-options build --quiet --release \
  --target wasm32-wasip1 --manifest-path "$src" \
  --artifact-dir "$out"

mkdir -p wasm
cp "$out"/*.wasm "wasm/$name.wasm"
ls -l "wasm/$name.wasm"
