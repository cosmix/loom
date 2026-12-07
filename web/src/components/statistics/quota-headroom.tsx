import { dayLabel, plural } from "@/lib/statistics/labels";
import type { StatsView } from "@/lib/statistics/view";

import { formatShare } from "./format";
import "./statistics-lower.css";

type Provider = StatsView["quota"][number];
type Point = Provider["points"][number];

const CHART_WIDTH = 1000;
const CHART_HEIGHT = 100;

const providerName = (provider: string) => provider.charAt(0).toUpperCase() + provider.slice(1);
/// `formatShare` takes a fraction; quota readings are percents.
const percent = (value: number | null) => formatShare(value === null ? null : value / 100);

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

/// Seconds since the epoch of the first selected day's start and the last one's end.
function domain(window: StatsView["window"]): [number, number] {
  const end = new Date(window.to);
  end.setDate(end.getDate() + 1);
  return [window.from.getTime() / 1000, end.getTime() / 1000];
}

/// A period of one reading draws a zero-length line, which the round cap shows as a dot.
function linePath(run: readonly Point[], [start, end]: [number, number]): string {
  const span = Math.max(1, end - start);
  const at = run.map((point) => {
    const x = Math.min(1, Math.max(0, (point.at - start) / span)) * CHART_WIDTH;
    const y = CHART_HEIGHT - Math.min(CHART_HEIGHT, Math.max(0, point.usedPercent));
    return `${x.toFixed(1)} ${y.toFixed(1)}`;
  });
  return `M${at[0]} L${(at.length === 1 ? at : at.slice(1)).join(" L")}`;
}

function QuotaChart({ series, window }: { series: Provider; window: StatsView["window"] }) {
  const runs = periods(series.points);
  const resets = series.points.filter((point) => point.reset).length;
  const label =
    `${providerName(series.provider)} seven-day quota used over the selected dates: ` +
    `${plural(series.points.length, "reading")}, ${plural(resets, "reset")}, ` +
    `latest ${percent(series.latest)}`;
  return (
    <div className="st-quota-plot">
      <svg
        viewBox={`0 0 ${CHART_WIDTH} ${CHART_HEIGHT}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={label}
      >
        {runs.map((run) => (
          <path key={run[0].at} d={linePath(run, domain(window))} className="st-quota-line" />
        ))}
      </svg>
      <span className="st-quota-limit" aria-hidden="true">
        100%
      </span>
    </div>
  );
}

function QuotaProvider({ series, window }: { series: Provider; window: StatsView["window"] }) {
  const name = providerName(series.provider);
  return (
    <div className="st-quota">
      <div className="st-quota-head">
        <h4>
          {name} {series.plan !== null && <span className="st-sub">{series.plan}</span>}
        </h4>
        {series.points.length >= 2 && (
          <dl className="st-quota-figures">
            <div>
              <dt>Median peak before reset</dt>
              <dd>{percent(series.medianPeak)}</dd>
            </div>
            <div>
              <dt>Windows at or above 90%</dt>
              <dd>{series.tightWindows}</dd>
            </div>
            <div>
              <dt>Latest reading</dt>
              <dd>{percent(series.latest)}</dd>
            </div>
          </dl>
        )}
      </div>
      {series.points.length >= 2 ? (
        <QuotaChart series={series} window={window} />
      ) : (
        <p className="st-empty-line">Fewer than two {name} readings in the selected dates.</p>
      )}
    </div>
  );
}

export function QuotaHeadroom({ view }: { view: StatsView }) {
  return (
    <section className="st-card" aria-labelledby="st-quota-title">
      <h3 id="st-quota-title" className="st-title">
        Subscription headroom
      </h3>
      <p className="st-sub">
        Seven-day quota used. A level, not a flow, so it follows the selected dates and ignores the
        weekday, hour and project selection.
      </p>
      {view.quota.length === 0 ? (
        <p className="st-empty-line">No quota readings in the selected dates.</p>
      ) : (
        <>
          {view.quota.map((series) => (
            <QuotaProvider key={series.provider} series={series} window={view.window} />
          ))}
          <div className="st-quota-axis st-sub">
            <span>{dayLabel(view.window.from)}</span>
            <span>{dayLabel(view.window.to)}</span>
          </div>
        </>
      )}
    </section>
  );
}
