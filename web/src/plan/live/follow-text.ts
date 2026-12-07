import type { FollowAnchor } from "./follow-wire";
import { offsetAt, pointAt } from "./source-map";

/** A place in the page's text: a text node and a character offset in it. */
export type Point = { node: Node; offset: number };

const RUN = "[data-src]";
const PLAN_RECORD = "[data-doc-container] > article > .md:not(:first-child)";
const SCOPED = "[data-focus][data-passage], [data-pointer-side][data-pointer-base], " + PLAN_RECORD;
const SENTENCE = "[data-sentence-id][data-focus]";
/** The elements whose text a view anchor can name. */
const TEXT = RUN + ", " + SENTENCE;

/** The box of the character at `offset`, or undefined where the text has no laid out box. */
export function textRect(node: Node, offset: number): DOMRect | undefined {
  const length = node.textContent?.length ?? 0;
  if (length === 0) return;
  const start = Math.min(offset, length - 1);
  const range = document.createRange();
  range.setStart(node, start);
  range.setEnd(node, start + 1);
  return range.getBoundingClientRect?.();
}

/** The first character whose line reaches below `top`, even when a run wraps across many lines. */
function firstTextBelow(element: Element, top: number): Point | null {
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const length = node.textContent?.length ?? 0;
    if (!length || (textRect(node, length - 1)?.bottom ?? -Infinity) <= top) continue;
    let low = 0;
    let high = length - 1;
    while (low < high) {
      const mid = (low + high) >>> 1;
      if ((textRect(node, mid)?.bottom ?? -Infinity) <= top) low = mid + 1;
      else high = mid;
    }
    return { node, offset: low };
  }
  return null;
}

/** The top of a character's box, or undefined for text with no box (collapsed white space). */
function lineTop(node: Node, offset: number): number | undefined {
  const rect = textRect(node, offset);
  return rect && rect.height > 0 ? rect.top : undefined;
}

/** The last character whose line starts above `bottom`. */
function lastTextAbove(element: Element, bottom: number): Point | null {
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  let last: Node | null = null;
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if ((lineTop(node, 0) ?? Infinity) < bottom) last = node;
  }
  if (!last) return null;
  let low = 0;
  let high = last.textContent!.length - 1;
  while (low < high) {
    const mid = (low + high + 1) >>> 1;
    if ((lineTop(last, mid) ?? Infinity) < bottom) low = mid;
    else high = mid - 1;
  }
  return { node: last, offset: low };
}

function scopeKey(element: HTMLElement): string {
  if (element.matches(PLAN_RECORD)) return "record";
  return element.dataset.pointerSide
    ? "diff:" + element.dataset.pointerSide + ":" + element.dataset.pointerBase
    : element.dataset.focus!;
}

function anchorOf(element: HTMLElement, point: Point): FollowAnchor | null {
  if (element.matches(SENTENCE)) {
    const range = document.createRange();
    range.setStart(element, 0);
    range.setEnd(point.node, point.offset);
    return { scope: scopeKey(element), offset: range.toString().length };
  }
  const scope = element.closest<HTMLElement>(SCOPED);
  const offset = offsetAt(point.node, point.offset);
  return offset === null ? null : { scope: scope && scopeKey(scope), offset };
}

function texts(root: Element): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(TEXT)];
}

/** The anchor of the first line that reaches below `top`: the first text a view from `top` shows. */
export function firstAnchorBelow(root: Element, top: number): FollowAnchor | null {
  for (const element of texts(root)) {
    if (element.getBoundingClientRect().bottom <= top) continue;
    const point = firstTextBelow(element, top);
    const anchor = point && anchorOf(element, point);
    if (anchor) return anchor;
  }
  return null;
}

/** The anchor of the last line that starts above `bottom`: the last text a view to `bottom` shows. */
export function lastAnchorAbove(root: Element, top: number, bottom: number): FollowAnchor | null {
  for (const element of texts(root).reverse()) {
    const rect = element.getBoundingClientRect();
    if (rect.height === 0 || rect.top >= bottom || rect.bottom <= top) continue;
    const point = lastTextAbove(element, bottom);
    const anchor = point && anchorOf(element, point);
    if (anchor) return anchor;
  }
  return null;
}

/** The anchor of the line under the viewport point (x, y), or null where no text is under it. */
export function anchorAtLine(root: Element, x: number, y: number): FollowAnchor | null {
  for (const element of texts(root)) {
    const rect = element.getBoundingClientRect();
    if (rect.top > y || rect.bottom <= y || rect.left > x || rect.right <= x) continue;
    const point = firstTextBelow(element, y);
    const anchor = point && anchorOf(element, point);
    if (anchor) return anchor;
  }
  return null;
}

/** The anchor of a selection end, when it lies in the text of `root`. */
export function anchorAtPoint(root: Element, point: Point): FollowAnchor | null {
  const parent = point.node.nodeType === Node.TEXT_NODE ? point.node.parentElement : null;
  const element = parent?.closest<HTMLElement>(TEXT);
  return element && root.contains(element) ? anchorOf(element, point) : null;
}

function sentencePoint(element: Element, offset: number): Point | null {
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const length = node.textContent?.length ?? 0;
    if (offset < length) return { node, offset };
    offset -= length;
  }
  return null;
}

/** The text an anchor names in this tab's page, or null while that text is not in it. */
export function mappedPoint(root: Element, anchor: FollowAnchor): Point | null {
  if (anchor.scope !== null) {
    const scope = [...root.querySelectorAll<HTMLElement>(SCOPED + ", " + SENTENCE)].find(
      (element) => scopeKey(element) === anchor.scope,
    );
    if (!scope) return null;
    return scope.matches(SENTENCE)
      ? sentencePoint(scope, anchor.offset)
      : pointAt(scope, anchor.offset);
  }
  const prose = root.querySelector(PLAN_RECORD)
    ? root.querySelector("article > .md:first-child")
    : root;
  return prose ? pointAt(prose, anchor.offset) : null;
}
