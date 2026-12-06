#!/bin/sh
# Usage: sh tools/wasmtime-bench/x86-insn/run.sh input.txt a.wasm [b.wasm...]
# Counts the x86-64 instructions each module costs in the board runner's
# timed windows (instantiate and `_start`, WASI calls included): the board's
# own runner, built for x86_64-unknown-linux-gnu, run under qemu-user with
# insn_window.c in Docker. Each module runs RUNS (default 5) times and each
# run counts as its cheapest timed sample. Per module: instantiate, `_start`
# and their sum (`total`) for the cheapest run, and the sum for the dearest
# (`hi`). The module's own code counts the same every time; the host's share
# moves by a few hundred from run to run (less.sh has the numbers).
# User-mode instructions only: they say nothing about page faults or cache
# misses (count pages with tools/d1-layout.mjs or the wat's addresses).
# Include a floor module (empty.wat, floor.wat, assembled with
# tools/node_modules/.bin/wasm-as) to see what is fixed cost.
# RUNNER_SRC: the directory with the board's Cargo.toml, Cargo.lock and
# main.rs (default: tools/wasmtime-bench). The runner compiles each module in
# a child process, which runs outside qemu through the Docker VM's x86-64
# binfmt handler (Rosetta on Docker Desktop for Mac), with that CPU's flags.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
if [ $# -lt 2 ]; then
  echo "usage: $0 input.txt a.wasm [b.wasm...]" >&2
  exit 1
fi
docker build -q -t aoc-x86-insn --build-context runner="${RUNNER_SRC:-$here/..}" "$here" >/dev/null
in=$1; shift
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cp "$in" "$tmp/input.txt"
# Each module goes in under a number: two paths with one file name stay two
# modules, and every path in the container is equally long (the runner's
# count moves with it: one module cost ~270 more as /w/names/copy_p1.wasm
# than as /w/names/day_01_part_1_opt.wasm). The table names the path given.
i=0
for w do
  i=$((i + 1))
  n=$(printf '%03d.wasm' "$i")
  cp "$w" "$tmp/$n"
  set -- "$@" "/w/$n" "$w"; shift
done
docker run --rm --network=none -e RUNS="${RUNS:-5}" -v "$tmp:/w:ro" aoc-x86-insn count.sh /w/input.txt "$@"
