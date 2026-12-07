import { Fragment } from "react";

import { formatSpan } from "@/components/plan-overview/plan-math";
import { hourName, WEEKDAY_NAMES } from "@/lib/statistics/labels";
import type { StatsView } from "@/lib/statistics/view";

import "./statistics-lower.css";

const STEPS = 4;
const BUSIEST_ROWS = 5;

interface Cell {
  day: number;
  hour: number;
  secs: number;
}

const cellName = ({ day, hour }: { day: number; hour: number }) =>
  `${WEEKDAY_NAMES[day]} ${hourName(hour)}`;

/// One sequential hue in four steps by `value / max`; an hour without agent time stays muted.
function heatColor(step: number): string {
  if (step <= 0) return "var(--muted)";
  const percent = Math.round(18 + (step / STEPS) * 82);
  // Mixed in oklab: a mix in oklch turns the hue on its way to the muted ground.
  return `color-mix(in oklab, var(--tone-executing) ${percent}%, var(--muted))`;
}

function stepOf(value: number, max: number): number {
  return value > 0 && max > 0 ? Math.ceil(Math.min(1, value / max) * STEPS) : 0;
}

function selected(view: StatsView, day: number, hour: number): boolean {
  return view.selection.weekdays[day] === true && view.selection.hours[hour] === true;
}

function busiestCells(view: StatsView): Cell[] {
  return view.heat.cells
    .flatMap((row, day) => row.map((secs, hour) => ({ day, hour, secs })))
    .filter((cell) => cell.secs > 0 && selected(view, cell.day, cell.hour))
    .sort((a, b) => b.secs - a.secs || a.day - b.day || a.hour - b.hour)
    .slice(0, BUSIEST_ROWS);
}

function HeatGrid({ view }: { view: StatsView }) {
  return (
    <div className="st-heat" role="img" aria-label="Agent hours by weekday and hour">
      {view.heat.cells.map((row, day) => (
        <Fragment key={WEEKDAY_NAMES[day]}>
          <span className="st-heat-day">{WEEKDAY_NAMES[day]}</span>
          {row.map((secs, hour) => (
            <span
              // The 24 hours of a row never reorder.
              // oxlint-disable-next-line react/no-array-index-key
              key={hour}
              className={selected(view, day, hour) ? "st-hc" : "st-hc st-hc-out"}
              style={{ background: heatColor(stepOf(secs, view.heat.max)) }}
              title={`${cellName({ day, hour })} · ${formatSpan(secs)}`}
            />
          ))}
        </Fragment>
      ))}
    </div>
  );
}

function BusiestTable({ cells }: { cells: Cell[] }) {
  return (
    // The wrapper carries `sr-only`: on a table the clip and the 1px box land on the table grid
    // box while `position` lands on the wrapper box, so the caption would stay visible.
    <div className="sr-only">
      <table>
        <caption>Busiest hours in the selection</caption>
        <thead>
          <tr>
            <th scope="col">Weekday and hour</th>
            <th scope="col">Agent time</th>
          </tr>
        </thead>
        <tbody>
          {cells.map((cell) => (
            <tr key={cellName(cell)}>
              <th scope="row">{cellName(cell)}</th>
              <td>{formatSpan(cell.secs)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function ActivityHeat({ view }: { view: StatsView }) {
  const { peak, cells, max } = view.heat;
  return (
    <section className="st-card" aria-labelledby="st-heat-title">
      <h3 id="st-heat-title" className="st-title">
        Weekday against hour
      </h3>
      <p className="st-sub">
        Agent hours in the selected dates, your local time. Faded cells are outside the selection.
      </p>
      <p className="st-heat-peak">
        {peak
          ? `Busiest selected hour: ${cellName(peak)}, ${formatSpan(cells[peak.day][peak.hour])} of agent time.`
          : "No agent time in the selected hours."}
      </p>
      <HeatGrid view={view} />
      <div className="st-heat-ticks" aria-hidden="true">
        <span />
        <span>00</span>
        <span>06</span>
        <span>12</span>
        <span>18</span>
      </div>
      <div className="st-heat-scale">
        <span>Less</span>
        {Array.from({ length: STEPS + 1 }, (_, step) => (
          <i key={step} aria-hidden="true" style={{ background: heatColor(step) }} />
        ))}
        <span>More · darkest cell {formatSpan(max)}</span>
      </div>
      <BusiestTable cells={busiestCells(view)} />
    </section>
  );
}
