import { loadCodeMirror } from "@/plan/editor/load";

import {
  anchorAtLine,
  anchorAtPoint,
  firstAnchorBelow,
  lastAnchorAbove,
  mappedPoint,
  textRect,
  type Point,
} from "./follow-text";
import type { FollowAnchor, FollowView } from "./follow-wire";

export const EDITOR = "[data-edit-mode]";
const ROOT = "[data-doc-container], .concept-column, .diff-rendered";
const SCROLLS = /^(auto|scroll)$/;
const PINNED = /^(sticky|fixed)$/;
/** The most room kept between the leader's focus line and the edge of a shorter view. */
const MARGIN = 48;
/** The least text a taller view must show below the leader's view before the edge is marked. */
const EDGE_ROOM = 24;

/**
 * The part of a view frame that says what the leader sees: the first and last text in their view
 * and the line they point at or select into (see `applyView` for how a follower uses them).
 */
export type ViewSpan = Pick<FollowView, "anchor" | "end" | "focus">;
/** A pointer position in viewport coordinates. */
export type ViewPoint = { x: number; y: number };
export type Edge = { top: number; left: number; width: number };
type Band = { top: number; bottom: number };
type Reading = { region: HTMLElement; root: Element | null; chain: HTMLElement[] };

const NOWHERE: ViewSpan = { anchor: null, end: null, focus: null };

let editorLookup: Awaited<ReturnType<typeof loadCodeMirror>> | undefined;

export async function loadEditorLookup(): Promise<void> {
  editorLookup ??= await loadCodeMirror();
}

function readingRegion(): HTMLElement | null {
  return (
    document.querySelector<HTMLElement>("[data-reading-scroll]") ??
    document.querySelector<HTMLElement>("main")
  );
}

/**
 * Calls `onChange` whenever the followed text can have moved: the reading root (the document, or
 * the editor when `editor`) appeared or was replaced, or its own content changed. Other changes on
 * the page, as the people bar or a chat, only make it check that its root is still in the page.
 * Returns the function that stops watching.
 */
export function watchReadingRoot(editor: boolean, onChange: () => void): () => void {
  const page = document.querySelector("main");
  if (!page) return () => undefined;
  let root: Element | null = null;
  const content = new MutationObserver(onChange);
  const locate = () => {
    if (root?.isConnected) return;
    const found = readingRegion()?.querySelector(editor ? EDITOR : ROOT) ?? null;
    if (found === root) return;
    content.disconnect();
    root = found;
    if (!root) return;
    content.observe(root, { childList: true, subtree: true, characterData: true });
    onChange();
  };
  const layout = new MutationObserver(locate);
  layout.observe(page, { childList: true, subtree: true });
  locate();
  return () => {
    layout.disconnect();
    content.disconnect();
  };
}

/**
 * The boxes that scroll `element` in the reading region, innermost first and the region last: a
 * pane inside it with its own scroll (a rendered diff, the editor's host) moves the text as much
 * as the region does.
 */
function scrollers(element: Element | null, region: HTMLElement): HTMLElement[] {
  const chain: HTMLElement[] = [];
  for (let node = element; node && node !== region; node = node.parentElement) {
    if (node instanceof HTMLElement && SCROLLS.test(getComputedStyle(node).overflowY)) {
      chain.push(node);
    }
  }
  chain.push(region);
  return chain;
}

function reading(): Reading | null {
  const region = readingRegion();
  if (!region) return null;
  const root = region.querySelector(ROOT);
  return { region, root, chain: scrollers(root, region) };
}

/** Where the reading starts: under the lowest top edge of the boxes that clip the text. */
function visibleTop(chain: readonly HTMLElement[]): number {
  return Math.max(...chain.map((scroller) => scroller.getBoundingClientRect().top));
}

/**
 * Narrows `band` to what a pinned box leaves of it: a strip over the text at the band's top or
 * bottom edge. A pinned box beside the text (the feature spine), or one taller than half the
 * band, covers no edge of it.
 */
function uncovered(band: Band, pinned: DOMRect, text: DOMRect): Band {
  const { top, bottom } = band;
  if (pinned.height === 0 || pinned.bottom <= top || pinned.top >= bottom) return band;
  if (pinned.right <= text.left || pinned.left >= text.right) return band;
  if (pinned.height > (bottom - top) / 2) return band;
  return pinned.top + pinned.bottom < top + bottom
    ? { top: Math.max(top, pinned.bottom), bottom }
    : { top, bottom: Math.min(bottom, pinned.top) };
}

/**
 * The part of the view that shows the text: inside every box that clips it, and clear of the
 * sticky or fixed chrome beside the text's ancestors (a comments toolbar or diff head pinned to
 * the top), which the text scrolls under.
 */
function viewBand({ region, root, chain }: Reading): Band {
  const rects = chain.map((scroller) => scroller.getBoundingClientRect());
  let band = {
    top: Math.max(...rects.map((rect) => rect.top)),
    bottom: Math.min(...rects.map((rect) => rect.bottom)),
  };
  const text = root?.getBoundingClientRect();
  for (let node = root; text && node && node !== region; node = node.parentElement) {
    for (const sibling of node.parentElement?.children ?? []) {
      if (sibling === node || !PINNED.test(getComputedStyle(sibling).position)) continue;
      band = uncovered(band, sibling.getBoundingClientRect(), text);
    }
  }
  return band;
}

/**
 * The line `chain[index]` brings the text to. While the boxes inside it start within its view, that
 * is where the reading starts; a box inside that starts below its view is brought into it, with the
 * text at the top of this box and those outside it.
 */
function targetLine(view: Reading, index: number): number {
  const line = viewBand(view).top;
  const { chain } = view;
  return line < chain[index].getBoundingClientRect().bottom ? line : visibleTop(chain.slice(index));
}

/** The line the leader points at, or else the end of a selection they made in their view. */
function focusOf(root: Element, band: Band, pointer: ViewPoint | null): FollowAnchor | null {
  if (pointer && pointer.y >= band.top && pointer.y < band.bottom) {
    const pointed = anchorAtLine(root, pointer.x, pointer.y);
    if (pointed) return pointed;
  }
  const selection = document.getSelection();
  const node = selection?.focusNode;
  // An element end (a whole paragraph selected) names no character: its offset counts children.
  if (!selection || selection.isCollapsed || !(node instanceof Text)) return null;
  const point = { node, offset: selection.focusOffset };
  const rect = textRect(point.node, point.offset);
  if (!rect || rect.bottom <= band.top || rect.top >= band.bottom) return null;
  return anchorAtPoint(root, point);
}

/** What this tab shows, for its followers; `pointer` is where its mouse last was, if anywhere. */
export function readViewSpan(pointer: ViewPoint | null): ViewSpan {
  const view = reading();
  if (!view) return NOWHERE;
  const { region, root, chain } = view;
  const editor = region.querySelector(EDITOR);
  if (editor) {
    const boxes = scrollers(editor.querySelector(".cm-editor") ?? editor, region);
    const scrolled = boxes.find((scroller) => scroller.scrollTop > 0) ?? region;
    const anchor = editorLookup?.readEditorAnchor(scrolled);
    // The live editor keeps the leader's caret in a follower's view itself (editor-binding.ts).
    if (anchor !== undefined) return { anchor, end: null, focus: null };
  }
  if (!root) return NOWHERE;
  const band = viewBand(view);
  return {
    anchor: chain.every((scroller) => scroller.scrollTop === 0)
      ? null
      : firstAnchorBelow(root, band.top),
    end: lastAnchorAbove(root, band.top, band.bottom),
    focus: focusOf(root, band, pointer),
  };
}

/**
 * Moves the text up by `shift`: the innermost box takes what it can of the move, and each box
 * outside it the rest.
 */
function scrollChain(chain: readonly HTMLElement[], shift: number) {
  for (const scroller of chain) {
    const before = scroller.scrollTop;
    scroller.scrollTo?.({ top: before + shift, behavior: "instant" });
    shift -= scroller.scrollTop - before;
    if (shift < 1) return;
  }
}

/** Puts `point` at the top of the view, or every box at its top for no point. */
function alignTop(view: Reading, point: Point | null): boolean {
  for (const [index, scroller] of view.chain.entries()) {
    const rect = point && textRect(point.node, point.offset);
    if (point && !rect) return false;
    const top = rect ? scroller.scrollTop + rect.top - targetLine(view, index) : 0;
    scroller.scrollTo?.({ top, behavior: "instant" });
  }
  return true;
}

function anchorRect(root: Element, anchor: FollowAnchor | null): DOMRect | undefined {
  const point = anchor && mappedPoint(root, anchor);
  return (point && textRect(point.node, point.offset)) || undefined;
}

/**
 * With the leader's top at this view's top, a leader's view taller than this one (a taller
 * window, or narrower text that wraps onto more lines) can leave the line they point at below
 * this view. The view then moves down just far enough to show that line with a margin, and
 * never past the end of the leader's view.
 */
function revealFocus(view: Reading & { root: Element }, { end, focus }: ViewSpan) {
  const endRect = anchorRect(view.root, end);
  const focusRect = anchorRect(view.root, focus);
  if (!endRect || !focusRect) return;
  const band = viewBand(view);
  const margin = Math.min(MARGIN, (band.bottom - band.top) / 4);
  const shift = Math.min(
    focusRect.bottom + margin - band.bottom,
    endRect.bottom - band.bottom,
    focusRect.top - margin - band.top,
  );
  if (shift >= 1) scrollChain(view.chain, shift);
}

/**
 * Shows the leader's view in this one. The rule: the leader's first visible text goes to the top
 * of this view, below its own sticky chrome. When the whole of the leader's view, down to their
 * last visible text, fits in this view, that is all: a taller view shows the leader's view and
 * more below it. When it does not fit, and the leader points at or selected a line, the view
 * moves down only as far as it takes to keep that line in view. With no such line, the tops
 * stay aligned. Every move is instant, so reduced motion needs nothing else.
 */
export function applyView(span: ViewSpan, editorOpen: boolean): boolean {
  const view = reading();
  if (!view) return false;
  const { region, root } = view;
  if (editorOpen) {
    return editorLookup?.applyEditorAnchor(region, span.anchor?.offset ?? 0) ?? false;
  }
  if (region.querySelector(EDITOR)) return false;
  const point = span.anchor && root && mappedPoint(root, span.anchor);
  if (span.anchor && !point) return false;
  if (!alignTop(view, point)) return false;
  if (root) revealFocus({ ...view, root }, span);
  return true;
}

/**
 * Where the leader's view ends in this one, when this view shows a line or more of text below it;
 * null when it does not, or the leader's last text is not in this page.
 */
export function leaderEdge(end: FollowAnchor | null): Edge | null {
  const view = reading();
  if (!view?.root || !end || view.region.querySelector(EDITOR)) return null;
  const rect = anchorRect(view.root, end);
  if (!rect) return null;
  const band = viewBand(view);
  const box = view.root.getBoundingClientRect();
  if (rect.bottom <= band.top || rect.bottom + EDGE_ROOM > Math.min(band.bottom, box.bottom)) {
    return null;
  }
  return { top: rect.bottom, left: box.left, width: box.width };
}
