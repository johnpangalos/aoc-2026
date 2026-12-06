#!/bin/sh
# Usage: sh tools/wasmtime-bench/x86-insn/disas.sh a.wasm > a.asm
# The x86-64 code the board runs for a module: compiles it with the board's
# runner (image built by run.sh) and disassembles the artifact.
set -eu
docker run --rm -i --network=none aoc-x86-insn sh -c \
  'aoc-benchmark --compile > /tmp/a.cwasm && x86_64-linux-gnu-objdump -d -M intel --no-show-raw-insn /tmp/a.cwasm' < "$1"
