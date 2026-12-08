import {
  useRef,
  useState,
  type ChangeEvent,
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
} from "react";

import "./statistics-brush.css";

/// What a handle says at each position: `text` to a screen reader, `tag` over its grip.
export interface EndTexts {
  text: readonly string[];
  tag: readonly string[];
}

export interface RangeSliderProps {
  first: EndTexts;
  last: EndTexts;
  from: number;
  to: number;
  /// What a position is, completing "First <label>" and "Last <label>".
  label: string;
  onChange: (from: number, to: number) => void;
  /// The positions are a circle (the hours of a day, the days of a week): the first handle may
  /// pass the last, and the range then runs through the end of the axis back to its start.
  wrap?: boolean;
  /// A click on the band that moved nothing, with the position under the pointer.
  onPick?: (index: number) => void;
  /// Both tags stay in view. Without it they show on keyboard focus and during a drag.
  pinned?: boolean;
  className?: string;
}

type End = "first" | "last";
type Grab = End | "band";

interface Range {
  from: number;
  to: number;
}

interface Held {
  pointerId: number;
  grab: Grab;
  /// Where the pointer went down, and where the axis sat then.
  x: number;
  left: number;
  width: number;
  /// The pointer's distance from the centre of the grip it took.
  offset: number;
  range: Range;
  sent: Range;
  moved: boolean;
}

/// A pointer that travels no further than this has clicked.
const CLICK_SLOP = 3;
/// How far a grip's hit area reaches to either side of its centre.
const GRIP_REACH = 22;
const GRIP_HALF = 7;
/// The steps Page Up and Page Down move both ends by.
const PAGE_KEYS: Record<string, number | undefined> = { PageUp: 1, PageDown: -1 };

const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value));

/// The position a slider's key moves `value` to: arrows step, Home and End jump. Null for any
/// other key.
export function sliderKey(key: string, value: number, last: number): number | null {
  if (key === "ArrowLeft" || key === "ArrowDown") return Math.max(0, value - 1);
  if (key === "ArrowRight" || key === "ArrowUp") return Math.min(last, value + 1);
  if (key === "Home") return 0;
  if (key === "End") return last;
  return null;
}

/// True when the ends of a circular axis would meet away from its two ends. The run between
/// them would be the whole circle, which the ends of the axis already stand for.
function meets({ from, to }: Range, size: number): boolean {
  return from !== 0 && (to + 1) % size === from;
}

/// One end moved to `next`, or null when it cannot go there. A straight axis stops an end at
/// the other. A circular one lets them pass, and steps `over` the position where they would
/// meet (0 refuses that position).
function moveEnd(
  props: RangeSliderProps,
  range: Range,
  end: End,
  next: number,
  over: number,
): Range | null {
  const size = props.first.text.length;
  const now = range[end === "first" ? "from" : "to"];
  const placed = (value: number): Range =>
    end === "first" ? { from: value, to: range.to } : { from: range.from, to: value };
  let value = clamp(next, 0, size - 1);
  if (!props.wrap)
    value = end === "first" ? Math.min(value, range.to) : Math.max(value, range.from);
  else if (meets(placed(value), size)) {
    value = clamp(value + over, 0, size - 1);
    if (meets(placed(value), size)) return null;
  }
  return value === now ? null : placed(value);
}

/// Both ends moved by `by` steps with the length kept. A circular axis turns the range through
/// its ends; a straight one stops it at either end.
function shiftBy(props: RangeSliderProps, { from, to }: Range, by: number): Range {
  const size = props.first.text.length;
  if (!props.wrap) {
    const within = clamp(by, -from, size - 1 - to);
    return { from: from + within, to: to + within };
  }
  // The whole circle turned is the whole circle.
  if (from === 0 && to === size - 1) return { from, to };
  const turn = (index: number) => (((index + by) % size) + size) % size;
  return { from: turn(from), to: turn(to) };
}

/// What a pointer that went down on `end`'s hit area takes. Where two hit areas overlap it is
/// the nearer grip. A hit area reaches into the band by a third of the band at most, so the
/// middle of a short band still moves the whole range.
function grabOf(
  end: End,
  range: Range,
  size: number,
  box: DOMRect,
  event: PointerEvent,
): { grab: Grab; offset: number } {
  const centre = (which: End) =>
    box.left + ((which === "first" ? range.from : range.to + 1) / size) * box.width;
  const other: End = end === "first" ? "last" : "first";
  const far = (which: End) => Math.abs(event.clientX - centre(which));
  const near = far(other) < far(end) ? other : end;
  const offset = event.clientX - centre(near);
  const length = ((range.to - range.from + size) % size) + 1;
  const reach = clamp(((length / size) * box.width) / 3, GRIP_HALF, GRIP_REACH);
  const inward = near === "first" ? offset > reach : -offset > reach;
  return inward && event.clientY <= box.bottom
    ? { grab: "band", offset: 0 }
    : { grab: near, offset };
}

/// The range a held pointer at `x` asks for.
function dragged(props: RangeSliderProps, held: Held, x: number): Range {
  const size = props.first.text.length;
  if (held.grab === "band") {
    return shiftBy(props, held.range, Math.round(((x - held.x) / held.width) * size));
  }
  const edge = Math.round(((x - held.offset - held.left) / held.width) * size);
  const index = held.grab === "first" ? edge : edge - 1;
  return moveEnd(props, held.sent, held.grab, index, 0) ?? held.sent;
}

/// A held pointer moved to `x`: a range that differs from the last one sent goes out.
function moveHeld(props: RangeSliderProps, now: Held, x: number) {
  if (Math.abs(x - now.x) > CLICK_SLOP) now.moved = true;
  const next = dragged(props, now, x);
  if (next.from === now.sent.from && next.to === now.sent.to) return;
  now.sent = next;
  props.onChange(next.from, next.to);
}

/// Pointer drags of the band and of either grip. The capture goes to the root, which outlives
/// the band parts a turning range adds and removes.
function useBrushDrag(props: RangeSliderProps) {
  const size = props.first.text.length;
  const root = useRef<HTMLDivElement>(null);
  const inputs = useRef<Record<End, HTMLInputElement | null>>({ first: null, last: null });
  const held = useRef<Held | null>(null);
  const [grab, setGrab] = useState<Grab | null>(null);
  const input = (which: End) => (node: HTMLInputElement | null) => {
    inputs.current[which] = node;
  };
  const release = () => {
    held.current = null;
    setGrab(null);
  };
  const take = (target: Grab) => (event: PointerEvent<HTMLElement>) => {
    const box = root.current?.getBoundingClientRect();
    if (event.button !== 0 || !box || box.width <= 0) return;
    event.preventDefault();
    root.current?.setPointerCapture?.(event.pointerId);
    const range = { from: props.from, to: props.to };
    const taken =
      target === "band" ? { grab: target, offset: 0 } : grabOf(target, range, size, box, event);
    if (taken.grab !== "band") inputs.current[taken.grab]?.focus({ preventScroll: true });
    const { pointerId, clientX: x } = event;
    const { left, width } = box;
    held.current = { pointerId, ...taken, x, left, width, range, sent: range, moved: false };
    setGrab(taken.grab);
  };
  const onPointerMove = (event: PointerEvent<HTMLElement>) => {
    const now = held.current;
    if (now?.pointerId === event.pointerId) moveHeld(props, now, event.clientX);
  };
  const onPointerUp = (event: PointerEvent<HTMLElement>) => {
    const now = held.current;
    if (now?.pointerId === event.pointerId && now.grab === "band" && !now.moved) {
      const at = Math.floor(((event.clientX - now.left) / now.width) * size);
      props.onPick?.(clamp(at, 0, size - 1));
    }
    release();
  };
  const track = {
    onPointerMove,
    onPointerUp,
    onPointerCancel: release,
    onLostPointerCapture: release,
  };
  return { root, input, grab, take, track };
}

interface HandleProps {
  slider: RangeSliderProps;
  which: End;
  drag: ReturnType<typeof useBrushDrag>;
}

/// One handle: a native range input for the keyboard and the screen reader, under the grip the
/// pointer takes and the tag that names its position. A grip stands on the outer edge of its
/// slot: the first on the left of `from`, the last on the right of `to`.
function Handle({ slider, which, drag }: HandleProps) {
  const { from, to, onChange } = slider;
  const texts = slider[which];
  const size = texts.text.length;
  const value = which === "first" ? from : to;
  const [at, other] = which === "first" ? [from, to + 1] : [to + 1, from];
  const report = (next: Range | null) => {
    if (next && (next.from !== from || next.to !== to)) onChange(next.from, next.to);
  };
  const move = (next: number) =>
    report(moveEnd(slider, { from, to }, which, next, Math.sign(next - value)));
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    const paged = PAGE_KEYS[event.key];
    const next = sliderKey(event.key, value, size - 1);
    if (paged === undefined && next === null) return;
    event.preventDefault();
    if (paged !== undefined) report(shiftBy(slider, { from, to }, paged));
    else if (next !== null) move(next);
  };
  // `--mid` is the point halfway to the other grip, which the two tags keep clear of.
  const place = { "--at": `${(at / size) * 100}%`, "--mid": `${((at + other) / 2 / size) * 100}%` };
  return (
    <div
      className="st-brush-end"
      data-side={at < other ? "left" : "right"}
      data-held={drag.grab === which || undefined}
      style={place as CSSProperties}
    >
      <input
        ref={drag.input(which)}
        type="range"
        className="st-brush-input"
        min={0}
        max={size - 1}
        step={1}
        value={value}
        aria-label={`${which === "first" ? "First" : "Last"} ${slider.label}`}
        aria-valuetext={texts.text[value] ?? ""}
        onChange={(event: ChangeEvent<HTMLInputElement>) => move(Number(event.target.value))}
        onKeyDown={onKeyDown}
      />
      <span className="st-brush-grip" aria-hidden="true" onPointerDown={drag.take(which)} />
      <span className="st-brush-tag" aria-hidden="true">
        {texts.tag[value] ?? ""}
      </span>
    </div>
  );
}

/// The slot under the pointer of a chart of `size` slots, for a readout: null while a button is
/// held, when the chart's brush is being dragged and the readout follows the selection.
export function useHoverSlot(size: number) {
  const [active, setActive] = useState<number | null>(null);
  const onPointerMove = (event: PointerEvent<HTMLElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    if (event.buttons !== 0 || box.width <= 0) return setActive(null);
    const slot = Math.floor(((event.clientX - box.left) / box.width) * size);
    setActive(clamp(slot, 0, size - 1));
  };
  return { active, setActive, hover: { onPointerMove, onPointerLeave: () => setActive(null) } };
}

interface HeadProps {
  label: string;
  /// The selection in words, or the slot under the pointer. Cut with an ellipsis when it does
  /// not fit; the whole text is the title.
  value: string;
  /// An action of the view, at the right end of the line.
  children?: ReactNode;
}

/// The heading line of a chart that carries a selection: its name and its current value.
export function BrushedHead({ label, value, children }: HeadProps) {
  return (
    <div className="st-brushed-head">
      <span className="eyebrow">{label}</span>
      <span className="st-brushed-value" title={value}>
        {value}
      </span>
      {children}
    </div>
  );
}

/// The band's stretches in slot edges: one, or two when the range turns through the axis end.
function bandParts({ from, to }: Range, size: number) {
  if (from <= to) return [{ start: from, end: to + 1, open: undefined }];
  return [
    { start: 0, end: to + 1, open: "start" },
    { start: from, end: size, open: "end" },
  ];
}

/// A selection drawn as a band with a grip at each end, over a chart's plot or on a track of
/// its own. Arrows step a handle, Home and End jump it, and Page Up and Page Down move both
/// ends, as a drag of the band does.
export function RangeSlider(props: RangeSliderProps) {
  const { from, to, pinned = false } = props;
  const size = props.first.text.length;
  const drag = useBrushDrag(props);
  if (size === 0) return null;
  const percent = (edge: number) => (edge / size) * 100;
  return (
    <div
      className={props.className ? `st-brush ${props.className}` : "st-brush"}
      ref={drag.root}
      data-drag={drag.grab ?? undefined}
      data-pinned={pinned || undefined}
      {...drag.track}
    >
      {bandParts({ from, to }, size).map((part, index) => (
        <div
          key={index}
          className="st-brush-band"
          data-open={part.open}
          style={{ left: `${percent(part.start)}%`, right: `${100 - percent(part.end)}%` }}
          onPointerDown={drag.take("band")}
        />
      ))}
      <Handle slider={props} which="first" drag={drag} />
      <Handle slider={props} which="last" drag={drag} />
    </div>
  );
}
