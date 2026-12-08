import { formatSpan } from "@/components/plan-overview/plan-math";
import { plural } from "@/lib/statistics/labels";
import type { Unit } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";
import { compactTokens } from "@/lib/tokens";

import { formatDelta, formatShare, measureDelta, selectionText } from "./format";

type Change = ReturnType<typeof formatDelta>;

const PER_HOUR: Readonly<Record<Unit, string>> = {
  tokens: "Fresh",
  weighted: "Weighted",
  cost: "Cost",
};

const GLYPHS = { up: "▲", down: "▼", flat: "●" } as const;
const WORDS = { up: "up", down: "down", flat: "unchanged" } as const;

interface Tile {
  label: string;
  value: string;
  change: Change;
  /// Which direction counts as an improvement.
  good: "up" | "down";
  /// What the figure counts, under the change.
  detail: string;
}

function DeltaMark({ change, good }: { change: NonNullable<Change>; good: "up" | "down" }) {
  const { direction, text } = change;
  const verdict = direction === "flat" ? "flat" : direction === good ? "good" : "bad";
  return (
    <span className="st-delta" data-verdict={verdict}>
      <span aria-hidden="true">{GLYPHS[direction]} </span>
      <span className="sr-only">{WORDS[direction]} </span>
      {text}
    </span>
  );
}

function tiles(view: StatsView): Tile[] {
  const { kpis, unit } = view;
  const measure = selectionText(view);
  const plans = formatDelta(kpis.plans, "relative");
  const value = measureDelta(view, kpis.value);
  const perHour = measureDelta(view, kpis.perHour);
  return [
    {
      label: "Plans active",
      value: String(kpis.plans.current),
      change: plans,
      good: "up",
      detail: "",
    },
    {
      label: "Agent time",
      value: formatSpan(kpis.agentSecs.current),
      change: formatDelta(kpis.agentSecs, "relative"),
      good: "up",
      detail: `in ${plural(kpis.activeHours, "active hour")} · ${kpis.parallel.toFixed(1)}× parallel`,
    },
    {
      label: view.unitLabel,
      value: measure(kpis.value.current),
      change: value,
      good: "down",
      detail: "",
    },
    {
      label: `${PER_HOUR[unit]} per active hour`,
      value: measure(kpis.perHour.current),
      change: perHour,
      good: "down",
      detail: "",
    },
    {
      label: "Cache hit",
      value: formatShare(kpis.cacheHit.current),
      change: formatDelta(kpis.cacheHit, "points"),
      good: "up",
      detail: `${compactTokens(view.kinds.cache_read)} read from cache`,
    },
    {
      label: "Friction",
      value: `${(kpis.friction.current * 100).toFixed(1)}%`,
      change: formatDelta(kpis.friction, "points"),
      good: "down",
      detail: "of agent time in adjudication or retry",
    },
  ];
}

/// Six totals of the selection in one ruled box. A change names the period it is measured
/// against; one that cannot be computed (a change from nothing, a cost with an unrated model)
/// shows no mark and no comparison.
export function KpiBand({ view }: { view: StatsView }) {
  const against = `vs the ${plural(view.window.days, "day")} before`;
  return (
    <div className="st-kpis" role="group" aria-label="Totals">
      {tiles(view).map((tile) => (
        <div key={tile.label} className="st-kpi">
          <span className="st-kpi-label">{tile.label}</span>
          <span className="st-kpi-value">{tile.value}</span>
          {tile.change ? (
            <span className="st-sub">
              <DeltaMark change={tile.change} good={tile.good} /> {against}
            </span>
          ) : null}
          {tile.detail ? <span className="st-sub">{tile.detail}</span> : null}
        </div>
      ))}
    </div>
  );
}
