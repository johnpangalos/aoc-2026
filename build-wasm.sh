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

CARGO_TARGET_DIR=target cargo -Zscript build --quiet --release \
  --target wasm32-wasip1 --manifest-path "$src"

mkdir -p wasm
cp "target/wasm32-wasip1/release/part_$2.wasm" "wasm/$name.wasm"
ls -l "wasm/$name.wasm"
