#!/bin/sh
# Usage: sh tools/wasmtime-bench/x86-insn/less.sh input.txt new.wasm old.wasm
# Fails unless both print the same answer and new.wasm runs fewer x86
# instructions than old.wasm by more than the noise: the dearest of new's
# RUNS runs (run.sh's `hi`) must be more than MARGIN below the cheapest of
# old's (its `total`).
# MARGIN is the noise, measured 2026-12-07 on day 1's input: 100 processes
# each of four modules (both parts, 6be2a10^ and 11144cd). The cheapest
# sample of a process spanned 469, 547, 407 and 546 instructions; one module
# against itself, min of 5 against min of 5, came out up to 333 apart. So
# two runs of the same bytes can't be MARGIN apart, whichever is called new,
# and a gain smaller than MARGIN plus the spread can't be shown this way.
# Tested without Docker by less-test.mjs.
set -eu
MARGIN=600
here=$(cd "$(dirname "$0")" && pwd)
out=$(sh "$here/run.sh" "$1" "$2" "$3") || { printf '%s\n' "$out"; exit 1; }
printf '%s\n' "$out"
printf '%s\n' "$out" | awk -v m="$MARGIN" '
  NR == 2 {hi = $4; a = $5}
  NR == 3 {lo = $3; b = $5}
  END {
    if (a "" != b "") {print "FAIL: answers differ"; exit 1}
    if (lo - hi > m) {print "ok: at least " lo - hi " fewer (new at most " hi ", old at least " lo ")"; exit}
    print "FAIL: not fewer by more than " m " (new at most " hi ", old at least " lo ")"; exit 1
  }'
