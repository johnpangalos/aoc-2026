#!/bin/sh
# Runs inside the aoc-x86-insn image (see run.sh):
#   count.sh input.txt a.wasm name-a [b.wasm name-b...]
# One table row per module, under the name given for it: x86 instructions in
# the runner's timed windows.
set -eu
in=$1; shift
tmp=$(mktemp -d)
printf '%12s %12s %12s %12s  %-12s %s\n' instantiate _start total hi answer module
while [ $# -gt 0 ]; do
  w=$1 name=$2; shift 2
  : > "$tmp/rows"
  for _ in $(seq "${RUNS:-5}"); do
    out=$(qemu-x86_64 -cpu max -plugin /usr/local/lib/libinsnwindow.so \
      /usr/local/bin/aoc-benchmark "$w" < "$in" 2> "$tmp/err") || { echo "FAIL $name"; cat "$tmp/err"; exit 1; }
    case $out in *'"status":"ok"'*) ;; *) echo "FAIL $name: $out"; exit 1 ;; esac
    samples=$(printf '%s' "$out" | sed -n 's/.*"samples":\([0-9]*\).*/\1/p')
    # Windows come in pairs (instantiate, _start), one pair per sample,
    # warmups first: keep the last `samples` pairs, the ones the runner times.
    sed -n 's/^insn-window //p' "$tmp/err" | paste - - | tail -n "$samples" > "$tmp/run"
    [ "$(wc -l < "$tmp/run")" -eq "$samples" ] || { echo "FAIL $name: windows"; cat "$tmp/err"; exit 1; }
    # The module's own code repeats exactly. The host's side (wasmtime-wasi,
    # the allocator) costs up to ~1400 more in some samples of a process: so
    # each run counts as its cheapest sample.
    awk '{print $1 + $2, $1, $2}' "$tmp/run" | sort -n | head -n 1 >> "$tmp/rows"
  done
  # That cheapest sample still differs from process to process (by up to 547
  # in 100 runs of one day 1 module; most runs sit near the top, a few come
  # out cheaper). `total` is the cheapest run, with its two windows; `hi` is
  # the dearest run. less.sh needs both ends.
  ans=$(printf '%s' "$out" | sed -n 's/.*"stdout":"\([^"]*\)\\n".*/\1/p')
  hi=$(sort -n "$tmp/rows" | tail -n 1 | cut -d ' ' -f 1)
  sort -n "$tmp/rows" | head -n 1 |
    { read -r total inst start; printf '%12s %12s %12s %12s  %-12s %s\n' "$inst" "$start" "$total" "$hi" "$ans" "$name"; }
done
rm -rf "$tmp"
