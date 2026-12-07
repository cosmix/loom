import { formatSpan } from "@/components/plan-overview/plan-math";
import { keyLabel, windowText } from "@/components/statistics/calendar-days";
import { formatShare, measureText, selectionText } from "@/components/statistics/format";
import { WEEKDAY_NAMES } from "@/lib/statistics/labels";
import { RangeSlider } from "@/components/statistics/range-slider";
import { dayKey, type StatsParams } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

import "./statistics-selection.css";

type Series = StatsView["series"][number];

interface MetricStripProps {
  view: StatsView;
  params: StatsParams;
  onParams: (next: StatsParams) => void;
}

/// The calendar positions the window covers, and the parameters a move to two positions gives.
interface Dates {
  days: StatsView["calendar"]["days"];
  steps: string[];
  from: number;
  to: number;
  pick: (from: number, to: number) => void;
}

function useDates({ view, params, onParams }: MetricStripProps): Dates {
  const { days } = view.calendar;
  const first = days.findIndex((day) => day.inWindow);
  const from = Math.max(0, first);
  const to = Math.max(
    0,
    days.findLastIndex((day) => day.inWindow),
  );
  // An end that did not move keeps the window's own day, which may be older than the calendar.
  const pick = (nextFrom: number, nextTo: number) =>
    onParams({
      ...params,
      from: first >= 0 && nextFrom === from ? dayKey(view.window.from) : days[nextFrom].date,
      to: first >= 0 && nextTo === to ? dayKey(view.window.to) : days[nextTo].date,
    });
  const steps = days.map((day) => `${WEEKDAY_NAMES[day.weekday]} ${keyLabel(day.date)}`);
  return { days, steps, from, to, pick };
}

type Format = (value: number) => string;

function figure(key: Series["key"], measure: Format, value: number): string {
  if (key === "value") return measure(value);
  if (key === "agent") return formatSpan(value);
  if (key === "plans") return String(Math.round(value));
  return formatShare(value);
}

interface MetricRowProps {
  series: Series;
  /// The measure of one day, and of the whole selection.
  measure: Format;
  total: Format;
  dates: Dates;
}

function MetricRow({ series, measure, total, dates }: MetricRowProps) {
  const { key, label, values, max, selected } = series;
  return (
    <div className="st-mrow">
      <div className="st-mhead">
        <span className="st-mname">{label}</span>
        <span className="st-mfig">{figure(key, total, selected)}</span>
        <span className="st-sub">in the dates · daily peak {figure(key, measure, max)}</span>
      </div>
      <div className="st-mplot">
        <div className="st-mbars" role="img" aria-label={`${label} per day`}>
          {dates.days.map((day, index) => (
            <span
              key={day.date}
              className={day.inWindow ? "st-mb" : "st-mb st-mb-out"}
              style={{ height: `${max > 0 ? ((values[index] ?? 0) / max) * 100 : 0}%` }}
              title={`${dates.steps[index]} · ${figure(key, measure, values[index] ?? 0)}`}
            />
          ))}
        </div>
        <RangeSlider
          steps={dates.steps}
          from={dates.from}
          to={dates.to}
          label={`day, on ${label.toLowerCase()}`}
          onChange={dates.pick}
        />
      </div>
    </div>
  );
}

/// One row per metric, each a way to narrow the same date window.
export function MetricStrip(props: MetricStripProps) {
  const { view } = props;
  const dates = useDates(props);
  const start = dates.days.length > 0 ? keyLabel(dates.days[0].date) : "";
  const measure = measureText(view);
  const total = selectionText(view);
  return (
    <section className="st-card">
      <div className="st-split">
        <div>
          <h3 className="st-title">Narrow the dates on any metric</h3>
          <p className="st-sub">
            One row per metric, one bar per day from {start} to today, under the current weekday,
            hour and project selection. Drag either handle under any row: every row and the whole
            page follow.
          </p>
        </div>
        <p className="st-sel-now">{windowText(view.window)}</p>
      </div>
      <div className="st-mrows">
        {view.series.map((series) => (
          <MetricRow
            key={series.key}
            series={series}
            measure={measure}
            total={total}
            dates={dates}
          />
        ))}
        <div className="st-mrow st-maxis" aria-hidden="true">
          <span />
          <span className="st-ends">
            <span>{start}</span>
            <span>today</span>
          </span>
        </div>
      </div>
    </section>
  );
}
