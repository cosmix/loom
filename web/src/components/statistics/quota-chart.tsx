import type { KeyboardEvent, MouseEvent } from "react";

import { clockHm } from "@/components/plan-overview/plan-math";
import { dayLabel, plural } from "@/lib/statistics/labels";
import { TIGHT_PERCENT } from "@/lib/statistics/quota";
import { domain, nearestIndex, share, ticks } from "@/lib/statistics/quota-axis";
import type { StatsView } from "@/lib/statistics/view";

import { formatShare } from "./format";
import { sliderKey } from "./range-slider";

export type Provider = StatsView["quota"][number];
export type Point = Provider["points"][number];
type Span = [number, number];

/// The line is drawn in a 1000x100 box stretched over the plot with a stroke that does not
/// scale, so a y of 100 - used reads straight off the percent.
const BOX_WIDTH = 1000;
const GRID = [100, 50, 0];
/// A reset this far along the axis has its label on the left of its mark, inside the plot.
const FLIP_SHARE = 0.85;

export const providerName = (provider: string) =>
  provider.charAt(0).toUpperCase() + provider.slice(1);
/// `formatShare` takes a fraction; quota readings are percents.
export const percent = (value: number | null) => formatShare(value === null ? null : value / 100);
/// "17 Nov, 10:00".
export const readingTime = (point: Point) => {
  const date = new Date(point.at * 1000);
  return `${dayLabel(date)}, ${clockHm(date)}`;
};

/// The points of each quota period: a `reset` point starts a new run, so no line joins the
/// level before a reset to the level after it.
function periods(points: readonly Point[]): Point[][] {
  const runs: Point[][] = [];
  for (const point of points) {
    if (point.reset || runs.length === 0) runs.push([point]);
    else runs[runs.length - 1].push(point);
  }
  return runs;
}

const level = (point: Point) => Math.min(100, Math.max(0, point.usedPercent));

/// A period of one reading draws a zero-length line, which the round cap shows as a dot.
function linePath(run: readonly Point[], span: Span): string {
  const at = run.map((point) => {
    const x = share(point.at, span) * BOX_WIDTH;
    return `${x.toFixed(1)} ${(100 - level(point)).toFixed(1)}`;
  });
  return `M${at[0]} L${(at.length === 1 ? at : at.slice(1)).join(" L")}`;
}

/// The same line closed down to the zero level.
function areaPath(run: readonly Point[], span: Span): string {
  const first = share(run[0].at, span) * BOX_WIDTH;
  const last = share(run[run.length - 1].at, span) * BOX_WIDTH;
  return `${linePath(run, span)} L${last.toFixed(1)} 100 L${first.toFixed(1)} 100 Z`;
}

interface Props {
  series: Provider;
  window: StatsView["window"];
  /// Index of the reading under the pointer or the keyboard cursor.
  active: number | null;
  onActive: (index: number | null) => void;
}

function Marks({ series, window, label }: Pick<Props, "series" | "window"> & { label: string }) {
  const span = domain(window);
  return (
    <svg viewBox={`0 0 ${BOX_WIDTH} 100`} preserveAspectRatio="none" role="img" aria-label={label}>
      {periods(series.points).map((run) => (
        <g key={run[0].at}>
          {run.length > 1 ? <path d={areaPath(run, span)} className="st-quota-area" /> : null}
          <path d={linePath(run, span)} className="st-quota-line" />
        </g>
      ))}
    </svg>
  );
}

function Cursor({ point, span }: { point: Point; span: Span }) {
  const left = `${share(point.at, span) * 100}%`;
  return (
    <>
      <span className="st-quota-cursor" style={{ left }} aria-hidden="true" />
      <span
        className="st-quota-dot"
        style={{ left, bottom: `${level(point)}%` }}
        aria-hidden="true"
      />
    </>
  );
}

/// A dashed mark where each quota period starts; the first one says what the marks are.
function Resets({ points, span }: { points: readonly Point[]; span: Span }) {
  const resets = points.filter((point) => point.reset);
  return resets.map((point, index) => {
    const at = share(point.at, span);
    return (
      <span
        key={point.at}
        className="st-quota-reset"
        style={{ left: `${at * 100}%` }}
        aria-hidden="true"
      >
        {index === 0 && (
          <span className="st-quota-reset-label" data-flip={at > FLIP_SHARE || undefined}>
            reset
          </span>
        )}
      </span>
    );
  });
}

/// The tight zone and a line at each labelled level, under the readings.
function Levels() {
  return (
    <>
      <div className="st-quota-zone" style={{ height: `${100 - TIGHT_PERCENT}%` }} />
      {GRID.map((at) => (
        <div key={at} className="st-gridline" data-base={at === 0} style={{ bottom: `${at}%` }}>
          <span className="st-gridline-label">{at}%</span>
        </div>
      ))}
    </>
  );
}

/// The slider over the plot: it reads one reading at a time to the pointer and to the keyboard.
function Reader({ series, span, active, onActive }: Omit<Props, "window"> & { span: Span }) {
  const { points } = series;
  const last = points.length - 1;
  const current = active ?? last;
  const onMove = (event: MouseEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    if (box.width > 0) onActive(nearestIndex(points, (event.clientX - box.left) / box.width, span));
  };
  const onKey = (event: KeyboardEvent<HTMLDivElement>) => {
    const next = sliderKey(event.key, current, last);
    if (next === null) return;
    event.preventDefault();
    onActive(next);
  };
  return (
    <div
      className="st-quota-hit"
      role="slider"
      tabIndex={0}
      aria-label={`${providerName(series.provider)} readings`}
      aria-valuemin={0}
      aria-valuemax={last}
      aria-valuenow={current}
      aria-valuetext={`${readingTime(points[current])}, ${percent(points[current].usedPercent)} used`}
      onMouseMove={onMove}
      onMouseLeave={() => onActive(null)}
      onFocus={() => onActive(current)}
      onBlur={() => onActive(null)}
      onKeyDown={onKey}
    />
  );
}

/// One provider's seven-day quota as a level over the window: the labelled tight zone, level
/// lines, a filled area per quota period and a mark where a period resets.
export function QuotaChart({ series, window, active, onActive }: Props) {
  const { points } = series;
  const span = domain(window);
  const label =
    `${providerName(series.provider)} seven-day quota used over the selected dates: ` +
    `${plural(points.length, "reading")}, ${plural(points.filter((p) => p.reset).length, "reset")}, ` +
    `latest ${percent(series.latest)}`;
  return (
    <div className="st-plot">
      <div className="st-quota-plot">
        <Levels />
        <Resets points={points} span={span} />
        <Marks series={series} window={window} label={label} />
        {/* Over the line, which runs through the zone exactly when the label matters. */}
        <span
          className="st-quota-zone-label"
          style={{ height: `${100 - TIGHT_PERCENT}%` }}
          aria-hidden="true"
        >
          tight, {TIGHT_PERCENT}% and up
        </span>
        {active !== null ? <Cursor point={points[active]} span={span} /> : null}
        <Reader series={series} span={span} active={active} onActive={onActive} />
      </div>
      <div className="st-quota-ticks st-sub" aria-hidden="true">
        {ticks(window).map((tick, index) => (
          <span
            key={tick.at}
            data-minor={index % 2 === 1}
            style={{ left: `${share(tick.at, span) * 100}%` }}
          >
            {tick.label}
          </span>
        ))}
      </div>
    </div>
  );
}
