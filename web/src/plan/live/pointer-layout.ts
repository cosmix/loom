import type { Target, TextPoint } from "./pointer-anchors";
import { textOrigin } from "./pointer-box";
import type { LinePoint } from "./pointer-frames";
import { lineBoxes, textRects } from "./pointer-tint";

export type Direction = "up" | "down" | "left" | "right";
type Bounds = Pick<DOMRect, "top" | "right" | "bottom" | "left">;
export type PointerLayout = {
  x: number;
  y: number;
  direction?: Direction;
  alignRight?: boolean;
  maxWidth?: number;
  scroll: () => void;
  selection: Bounds[];
  /** Only the selection shows: the mouse position is out of date or has no place here. */
  markerless?: boolean;
};

const CLIPS = /^(auto|scroll|overlay|hidden|clip)$/;

export function visibleBounds(root: HTMLElement): Bounds {
  const box = root.getBoundingClientRect();
  const bounds = {
    left: Math.max(0, box.left),
    top: Math.max(0, box.top),
    right: Math.min(window.innerWidth, box.right),
    bottom: Math.min(window.innerHeight, box.bottom),
  };
  for (let ancestor = root.parentElement; ancestor; ancestor = ancestor.parentElement) {
    const { overflowX, overflowY, overflow } = getComputedStyle(ancestor);
    if (!CLIPS.test(overflowX || overflow) && !CLIPS.test(overflowY || overflow)) continue;
    const rect = ancestor.getBoundingClientRect();
    if (CLIPS.test(overflowX || overflow)) {
      bounds.left = Math.max(bounds.left, rect.left + ancestor.clientLeft);
      bounds.right = Math.min(bounds.right, rect.left + ancestor.clientLeft + ancestor.clientWidth);
    }
    if (CLIPS.test(overflowY || overflow)) {
      bounds.top = Math.max(bounds.top, rect.top + ancestor.clientTop);
      bounds.bottom = Math.min(
        bounds.bottom,
        rect.top + ancestor.clientTop + ancestor.clientHeight,
      );
    }
  }
  return bounds;
}

export function edgeDirection(bounds: Bounds, x: number, y: number): Direction | undefined {
  if (y < bounds.top) return "up";
  if (y >= bounds.bottom) return "down";
  if (x < bounds.left) return "left";
  if (x >= bounds.right) return "right";
}

function caretRect(doc: Document, { node, offset }: TextPoint): DOMRect | undefined {
  const range = doc.createRange();
  range.setStart(node, offset);
  range.collapse(true);
  return range.getClientRects?.()[0];
}

function elementScrollTarget(target: Element, point?: TextPoint): () => void {
  return () => {
    target.scrollIntoView({ block: "center", inline: "nearest", behavior: "instant" });
    if (!point) return;
    // The target element can be a whole paragraph or code block taller than its scroller.
    const doc = target.ownerDocument;
    for (let ancestor = target.parentElement; ancestor; ancestor = ancestor.parentElement) {
      const viewport = ancestor === doc.scrollingElement;
      const { overflowX, overflowY, overflow } = getComputedStyle(ancestor);
      const vertical = viewport || /^(auto|scroll|overlay)$/.test(overflowY || overflow);
      const horizontal = viewport || /^(auto|scroll|overlay)$/.test(overflowX || overflow);
      if (!vertical && !horizontal) continue;
      const caret = caretRect(doc, point);
      if (!caret) return;
      const box = ancestor.getBoundingClientRect();
      const top = viewport ? 0 : box.top + ancestor.clientTop;
      const left = viewport ? 0 : box.left + ancestor.clientLeft;
      const height = viewport ? window.innerHeight : ancestor.clientHeight;
      const width = viewport ? window.innerWidth : ancestor.clientWidth;
      if (vertical && (caret.top < top || caret.bottom > top + height)) {
        ancestor.scrollTop += caret.top - top - height / 2;
      }
      if (horizontal && (caret.left < left || caret.right > left + width)) {
        ancestor.scrollLeft += caret.left - left - width / 2;
      }
    }
  };
}

function selectionRange(doc: Document, point: TextPoint, end: TextPoint): Range {
  const range = doc.createRange();
  range.setStart(point.node, point.offset);
  range.setEnd(end.node, end.offset);
  if (range.collapsed) {
    range.setStart(end.node, end.offset);
    range.setEnd(point.node, point.offset);
  }
  return range;
}

/** The selected text's rects: inside the target's parts and accepted by its filter. */
function selectedRects(doc: Document, target: Extract<Target, { point: TextPoint }>): DOMRect[] {
  if (!target.end) return [];
  const selection = selectionRange(doc, target.point, target.end);
  const contents = target.parts?.map((part) => part.querySelector(":scope > .md") ?? part);
  return textRects(
    selection,
    (text) =>
      (!contents || contents.some((content) => content.contains(text))) &&
      (target.within?.(text) ?? true),
  );
}

function clipped(rect: Bounds, bounds: Bounds): Bounds[] {
  const left = Math.max(rect.left, bounds.left);
  const top = Math.max(rect.top, bounds.top);
  const right = Math.min(rect.right, bounds.right);
  const bottom = Math.min(rect.bottom, bounds.bottom);
  return left < right && top < bottom ? [{ left, top, right, bottom }] : [];
}

function inset(value: number, start: number, end: number): number {
  const margin = Math.min(12, (end - start) / 2);
  return Math.min(Math.max(value, start + margin), end - margin);
}

/** The tint over the text `target` selects, one box per line, clipped to `bounds`. */
export function selectionBoxes(root: HTMLElement, bounds: Bounds, target: Target): Bounds[] {
  if (!("point" in target)) return [];
  const rects = selectedRects(root.ownerDocument, target);
  return lineBoxes(rects.flatMap((mark) => clipped(mark, bounds)));
}

type Spot = { x: number; y: number; scroll: () => void };

/** The client point a target shows at: the mouse beside its text, a caret, or a folded part. */
function spotOf(root: HTMLElement, target: Target, at?: LinePoint): Spot | null {
  if ("folded" in target) {
    const rect = target.folded.getBoundingClientRect();
    if (rect.height <= 0) return null;
    const scroll = elementScrollTarget(target.folded);
    return { x: rect.left, y: rect.top + rect.height / 2, scroll };
  }
  const owner = target.point.node.parentElement;
  if (!owner) return null;
  const scroll = elementScrollTarget(owner, target.point);
  if (at) {
    const origin = textOrigin(root.ownerDocument, target.point);
    if (!origin) return null;
    return { x: origin.left + at.x * origin.unit, y: origin.top + at.y * origin.unit, scroll };
  }
  const rect = caretRect(root.ownerDocument, target.point);
  if (!rect || rect.height <= 0) return null;
  return { x: rect.left, y: rect.top + rect.height / 2, scroll };
}

export function layoutPointer(
  root: HTMLElement,
  bounds: Bounds,
  target: Target,
  at?: LinePoint,
): PointerLayout | null {
  if (bounds.left >= bounds.right || bounds.top >= bounds.bottom) return null;
  const spot = spotOf(root, target, at);
  if (!spot) return null;
  const { x, y, scroll } = spot;
  const direction = edgeDirection(bounds, x, y) ?? ("folded" in target ? "down" : undefined);
  const edgeX = inset(x, bounds.left, bounds.right);
  const alignRight = edgeX > (bounds.left + bounds.right) / 2;
  const selection = selectionBoxes(root, bounds, target);
  return direction
    ? {
        x: edgeX,
        y: inset(y, bounds.top, bounds.bottom),
        direction,
        alignRight,
        maxWidth: alignRight ? edgeX - bounds.left : bounds.right - edgeX,
        scroll,
        selection,
      }
    : { x, y, scroll, selection };
}

export function watchPointerLayout(root: HTMLElement, refresh: () => void): () => void {
  let frame: number | undefined;
  const schedule = () => {
    if (frame !== undefined) return;
    frame = requestAnimationFrame(() => {
      frame = undefined;
      refresh();
    });
  };
  const doc = root.ownerDocument;
  doc.addEventListener("scroll", schedule, { capture: true, passive: true });
  window.addEventListener("resize", schedule);
  const content = new MutationObserver(schedule);
  content.observe(root, { subtree: true, childList: true, characterData: true, attributes: true });
  const resize = typeof ResizeObserver === "undefined" ? undefined : new ResizeObserver(schedule);
  for (
    let ancestor: HTMLElement | null = root;
    resize && ancestor;
    ancestor = ancestor.parentElement
  ) {
    resize.observe(ancestor);
  }
  return () => {
    doc.removeEventListener("scroll", schedule, true);
    window.removeEventListener("resize", schedule);
    content.disconnect();
    resize?.disconnect();
    if (frame !== undefined) cancelAnimationFrame(frame);
  };
}
