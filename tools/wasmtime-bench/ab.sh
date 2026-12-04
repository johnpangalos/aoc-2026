#!/bin/sh
# Usage: sh tools/wasmtime-bench/ab.sh A.wasm B.wasm input.txt [rounds=30]
# Runs the board's own runner (Wasmtime 51 AOT; median thread-CPU time of
# instantiate + _start over 21 samples, WASI calls included) on A and B
# alternately, `rounds` times each, and prints the median of the per-run
# medians for each, in microseconds, plus both answers. Build the runner first
# (see README.md); AOC_BENCH overrides where its binary is.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
B=${AOC_BENCH:-$here/target/release/aoc-benchmark}
if [ $# -lt 3 ] || [ $# -gt 4 ]; then
  echo "usage: $0 A.wasm B.wasm input.txt [rounds=30]" >&2
  exit 1
fi
if [ ! -x "$B" ]; then
  echo "runner not found at $B: build it (tools/wasmtime-bench/README.md) or set AOC_BENCH" >&2
  exit 1
fi
a=$1; b=$2; in=$3; n=${4:-30}
ta=; tb=
for _ in $(seq "$n"); do
  for slot in A B; do
    if [ $slot = A ]; then w=$a; else w=$b; fi
    out=$("$B" "$w" < "$in")
    ns=$(printf '%s' "$out" | sed -n 's/.*"cpuMedianNs":\([0-9]*\).*/\1/p')
    [ -n "$ns" ] || { echo "FAIL $w: $out"; exit 1; }
    if [ $slot = A ]; then ta="$ta $ns"; else tb="$tb $ns"; fi
  done
done
med() { printf '%s\n' $1 | sort -n | awk '{v[NR]=$1} END {printf "%.2f", v[int((NR+1)/2)]/1000}'; }
ans() { "$B" "$1" < "$in" | sed -n 's/.*"stdout":"\([^"]*\)\\n".*/\1/p'; }
echo "A $(med "$ta") us  B $(med "$tb") us  (answers $(ans "$a") / $(ans "$b"); $n runs each)"
