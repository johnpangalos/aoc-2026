#!/bin/sh
# Usage: tools/check.sh <day> <part> [input-file...]
# Checks day_NN/part_P_opt.rs against the reference day_NN/part_P.rs on every
# given input (default: the day's example*.txt and input.txt if present):
# native opt and wasm opt must both print exactly what the reference prints.
# Then prints wasm size and median wasm exec time under the JS WASI shim (like
# Cloudflare Workers'; the board itself runs Wasmtime, timed with
# tools/wasmtime-bench) on input.txt (or the last input).
set -eu
cd "$(dirname "$0")/.."
day=$1; d=$(printf 'day_%02d' "$1"); p=$2
shift 2
if [ $# -eq 0 ]; then set -- $(ls $d/example*.txt $d/input.txt 2>/dev/null); fi
./build-wasm.sh "$day" "$p" _opt >/dev/null
wasm=wasm/${d}_part_${p}_opt.wasm
fail=0
for f in "$@"; do
  want=$(cargo -Zscript --quiet $d/part_$p.rs < "$f")
  nat=$(cargo -Zscript --quiet $d/part_${p}_opt.rs < "$f")
  was=$(node --no-warnings tools/wasm-run.mjs $wasm "$f")
  shm=$(node --no-warnings tools/wasm-run.mjs --shim $wasm "$f")
  if [ "$want" = "$nat" ] && [ "$want" = "$was" ] && [ "$want" = "$shm" ]; then echo "ok   $f: $want"
  else echo "FAIL $f: ref=$want native=$nat wasm=$was shim=$shm"; fail=1; fi
done
echo "size $(wc -c < $wasm) B"
node --no-warnings --expose-gc tools/wasm-run.mjs --shim $wasm "$(eval echo \${$#})" 200 >/dev/null
exit $fail
