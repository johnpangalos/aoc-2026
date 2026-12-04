# Optimization team protocol

Goal: faster wasm32-wasip1 builds of the `_opt` solutions for the run-my-wasm
leaderboard (ranked by exec time; wasm size breaks ties). Answers must never change.

This branch (`claude/opt-board`) is the shared board. It holds only `board/`.
Git push is atomic, and that is the lock: a push rejected as non-fast-forward
means someone else changed the board first.

- `tasks.md`: one line per task, `| id | status | task | result |`.
  Status is `open`, `claimed <session_id>`, `done` or `dropped`.
- `notes.md`: append-only log of findings that matter to others, newest last.
  Write `<task id> <session_id>: finding`.

## Helper loop

1. `git fetch origin claude/opt-board && git checkout -B claude/opt-board origin/claude/opt-board`
2. Read `notes.md` in full (other helpers' findings), then `tasks.md`.
   Pick the first `open` task whose "after" dependency (if any) is `done`.
   If none: message the lead that you are idle and stop.
3. Claim: set its status to `claimed <your session_id>`, commit `claim T0N`, and push.
   If the push is rejected: fetch, reset to origin, go back to step 2.
4. Work on a branch `claude/opt-T0N` started from the latest
   `origin/claude/inspiring-ritchie-d8c0lw` (it contains everything merged so far).
   Edit only the files that task names.
5. Verify. `tools/check.sh D P day_0D/example*.txt day_0D/input.txt` must print `ok` on
   every input, for every day/part your change can affect. A task touching aoc.rs or
   build-wasm.sh affects all five: 1 1, 1 2, 2 1, 2 2, 3 1. Also differential-test
   against the reference part_P.rs on 2000+ random inputs from a throwaway generator in
   /tmp (committed nowhere). Time with
   `node --no-warnings --expose-gc tools/wasm-run.mjs wasm/<file>.wasm day_0D/input.txt 300`,
   several runs. Claim only gains you can reproduce; noise is about 5%.
6. If it is better: push `claude/opt-T0N`. Then, on the board, set the task to `done` and
   the result to `claude/opt-T0N: <before -> after total / _start / size>`. If it is
   not better: set it to `done`, result `no gain: <why>`, and push no work branch.
   Append a note for anything others should know (tricks, dead ends). You may append
   new `open` tasks (next free id) for follow-up work you found, with `added by T0N`.
   Commit `done T0N` and push. If the push is rejected: fetch, rebase, push again.
7. Send the lead (session_01Q88F7H8YNokzPsWdDTWiKx) a message of at most 3 lines:
   the task, the result and the branch. Then go back to step 1.

## Rules

- Never edit `day_NN/part_P.rs`: those are the user's references. Never touch day 3 part 2.
- Edit no file outside your task's scope. Only the lead merges into
  `claude/inspiring-ritchie-d8c0lw`; never push there.
- Every `unsafe` block needs a SAFETY comment and must be sound (FEATURE_FLOW.md).
- Never upload or submit to run-my-wasm or call its API.
- If a push to the board or your work branch is refused for permission reasons
  (not as non-fast-forward), message the lead with the exact error and stop.
