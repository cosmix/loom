import { isOverviewKey } from "@/plan/api/page-key";
import {
  sentenceCitations,
  sentenceKey,
  summaryIdOfKey,
  type ColumnContextValue,
} from "@/plan/concept/column-context";
import { fragmentMembers } from "@/plan/concept/fragments";
import { pageSentences } from "@/plan/concept/open-state";
import { docRel } from "@/plan/files/address";

import { AnchorKind, type PointerSample } from "./pointer-frames";
import { offsetAt, pointAt } from "./source-map";

export type ReadingMode = "document" | "concept" | "diff";
export type ReadingAnchor = {
  mode: ReadingMode;
  path: string;
  column: ColumnContextValue | null;
  carriageReturns?: readonly number[];
  recordOffset?: number;
};
export type TextPoint = { node: Node; offset: number };
/**
 * Where a sample shows: text, with an `end` for a range whose tint covers only the text inside
 * `parts` and accepted by `within`; or a folded part that holds it.
 */
export type Target =
  | { point: TextPoint; end?: TextPoint; parts?: Element[]; within?: (text: Text) => boolean }
  | { folded: Element };

export const SENTENCE = "[data-sentence-id]";
const DIFF = "[data-pointer-side]";
const RECORD = "[data-doc-container] > article > .md:not(:first-child)";

function summaryPath(view: ReadingAnchor, summary: string | undefined): string | null {
  const { column, path } = view;
  if (!column || !summary || summary === summaryIdOfKey(column.pageKey)) return path;
  const linked =
    column.page.key_chips.find(({ doc }) => doc.id === summary)?.doc.path ??
    pageSentences(column.page)
      .flatMap((sentence) => sentence.marks)
      .find(({ doc }) => doc.id === summary)?.doc.path;
  const source = column.citedPage(summary)?.path ?? linked;
  return source ? docRel(source) : null;
}

function conceptKey(view: ReadingAnchor, summary: string | undefined, id: string): string | null {
  const path = summaryPath(view, summary);
  return path === null ? null : `concept:${path}#${id}`;
}

export function sentenceKeyOf(view: ReadingAnchor, sentence: HTMLElement): string | null {
  return conceptKey(view, sentence.dataset.summary, sentence.dataset.sentenceId!);
}

export function overviewOf(view: ReadingAnchor): boolean {
  return view.mode === "concept" && !!view.column && isOverviewKey(view.column.pageKey);
}

function textIn(element: Element, offset: number): TextPoint | null {
  const walker = element.ownerDocument.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const length = node.textContent!.length;
    if (offset <= length) return { node, offset };
    offset -= length;
  }
  return null;
}

export function sampleAt(
  root: HTMLElement,
  view: ReadingAnchor,
  point: TextPoint,
): PointerSample | null {
  const { node, offset } = point;
  if (!root.contains(node)) return null;
  const element = node instanceof Element ? node : node.parentElement;
  if (view.mode === "concept") {
    const sentence = element?.closest<HTMLElement>(SENTENCE);
    if (!sentence || !root.contains(sentence)) return null;
    const key = sentenceKeyOf(view, sentence);
    if (!key) return null;
    const range = root.ownerDocument.createRange();
    range.setStart(sentence, 0);
    range.setEnd(node, offset);
    return { kind: AnchorKind.Concept, key, offset: range.toString().length };
  }
  const source = offsetAt(node, offset);
  if (source === null) return null;
  if (view.mode === "diff") {
    const side = element?.closest<HTMLElement>(DIFF);
    if (!side || !root.contains(side)) return null;
    return {
      kind: AnchorKind.Diff,
      key: `diff:${view.path}:${side.dataset.pointerSide}`,
      offset: source + Number(side.dataset.pointerBase),
    };
  }
  const raw = source + (element?.closest(RECORD) ? (view.recordOffset ?? 0) : 0);
  let normalized = raw;
  for (const cr of view.carriageReturns ?? []) {
    if (cr >= raw) break;
    normalized--;
  }
  return { kind: AnchorKind.Document, key: `doc:${view.path}`, offset: normalized };
}

function foldedSentence(root: HTMLElement, view: ReadingAnchor, key: string): Element | undefined {
  if (!view.column) return;
  const { page, pageKey } = view.column;
  const summary = summaryIdOfKey(pageKey);
  const elements = [...root.querySelectorAll<HTMLElement>("[data-focus]")];
  const find = (focus: string) => elements.find((element) => element.dataset.focus === focus);
  for (const sentence of pageSentences(page)) {
    const parent = find(sentenceKey(null, sentence.id));
    if (!parent) continue;
    if (fragmentMembers(sentence).some(({ id }) => conceptKey(view, summary, id) === key)) {
      return parent;
    }
    for (const citation of sentenceCitations(sentence)) {
      if (conceptKey(view, citation.summary, citation.id) !== key) continue;
      return find(sentenceKey(sentence.id, citation.id)) ?? parent;
    }
  }
}

function conceptTarget(
  root: HTMLElement,
  view: ReadingAnchor,
  sample: PointerSample,
): Target | null {
  const owners = [...root.querySelectorAll<HTMLElement>(SENTENCE)];
  // The fragment wrapper repeats its first member's id. Prefer the actual text owner.
  const owner = owners.reverse().find((element) => sentenceKeyOf(view, element) === sample.key);
  const point = owner && textIn(owner, sample.offset);
  if (point) {
    const end = sample.selectionEnd === undefined ? undefined : textIn(owner, sample.selectionEnd);
    return { point, end: end ?? undefined };
  }
  if (owner) return null;
  const folded = foldedSentence(root, view, sample.key);
  return folded ? { folded } : null;
}

function diffTarget(root: HTMLElement, view: ReadingAnchor, sample: PointerSample): Target | null {
  const before = sample.key === `diff:${view.path}:before`;
  if (!before && sample.key !== `diff:${view.path}:after`) return null;
  const side = before ? "before" : "after";
  const parts = [...root.querySelectorAll<HTMLElement>(`[data-pointer-side="${side}"]`)];
  const resolve = (offset: number) => {
    for (const part of parts) {
      // The definitions prepended for Markdown rendering shift its local source offsets.
      const source = offset - Number(part.dataset.pointerBase);
      const markdown = part.querySelector(":scope > .md") ?? part;
      const point = pointAt(markdown, source);
      if (point) return point;
    }
    return undefined;
  };
  const point = resolve(sample.offset);
  if (point) {
    const end = sample.selectionEnd === undefined ? undefined : resolve(sample.selectionEnd);
    return { point, end, parts };
  }
  const folded = [...root.querySelectorAll<HTMLElement>("[data-pointer-fold]")].find((button) => {
    const bounds = (before ? button.dataset.pointerBefore : button.dataset.pointerAfter)?.split(
      ",",
    );
    return bounds && sample.offset >= Number(bounds[0]) && sample.offset < Number(bounds[1]);
  });
  return folded ? { folded } : null;
}

export function targetFor(
  root: HTMLElement,
  view: ReadingAnchor,
  sample: PointerSample,
): Target | null {
  if (view.mode === "concept" && sample.kind === AnchorKind.Concept) {
    return conceptTarget(root, view, sample);
  }
  if (view.mode === "diff" && sample.kind === AnchorKind.Diff)
    return diffTarget(root, view, sample);
  if (
    view.mode !== "document" ||
    sample.kind !== AnchorKind.Document ||
    sample.key !== `doc:${view.path}`
  )
    return null;
  const base = view.recordOffset ?? 0;
  const record = base ? root.querySelector(RECORD) : null;
  const prose = record ? (root.querySelector(":scope > article > .md:first-child") ?? root) : root;
  const resolve = (offset: number) => {
    // The shown Markdown can still be the original CRLF file while live LF text is loading.
    for (const cr of view.carriageReturns ?? []) {
      if (cr > offset) break;
      offset++;
    }
    return base && offset >= base && record
      ? pointAt(record, offset - base)
      : pointAt(prose, offset);
  };
  const point = resolve(sample.offset);
  const end = sample.selectionEnd === undefined ? null : resolve(sample.selectionEnd);
  return point
    ? { point, end: end ?? undefined, parts: record ? [prose, record] : undefined }
    : null;
}
