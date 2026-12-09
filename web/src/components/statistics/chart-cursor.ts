import type { Dispatch, KeyboardEvent, SetStateAction } from "react";

/// Marks a page key moves the cursor by.
const PAGE = 10;

/// Where a key moves a chart's cursor among `count` marks: the arrows by one, Page Up and Page
/// Down by ten, Home and End to the ends. Null for a key the cursor does not take.
export function cursorTarget(key: string, current: number, count: number): number | null {
  const last = count - 1;
  if (key === "ArrowLeft" || key === "ArrowDown") return Math.max(0, current - 1);
  if (key === "ArrowRight" || key === "ArrowUp") return Math.min(last, current + 1);
  if (key === "PageDown") return Math.max(0, current - PAGE);
  if (key === "PageUp") return Math.min(last, current + PAGE);
  if (key === "Home") return 0;
  if (key === "End") return last;
  return null;
}

interface Cursor {
  label: string;
  count: number;
  /// The mark the cursor is on, or would start from when the chart takes focus.
  current: number;
  /// What a screen reader says for `current`.
  text: string;
  /// The chart's state of the mark being read; null while none is.
  setActive: Dispatch<SetStateAction<number | null>>;
}

/// The attributes of the layer over a plot that reads one mark at a time to the keyboard: a
/// slider whose value is the mark's position and whose text is its reading. One tab stop for
/// the whole chart, however many marks it holds.
export function cursorProps({ label, count, current, text, setActive }: Cursor) {
  return {
    role: "slider",
    tabIndex: 0,
    "aria-label": label,
    "aria-valuemin": 1,
    "aria-valuemax": count,
    "aria-valuenow": current + 1,
    "aria-valuetext": text,
    // A tap moves the pointer and then focuses: the mark it chose stays.
    onFocus: () => setActive((was) => was ?? current),
    onBlur: () => setActive(null),
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => {
      const next = cursorTarget(event.key, current, count);
      if (next === null) return;
      event.preventDefault();
      setActive(next);
    },
  } as const;
}
