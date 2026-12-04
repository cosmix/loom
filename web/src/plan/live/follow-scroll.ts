import { loadCodeMirror } from "@/plan/editor/load";

import type { FollowAnchor } from "./follow-wire";
import { offsetAt, pointAt } from "./source-map";

type Point = { node: Node; offset: number };
const RUN = "[data-src]";
const PLAN_RECORD = "[data-doc-container] > article > .md:not(:first-child)";
const SCOPED = "[data-focus][data-passage], [data-pointer-side][data-pointer-base], " + PLAN_RECORD;
const SENTENCE = "[data-sentence-id][data-focus]";
export const EDITOR = "[data-edit-mode]";
const ROOT = "[data-doc-container], .concept-column, .diff-rendered";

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

function textRect(node: Node, offset: number): DOMRect | undefined {
  const length = node.textContent?.length ?? 0;
  if (length === 0) return;
  const start = Math.min(offset, length - 1);
  const range = document.createRange();
  range.setStart(node, start);
  range.setEnd(node, start + 1);
  return range.getBoundingClientRect?.();
}

/** Find text on the first visible line even when a source run wraps across many lines. */
function firstVisibleText(element: Element, top: number): Point | null {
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

export function readAnchor(): FollowAnchor | null {
  const region = readingRegion();
  if (!region || (region.scrollTop === 0 && !region.querySelector(EDITOR))) return null;
  const editorAnchor = editorLookup?.readEditorAnchor(region);
  if (editorAnchor !== undefined) return editorAnchor;
  const root = region.querySelector(ROOT);
  const top = region.getBoundingClientRect().top;
  for (const element of root?.querySelectorAll<HTMLElement>(RUN + ", " + SENTENCE) ?? []) {
    if (element.getBoundingClientRect().bottom <= top) continue;
    const point = firstVisibleText(element, top);
    const anchor = point && anchorOf(element, point);
    if (anchor) return anchor;
  }
  return null;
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

function mappedPoint(root: Element, anchor: FollowAnchor): Point | null {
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

export function applyAnchor(anchor: FollowAnchor | null, editorOpen: boolean): boolean {
  const region = readingRegion();
  if (!region) return false;
  if (editorOpen) return editorLookup?.applyEditorAnchor(region, anchor?.offset ?? 0) ?? false;
  if (region.querySelector(EDITOR)) return false;
  const root = region.querySelector(ROOT);
  const point = anchor && root && mappedPoint(root, anchor);
  const rect = point && textRect(point.node, point.offset);
  if (anchor && !rect) return false;
  const top = rect ? region.scrollTop + rect.top - region.getBoundingClientRect().top : 0;
  region.scrollTo?.({ top, behavior: "instant" });
  return true;
}
