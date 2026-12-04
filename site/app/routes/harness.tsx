import { Alert, Card, CardContent, CardDescription, CardHeader, CardTitle, Link } from "@workers-comp/ui";
import { TaskLedger } from "~/components/task-ledger";
import { tasks } from "~/data";
import type { Route } from "./+types/harness";

export function meta({}: Route.MetaArgs) {
  return [
    { title: "The harness · AoC 2026 optimization team" },
    { name: "description", content: "How one lead Claude session ran five helper sessions off a task board kept in git." },
  ];
}

const mapping = [
  ["Helpers", "999 workers", "5 Claude Code cloud sessions, all Opus, started from the lead with create_session"],
  ["Task board", "Postgres table", "board/tasks.md on its own git branch, claude/opt-board"],
  ["Claiming a task", "Row lock", "A pushed commit. Git push is atomic: a non-fast-forward rejection means someone else claimed first"],
  ["Shared memory", "Database rows", "board/notes.md, append-only, read in full before every claim"],
  ["Code", "Git", "Git: one work branch per task, claude/opt-T<NN>"],
  ["Messages", "Coordinator", "send_message between sessions, three lines max: task, result, branch"],
  ["Merging", "Lead", "Only the lead merges into the dev branch, after re-checking the result"],
];

const loop = [
  ["Sync", "Fetch claude/opt-board and reset to it. Read notes.md in full, then tasks.md."],
  ["Pick", "Take the first open task whose “after:” dependencies are done. If there is none, tell the lead you are idle and stop."],
  ["Claim", "Set it to “claimed <session>”, commit, push. A rejected push means a race was lost: fetch, reset, pick again."],
  ["Work", "Branch claude/opt-T<NN> from the latest dev branch. Edit only the files the task names."],
  ["Verify", "tools/check.sh against the reference on every example and the real input, plus 2000+ random differential inputs. Claim only gains you can reproduce."],
  ["Report", "Mark it done with numbers, or “no gain: why”. Append notes. Add follow-up tasks with “added by T<NN>”. Message the lead. Repeat."],
];

const leadJobs = [
  ["Write and order the work", "Wrote the first tasks, kept dependencies straight, and pushed urgent findings to the top."],
  ["Fold duplicates", "Helpers proposed overlapping work twice: T25 went into T21/T20, and T23 went into T20."],
  ["Ask you, not guess", "T10 (mistyping WASI imports) was blocked until you said the leaderboard runs on Cloudflare Workers. That answer dropped it and changed every measurement after."],
  ["Re-check every result", "Re-ran check.sh, A/B timings and read every unsafe block before merging. Found a soundness bug in T33 and fixed it."],
  ["Merge or reject", "17 tasks merged. T20 and T23 were rejected even though their helpers reported them as wins."],
  ["Keep helpers busy", "Woke idle helpers with new work, and kept a scheduled check-in as a fallback in case a message got lost."],
];

const events = [
  ["06:26", "Board opens", "Protocol, five tasks for the five files, one research task. Four helpers claim in the first minute."],
  ["06:34", "A helper finds a 5× trick", "T06: in node, each WASI import costs ~100 µs. It files T10 to exploit that, gated on knowing the real runtime."],
  ["06:37", "You answer: Cloudflare Workers", "T10 is dropped. Everything is re-measured under a JS WASI shim, which is what Workers uses."],
  ["06:41", "The lead gets one wrong", "T01 looked slower, but only because back-to-back runs drift. An interleaved A/B and an A/A run (±2 µs noise floor) fixed the verdict and the method."],
  ["06:58", "A claim race", "Two helpers went for T19 at the same moment. One push was rejected, and that helper took the next task. One claimed T20 before its dependency was done, then un-claimed it."],
  ["07:00", "Helpers write the backlog", "The audit (T17) files T23 and T24; the run of every just recipe (T27) finds reference builds colliding and files T28."],
  ["07:18", "A benchmark on the real runtime", "T30 runs the modules in a local workerd: ±1.4 µs noise, and every merged gain held."],
  ["07:21", "workerd catches a regression node missed", "T20 is 3 µs faster in node but 60 µs slower in workerd: its statics grew initial memory from 33 to 99 pages. Rejected."],
  ["07:23", "The biggest lever", "Initial memory costs ~1.3 µs per 64 KiB page in workerd. T32 and T33 cut days 1 and 2 from 33 pages to 1, about −45 µs each. T34 took d3p1 to 1 page too."],
  ["07:41", "Board closed", "34 tasks: 17 merged, 7 research, 4 no gain, 2 rejected, 1 on hold, 3 dropped."],
];

export default function Harness() {
  const added = tasks.filter((t) => t.by).length;
  return (
    <article>
      <h1>The harness</h1>
      <p className="lede">
        A{" "}
        <Link external href="https://claude.dev/blog/safely-scaling-multi-agent-teams-with-fable-5-2/">
          recent post
        </Link>{" "}
        ran one lead and 999 helpers off a shared task board. This is the same shape at subscription scale: one Claude
        Code cloud session as lead, five cloud sessions as helpers, and a git branch as the board.
      </p>

      <div className="stats">
        <div className="stat"><div className="stat-value">5</div><div className="stat-label">helper sessions</div></div>
        <div className="stat"><div className="stat-value">34</div><div className="stat-label">tasks on the board</div></div>
        <div className="stat"><div className="stat-value">{added}</div><div className="stat-label">tasks the helpers wrote themselves</div></div>
        <div className="stat"><div className="stat-value">75 min</div><div className="stat-label">from the first claim to board closed</div></div>
      </div>

      <h2>From the post to a subscription</h2>
      <div className="table-wrap">
        <table>
          <thead>
            <tr><th>Piece</th><th>In the post</th><th>Here</th></tr>
          </thead>
          <tbody>
            {mapping.map(([what, post, ours]) => (
              <tr key={what}><td><strong>{what}</strong></td><td className="muted">{post}</td><td>{ours}</td></tr>
            ))}
          </tbody>
        </table>
      </div>
      <Alert tone="info" title="Why git and not a database" className="callout">
        Every session already has git and push rights on its own branches, and needs no extra service or credentials. The
        atomic push is the lock and the commit log is the audit trail.
      </Alert>

      <h2>The helper loop</h2>
      <p className="prose">
        Every helper got the same protocol (<code>board/PROTOCOL.md</code>) and nothing else. Nobody assigns work: helpers
        pull it.
      </p>
      <ol className="steps">
        {loop.map(([title, body]) => (
          <li key={title}><div><h3>{title}</h3><p>{body}</p></div></li>
        ))}
      </ol>
      <p className="prose">The board is a plain markdown table:</p>
      <pre className="board">{`| id  | status                  | task                                  | result |
|-----|-------------------------|---------------------------------------|--------|
| T19 | done                    | Speed-oriented wasm-opt passes …      | no gain: -O3/-O4/rereloop within 1.5 µs of -Oz |
| T20 | claimed session_01Q88…  | d3p1 chunked stdin + bit grid. after: T18, T21 | |
| T21 | open                    | aoc.rs chunk API … added by T12        | |`}</pre>

      <h2>What the lead did</h2>
      <p className="prose">
        The lead wrote almost no code (one soundness fix). Its job was everything around the code, which is what keeps a
        team like this honest.
      </p>
      <div className="grid">
        {leadJobs.map(([title, body]) => (
          <Card key={title}>
            <CardHeader><CardTitle>{title}</CardTitle></CardHeader>
            <CardContent><CardDescription>{body}</CardDescription></CardContent>
          </Card>
        ))}
      </div>

      <h2>How the run went</h2>
      <ol className="timeline">
        {events.map(([when, title, body]) => (
          <li key={when + title}>
            <span className="when">{when}</span>
            <h3>{title}</h3>
            <p>{body}</p>
          </li>
        ))}
      </ol>

      <h2>Every task</h2>
      <p className="prose">
        Tasks marked “added by” were written by a helper while it worked on another task. The lead only reordered them,
        folded duplicates or gated them.
      </p>
      <TaskLedger />

      <h2>Takeaways</h2>
      <div className="prose">
        <ul>
          <li><strong>Pull beats push.</strong> Self-claiming kept five helpers busy without the lead picking the next task for each one, and races resolved themselves on push.</li>
          <li><strong>Helpers find the work.</strong> {added} of 34 tasks came from helpers. The two biggest wins, T32 and T33, came out of their findings.</li>
          <li><strong>Verify everything independently.</strong> The lead caught its own timing mistake, a soundness bug, and a +60 µs regression that a helper had reported as a win.</li>
          <li><strong>Measure where it runs.</strong> Node, a JS shim and workerd disagreed. Only the last one matched the leaderboard.</li>
          <li><strong>Ask the human the one question that matters.</strong> “Where does it run?” changed the plan more than any single task did.</li>
        </ul>
      </div>
    </article>
  );
}
