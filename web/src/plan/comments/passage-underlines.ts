import { useLayoutEffect, useRef, useState, type RefObject } from "react";

import type { ThreadView } from "@/plan/api/schema-comments";
import { planRecordOffset } from "@/plan/files/plan/source-offset";
import { offsetAt, pointAt } from "@/plan/live/source-map";

import { SOURCE_RUNS } from "./selection-to-source";

const HIGHLIGHT_NAME = "comment-passages";
type Interval = { start: number; end: number };
type Underlines = Map<string, Range[]>;

function sourceGaps(text: string) {
  return Array.from(text.matchAll(/\r\n/g), ({ index }, preceding) => index - preceding);
}

function rawOffset(offset: number, gaps: number[]) {
  // A CRLF adds one more rendered-source code unit once its LF has been crossed.
  const next = gaps.findIndex((gap) => gap >= offset);
  return offset + (next === -1 ? gaps.length : next);
}

type Run = { element: HTMLElement; start: number; end: number; base: number };

function sourceRun(element: HTMLElement): Run[] {
  const from = offsetAt(element, 0);
  const to = offsetAt(element, element.childNodes.length);
  if (from === null || to === null || from >= to) return [];
  const base = planRecordOffset(element);
  return [{ element, base, start: from + base, end: to + base }];
}

function runRange(run: Run, from: number, to: number) {
  if (to <= run.start || from >= run.end) return null;
  const start = pointAt(run.element, Math.max(from, run.start) - run.base);
  const end = pointAt(run.element, Math.min(to, run.end) - run.base);
  if (!start || !end) return null;
  const range = run.element.ownerDocument.createRange();
  range.setStart(start.node, start.offset);
  range.setEnd(end.node, end.offset);
  return range.collapsed ? null : range;
}

function sourceIntervals(thread: ThreadView, path: string, gaps: number[]): Interval[] {
  return thread.anchors.flatMap(({ doc_path, placement, start, end }) =>
    doc_path === path && placement === "anchored" && start !== null && end !== null && start < end
      ? [{ start: rawOffset(start, gaps), end: rawOffset(end, gaps) }]
      : [],
  );
}

function readingRanges(root: HTMLElement, threads: ThreadView[], path: string, text: string) {
  const gaps = sourceGaps(text);
  const runs = [...root.querySelectorAll<HTMLElement>(SOURCE_RUNS)].flatMap(sourceRun);
  const result: Underlines = new Map();
  for (const thread of threads) {
    if (thread.state !== "open") continue;
    const intervals = sourceIntervals(thread, path, gaps);
    if (!intervals.length) continue;
    const ranges: Range[] = [];
    for (const run of runs) {
      for (const { start, end } of intervals) {
        const range = runRange(run, start, end);
        if (range) ranges.push(range);
      }
    }
    if (ranges.length > 0) result.set(thread.id, ranges);
  }
  return result;
}

// Style ranges across inline Markdown without altering React-owned text nodes.
function registerHighlights(root: HTMLElement, underlines: Underlines) {
  const view = root.ownerDocument.defaultView;
  if (!view?.CSS?.highlights || typeof view.Highlight !== "function") return;
  const registry = view.CSS.highlights;
  const highlight = registry.get(HIGHLIGHT_NAME) ?? new view.Highlight();
  const added = [...underlines.values()].flat();
  if (!added.length) return;
  added.forEach((range) => highlight.add(range));
  registry.set(HIGHLIGHT_NAME, highlight);
  return () => {
    added.forEach((range) => highlight.delete(range));
    if (highlight.size === 0) registry.delete(HIGHLIGHT_NAME);
  };
}

function measure(root: HTMLElement, underlines: Underlines) {
  const top = root.getBoundingClientRect().top;
  return new Map(
    [...underlines].map(([id, ranges]) => {
      const first = ranges[0]!;
      const rect = first.getBoundingClientRect?.();
      return [id, Math.max(0, Math.round((rect?.top ?? top) - top))];
    }),
  );
}

export function usePassageUnderlines(
  container: RefObject<HTMLElement | null> | undefined,
  threads: ThreadView[],
  path: string,
  source: string,
  renderKey: unknown,
) {
  const underlines = useRef<Underlines>(new Map());
  const [positions, setPositions] = useState<ReadonlyMap<string, number>>(new Map());
  useLayoutEffect(() => {
    const root = container?.current;
    if (!root) return;
    const ranges = readingRanges(root, threads, path, source);
    underlines.current = ranges;
    const unregister = registerHighlights(root, ranges);
    const refresh = () => setPositions(measure(root, ranges));
    refresh();
    const observer = typeof ResizeObserver === "function" ? new ResizeObserver(refresh) : null;
    observer?.observe(root);
    window.addEventListener("resize", refresh);
    return () => {
      unregister?.();
      observer?.disconnect();
      window.removeEventListener("resize", refresh);
      underlines.current = new Map();
    };
  }, [container, threads, path, source, renderKey]);
  return { positions, underlines };
}

export function threadsAtPoint(underlines: Underlines, x: number, y: number) {
  return [...underlines].flatMap(([id, ranges]) =>
    ranges.some((range) =>
      Array.from(range.getClientRects?.() ?? []).some(
        (rect) => x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom,
      ),
    )
      ? [id]
      : [],
  );
}
