#!/bin/sh
# Usage: sh tools/wasmtime-bench/x86-insn/less.sh input.txt new.wasm old.wasm
# Fails unless new.wasm runs fewer x86 instructions than old.wasm (run.sh's
# total) and both print the same answer.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=$(sh "$here/run.sh" "$1" "$2" "$3")
printf '%s\n' "$out"
printf '%s\n' "$out" | awk 'NR == 2 {n = $4; a = $5} NR == 3 {o = $4; b = $5}
  END {if (NR == 3 && a == b && n < o) print "ok: " o - n " fewer"; else {print "FAIL: not fewer"; exit 1}}'
