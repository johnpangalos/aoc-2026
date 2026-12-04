# d1p1 team protocol

Goal: retake #1 on the run-my-wasm board for day 1 part 1
(https://run-my-wasm.jactor.dev/leaderboards/aoc-2026?day=1&part=1). Leader: 61.59 us,
2.7 KiB. Our best on the board: 81.72 us (959 B, the old day_01/part_1_opt.rs). Our SIMD
build (2881 B, branch `d1p1-speed`) was 27% faster on Apple Silicon but 90.56 us on the
board: **local Mac timings do not predict the board.** The board runs Wasmtime 51 AOT on
x86-64 Linux, 1 vCPU, and ranks by median thread-CPU time of instantiate + `_start`
(WASI calls included); size breaks ties.

The only grader is the x86 bench: push a branch `bench/<task id>-<anything>` whose tree has
`bench/candidates/*.wasm` (and optionally `bench/config`: `INPUT=...`, `ROUNDS=...`). The
`Board bench` GitHub workflow builds the board's runner on x86-64 Linux and times every
candidate round-robin; read the table in the run summary
(`gh run list --branch <branch>`, `gh run view <id> --log`). Always include the baselines
`a_old959.wasm` and `b_simd2881.wasm` (copies are on `bench/d1-x86-1`) in every run, and
compare only within one run: runner hosts differ between runs.

This branch (`claude/d1-board`) is the shared board. It holds only `board/`. Git push is
atomic and is the lock: a push rejected as non-fast-forward means someone changed the
board first.

- `tasks.md`: `| id | status | task | result |`. Status: `open`, `claimed <helper>`,
  `done`, `dropped`.
- `notes.md`: append-only findings others need, newest last: `<task id> <helper>: finding`.

## Helper loop

1. Fetch the board: `git fetch origin claude/d1-board`, read `board/notes.md` in full, then
   `board/tasks.md`. Pick the first `open` task whose dependencies are `done`. None left:
   report to the lead and stop.
2. Claim it: status `claimed <your helper name>`, commit `claim D0N`, push to
   `claude/d1-board`. Rejected: fetch, reset to origin, back to step 1.
3. Work in your own worktree on a branch `claude/d1-D0N` from `origin/d1p1-speed`. Edit only
   what the task names. Throwaway diagnostics go in your scratch dir, never in a commit.
4. Verify correctness for anything that could ship: `sh tools/check.sh 1 1` and
   `node tools/fuzz.mjs 1 1 2000 1` pass (export `CARGO_BUILD_BUILD_DIR=$PWD/target/build`).
5. Time on x86: push `bench/D0N-<n>` with your candidates plus the two baselines, wait for
   the run (about 5-10 min; `gh run watch <id>`), read the table. Run at least twice (two
   pushes, or ROUNDS >= 60) before claiming a gain. Local timing is a hint, never a result.
6. Done: set the task `done`, result `<branch>: <candidate> x86 median vs a_old959 and
   b_simd2881, both runs, size>`; or `no gain: <why>`. Append notes for anything others need
   (what the x86 numbers showed, dead ends), and new `open` tasks you found (`added by D0N`).
   Commit `done D0N`, push (rejected: fetch, rebase, push). Report to the lead in at most 3
   lines, then go back to step 1.

## Rules

- No cheating (the user's rule): every run reads and solves the whole input it is given.
  No hardcoded or precomputed answers, nothing keyed on the input's contents or size, no
  state across runs, no detecting the runner, no work moved out of the timed window.
- Never edit `day_NN/part_P.rs`. Only the lead edits `d1p1-speed` or `main`.
- Never upload or submit to run-my-wasm; the lead does that once x86 shows a clear win.
- `unsafe` needs a SAFETY comment and must be sound.
- Keep bench branches small: candidates and config only, on top of `origin/bench/d1-x86-1`.
- If a push or gh call is refused for permissions (not non-fast-forward), report the exact
  error to the lead and stop.
