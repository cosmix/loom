import { useEffect, useState, type RefObject } from "react";

import type { SummaryPassage } from "@/plan/api/schema-comments";
import { repoRel } from "@/plan/files/address";
import { planRecordOffset } from "@/plan/files/plan/source-offset";
import { offsetAt } from "@/plan/live/source-map";

export const SOURCE_RUNS = ":scope > .md [data-src], :scope > article > .md [data-src]";

function normaliseSource(text: string) {
  return text.replace(/\r\n?/g, "\n");
}

function isCharacterBoundary(source: string, offset: number) {
  const code = source.charCodeAt(offset);
  return !(code >= 0xdc00 && code <= 0xdfff && /[\ud800-\udbff]/.test(source[offset - 1] ?? ""));
}

function documentMarkdown(root: HTMLElement, node: Node) {
  const element = node instanceof Element ? node : node.parentElement;
  const markdown = element?.closest<HTMLElement>(".md");
  const parent = markdown?.parentElement;
  return parent === root || (parent?.tagName === "ARTICLE" && parent.parentElement === root)
    ? markdown
    : null;
}

function sourceBoundary(root: HTMLElement, range: Range, start: boolean) {
  const node = start ? range.startContainer : range.endContainer;
  const offset = start ? range.startOffset : range.endOffset;
  const markdown = documentMarkdown(root, node);
  if (!markdown) return null;
  let at = offsetAt(node, offset);
  // A browser can report a block element as the boundary of a selected line or paragraph.
  if (at === null && node instanceof Element) {
    const runs = [...node.querySelectorAll("[data-src]")];
    const ordered = start ? runs : runs.reverse();
    const run = ordered.find(
      (candidate) => range.comparePoint(candidate, start ? 0 : candidate.childNodes.length) === 0,
    );
    if (run) at = offsetAt(run, start ? 0 : run.childNodes.length);
  }
  return at === null ? null : { at: at + planRecordOffset(markdown), markdown };
}

export function selectionToSource(
  root: HTMLElement,
  selection: Selection | null,
  path: string,
  source: string,
): SummaryPassage | null {
  if (!selection || selection.rangeCount !== 1 || selection.isCollapsed) return null;
  const range = selection.getRangeAt(0);
  const from = sourceBoundary(root, range, true);
  const to = sourceBoundary(root, range, false);
  if (
    !from ||
    !to ||
    from.markdown !== to.markdown ||
    from.at >= to.at ||
    to.at > source.length ||
    !isCharacterBoundary(source, from.at) ||
    !isCharacterBoundary(source, to.at)
  )
    return null;

  const start = normaliseSource(source.slice(0, from.at)).length;
  const end = normaliseSource(source.slice(0, to.at)).length;
  if (start >= end) return null;
  const quote = normaliseSource(source).slice(start, end);
  return { doc_path: repoRel(path), start, end, quote };
}

export function useCommentSelection(
  container: RefObject<HTMLElement | null> | undefined,
  path: string,
  source: string,
  enabled: boolean,
) {
  const [picked, setPicked] = useState<{ source: string; passage: SummaryPassage } | null>(null);
  useEffect(() => {
    if (!enabled || !container) return;
    const update = () => {
      const root = container.current;
      const passage = root && selectionToSource(root, document.getSelection(), path, source);
      setPicked(passage ? { source, passage } : null);
    };
    document.addEventListener("selectionchange", update);
    return () => document.removeEventListener("selectionchange", update);
  }, [container, enabled, path, source]);
  return enabled && picked?.source === source ? picked.passage : null;
}
