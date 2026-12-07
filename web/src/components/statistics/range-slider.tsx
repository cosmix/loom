import { useRef, type KeyboardEvent, type PointerEvent } from "react";

export interface RangeSliderProps {
  /// The text of each position, read out as the handle's value.
  steps: readonly string[];
  from: number;
  to: number;
  /// What a position is, completing "First <label>" and "Last <label>".
  label: string;
  onChange: (from: number, to: number) => void;
}

interface Drag {
  pointerId: number;
  x: number;
  width: number;
  from: number;
  to: number;
  sent: number;
}

/// Both ends moved by `by` steps, stopping at either end of the track with the length kept.
function shiftBy(from: number, to: number, by: number, last: number): number {
  return Math.max(-from, Math.min(last - to, by));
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
        drag.current = { pointerId, x, width, from: props.from, to: props.to, sent: 0 };
      },
      onPointerMove(event: PointerEvent<HTMLButtonElement>) {
        const held = drag.current;
        if (!held || held.pointerId !== event.pointerId) return;
        const steps = Math.round(((event.clientX - held.x) / held.width) * last);
        const by = shiftBy(held.from, held.to, steps, last);
        if (by === held.sent) return;
        held.sent = by;
        props.onChange(held.from + by, held.to + by);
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
  const { steps, from, to, label, onChange } = props;
  const last = Math.max(0, steps.length - 1);
  const { track, grip } = useSpanDrag(props, last);
  const percent = (index: number) => (last === 0 ? 0 : (index / last) * 100);
  const report = (nextFrom: number, nextTo: number) => {
    if (nextFrom !== from || nextTo !== to) onChange(nextFrom, nextTo);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "PageUp" && event.key !== "PageDown") return;
    event.preventDefault();
    const by = shiftBy(from, to, event.key === "PageUp" ? 1 : -1, last);
    report(from + by, to + by);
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
  return (
    <div className="st-rs" ref={track}>
      <button
        type="button"
        className="st-rsf"
        tabIndex={-1}
        aria-hidden="true"
        title="Drag to move the whole range"
        style={{ left: `${percent(from)}%`, width: `${percent(to) - percent(from)}%` }}
        {...grip}
      />
      {handle("First", from, (next) => report(Math.min(next, to), to), firstOnTop)}
      {handle("Last", to, (next) => report(from, Math.max(next, from)), false)}
    </div>
  );
}
