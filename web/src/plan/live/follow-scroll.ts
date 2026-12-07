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
const SCROLLS = /^(auto|scroll)$/;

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

/** Where the reading starts: under the lowest top edge of the boxes that clip the text. */
function visibleTop(chain: readonly HTMLElement[]): number {
  return Math.max(...chain.map((scroller) => scroller.getBoundingClientRect().top));
}

/**
 * The line `chain[index]` brings the text to. While the boxes inside it start within its view, that
 * is where the reading starts; a box inside that starts below its view is brought into it, with the
 * text at the top of this box and those outside it.
 */
function targetLine(chain: readonly HTMLElement[], index: number): number {
  const line = visibleTop(chain);
  return line < chain[index].getBoundingClientRect().bottom ? line : visibleTop(chain.slice(index));
}

export function readAnchor(): FollowAnchor | null {
  const region = readingRegion();
  if (!region) return null;
  const editor = region.querySelector(EDITOR);
  if (editor) {
    const chain = scrollers(editor.querySelector(".cm-editor") ?? editor, region);
    const scrolled = chain.find((scroller) => scroller.scrollTop > 0) ?? region;
    const editorAnchor = editorLookup?.readEditorAnchor(scrolled);
    if (editorAnchor !== undefined) return editorAnchor;
  }
  const root = region.querySelector(ROOT);
  const chain = scrollers(root, region);
  if (chain.every((scroller) => scroller.scrollTop === 0)) return null;
  const top = visibleTop(chain);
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
  if (anchor && !point) return false;
  const chain = scrollers(root, region);
  // The innermost box takes what it can of the move, and each box outside it the rest.
  for (const [index, scroller] of chain.entries()) {
    const rect = point && textRect(point.node, point.offset);
    if (anchor && !rect) return false;
    const top = rect ? scroller.scrollTop + rect.top - targetLine(chain, index) : 0;
    scroller.scrollTo?.({ top, behavior: "instant" });
  }
  return true;
}
