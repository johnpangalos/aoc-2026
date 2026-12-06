import { Alert, Badge, Card, CardCode, CardContent, CardDescription, CardDetail, CardDetails, CardHeader, CardMeta, CardTitle, Link } from "@workers-comp/ui";
import { statusFor } from "~/components/task-ledger";
import { day4, round2Tasks, standings } from "~/data";
import type { Route } from "./+types/round-two";

export function meta({}: Route.MetaArgs) {
  return [
    { title: "Round 2: Wasmtime · AoC 2026 optimization team" },
    { name: "description", content: "The leaderboard moved to Wasmtime on x86. How we built a grader for it and took #1 on all six parts." },
  ];
}

const graders = [
  {
    tool: "Wasmtime on the Mac",
    finding: "The board's own runner, built locally on Apple Silicon. The SIMD d1p1 was 0.73× the old build here.",
    verdict: "Misleading: on the board the same build came out 1.11×. Pages and syscalls cost differently on x86 Linux.",
  },
  {
    tool: "x86 grader in CI",
    finding: "Push a bench/<name> branch and GitHub Actions times every candidate round-robin with our Wasmtime 51 runner on x86-64 Linux.",
    verdict: "Right architecture, but hosts vary 2× between runs, so only compare inside one run, against the old build and an I/O floor module.",
  },
  {
    tool: "Firecracker mode (G01)",
    finding: "The same runner inside a 1-vCPU Firecracker microVM, like a Cloudflare Container. Median and min within ~3%.",
    verdict: "The quietest grader, and it predicted d1p1's board ratio (0.68). It still didn't reproduce the SIMD board result.",
  },
  {
    tool: "Resubmitting to the board",
    finding: "The same modules again: old d1p1 81.72 → 38.77 µs, SIMD d1p1 90.56 → 43.59 µs.",
    verdict: "The board itself varies ~2× between submissions. The grader wasn't wrong; one submission can't rank two builds.",
  },
];

const levers = [
  {
    title: "One page, own I/O",
    tasks: "D02 · D05 · D07 · P12 · P21",
    body: "On x86 each fresh 4 KiB page costs ~1.5–2 µs and fd_write ~10 µs, while an extra fd_read is ~0.3 µs. So d1p1, d1p2 and d2p1 now read stdin themselves through a ~2 KiB buffer in the same page as the iovec, answer digits and counts, with no data segment and no shadow stack.",
    gain: "At or near the read+write floor",
  },
  {
    title: "SIMD where Cranelift likes it",
    tasks: "D03 · D04 · D07",
    body: "64-byte blocks of sixteen \"ddd\\n\" lines parsed with i16x8 multiplies, and SIMD top-3 and bottom-3 scans with ten vectors per loop iteration so Cranelift's per-iteration epoch check stays cheap.",
    gain: "−1 to −2.5 µs against scalar",
  },
  {
    title: "A better algorithm",
    tasks: "P32",
    body: "d3p2 keeps the grid as bits five ways (rows, reversed rows, columns, diagonals, anti-diagonals). Each walk step is a popcount of three ANDed 64-bit strings, with a checked fallback for grids too big for the layout.",
    gain: "0.40–0.45× the old build",
  },
  {
    title: "Size for ties",
    tasks: "D08",
    body: "Size breaks ties, so the d1p1 team trimmed its build from 3421 to 2614 B with no slowdown on the grader.",
    gain: "−807 B",
  },
];

const day4Levers = [
  {
    title: "Every line in one step",
    file: "d4p1",
    body: "Every line of the input is at most 8 bytes. Four shuffles line up all 28 byte pairs, one compare finds the clashing ones (two different colours), and one more finds the first period w with no clash a multiple of w apart. No branch depends on the line.",
  },
  {
    title: "Sixteen periods at a time",
    file: "d4p2",
    body: "Almost every candidate period is wrong. The first 16 known colours are each compared with the 16 bytes w to w + 15 after them, which rules out 16 periods per pass; only ~0.5% of wrong ones reach the full row-by-row check.",
  },
  {
    title: "A fixed stride through the lines",
    file: "both",
    body: "Jumping from one newline to the next made each load wait on the last search (~9 ns a line). Finding newlines 16 or 64 bytes at a time and walking the bit mask took part 2's newline strip from ~38 to ~10 µs on the local runner.",
  },
];

export default function RoundTwo() {
  return (
    <article>
      <h1>Round 2: Wasmtime</h1>
      <p className="lede">
        The leaderboard stopped running on Cloudflare Workers and moved to Wasmtime 51, compiled ahead of time on x86-64
        inside a Cloudflare Container. A rival took day 1. This round was mostly about measuring the new board, then
        winning it back: we are #1 on all six parts.
      </p>

      <h2>Standings</h2>
      <p className="prose muted">
        Best verified exec time per part (instantiate + <code>_start</code>, median of 21 runs, as the board reports it).
      </p>
      <div className="table-wrap">
        <table>
          <thead>
            <tr>
              <th>File</th>
              <th className="num">Ours</th>
              <th className="num">Size</th>
              <th className="num">Runner-up</th>
            </tr>
          </thead>
          <tbody>
            {standings.map((s) => (
              <tr key={s.file}>
                <td>{s.label} <span className="muted mono">{s.file}</span></td>
                <td className="num">{s.ours} µs</td>
                <td className="num">{s.size} B</td>
                <td className="num">{s.next} µs</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <Alert tone="warning" title="d1p1's best is partly luck" className="callout">
        {standings[0].note}
      </Alert>

      <h2>A grader for the new board</h2>
      <p className="prose">
        Round 1's lesson was to measure where it runs. This time the board's runner was published, but our machines still
        disagreed with it, so the team went through four ways of judging a build.
      </p>
      <div className="grid">
        {graders.map((g, i) => (
          <Card key={g.tool}>
            <CardHeader>
              <CardMeta><CardCode>step {i + 1}</CardCode></CardMeta>
              <CardTitle>{g.tool}</CardTitle>
            </CardHeader>
            <CardContent>
              <CardDescription>{g.finding}</CardDescription>
              <CardDetails>
                <CardDetail term="Verdict">{g.verdict}</CardDetail>
              </CardDetails>
            </CardContent>
          </Card>
        ))}
      </div>

      <h2>What made it faster</h2>
      <div className="grid">
        {levers.map((l) => (
          <Card key={l.title}>
            <CardHeader>
              <CardMeta><CardCode>{l.tasks}</CardCode></CardMeta>
              <CardTitle>{l.title}</CardTitle>
            </CardHeader>
            <CardContent>
              <CardDescription>{l.body}</CardDescription>
              <CardDetails>
                <CardDetail term="Effect">{l.gain}</CardDetail>
              </CardDetails>
            </CardContent>
          </Card>
        ))}
      </div>

      <h2>Day 4</h2>
      <p className="prose">
        Day 4 asks for the shortest repeating instruction sequence that prints each barcode, with <code>?</code> matching
        any colour: per line in part 1, over the whole input joined into one 20,000-byte barcode in part 2. Both opts were
        written in one session, without the team, and are checked against the references with tools/check.sh and ~10k
        fuzz inputs per part.
      </p>
      <div className="table-wrap">
        <table>
          <thead>
            <tr>
              <th>File</th>
              <th className="num">Reference</th>
              <th className="num">Ours</th>
              <th className="num">Size</th>
              <th className="num">Board #1</th>
            </tr>
          </thead>
          <tbody>
            {day4.map((s) => (
              <tr key={s.file}>
                <td>{s.label} <span className="muted mono">{s.file}</span></td>
                <td className="num">{s.reference} µs</td>
                <td className="num">{s.ours} µs</td>
                <td className="num">{s.size} B</td>
                <td className="num">{s.leader} µs</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <Alert tone="warning" title="Local numbers, not the board's" className="callout">
        Reference and ours are from the board's runner built on a Mac; board #1 is another solver's time on the board,
        which reads several times higher. The builds haven't been submitted or timed on the x86 grader yet.
      </Alert>
      <div className="grid">
        {day4Levers.map((l) => (
          <Card key={l.title}>
            <CardHeader>
              <CardMeta><CardCode>{l.file}</CardCode></CardMeta>
              <CardTitle>{l.title}</CardTitle>
            </CardHeader>
            <CardContent>
              <CardDescription>{l.body}</CardDescription>
            </CardContent>
          </Card>
        ))}
      </div>

      <h2>The team</h2>
      <p className="prose">
        The same harness as round 1, at smaller scale: a lead, helpers that claim tasks by pushing to a board branch
        (<code>claude/d1-board</code>), and one helper per part for the last three. Helpers ran on Opus, and on Fable for
        the two parts that needed a new idea.
      </p>
      <div className="table-wrap">
        <table>
          <tbody>
            {round2Tasks.map((t) => (
              <tr key={t.id}>
                <td className="mono">{t.id}</td>
                <td>{t.title}</td>
                <td><Badge status={statusFor[t.outcome]}>{t.outcome}</Badge></td>
                <td>{t.note}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      <h2>Rules that held</h2>
      <div className="prose">
        <ul>
          <li><strong>No cheating.</strong> Every build parses and solves its whole input on every run: nothing precomputed, nothing keyed on the input, no state between runs, no runner detection.</li>
          <li><strong>Checked against the reference.</strong> tools/check.sh and thousands of fuzz inputs per build, plus 1 MiB, CRLF, no-final-newline and short-read inputs.</li>
          <li><strong>The grader decides, the board confirms.</strong> A build was submitted only after it beat the current one on the grader, and the board only keeps a faster time.</li>
        </ul>
      </div>
      <p className="prose muted">
        Code: <Link external href="https://github.com/johnpangalos/aoc-2026/pull/8">PR #8</Link>.
      </p>
    </article>
  );
}
