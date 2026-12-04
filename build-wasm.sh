#!/bin/sh
# Usage: ./build-wasm.sh <day> <part> [_opt]
# Builds day_NN/part_P.rs (or the optimised day_NN/part_P_opt.rs with `_opt`)
# for wasm32-wasip1 and writes wasm/day_NN_part_P[_opt].wasm, ready to upload
# to https://run-my-wasm.jactor.dev/leaderboards/aoc-2026.
# Solutions read the puzzle input from stdin and print only the answer.
set -eu
cd "$(dirname "$0")"

if [ $# -lt 2 ] || [ $# -gt 3 ] || { [ $# -eq 3 ] && [ "$3" != _opt ]; }; then
  echo "usage: $0 <day> <part> [_opt]" >&2
  exit 1
fi
suffix=${3:-}
name=$(printf 'day_%02d_part_%d%s' "$1" "$2" "$suffix")
src=$(printf 'day_%02d/part_%d%s.rs' "$1" "$2" "$suffix")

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
# A solution can pick its own opt-level in its frontmatter
# (`[profile.release]` / `opt-level = "z"`): for tiny solutions "z" runs as
# fast under node (which runs `_start` in its baseline compiler) and is
# smaller, but bigger loops can go the other way, so measure per solution.
opt=$(sed -n '2,/^---$/s/^opt-level *= *"\{0,1\}\([0-3sz]\)"\{0,1\} *$/\1/p' "$src")
CARGO_TARGET_DIR=target \
CARGO_PROFILE_RELEASE_OPT_LEVEL=${opt:-3} \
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
