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
# frontmatter sets a name), so collect it from a fresh artifact dir. Each
# script also builds in its own target dir: the user's part_P.rs scripts share
# package names, and in one shared dir cargo would find its fingerprint fresh
# and hand back another day's same-named binary.
target="target/${src%.rs}"
out="target/wasm-artifacts/$name"
rm -rf "$out"

# no_std solutions (the aoc.rs opt-in) bring their own `_start`, so they
# link without libc's self-contained startup objects; std ones need them.
flags=
if grep -q '^#!\[.*no_std' "$src"; then
  flags="-C link-self-contained=no"
  # Shrink the stack from rustc's default 1 MiB. Initial memory costs at
  # instantiation (Cloudflare Workers, where the leaderboard used to run:
  # ~1.3 us per 64 KiB page; local workerd: 1 page ~11 us, 33 pages ~50 us;
  # the board now runs Wasmtime, see tools/wasmtime-bench), and the stack is
  # part of it. The stack sits below all data (lld --stack-first), so an overflow
  # traps instead of corrupting anything. 16 KiB fits every solution with
  # small frames; one with a big frame sets its own in its frontmatter:
  #   [package.metadata.wasm]
  #   stack-size = 278528
  stack=$(sed -n '2,/^---$/s/^stack-size *= *\([0-9][0-9]*\) *$/\1/p' "$src")
  flags="$flags -C link-arg=-zstack-size=${stack:-16384}"
fi

# Leaderboard ranks by exec time, then wasm size: optimise for speed, then
# trim everything else (no unwinding, one LTO'd codegen unit, no symbols).
# A solution can pick its own opt-level in its frontmatter
# (`[profile.release]` / `opt-level = "z"`): for tiny solutions "z" runs as
# fast under node (which runs `_start` in its baseline compiler) and is
# smaller, but bigger loops can go the other way, so measure per solution.
opt=$(sed -n '2,/^---$/s/^opt-level *= *"\{0,1\}\([0-3sz]\)"\{0,1\} *$/\1/p' "$src")
CARGO_TARGET_DIR="$target" \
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

# Post-link pass with binaryen's wasm-opt: ~10% smaller, same speed. Part of
# the gain is lld's padded 5-byte LEB128 fields, re-encoded compactly. It uses
# the pinned npm copy (a wasm build, no native binaries) once installed with
# `npm ci --prefix tools`, so output is reproducible, or else wasm-opt from
# PATH. Without either, the build still works and the module is just bigger. The enabled features are
# the ones rustc's wasm32-wasip1 target emits by default, plus SIMD for
# solutions that opt into simd128.
wasm_opt=tools/node_modules/.bin/wasm-opt
[ -x "$wasm_opt" ] || wasm_opt=$(command -v wasm-opt || true)
if [ -n "$wasm_opt" ]; then
  features="--enable-bulk-memory --enable-multivalue --enable-mutable-globals
    --enable-nontrapping-float-to-int --enable-reference-types --enable-sign-ext"
  if grep -q simd128 "$src"; then features="$features --enable-simd"; fi
  # shellcheck disable=SC2086 # $features is a list of flags
  "$wasm_opt" $features -Oz --converge --strip-debug --strip-producers \
    "wasm/$name.wasm" -o "wasm/$name.wasm"
else
  echo "note: wasm-opt not found (npm ci --prefix tools); skipping the post-link pass" >&2
fi
ls -l "wasm/$name.wasm"
