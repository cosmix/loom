import { formatSpan } from "@/components/plan-overview/plan-math";
import {
  DateBrush,
  dateSpan,
  datesOf,
  DayBars,
  type Dates,
  type SelectionProps,
} from "@/components/statistics/date-strip";
import { formatShare, measureText, selectionText } from "@/components/statistics/format";
import { dayOf } from "@/lib/statistics/days";
import { plural, spanText } from "@/lib/statistics/labels";
import type { StatsView } from "@/lib/statistics/view";

import "./statistics-selection.css";

type Series = StatsView["series"][number];
type Format = (value: number) => string;

/// Plot height of one measure, in pixels.
const ROW_HEIGHT = 58;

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
        <span className="st-sub">in the dates, daily peak {figure(key, measure, max)}</span>
      </div>
      <div className="st-mplot">
        <DayBars
          dates={dates}
          values={values}
          max={max}
          name={`${label} per day`}
          height={ROW_HEIGHT}
          title={(index) =>
            `${dates.texts.text[index]}: ${figure(key, measure, values[index] ?? 0)}`
          }
        />
        <span className="st-mband" style={dateSpan(dates)} aria-hidden="true" />
      </div>
    </div>
  );
}

/// One row per measure over the page's date axis, under one date slider whose band runs
/// through every row.
export function MetricStrip(props: SelectionProps) {
  const { view } = props;
  const dates = datesOf(props);
  const start = dates.texts.tag[0] ?? "";
  const measure = measureText(view);
  const total = selectionText(view);
  const { from, to, days } = view.window;
  return (
    <section className="st-card">
      <h3 className="st-title">Five measures over the same dates</h3>
      <p className="st-sub">
        One bar per day from {start} to today, under the current weekday, hour and project
        selection. Drag a grip or the band to set the dates for the whole page.
      </p>
      <div className="st-mrows">
        <div className="st-mrow st-mdates">
          <div className="st-mhead">
            <span className="eyebrow">Dates</span>
            <span className="st-mname">{spanText({ from: dayOf(from), to: dayOf(to) })}</span>
            <span className="st-sub">{plural(days, "day")}</span>
          </div>
          <DateBrush dates={dates} label="day of the measures" pinned className="st-brush-track" />
        </div>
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
