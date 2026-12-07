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
  sub: string;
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
  // The comparison is named only where a figure follows it: a previous period of nothing, or a
  // cost that cannot be rated, has no change to show.
  const against = (change: Change) =>
    change === null ? "" : `vs the ${plural(view.window.days, "day")} before`;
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
      sub: against(plans),
    },
    {
      label: "Agent time",
      value: formatSpan(kpis.agentSecs.current),
      change: formatDelta(kpis.agentSecs, "relative"),
      good: "up",
      sub: `in ${plural(kpis.activeHours, "active hour")} · ${kpis.parallel.toFixed(1)}× parallel`,
    },
    {
      label: view.unitLabel,
      value: measure(kpis.value.current),
      change: value,
      good: "down",
      sub: against(value),
    },
    {
      label: `${PER_HOUR[unit]} per active hour`,
      value: measure(kpis.perHour.current),
      change: perHour,
      good: "down",
      sub: against(perHour),
    },
    {
      label: "Cache hit",
      value: formatShare(kpis.cacheHit.current),
      change: formatDelta(kpis.cacheHit, "points"),
      good: "up",
      sub: `${compactTokens(view.kinds.cache_read)} read from cache`,
    },
    {
      label: "Friction",
      value: `${(kpis.friction.current * 100).toFixed(1)}%`,
      change: formatDelta(kpis.friction, "points"),
      good: "down",
      sub: "of agent time in adjudication or retry",
    },
  ];
}

/// Six totals of the selection in one ruled box.
export function KpiBand({ view }: { view: StatsView }) {
  return (
    <div className="st-kpis" role="group" aria-label="Totals">
      {tiles(view).map((tile) => (
        <div key={tile.label} className="st-kpi">
          <span className="st-kpi-label">{tile.label}</span>
          <span className="st-kpi-value">{tile.value}</span>
          <span className="st-sub">
            {tile.change ? <DeltaMark change={tile.change} good={tile.good} /> : null} {tile.sub}
          </span>
        </div>
      ))}
    </div>
  );
}
