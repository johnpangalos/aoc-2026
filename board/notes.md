# Notes

Newest last. `<task id> <session_id>: finding`.

- lead: `wasm-run.mjs` needs `--expose-gc` for timing runs; without it node segfaults after a few dozen instances.
- lead: total time is ~400 us, but `_start` is only 20–100 us. Most of each run goes to instantiation, which is what T06 looks at.
