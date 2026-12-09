import { useState, type CSSProperties, type MouseEvent } from "react";

import { formatSpan } from "@/components/plan-overview/plan-math";
import { plural } from "@/lib/statistics/labels";
import type { PlanShape, ShapeRow } from "@/lib/statistics/shape";

import { cursorProps } from "./chart-cursor";
import "./statistics-insights.css";

/// Tick steps of a duration axis in seconds, from a minute to a day.
const SPAN_STEPS = [60, 300, 600, 900, 1800, 3600, 7200, 10800, 21600, 43200, 86400];
const DAY = 86400;
/// Pixels from a dot's centre within which the pointer reads it.
const REACH = 24;
/// Past this many plans the dots shrink and thin out, so a crowd still shows its density.
const CROWD = 60;

interface Axis {
  top: number;
  ticks: number[];
}

/// A duration axis from zero: at most four round steps, the last at or above `longest`. Past
/// four days the step is whole days.
export function spanAxis(longest: number): Axis {
  const step = SPAN_STEPS.find((secs) => longest / secs <= 4) ?? Math.ceil(longest / DAY / 4) * DAY;
  const count = Math.max(1, Math.ceil(longest / step));
  return {
    top: count * step,
    ticks: Array.from({ length: count }, (_, index) => (index + 1) * step),
  };
}

/// A tick in hours ("6h"); minutes below an hour, and both for a step of half an hour.
export function spanTick(secs: number): string {
  if (secs % 3600 === 0) return `${secs / 3600}h`;
  const minutes = (secs % 3600) / 60;
  return secs < 3600 ? `${minutes}m` : `${Math.floor(secs / 3600)}h ${minutes}m`;
}

/// "2.2× gain"; a plan without wall time has no ratio to state.
export function gainText(row: ShapeRow): string {
  return row.wallSecs > 0 ? `${row.gain.toFixed(1)}× gain` : "no wall time";
}

/// A plan in the plot: its place as fractions of the axes and its radius in pixels. The dot's
/// area follows the stage count, from 4px for the fewest to 11px for the most; a crowd takes
/// three quarters of that.
interface Dot {
  row: ShapeRow;
  x: number;
  y: number;
  r: number;
}

function place(shape: PlanShape, across: number, up: number): Dot[] {
  const most = Math.max(1, shape.max.stages);
  const scale = shape.rows.length > CROWD ? 0.75 : 1;
  return shape.rows.map((row) => ({
    row,
    x: row.wallSecs / across,
    y: row.executionSecs / up,
    r: (4 + 7 * Math.sqrt(row.stages / most)) * scale,
  }));
}

/// The index of the plan with the highest gain, the longest-running on a tie; -1 when no plan
/// has a wall time.
function highestGain(rows: readonly ShapeRow[]): number {
  let best = -1;
  rows.forEach((row, index) => {
    if (row.gain > 0 && (best < 0 || row.gain > rows[best].gain)) best = index;
  });
  return best;
}

/// What the plot shows, for a screen reader: the count and the plan that stands out.
function plotLabel(rows: readonly ShapeRow[], best: number): string {
  const counted = `${plural(rows.length, "plan")} by wall time and execution time`;
  if (best < 0) return counted;
  return `${counted}; the highest gain is ${rows[best].gain.toFixed(1)}×, ${rows[best].name}`;
}

/// The index of the dot nearest the pointer, within reach; null when none is.
function nearest(dots: readonly Dot[], left: number, top: number, box: DOMRect): number | null {
  let best: number | null = null;
  let reach = REACH * REACH;
  dots.forEach((dot, index) => {
    const dx = dot.x * box.width - left;
    const dy = (1 - dot.y) * box.height - top;
    if (dx * dx + dy * dy < reach) {
      reach = dx * dx + dy * dy;
      best = index;
    }
  });
  return best;
}

/// The dashed line where execution equals wall time, to the edge it leaves the plot by, and
/// its label hung under its middle: the line climbs away to the right, clear of the words.
function EvenLine({ across, up }: { across: number; up: number }) {
  const reach = Math.min(across, up);
  const [endX, endY] = [(reach / across) * 100, (reach / up) * 100];
  return (
    <>
      <svg aria-hidden="true">
        <line className="st-shape-even" x1="0" y1="100%" x2={`${endX}%`} y2={`${100 - endY}%`} />
      </svg>
      <span className="st-shape-note" style={{ left: `${endX / 2}%`, top: `${100 - endY / 2}%` }}>
        on the line: one stage at a time
      </span>
    </>
  );
}

/// The words beside a dot sit on the side with room for them.
function besideDot(dot: Dot): CSSProperties {
  const gap = `${dot.r + 6}px`;
  const side =
    dot.x < 0.7
      ? { left: `calc(${dot.x * 100}% + ${gap})` }
      : { right: `calc(${(1 - dot.x) * 100}% + ${gap})` };
  return { ...side, bottom: `${dot.y * 100}%` };
}

/// The plan with the highest gain, named by what sets it apart.
function BestMark({ dot }: { dot: Dot }) {
  return (
    <span className="st-chart-mark st-shape-best" style={besideDot(dot)} aria-hidden="true">
      {plural(dot.row.stages, "stage")}, {dot.row.gain.toFixed(1)}×
    </span>
  );
}

/// One plan read out to a screen reader.
function planText(row: ShapeRow): string {
  return (
    `${row.name}: ${plural(row.stages, "stage")}, wall time ${formatSpan(row.wallSecs)}, ` +
    `execution time ${formatSpan(row.executionSecs)}, ${gainText(row)}`
  );
}

/// The plan under the pointer or the keyboard cursor, above its dot or under it near the top.
/// The shift by its own position keeps it inside the plot at either side.
function Reading({ dot }: { dot: Dot }) {
  const { row } = dot;
  const gap = `${dot.r + 8}px`;
  const vertical =
    dot.y > 0.6
      ? { top: `calc(${(1 - dot.y) * 100}% + ${gap})` }
      : { bottom: `calc(${dot.y * 100}% + ${gap})` };
  return (
    <div
      className="st-chart-reading"
      data-testid="shape-reading"
      style={{ left: `${dot.x * 100}%`, transform: `translateX(-${dot.x * 100}%)`, ...vertical }}
      aria-hidden="true"
    >
      <span className="st-strong st-shape-name">{row.name}</span>
      <span>
        {plural(row.stages, "stage")}, {gainText(row)}
      </span>
      <span className="st-sub">
        {formatSpan(row.wallSecs)} wall time, {formatSpan(row.executionSecs)} execution
      </span>
    </div>
  );
}

/// The plot as a table for a screen reader. The wrapper does the hiding, since a table box
/// ignores the clip of `sr-only`.
function ShapeTable({ rows }: { rows: readonly ShapeRow[] }) {
  return (
    <div className="sr-only">
      <table>
        <caption>Plans by wall time</caption>
        <thead>
          <tr>
            <th scope="col">Plan</th>
            <th scope="col">Stages</th>
            <th scope="col">Wall time</th>
            <th scope="col">Execution time</th>
            <th scope="col">Parallel gain</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.plan}>
              <th scope="row">{row.name}</th>
              <td>{row.stages}</td>
              <td>{formatSpan(row.wallSecs)}</td>
              <td>{formatSpan(row.executionSecs)}</td>
              <td>{row.wallSecs > 0 ? `${row.gain.toFixed(1)}×` : "—"}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/// The dots, the largest first so a small one is never painted over, and a ring on the one
/// being read.
function Dots({ dots, shown, label }: { dots: readonly Dot[]; shown: Dot | null; label: string }) {
  const point = (dot: Dot) => ({ cx: `${dot.x * 100}%`, cy: `${(1 - dot.y) * 100}%` });
  return (
    <svg role="img" aria-label={label} data-crowd={dots.length > CROWD}>
      {dots
        .toSorted((a, b) => b.r - a.r)
        .map((dot) => (
          <circle key={dot.row.plan} className="st-shape-dot" {...point(dot)} r={dot.r} />
        ))}
      {shown ? <circle className="st-shape-ring" {...point(shown)} r={shown.r + 3} /> : null}
    </svg>
  );
}

const tickLabel = (at: number) => (at === 0 ? "0" : spanTick(at));

/// Gridlines of the execution axis, each labelled at the left.
function UpAxis({ axis }: { axis: Axis }) {
  return [0, ...axis.ticks].map((at) => (
    <div key={at} className="st-gridline" style={{ bottom: `${(at / axis.top) * 100}%` }}>
      <span className="st-gridline-label">{tickLabel(at)}</span>
    </div>
  ));
}

/// Labels of the wall-time axis under the plot.
function AcrossAxis({ axis }: { axis: Axis }) {
  return (
    <div className="st-time-ticks st-sub" aria-hidden="true">
      {[0, ...axis.ticks].map((at) => (
        <span key={at} style={{ left: `${(at / axis.top) * 100}%` }}>
          {tickLabel(at)}
        </span>
      ))}
    </div>
  );
}

/// Wall time across against execution time up, one dot per plan. A plan above the dashed line
/// ran stages side by side. The slider over the plot reads one plan at a time to the pointer
/// and to the keyboard, longest wall time first.
export function ShapePlot({ shape }: { shape: PlanShape }) {
  const [active, setActive] = useState<number | null>(null);
  const { rows } = shape;
  const across = spanAxis(shape.max.wallSecs);
  const up = spanAxis(rows.reduce((most, row) => Math.max(most, row.executionSecs), 0));
  const dots = place(shape, across.top, up.top);
  const best = highestGain(rows);
  const read = active !== null && active < dots.length ? active : null;
  const shown = read === null ? null : dots[read];
  const current = read ?? Math.max(0, best);
  const onMove = (event: MouseEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    if (box.width > 0) {
      setActive(nearest(dots, event.clientX - box.left, event.clientY - box.top, box));
    }
  };

  return (
    <figure className="st-shape-chart">
      <div className="st-shape-plot">
        <UpAxis axis={up} />
        <EvenLine across={across.top} up={up.top} />
        <Dots dots={dots} shown={shown} label={plotLabel(rows, best)} />
        {best < 0 ? null : <BestMark dot={dots[best]} />}
        {shown ? <Reading dot={shown} /> : null}
        <div
          className="st-chart-hit"
          {...cursorProps({
            label: "Plans in the plot",
            count: dots.length,
            current,
            text: planText(dots[current].row),
            setActive,
          })}
          onMouseMove={onMove}
          onMouseLeave={() => setActive(null)}
        />
      </div>
      <AcrossAxis axis={across} />
      <figcaption className="st-sub">
        Across: wall time. Up: execution time of all stages. A larger dot has more stages.
        <span className="st-shape-note-below"> On the dashed line: one stage at a time.</span>
      </figcaption>
      <ShapeTable rows={rows} />
    </figure>
  );
}
