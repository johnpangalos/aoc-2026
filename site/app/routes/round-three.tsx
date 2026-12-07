import { Alert, Card, CardCode, CardContent, CardDescription, CardDetail, CardDetails, CardHeader, CardMeta, CardTitle, Link } from "@workers-comp/ui";
import { round3 } from "~/data";
import type { Route } from "./+types/round-three";

export function meta({}: Route.MetaArgs) {
  return [
    { title: "Round 3: one machine · AoC 2026 optimization team" },
    { name: "description", content: "The leaderboard moved to one dedicated x86 machine. Days 1 to 6 on it, an x86 instruction counter, and where the floor is." },
  ];
}

const measuring = [
  {
    tool: "Linux Wasmtime in an arm64 container",
    finding: "The board's runner in a native Linux container on the Mac. It priced each WASI call at about two fresh 4 KiB pages, so day 1 moved to reading its whole input in one call into a 40 KiB buffer.",
    verdict: "Wrong for x86: that build scored worse on the board. On x86 a fresh page costs more than a read, which the round 2 cost ladder had already shown.",
  },
  {
    tool: "x86 instruction counter",
    finding: "The board's runner built for x86-64 and run under qemu-user, with a small plugin that counts instructions between the runner's own CPU-clock reads. The module's code repeats exactly; one fd_read is ~4,400 instructions.",
    verdict: "Ranks builds that touch the same pages and make the same WASI calls. A comparison passes only with at least 600 fewer instructions, above the host's run-to-run spread (up to 547).",
  },
];

const levers = [
  {
    file: "d1p1 · d1p2",
    title: "One page, fewer instructions",
    body: "Byte counts leave a 3 KiB read buffer in the counts' page: 3 reads and the EOF read for the 8 KB input. Parse 128 bytes per block, two blocks per loop round, with a 16-byte loop for the end of each chunk, and a straight-line first pass of top/bottom 3.",
    gain: "~49.7k → ~46.4k x86 instructions per run",
  },
  {
    file: "d3p1",
    title: "Bit-set windows",
    body: "Each square is counted at its bottom-right corner: the sides that fit are the set bits of three windows ANDed together (row, column and diagonal '#' bit sets), one popcount per 56 sides, with no branch per pair.",
    gain: "41.9 → 28.0 µs locally",
  },
  {
    file: "d3p2",
    title: "One walk per A",
    body: "Each A's walk is one multiword call, one to three 64-bit words a step, instead of one call per 64-bit slice. The bit grids fill 16 bytes at a time with a SIMD compare and bitmask.",
    gain: "~116 → ~91 µs locally",
  },
  {
    file: "d4p1 · d4p2",
    title: "One page, branch-free SIMD",
    body: "Part 1 finds the periods of 64-byte windows with masks and shuffles, with no per-line work. Part 2 strips line breaks with one swizzle per 16 bytes and checks the barcode four blocks at a time. Both went from 33 pages of memory to 1.",
    gain: "41.4 → 30.3 and 29.5 → 23.1 µs locally",
  },
  {
    file: "d5p1",
    title: "u64 search, u128 rerun",
    body: "The three-press search runs in u64 and reruns in u128 only if a value overflows. Small values dedupe in a 1 KiB bitmap, one-digit replaces and octal run on packed decimal digits, and everything fits in one page.",
    gain: "#1 by 0.2 µs",
  },
  {
    file: "d6p1",
    title: "Walk, don't search",
    body: "Connections go into a table indexed by light ID, and the answer is a walk: corner, along a side, back to its middle, straight into the grid. Numbers of up to 4 digits decode 64 bytes at a time with SIMD multiply-adds.",
    gain: "72.05 µs against 108.48",
  },
];

export default function RoundThree() {
  const ahead = round3.filter((s) => s.ours !== null && s.ours < s.rival).length;
  const submitted = round3.filter((s) => s.ours !== null).length;
  return (
    <article>
      <h1>Round 3: one machine</h1>
      <p className="lede">
        The leaderboard moved again, from a Cloudflare Container to one dedicated x86-64 Linux machine with one vCPU. It
        still runs Wasmtime 51 with Cranelift ahead of time, now scoring the median thread CPU time of instantiate +{" "}
        <code>_start</code> over 21 runs after 5 warm-ups. The rival came back with faster day 1 and 2 builds. We are #1
        on {ahead} of the {submitted} parts we have submitted.
      </p>

      <h2>Standings</h2>
      <p className="prose muted">
        Best verified exec time per part on 7 December, as the board reports it. Size only breaks ties.
      </p>
      <div className="table-wrap">
        <table>
          <thead>
            <tr>
              <th>File</th>
              <th className="num">Ours</th>
              <th className="num">Size</th>
              <th className="num">Rival</th>
            </tr>
          </thead>
          <tbody>
            {round3.map((s) => (
              <tr key={s.file}>
                <td>{s.label} <span className="muted mono">{s.file}</span></td>
                <td className="num">{s.ours === null ? "—" : s.ours < s.rival ? <strong>{s.ours} µs</strong> : `${s.ours} µs`}</td>
                <td className="num">{s.size === null ? "—" : `${s.size} B`}</td>
                <td className="num">{s.ours !== null && s.rival < s.ours ? <strong>{s.rival} µs</strong> : `${s.rival} µs`}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <Alert tone="warning" title="Day 2 is at the floor" className="callout">
        Our Rust builds, an 814 B hand-written WebAssembly module, and a module that only reads stdin to the end and
        writes an answer all time the same locally. There is no code left to cut, so the 0.3–0.6 µs gap comes down to
        which run of the board's noise a build landed on. We don't resubmit an unchanged build to fish for a better one.
      </Alert>
      <p className="prose muted">
        Days 5 and 6 part 2 aren't attempted yet: their puzzle text opens only after part 1's answer is entered on
        Advent of Code.
      </p>

      <h2>Measuring on the wrong machine, then the right one</h2>
      <div className="grid">
        {measuring.map((g, i) => (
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
          <Card key={l.file}>
            <CardHeader>
              <CardMeta><CardCode>{l.file}</CardCode></CardMeta>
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

      <h2>How day 1 was checked</h2>
      <p className="prose">
        The last day 1 change went through a four-role pipeline, every agent on Fable: an implementor, a simplifier
        (which found nothing to simplify), and a red-team reviewer that tried to break it with hostile inputs, mutants
        and a 6,000-run property test. The solver held up. The reviewer did catch the instruction-count comparison
        passing two identical files, which two fix rounds closed with a measured noise margin and a test of its own.
      </p>

      <h2>Rules that held</h2>
      <div className="prose">
        <ul>
          <li><strong>No cheating.</strong> Every build reads stdin to the end and solves its whole input on every run: nothing precomputed, nothing keyed on the input, no state between runs, no runner detection.</li>
          <li><strong>One upload per real change.</strong> A build goes to the board once, and only after it measured faster.</li>
          <li><strong>Checked against the reference.</strong> tools/check.sh and thousands of fuzz inputs per build, with 1 MiB, CRLF, no-final-newline and split-read inputs.</li>
        </ul>
      </div>
      <p className="prose muted">
        Code: <Link external href="https://github.com/johnpangalos/aoc-2026">johnpangalos/aoc-2026</Link>.
      </p>
    </article>
  );
}
