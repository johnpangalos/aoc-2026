import { Alert, Badge, Card, CardContent, CardDescription, CardDetail, CardDetails, CardHeader, CardMeta, CardCode, CardTitle, Tab, TabList, TabPanel, Tabs, Tooltip } from "@workers-comp/ui";
import { SpeedChart } from "~/components/speed-chart";
import { statusFor } from "~/components/task-ledger";
import { mid, results, tasks } from "~/data";
import type { Route } from "./+types/optimization";

export function meta({}: Route.MetaArgs) {
  return [
    { title: "The optimization · AoC 2026 optimization team" },
    { name: "description", content: "How five wasm solutions got 2.8–4.5× faster on Cloudflare Workers." },
  ];
}

const benches = [
  {
    tool: "node:wasi",
    noise: "±5%",
    finding: "~400 µs per run, ~100 µs of it per WASI import (V8 Fast-API wrappers).",
    verdict: "Wrong runtime. It sent the team after a 5× trick (T10) that Workers would never see.",
  },
  {
    tool: "JS WASI shim",
    noise: "±5%",
    finding: "Closer to Workers, which also runs a JS WASI. Revealed ~34 µs per instance and ~2–3 µs per page touched.",
    verdict: "Better, but back-to-back runs drifted enough to flip a verdict (T01).",
  },
  {
    tool: "tools/ab.mjs",
    noise: "±2 µs",
    finding: "Interleaves A and B in one process, with an A/A run to measure the noise floor.",
    verdict: "Made small wins and losses trustworthy. Most of T02–T19 were judged with it.",
  },
  {
    tool: "tools/workerd-bench",
    noise: "±1.4 µs",
    finding: "The modules in Cloudflare's own runtime, locally. Initial memory costs ~1.3 µs per 64 KiB page.",
    verdict: "The real target. It rejected T20 and found the biggest win of the run.",
  },
];

const levers = [
  {
    title: "Initial memory",
    tasks: "T32 · T33 · T34",
    body: "Every module started with 33 pages: a 1 MiB stack and a 1 MiB static input buffer. The stack went to 16 KiB, and input now lands at __heap_base and grows memory only when it needs to. All five now start with 1 page.",
    gain: "−45 µs on days 1 and 2",
  },
  {
    title: "Less work per byte",
    tasks: "T02 · T03 · T04 · T05 · T09",
    body: "SWAR scans that read 8 bytes at a time, two lines per step for day 1, a packed rank lookup and a closed form (6·len − k) for day 2, and branch-light '#' scanning with unchecked pair lookups for day 3.",
    gain: "−2 to −5 µs per file",
  },
  {
    title: "A leaner runtime shim",
    tasks: "T07 · T21",
    body: "aoc.rs keeps one State static, makes fewer fd_read calls and never zeroes a buffer it is about to overwrite. An opt-in for_each_chunk API is there for solutions that want streaming input.",
    gain: "−1 to −6 µs",
  },
  {
    title: "Smaller binaries",
    tasks: "T08 · T11 · T14",
    body: "Size breaks ties on the leaderboard. Per-solution opt-level in the script's frontmatter, z for day 2, and a pinned binaryen wasm-opt -Oz pass after linking.",
    gain: "9–14% smaller",
  },
];

const safeguards = [
  ["tools/check.sh", "Opt against the reference on every example and the real input: native, node:wasi and the shim."],
  ["tools/fuzz.mjs", "Seeded random and adversarial inputs (empty, CRLF, 1 MiB, all-'#' grids), with a saved repro on any mismatch."],
  ["Unsafe review", "Every unsafe block needs a SAFETY comment and the lead read each one. T33's input slice could span a static and grown memory: fixed before merge."],
  ["Tier check", "T15 re-ran every gain under --liftoff-only and --no-liftoff. Nothing regressed in either V8 tier."],
];

export default function Optimization() {
  const lo = Math.min(...results.map((r) => mid(r.before) / mid(r.after)));
  const hi = Math.max(...results.map((r) => mid(r.before) / mid(r.after)));
  const rejected = tasks.filter((t) => ["no gain", "not merged", "on hold"].includes(t.outcome));

  return (
    <article>
      <h1>The optimization</h1>
      <p className="lede">
        Five Rust solutions compiled to wasm32-wasip1 and ranked on a leaderboard by run time, then size. The answers
        could never change. Each one ended up {lo.toFixed(1)}–{hi.toFixed(1)}× faster in Cloudflare's runtime.
      </p>

      <h2>Before and after</h2>
      <p className="prose muted">
        Total µs per run (instantiate + <code>_start</code>) in a local workerd, <code>main</code> against the PR branch, three
        rounds each. Bars sit at the middle of each range.
      </p>
      <Tabs defaultValue="chart" className="tabs-block">
        <TabList aria-label="View">
          <Tab value="chart">Chart</Tab>
          <Tab value="table">Table</Tab>
        </TabList>
        <TabPanel value="chart">
          <SpeedChart />
        </TabPanel>
        <TabPanel value="table">
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>File</th>
                  <th className="num">Before</th>
                  <th className="num">After</th>
                  <th className="num">Speed-up</th>
                  <th className="num">Size</th>
                </tr>
              </thead>
              <tbody>
                {results.map((r) => (
                  <tr key={r.file}>
                    <td>{r.label} <span className="muted mono">{r.file}</span></td>
                    <td className="num">{r.before[0]}–{r.before[1]} µs</td>
                    <td className="num">{r.after[0]}–{r.after[1]} µs</td>
                    <td className="num">{(mid(r.before) / mid(r.after)).toFixed(1)}×</td>
                    <td className="num">{r.size[0]} → {r.size[1]} B</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </TabPanel>
      </Tabs>
      <Alert tone="warning" title="Two files got bigger" className="callout">
        d1p2 (+113 B) and d3p1 (+550 B) traded size for speed. d3p1's growth is mostly a fallback that keeps grids with
        thousands of '#' per row correct without a stack buffer.
      </Alert>

      <h2>Measuring was the hard part</h2>
      <p className="prose">
        The modules run in tens of microseconds, so the benchmark decided which changes looked like wins. The team
        changed benchmarks three times, and each change overturned something.
      </p>
      <div className="grid">
        {benches.map((b, i) => (
          <Card key={b.tool}>
            <CardHeader>
              <CardMeta><CardCode>step {i + 1}</CardCode></CardMeta>
              <CardTitle>{b.tool}</CardTitle>
            </CardHeader>
            <CardContent>
              <CardDescription>{b.finding}</CardDescription>
              <CardDetails>
                <CardDetail term="Noise">{b.noise}</CardDetail>
                <CardDetail term="Verdict">{b.verdict}</CardDetail>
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
      <div className="prose" style={{ marginTop: "1.5rem" }}>
        Most of the total came from memory, not from the algorithms. A run that used to take ~95 µs spent ~45 of them on
        pages it never needed.{" "}
        <Tooltip content="Minimal wat modules with 1, 2, 17, 33 and 99 initial pages measured ~11, 12, 34, 52 and 103 µs in workerd (T32).">
          <span style={{ textDecoration: "underline dotted", cursor: "help" }}>How we know</span>
        </Tooltip>
      </div>

      <h2>What didn't work</h2>
      <p className="prose">
        Rejected work is still a result: each of these is written up on the board so nobody tries it again blind.
      </p>
      <div className="table-wrap">
        <table>
          <tbody>
            {rejected.map((t) => (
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

      <h2>Keeping the answers right</h2>
      <div className="grid">
        {safeguards.map(([title, body]) => (
          <Card key={title}>
            <CardHeader><CardTitle>{title}</CardTitle></CardHeader>
            <CardContent><CardDescription>{body}</CardDescription></CardContent>
          </Card>
        ))}
      </div>
    </article>
  );
}
