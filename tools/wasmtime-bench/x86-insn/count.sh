#!/bin/sh
# Runs inside the aoc-x86-insn image (see run.sh): count.sh input.txt a.wasm...
# One table row per module: x86 instructions in the runner's timed windows.
set -eu
in=$1; shift
tmp=$(mktemp -d)
printf '%-28s %12s %12s %12s  %s\n' module instantiate _start total answer
for w in "$@"; do
  : > "$tmp/rows"
  for _ in $(seq "${RUNS:-5}"); do
    out=$(qemu-x86_64 -cpu max -plugin /usr/local/lib/libinsnwindow.so \
      /usr/local/bin/aoc-benchmark "$w" < "$in" 2> "$tmp/err") || { echo "FAIL $w"; cat "$tmp/err"; exit 1; }
    case $out in *'"status":"ok"'*) ;; *) echo "FAIL $w: $out"; exit 1 ;; esac
    samples=$(printf '%s' "$out" | sed -n 's/.*"samples":\([0-9]*\).*/\1/p')
    # Windows come in pairs (instantiate, _start), one pair per sample,
    # warmups first: keep the last `samples` pairs, the ones the runner times.
    sed -n 's/^insn-window //p' "$tmp/err" | paste - - | tail -n "$samples" > "$tmp/run"
    [ "$(wc -l < "$tmp/run")" -eq "$samples" ] || { echo "FAIL $w: windows"; cat "$tmp/err"; exit 1; }
    cat "$tmp/run" >> "$tmp/rows"
  done
  # The module's own code repeats exactly. The host's side (wasmtime-wasi,
  # the allocator) moves by a few hundred from sample to sample and from
  # process to process, only ever up from a floor: so the lowest sample.
  ans=$(printf '%s' "$out" | sed -n 's/.*"stdout":"\([^"]*\)\\n".*/\1/p')
  awk '{print $1 + $2, $1, $2}' "$tmp/rows" | sort -n | head -n 1 |
    { read -r total inst start; printf '%-28s %12s %12s %12s  %s\n' "$(basename "$w")" "$inst" "$start" "$total" "$ans"; }
done
rm -rf "$tmp"
