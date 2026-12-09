import { useRef, useState, type CSSProperties, type KeyboardEvent } from "react";

import type { SelectionProps } from "@/components/statistics/date-strip";
import { cursorTarget } from "@/components/statistics/chart-cursor";
import { formatShare, measureText } from "@/components/statistics/format";
import {
  BrushedHead,
  RangeSlider,
  useHoverSlot,
  type EndTexts,
} from "@/components/statistics/range-slider";
import { hourName, hourRuns, WEEKDAY_NAMES, weekdayRuns } from "@/lib/statistics/labels";
import { toggleIndex } from "@/lib/statistics/params";

import "./statistics-brush.css";

type Bar = { value: number; selected: boolean };

/// What does not change about a circular axis of bars: its names and its copy.
export interface ProfileAxis {
  /// The view's heading: "Weekdays".
  heading: string;
  /// What one index is, for the handle names: "weekday".
  label: string;
  /// The full text of each index: a weekday name or an hour.
  steps: readonly string[];
  first: EndTexts;
  last: EndTexts;
  /// The action that selects every index again: "All week".
  all: string;
  /// The readout's word before a narrowed selection: "on" Mon–Fri, "in" 09:00–18:00.
  preposition: string;
}

interface ProfileBarsProps {
  axis: ProfileAxis;
  /// The accessible name of the group of bars.
  name: string;
  bars: readonly Bar[];
  /// The text under each bar, empty where the axis is not labelled.
  ticks: readonly string[];
  /// The selection in words: "Mon–Fri", "all day".
  value: string;
  /// Plot height in pixels.
  height: number;
  format: (value: number) => string;
  /// The measure as the readout names it ("fresh tokens"). Left out, there is no readout.
  measure?: string;
  /// The "empty means all" list the bars toggle.
  list: readonly number[];
  onList: (next: number[]) => void;
}

/// The run from `from` to `to` as an ascending parameter list: `[]` when it covers every index.
/// With `from` past `to` the run turns through the end of the axis: 21 to 3 over 24 hours holds
/// 21, 22, 23, 0, 1, 2 and 3.
function run(from: number, to: number, size: number): number[] {
  const length = ((to - from + size) % size) + 1;
  if (length === size) return [];
  const members = Array.from({ length }, (_, offset) => (from + offset) % size);
  return members.sort((a, b) => a - b);
}

/// Where the handles sit: on the ends of a selection that is one run turning through the end of
/// the axis (21 and 3 for 21:00 to 04:00), else on its first and last selected index.
function handles(bars: readonly Bar[]): { from: number; to: number } {
  const size = bars.length;
  const on = (index: number) => bars[(index + size) % size].selected;
  const starts = bars.flatMap((_, index) => (on(index) && !on(index - 1) ? [index] : []));
  if (starts.length === 1 && on(0) && on(size - 1) && !bars.every((bar) => bar.selected)) {
    return { from: starts[0], to: bars.findIndex((_, index) => on(index) && !on(index + 1)) };
  }
  const first = bars.findIndex((bar) => bar.selected);
  const last = bars.findLastIndex((bar) => bar.selected);
  return { from: Math.max(0, first), to: last < 0 ? size - 1 : last };
}

/// "4.2M fresh tokens on Mon–Fri, 89%": the selected bars' total and their share of all of them.
function Readout({ axis, bars, value, format, measure }: ProfileBarsProps) {
  const total = bars.reduce((sum, bar) => sum + bar.value, 0);
  const chosen = bars.reduce((sum, bar) => sum + (bar.selected ? bar.value : 0), 0);
  const narrowed = bars.some((bar) => !bar.selected);
  const where = narrowed ? `${axis.preposition} ${value}` : value;
  const share = narrowed && total > 0 ? `, ${formatShare(chosen / total)}` : "";
  return (
    <p className="st-brushed-read">
      <strong>{format(chosen)}</strong>{" "}
      <span className="st-sub">
        {measure} {where}
        {share}
      </span>
    </p>
  );
}

interface BarsProps extends ProfileBarsProps {
  /// The bar under the pointer or the focus.
  active: number | null;
  onActive: (index: number | null) => void;
  text: (index: number) => string;
}

/// A roving tabindex over `bars`: one tab stop for the group, on the bar last focused (before
/// any focus, the first selected one). The arrows, Home and End move the focus between bars.
function useRovingBars(bars: readonly Bar[]) {
  const buttons = useRef<(HTMLButtonElement | null)[]>([]);
  const [focused, setFocused] = useState<number | null>(null);
  const first = bars.findIndex((bar) => bar.selected);
  return {
    stop: focused ?? Math.max(0, first),
    setFocused,
    ref: (index: number) => (node: HTMLButtonElement | null) => {
      buttons.current[index] = node;
    },
    onKeyDown: (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
      const next = cursorTarget(event.key, index, bars.length);
      if (next === null) return;
      event.preventDefault();
      buttons.current[next]?.focus();
    },
  };
}

/// One toggle button per index, as tall as the plot, so a click anywhere in a column counts. The
/// group is one tab stop (`useRovingBars`); Enter and Space toggle the focused bar as on any
/// button.
function Bars({ axis, bars, list, onList, active, onActive, text, ...props }: BarsProps) {
  const size = bars.length;
  const max = bars.reduce((top, bar) => Math.max(top, bar.value), 0);
  const frame = { height: `${props.height}px`, "--st-gutter": size > 12 ? "1px" : "2px" };
  const roving = useRovingBars(bars);
  return (
    <div className="st-prof" role="group" aria-label={props.name} style={frame as CSSProperties}>
      {bars.map((bar, index) => (
        <button
          key={axis.steps[index]}
          ref={roving.ref(index)}
          type="button"
          className="st-pb"
          tabIndex={index === roving.stop ? 0 : -1}
          aria-pressed={bar.selected}
          aria-label={text(index)}
          data-active={active === index || undefined}
          onFocus={() => {
            roving.setFocused(index);
            onActive(index);
          }}
          onBlur={() => onActive(null)}
          onKeyDown={(event) => roving.onKeyDown(event, index)}
          onClick={() => onList(toggleIndex(list, index, size))}
        >
          <span
            className="st-pf"
            style={{ height: bar.value > 0 ? `max(2px, ${(bar.value / max) * 100}%)` : 0 }}
          />
        </button>
      ))}
    </div>
  );
}

/// Bars over a circular axis (the days of a week, the hours of a day) with the selection drawn
/// on them: click a bar to toggle it, drag a grip or the band to move the run. The heading
/// carries the selection, or the bar under the pointer or the focus.
export function ProfileBars(props: ProfileBarsProps) {
  const { axis, bars, format, list, onList } = props;
  const size = bars.length;
  const chart = useRef<HTMLDivElement>(null);
  const { active, setActive, hover } = useHoverSlot(size);
  const { from, to } = handles(bars);
  const figure = (index: number) => format(bars[index].value);
  const text = (index: number) => `${axis.steps[index]}: ${figure(index)}`;
  // The heading has room for the short name of a slot; its button carries the full one.
  const value = active === null ? props.value : `${axis.first.tag[active]}: ${figure(active)}`;
  const clear = () => {
    onList([]);
    // The action leaves with the selection it clears: the focus goes on to the first handle.
    chart.current?.querySelector("input")?.focus();
  };
  return (
    <div className="st-brushed">
      <BrushedHead label={axis.heading} value={value}>
        {bars.some((bar) => !bar.selected) && (
          <button type="button" className="st-btn st-brushed-clear" onClick={clear}>
            {axis.all}
          </button>
        )}
      </BrushedHead>
      <div className="st-brushed-chart" ref={chart} {...hover}>
        <RangeSlider
          first={axis.first}
          last={axis.last}
          from={from}
          to={to}
          label={axis.label}
          wrap
          onChange={(first, last) => onList(run(first, last, size))}
          onPick={(index) => onList(toggleIndex(list, index, size))}
        />
        <Bars {...props} active={active} onActive={setActive} text={text} />
      </div>
      <div className="st-ticks" aria-hidden="true">
        {props.ticks.map((tick, index) => (
          <span key={axis.steps[index]}>{tick}</span>
        ))}
      </div>
      {props.measure !== undefined && <Readout {...props} />}
    </div>
  );
}

const LONG_WEEKDAYS = [
  "Monday",
  "Tuesday",
  "Wednesday",
  "Thursday",
  "Friday",
  "Saturday",
  "Sunday",
];
const WEEKDAY_TEXTS: EndTexts = { text: LONG_WEEKDAYS, tag: WEEKDAY_NAMES };
const WEEKDAY_AXIS: ProfileAxis = {
  heading: "Weekdays",
  label: "weekday",
  steps: LONG_WEEKDAYS,
  first: WEEKDAY_TEXTS,
  last: WEEKDAY_TEXTS,
  all: "All week",
  preposition: "on",
};

/// A handle of the hours stands on an edge of its hour: the first on its start, the last on
/// its end, so 09:00 and 18:00 hold the hours from 09:00 up to 18:00.
const HOUR_NAMES = Array.from({ length: 24 }, (_, hour) => hourName(hour));
const HOUR_ENDS = HOUR_NAMES.map((_, hour) => hourName(hour + 1));
const HOUR_AXIS: ProfileAxis = {
  heading: "Hours",
  label: "hour",
  steps: HOUR_NAMES,
  first: { text: HOUR_NAMES.map((name) => `from ${name}`), tag: HOUR_NAMES },
  last: { text: HOUR_ENDS.map((name) => `until ${name}`), tag: HOUR_ENDS },
  all: "All day",
  preposition: "in",
};

export interface TimeBarsProps extends SelectionProps {
  /// Plot height in pixels; 72 by default.
  height?: number;
  /// Print the selection's total and share under the chart.
  readout?: boolean;
}

const WEEKDAY_LETTERS = WEEKDAY_NAMES.map((name) => name.slice(0, 1));

/// The seven weekday bars in the current measure, with the weekday selection drawn on them.
/// `ticks` picks the axis labels: "Mon" by default, "M" for a plot under about 190px wide.
export function WeekdayBars(props: TimeBarsProps & { ticks?: "names" | "letters" }) {
  const { view, params, onParams, height = 72, readout, ticks = "names" } = props;
  const measure = view.unitLabel.toLowerCase();
  const flags = view.selection.weekdays;
  return (
    <ProfileBars
      axis={WEEKDAY_AXIS}
      name={`Weekdays by ${measure}`}
      bars={view.byWeekday}
      ticks={ticks === "names" ? WEEKDAY_NAMES : WEEKDAY_LETTERS}
      value={flags.every(Boolean) ? "all week" : weekdayRuns(flags)}
      height={height}
      format={measureText(view)}
      measure={readout ? measure : undefined}
      list={params.weekdays}
      onList={(weekdays) => onParams({ ...params, weekdays })}
    />
  );
}

/// The 24 hour bars in the current measure, with the hour selection drawn on them. `tickEvery`
/// is the number of hours between two labels of the axis.
export function HourBars(props: TimeBarsProps & { tickEvery?: number }) {
  const { view, params, onParams, height = 72, readout, tickEvery = 6 } = props;
  const measure = view.unitLabel.toLowerCase();
  const flags = view.selection.hours;
  return (
    <ProfileBars
      axis={HOUR_AXIS}
      name={`Hours of the day by ${measure}`}
      bars={view.byHour}
      ticks={HOUR_NAMES.map((name, hour) => (hour % tickEvery === 0 ? name.slice(0, 2) : ""))}
      value={flags.every(Boolean) ? "all day" : hourRuns(flags)}
      height={height}
      format={measureText(view)}
      measure={readout ? measure : undefined}
      list={params.hours}
      onList={(hours) => onParams({ ...params, hours })}
    />
  );
}
