import { useState } from "react";

import { plural } from "@/lib/statistics/labels";
import { dayKey, type Bucket, type StatsParams } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

import { formatShare, formatValue, measureText, selectionText } from "./format";

interface Props {
  view: StatsView;
  params: StatsParams;
  onParams: (next: StatsParams) => void;
}

type Row = StatsView["buckets"][number];

const SIZES: readonly { value: Bucket; label: string }[] = [
  { value: "day", label: "Day" },
  { value: "week", label: "Week" },
  { value: "month", label: "Month" },
];

/// One legend entry per model name: `view.models` has a row per effort.
/// In the cost measure a model without a rate has no share to show.
function legend(view: StatsView): { model: string; color: string; share: number }[] {
  const entries = new Map<string, { model: string; color: string; share: number }>();
  for (const { model, color, share } of view.models) {
    const entry = entries.get(model);
    if (entry) entry.share += share;
    else entries.set(model, { model, color, share });
  }
  return [...entries.values()];
}

function Head({ view, params, onParams, hovered }: Props & { hovered: Row | null }) {
  const readout = hovered
    ? measureText(view)(hovered.total)
    : selectionText(view)(view.kpis.value.current);
  return (
    <div className="st-card-head">
      <div>
        <h3 className="st-title">
          {view.unitLabel} by {params.bucket}
        </h3>
        <span className="st-sub">
          Stacked by model, counted in the hours the work happened. Click a bar to narrow the dates
          to it.
        </span>
      </div>
      <div className="st-usage-tools">
        <div className="st-segs" role="group" aria-label="Bar size">
          {SIZES.map(({ value, label }) => (
            <button
              key={value}
              type="button"
              className="st-seg"
              aria-pressed={params.bucket === value}
              onClick={() => onParams({ ...params, bucket: value })}
            >
              {label}
            </button>
          ))}
        </div>
        <div className="st-readout" data-testid="usage-readout">
          <span className="st-readout-total">{readout}</span>
          <span className="st-sub">
            {hovered ? `${hovered.label} · ${plural(hovered.plans, "plan")}` : "whole selection"}
          </span>
        </div>
      </div>
    </div>
  );
}

function Bars({ view, params, onParams, onHover }: Props & { onHover: (row: Row | null) => void }) {
  const max = view.buckets.reduce((high, bucket) => Math.max(high, bucket.total), 0);
  const colors = new Map(view.models.map(({ model, color }) => [model, color]));
  const measure = measureText(view);
  const density =
    view.buckets.length > 150 ? "packed" : view.buckets.length > 60 ? "dense" : "wide";
  return (
    <div
      className="st-bars"
      data-density={density}
      role="group"
      aria-label={`${view.unitLabel} by ${params.bucket}`}
      onMouseLeave={() => onHover(null)}
    >
      {max > 0
        ? [1, 0.5].map((at) => (
            <div key={at} className="st-gridline" style={{ bottom: `${at * 100}%` }}>
              <span className="st-gridline-label">{formatValue(view.unit, max * at)}</span>
            </div>
          ))
        : null}
      {view.buckets.map((bucket) => (
        <button
          key={bucket.start.getTime()}
          type="button"
          className="st-bar"
          aria-label={`${bucket.label}: ${measure(bucket.total)}, ${plural(bucket.plans, "plan")}`}
          onMouseEnter={() => onHover(bucket)}
          onFocus={() => onHover(bucket)}
          onBlur={() => onHover(null)}
          onClick={() => {
            onHover(null);
            onParams({
              ...params,
              from: dayKey(bucket.start),
              to: dayKey(bucket.end),
              bucket: "day",
            });
          }}
        >
          {bucket.byModel.map(({ model, value }) =>
            value > 0 ? (
              <span
                key={model}
                className="st-bar-seg"
                style={{ height: `${(value / max) * 100}%`, background: colors.get(model) }}
              />
            ) : null,
          )}
        </button>
      ))}
    </div>
  );
}

function Axis({ buckets }: { buckets: StatsView["buckets"] }) {
  if (buckets.length === 0) return null;
  const last = buckets.length - 1;
  const shown = [...new Set([0, Math.floor(last / 2), last])];
  return (
    <div className="st-axis st-sub">
      {shown.map((index) => (
        <span key={index}>{buckets[index].label}</span>
      ))}
    </div>
  );
}

/// Stacked bars of the measure, one per day, week or month of the window.
export function UsageChart(props: Props) {
  const { view } = props;
  const [hovered, setHovered] = useState<number | null>(null);
  // Held by start time, so a readout never outlives its bucket after the dates change.
  const row = view.buckets.find((bucket) => bucket.start.getTime() === hovered) ?? null;
  return (
    <section className="st-card" aria-label="Usage over time">
      <Head {...props} hovered={row} />
      <div className="st-plot">
        <Bars {...props} onHover={(next) => setHovered(next?.start.getTime() ?? null)} />
        <Axis buckets={view.buckets} />
      </div>
      <ul className="st-legend" aria-label="Models">
        {legend(view).map(({ model, color, share }) => (
          <li key={model}>
            <i className="st-swatch" style={{ background: color }} aria-hidden="true" />
            {model}{" "}
            <span className="st-sub">
              {view.unit === "cost" && view.unpriced.includes(model)
                ? "unpriced"
                : formatShare(share)}
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}
