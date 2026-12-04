import { useState } from "react";
import { mid, results } from "~/data";

const W = 720;
const LEFT = 116;
const RIGHT = 96;
const TOP = 8;
const ROW = 60;
const BAR = 16;
const GAP = 2;
const MAX = 150;
const H = TOP + results.length * ROW + 28;
const x = (v: number) => LEFT + (v / MAX) * (W - LEFT - RIGHT);
const ticks = [0, 25, 50, 75, 100, 125, 150];

/** A bar anchored square at the baseline with a 4px rounded data end. */
function bar(x0: number, x1: number, y: number, h: number) {
  const r = Math.min(4, (x1 - x0) / 2, h / 2);
  return `M${x0},${y}H${x1 - r}Q${x1},${y} ${x1},${y + r}V${y + h - r}Q${x1},${y + h} ${x1 - r},${y + h}H${x0}Z`;
}

const fmt = (r: readonly [number, number]) => `${r[0]}–${r[1]} µs`;

export function SpeedChart() {
  const [hover, setHover] = useState<number | null>(null);
  const h = hover === null ? null : results[hover];

  return (
    <figure className="chart" style={{ margin: 0 }}>
      <ul className="chart-legend" aria-hidden="true">
        <li><span className="swatch" style={{ background: "var(--chart-before)" }} />Before (main)</li>
        <li><span className="swatch" style={{ background: "var(--chart-after)" }} />After (PR #4)</li>
        <li><svg width="18" height="12"><line x1="1" x2="17" y1="6" y2="6" stroke="currentColor" strokeWidth="1.5" opacity="0.55" /></svg>Range of 3 rounds</li>
      </ul>
      <svg className="plot" viewBox={`0 0 ${W} ${H}`} role="img" aria-label="Time per run in workerd, before and after, for each of the five files. Full numbers in the Table tab.">
        <g className="axis">
          {ticks.map((t) => (
            <g key={t}>
              <line className="grid-line" x1={x(t)} x2={x(t)} y1={TOP} y2={H - 24} />
              <text x={x(t)} y={H - 6} textAnchor="middle">{t === MAX ? `${t} µs` : t}</text>
            </g>
          ))}
        </g>
        {results.map((r, i) => {
          const y = TOP + i * ROW + (ROW - (2 * BAR + GAP)) / 2;
          const b = mid(r.before);
          const a = mid(r.after);
          const ya = y + BAR + GAP;
          return (
            <g
              key={r.file}
              className="row"
              tabIndex={0}
              aria-label={`${r.label}: before ${fmt(r.before)}, after ${fmt(r.after)}`}
              onMouseEnter={() => setHover(i)}
              onMouseLeave={() => setHover(null)}
              onFocus={() => setHover(i)}
              onBlur={() => setHover(null)}
            >
              <rect className="row-hit" x={0} y={TOP + i * ROW + 2} width={W} height={ROW - 4} rx={4} />
              <text x={0} y={y + BAR + 5} fontWeight={600}>{r.label}</text>
              <path d={bar(x(0), x(b), y, BAR)} fill="var(--chart-before)" />
              <path d={bar(x(0), x(a), ya, BAR)} fill="var(--chart-after)" />
              <line className="range" x1={x(r.before[0])} x2={x(r.before[1])} y1={y + BAR / 2} y2={y + BAR / 2} />
              <line className="range" x1={x(r.after[0])} x2={x(r.after[1])} y1={ya + BAR / 2} y2={ya + BAR / 2} />
              <text x={x(r.after[1]) + 8} y={ya + 12}>
                <tspan fontWeight={600}>{(b / a).toFixed(1)}× faster</tspan>
              </text>
            </g>
          );
        })}
        <line className="baseline" x1={x(0)} x2={x(0)} y1={TOP} y2={H - 24} />
      </svg>
      {h && hover !== null && (
        <div
          className="chart-tip"
          role="status"
          style={{
            left: `${(x(Math.max(mid(h.before), 60)) / W) * 100}%`,
            top: `${((TOP + hover * ROW) / H) * 100}%`,
            transform: "translate(-40%, calc(-100% + 6px))",
          }}
        >
          <strong>{h.label}</strong>
          <div className="tip-row"><span><i className="swatch" style={{ background: "var(--chart-before)" }} />Before</span><b>{fmt(h.before)}</b></div>
          <div className="tip-row"><span><i className="swatch" style={{ background: "var(--chart-after)" }} />After</span><b>{fmt(h.after)}</b></div>
          <div className="tip-row"><span>Size</span><b>{h.size[0]} → {h.size[1]} B</b></div>
        </div>
      )}
    </figure>
  );
}
