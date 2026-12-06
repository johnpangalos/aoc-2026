#!/bin/sh
# Usage: sh tools/wasmtime-bench/batch.sh input.txt rounds a.wasm b.wasm ...
# Runs the board's runner on every module in turn, `rounds` times round-robin
# (the start rotates each round, so no module always runs first), and prints
# one Markdown table row per module: the median and min of its per-run
# cpuMedianNs (us), its size and its answer. Build the runner first
# (README.md); AOC_BENCH overrides where its binary is.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
B=${AOC_BENCH:-$here/target/release/aoc-benchmark}
if [ $# -lt 3 ]; then
  echo "usage: $0 input.txt rounds a.wasm [b.wasm ...]" >&2
  exit 1
fi
[ -x "$B" ] || { echo "runner not found at $B (README.md, or set AOC_BENCH)" >&2; exit 1; }
in=$1; n=$2; shift 2
tmp=$(mktemp -d "${TMPDIR:-/tmp}/batch.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
count=$#
r=0
while [ $r -lt "$n" ]; do
  k=0
  while [ $k -lt "$count" ]; do
    # Rotate the start: module (r + k) mod count runs k-th this round.
    idx=$(( (r + k) % count + 1 ))
    eval "w=\${$idx}"
    out=$("$B" "$w" < "$in" || true)
    ns=$(printf '%s' "$out" | sed -n 's/.*"cpuMedianNs":\([0-9]*\).*/\1/p')
    if [ -z "$ns" ]; then echo "FAIL $w: $out" >&2; exit 1; fi
    echo "$ns" >> "$tmp/$idx"
    if [ $r -eq 0 ]; then
      printf '%s' "$out" | sed -n 's/.*"stdout":"\([^"]*\)\\n".*/\1/p' > "$tmp/$idx.ans"
    fi
    k=$((k + 1))
  done
  r=$((r + 1))
done
echo "| module | median us | min us | size B | answer |"
echo "|---|---|---|---|---|"
i=1
for w in "$@"; do
  stats=$(sort -n "$tmp/$i" | awk '{v[NR]=$1} END {printf "%.2f | %.2f", v[int((NR+1)/2)]/1000, v[1]/1000}')
  echo "| $(basename "$w") | $stats | $(wc -c < "$w" | tr -d ' ') | $(cat "$tmp/$i.ans") |"
  i=$((i + 1))
done
