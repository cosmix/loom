import { measureText } from "@/components/statistics/format";
import {
  BrushedHead,
  RangeSlider,
  useHoverSlot,
  type EndTexts,
} from "@/components/statistics/range-slider";
import { dayOf } from "@/lib/statistics/days";
import { dayLabel, keyLabel, plural, spanText, WEEKDAY_NAMES } from "@/lib/statistics/labels";
import { dayKey, type StatsParams } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

import "./statistics-brush.css";

/// What every control of the selection takes: the view, and the parameters it writes.
export interface SelectionProps {
  view: StatsView;
  params: StatsParams;
  onParams: (next: StatsParams) => void;
}

/// The page's date axis (one position per calendar day), the positions the window covers, and
/// the parameters a move to two positions gives.
export interface Dates {
  days: StatsView["calendar"]["days"];
  /// "Thu 5 Nov" to a screen reader, "5 Nov" on a tag.
  texts: EndTexts;
  from: number;
  to: number;
  /// The first day the archive holds activity on; every day when it holds none.
  archiveFrom: number;
  pick: (from: number, to: number) => void;
}

/// What the axis is for a view: all of `Dates` but the way back to the parameters, and where the
/// window starts in the calendar (-1 when none of its days is on the axis).
interface Axis extends Omit<Dates, "pick"> {
  first: number;
}

/// The strip in the panel, the measures and the line each read the axis of the same view: it is
/// worked out once per view, which a control change replaces.
const axes = new WeakMap<StatsView, Axis>();

function axisOf(view: StatsView): Axis {
  const known = axes.get(view);
  if (known) return known;
  const { days } = view.calendar;
  const first = days.findIndex((day) => day.inWindow);
  const to = Math.max(
    0,
    days.findLastIndex((day) => day.inWindow),
  );
  const tag = days.map((day) => keyLabel(day.date));
  const text = days.map((day, index) => `${WEEKDAY_NAMES[day.weekday]} ${tag[index]}`);
  const { firstActive } = view.coverage;
  const oldest = firstActive === null ? null : dayKey(firstActive);
  const active = oldest === null ? -1 : days.findIndex((day) => day.date >= oldest);
  const axis = {
    days,
    texts: { text, tag },
    from: Math.max(0, first),
    to,
    archiveFrom: active < 0 ? days.length : active,
    first,
  };
  axes.set(view, axis);
  return axis;
}

export function datesOf({ view, params, onParams }: SelectionProps): Dates {
  const { first, ...axis } = axisOf(view);
  // An end that did not move keeps the window's own day, which may be older than the calendar.
  const pick = (nextFrom: number, nextTo: number) =>
    onParams({
      ...params,
      from:
        first >= 0 && nextFrom === axis.from ? dayKey(view.window.from) : axis.days[nextFrom].date,
      to: first >= 0 && nextTo === axis.to ? dayKey(view.window.to) : axis.days[nextTo].date,
    });
  return { ...axis, pick };
}

/// The slot of the date axis as a percent box, for a mark drawn over a chart on it.
export function dateSpan(dates: Dates): { left: string; right: string } {
  const size = Math.max(1, dates.days.length);
  return {
    left: `${(dates.from / size) * 100}%`,
    right: `${100 - ((dates.to + 1) / size) * 100}%`,
  };
}

/// Past this many days the bars touch; past the first limit they keep a gutter on one side only.
const SPARSE_DAYS = 70;
const MID_DAYS = 200;

interface DayBarsProps {
  dates: Dates;
  /// One value per day of the axis, and the largest of them.
  values: readonly number[];
  max: number;
  /// The accessible name of the chart.
  name: string;
  /// Plot height in pixels.
  height: number;
  /// The hover text of one day; left out, the bars carry none.
  title?: (index: number) => string;
}

/// One bar per day of the date axis. A day outside the dates is dimmed, a day without a value
/// draws nothing, and the days before the archive are a flat rule.
export function DayBars({ dates, values, max, name, height, title }: DayBarsProps) {
  const { days, archiveFrom } = dates;
  const density = days.length <= SPARSE_DAYS ? "sparse" : days.length <= MID_DAYS ? "mid" : "dense";
  return (
    <div
      className="st-dayplot"
      role="img"
      aria-label={name}
      data-density={density}
      style={{ height: `${height}px` }}
    >
      {days.map((day, index) => {
        const value = values[index] ?? 0;
        const tall = max > 0 && value > 0 ? `max(2px, ${(value / max) * 100}%)` : "0";
        return (
          <span
            key={day.date}
            className="st-day"
            data-out={!day.inWindow || undefined}
            data-void={index < archiveFrom || undefined}
            style={index < archiveFrom ? undefined : { height: tall }}
            title={title?.(index)}
          />
        );
      })}
    </div>
  );
}

/// "no archive before 23 Nov" when the date axis starts before the archive does.
function archiveNote(view: StatsView, dates: Dates): string | null {
  if (dates.archiveFrom === 0 || dates.days.length === 0) return null;
  const { firstActive } = view.coverage;
  return firstActive === null ? "no archive yet" : `no archive before ${dayLabel(firstActive)}`;
}

/// The daily activity strip: one bar per day of the date axis in the current measure, with the
/// band and two grips that set the dates. Its heading carries the dates, or the day under the
/// pointer. Where the archive starts is written on the axis line, under the flat rule it
/// explains: a label over the rule itself is cut when the rule is shorter than the label.
export function DateStrip(props: SelectionProps & { height?: number }) {
  const { view, height = 72 } = props;
  const dates = datesOf(props);
  const { days, texts } = dates;
  const format = measureText(view);
  const { active, hover } = useHoverSlot(days.length);
  const { from, to } = view.window;
  const span = `${spanText({ from: dayOf(from), to: dayOf(to) })}, ${plural(view.window.days, "day")}`;
  const hovered = active === null ? undefined : days[active];
  const value = hovered ? `${texts.text[active ?? 0]}: ${format(hovered.value)}` : span;
  const start = texts.tag[0] ?? "";
  const note = archiveNote(view, dates);
  return (
    <div className="st-brushed">
      <BrushedHead label="Dates" value={value} />
      <div className="st-brushed-chart" {...hover}>
        <RangeSlider
          first={texts}
          last={texts}
          from={dates.from}
          to={dates.to}
          label="day"
          className="st-brush-dates"
          onChange={dates.pick}
        />
        <DayBars
          dates={dates}
          values={days.map((day) => day.value)}
          max={view.calendar.max}
          name={`${view.unitLabel} per day from ${start} to today${note ? `, ${note}` : ""}`}
          height={height}
        />
      </div>
      <div className="st-ticks st-ticks-ends" aria-hidden="true">
        <span>{note === null ? start : `${start}, ${note}`}</span>
        <span>today</span>
      </div>
    </div>
  );
}
