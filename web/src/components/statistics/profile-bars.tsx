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

/// The run from `from` to `to` as a parameter list: `[]` when it covers every index.
function run(from: number, to: number, size: number): number[] {
  if (from === 0 && to === size - 1) return [];
  return Array.from({ length: to - from + 1 }, (_, offset) => from + offset);
}

/// One toggle button per weekday or hour, with a slider over the same indexes.
export function ProfileBars(props: ProfileBarsProps) {
  const { bars, steps, ticks, format, figures, list, onList } = props;
  const size = bars.length;
  const max = bars.reduce((top, bar) => Math.max(top, bar.value), 0);
  const first = bars.findIndex((bar) => bar.selected);
  const last = bars.findLastIndex((bar) => bar.selected);
  return (
    <div className="st-sel-view">
      <span className="eyebrow">{props.heading}</span>
      <div className="st-prof" role="group" aria-label={props.name}>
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
        from={Math.max(0, first)}
        to={last < 0 ? size - 1 : last}
        label={props.label}
        onChange={(from, to) => onList(run(from, to, size))}
      />
    </div>
  );
}
