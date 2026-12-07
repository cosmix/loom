import { useState } from "react";

import { EMPTY, formatSpan } from "@/components/plan-overview/plan-math";
import { keyLabel } from "@/components/statistics/calendar-days";
import { formatShare, measureText, ratesMissing, UNIT_HEADS } from "@/components/statistics/format";
import { WEEKDAY_NAMES } from "@/lib/statistics/labels";
import type { StatsParams } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

import "./statistics-selection.css";

const SHOWN = 10;

type Day = StatsView["days"][number];

/// The right-aligned figure of `day` in each column left of the bar.
function leadFigures(day: Day, head: string, format: (value: number) => string) {
  return [
    { label: "Plans active", text: String(day.plans) },
    { label: "Active hours", text: String(day.activeHours) },
    { label: "Agent time", text: formatSpan(day.agentSecs) },
    { label: head, text: format(day.value), strong: true },
  ];
}

function ModelBar({
  used,
  max,
  colors,
  split,
  empty,
}: {
  used: Day["byModel"];
  max: number;
  colors: ReadonlyMap<string, string>;
  split: string;
  /// What the bar is called when no model has a figure to show.
  empty: string;
}) {
  return (
    <div className="st-hbar st-hbar-thin st-daybar" role="img" aria-label={split || empty}>
      {used.map((entry) => (
        <span
          key={entry.model}
          style={{
            width: `${max > 0 ? (entry.value / max) * 100 : 0}%`,
            background: colors.get(entry.model),
          }}
        />
      ))}
    </div>
  );
}

interface DayRowProps {
  day: Day;
  /// The column head of the measure.
  head: string;
  format: (value: number) => string;
  /// The largest value of any listed day, which a full-width bar stands for.
  max: number;
  colors: ReadonlyMap<string, string>;
  empty: string;
  onPick: () => void;
}

function DayRow({ day, head, format, max, colors, empty, onPick }: DayRowProps) {
  const active = day.plans > 0;
  const shown = (text: string) => (active ? text : EMPTY);
  const used = day.byModel.filter((entry) => entry.value > 0);
  const split = used.map((entry) => `${entry.model} ${format(entry.value)}`).join(", ");
  return (
    <tr className="st-day-row">
      <td data-span="">
        <button type="button" className="st-day-btn" title={split || undefined} onClick={onPick}>
          {keyLabel(day.date)}
        </button>{" "}
        <span className="st-sub">{WEEKDAY_NAMES[day.weekday]}</span>
      </td>
      {leadFigures(day, head, format).map(({ label, text, strong }) => (
        <td key={label} className={strong ? "st-num st-strong" : "st-num"} data-label={label}>
          {shown(text)}
        </td>
      ))}
      <td data-label="Against the busiest day" data-span="">
        <ModelBar used={used} max={max} colors={colors} split={split} empty={empty} />
      </td>
      <td className="st-num" data-label="Cache hit">
        {shown(formatShare(day.cacheHit))}
      </td>
      <td className="st-num" data-label="Friction">
        {shown(formatShare(day.friction))}
      </td>
      <td className="st-sub" data-label="Top model">
        {day.topModel ?? EMPTY}
      </td>
    </tr>
  );
}

function DayHead({ measure }: { measure: string }) {
  const figures = ["Plans active", "Active hours", "Agent time", measure];
  const figure = (name: string) => (
    <th key={name} scope="col" className="st-num">
      {name}
    </th>
  );
  return (
    <thead>
      <tr>
        <th scope="col">Day</th>
        {figures.map(figure)}
        <th scope="col" className="st-daybar-head">
          Against the busiest day
        </th>
        {["Cache hit", "Friction"].map(figure)}
        <th scope="col">Top model</th>
      </tr>
    </thead>
  );
}

interface DayTableProps {
  view: StatsView;
  params: StatsParams;
  onParams: (next: StatsParams) => void;
}

/// One row per selected day, newest first; it is also the calendar's text equivalent.
export function DayTable({ view, params, onParams }: DayTableProps) {
  const [all, setAll] = useState(false);
  const { days } = view;
  const head = UNIT_HEADS[view.unit];
  const format = measureText(view);
  const unpriced = ratesMissing(view);
  const max = days.reduce((top, day) => Math.max(top, day.value), 0);
  const colors = new Map(view.models.map((model) => [model.model, model.color]));
  return (
    <section className="st-card">
      <h3 className="st-title">Day by day</h3>
      <p className="st-sub">
        One row per selected day, newest first, counting only the selected hours. Click a day to
        look at it alone.
      </p>
      <div className="ledger st-scroll st-days">
        <table className="st-table">
          <DayHead measure={head} />
          <tbody>
            {(all ? days : days.slice(0, SHOWN)).map((day) => (
              <DayRow
                key={day.date}
                day={day}
                head={head}
                format={format}
                max={max}
                colors={colors}
                empty={unpriced ? "No priced usage" : "No usage"}
                onPick={() => onParams({ ...params, from: day.date, to: day.date })}
              />
            ))}
          </tbody>
        </table>
      </div>
      {!all && days.length > SHOWN && (
        <button type="button" className="st-btn st-more" onClick={() => setAll(true)}>
          Show all {days.length} days
        </button>
      )}
    </section>
  );
}
