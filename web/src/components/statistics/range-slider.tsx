import { useRef, type KeyboardEvent, type PointerEvent } from "react";

export interface RangeSliderProps {
  /// The text of each position, read out as the handle's value.
  steps: readonly string[];
  from: number;
  to: number;
  /// What a position is, completing "First <label>" and "Last <label>".
  label: string;
  onChange: (from: number, to: number) => void;
  /// The track is a circle (the hours of a day, the days of a week): the first handle may pass
  /// the last, and the range then runs through the end of the track back to its start.
  wrap?: boolean;
}

interface Drag {
  pointerId: number;
  x: number;
  width: number;
  from: number;
  to: number;
  sent: readonly [number, number];
}

/// Both ends moved by `by` steps. A wrapped range of a circular track turns through the ends;
/// any other stops at either end of the track with its length kept.
function shiftBy(
  props: RangeSliderProps,
  range: { from: number; to: number },
  by: number,
): [number, number] {
  const { from, to } = range;
  const size = props.steps.length;
  if (props.wrap && from > to) {
    const turn = (index: number) => (((index + by) % size) + size) % size;
    return [turn(from), turn(to)];
  }
  const clamped = Math.max(-from, Math.min(size - 1 - to, by));
  return [from + clamped, to + clamped];
}

/// Dragging the filled span: pointer capture keeps the moves coming to the grip.
function useSpanDrag(props: RangeSliderProps, last: number) {
  const track = useRef<HTMLDivElement>(null);
  const drag = useRef<Drag | null>(null);
  const end = () => {
    drag.current = null;
  };
  return {
    track,
    grip: {
      onPointerDown(event: PointerEvent<HTMLButtonElement>) {
        const width = track.current?.getBoundingClientRect().width ?? 0;
        if (event.button !== 0 || width <= 0) return;
        event.preventDefault();
        event.currentTarget.setPointerCapture?.(event.pointerId);
        const { pointerId, clientX: x } = event;
        const { from, to } = props;
        drag.current = { pointerId, x, width, from, to, sent: [from, to] };
      },
      onPointerMove(event: PointerEvent<HTMLButtonElement>) {
        const held = drag.current;
        if (!held || held.pointerId !== event.pointerId) return;
        const steps = Math.round(((event.clientX - held.x) / held.width) * last);
        const next = shiftBy(props, held, steps);
        if (next[0] === held.sent[0] && next[1] === held.sent[1]) return;
        held.sent = next;
        props.onChange(next[0], next[1]);
      },
      onPointerUp: end,
      onPointerCancel: end,
      onLostPointerCapture: end,
    },
  };
}

/// Two native range inputs over one track, with a draggable span between their thumbs. Page Up and
/// Page Down on either handle move both ends, as a drag of the span does.
export function RangeSlider(props: RangeSliderProps) {
  const { steps, from, to, label, onChange, wrap = false } = props;
  const last = Math.max(0, steps.length - 1);
  const { track, grip } = useSpanDrag(props, last);
  const percent = (index: number) => (last === 0 ? 0 : (index / last) * 100);
  const report = (nextFrom: number, nextTo: number) => {
    if (nextFrom !== from || nextTo !== to) onChange(nextFrom, nextTo);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "PageUp" && event.key !== "PageDown") return;
    event.preventDefault();
    const next = shiftBy(props, { from, to }, event.key === "PageUp" ? 1 : -1);
    report(next[0], next[1]);
  };
  const handle = (name: string, value: number, move: (next: number) => void, top: boolean) => (
    <input
      type="range"
      className={top ? "st-rsl st-rsl-top" : "st-rsl"}
      min={0}
      max={last}
      step={1}
      value={value}
      aria-label={`${name} ${label}`}
      aria-valuetext={steps[value] ?? ""}
      onChange={(event) => move(Number(event.target.value))}
      onKeyDown={onKeyDown}
    />
  );
  // Two thumbs on one position: the one with room to move has to be the one the pointer reaches.
  const firstOnTop = from === to && from * 2 > last;
  // A wrapped range fills both ends of the track, each part a grip for the whole range. The
  // parts are keyed by place, so the grip under the pointer survives the range moving.
  const parts =
    wrap && from > to
      ? [
          [0, to],
          [from, last],
        ]
      : [[from, to]];
  return (
    <div className="st-rs" ref={track}>
      {parts.map(([start, end], part) => (
        <button
          key={part}
          type="button"
          className="st-rsf"
          tabIndex={-1}
          aria-hidden="true"
          title="Drag to move the whole range"
          style={{ left: `${percent(start)}%`, width: `${percent(end) - percent(start)}%` }}
          {...grip}
        />
      ))}
      {handle("First", from, (next) => report(wrap ? next : Math.min(next, to), to), firstOnTop)}
      {handle("Last", to, (next) => report(from, wrap ? next : Math.max(next, from)), false)}
    </div>
  );
}
