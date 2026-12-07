import { useState } from "react";

import { RangeSlider } from "@/components/statistics/range-slider";
import { toggleIndex } from "@/lib/statistics/params";

interface ProfileBarsProps {
  heading: string;
  /// The accessible name of the group of bars.
  name: string;
  bars: readonly { value: number; selected: boolean }[];
  /// The full text of each index: a weekday name or an hour.
  steps: readonly string[];
  /// The text under each bar, empty where the axis is not labelled.
  ticks: readonly string[];
  /// What one index is, for the slider's handle names.
  label: string;
  format: (value: number) => string;
  /// Print each bar's figure above it; 24 bars leave no room.
  figures: boolean;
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
function handles(bars: readonly { selected: boolean }[]): { from: number; to: number } {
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

/// One toggle button per weekday or hour, with a slider over the same indexes.
export function ProfileBars(props: ProfileBarsProps) {
  const { bars, steps, ticks, format, figures, list, onList } = props;
  const size = bars.length;
  const max = bars.reduce((top, bar) => Math.max(top, bar.value), 0);
  const [active, setActive] = useState<number | null>(null);
  const { from, to } = handles(bars);
  return (
    <div className="st-sel-view">
      <span className="eyebrow">{props.heading}</span>
      <div
        className="st-prof"
        role="group"
        aria-label={props.name}
        onMouseLeave={() => setActive(null)}
      >
        {bars.map((bar, index) => {
          const text = `${steps[index]}: ${format(bar.value)}`;
          return (
            <button
              key={steps[index]}
              type="button"
              className={bar.selected ? "st-pb" : "st-pb st-pb-off"}
              aria-pressed={bar.selected}
              aria-label={text}
              title={text}
              onMouseEnter={() => setActive(index)}
              onFocus={() => setActive(index)}
              onBlur={() => setActive(null)}
              onClick={() => onList(toggleIndex(list, index, size))}
            >
              {figures && <span className="st-pv">{format(bar.value)}</span>}
              <span
                className="st-pf"
                style={{ height: `${max > 0 ? (bar.value / max) * 100 : 0}%` }}
              />
              <span className="st-pl">{ticks[index]}</span>
            </button>
          );
        })}
      </div>
      <RangeSlider
        steps={steps}
        from={from}
        to={to}
        label={props.label}
        wrap
        onChange={(first, last) => onList(run(first, last, size))}
      />
      <div className="st-readout st-readout-bars">
        <span className="st-readout-total">
          {active === null ? "" : format(bars[active].value)}
        </span>
        <span className="st-sub">{active === null ? "Hover or focus a bar" : steps[active]}</span>
      </div>
    </div>
  );
}
