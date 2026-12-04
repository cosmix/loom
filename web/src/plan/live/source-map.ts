import type { Code, InlineCode, Parent, RootContent, Text } from "mdast";
import type { Extension, Handle } from "mdast-util-from-markdown";

import { visibleBidi } from "@/lib/visible-bidi";

type RunNode = Text | Code | InlineCode;
type Part = { start: number; end: number; value: string };
// A span of source and the number of DOM code units it produced.
type Segment = [start: number, end: number, length: number];
const RUN = "[data-src]";

export type SourceRun = {
  "data-src": number;
  "data-src-map"?: string;
};

function isCode(node: { type: string }): node is Code | InlineCode {
  return node.type === "code" || node.type === "inlineCode";
}

function sliceParts(parts: readonly Part[], from: number, to: number): Part[] {
  const result: Part[] = [];
  let at = 0;
  for (const { start, end, value } of parts) {
    const left = Math.max(0, from - at);
    const right = Math.min(value.length, to - at);
    if (left < right) {
      result.push({
        start: start + Math.floor(((end - start) * left) / value.length),
        end: start + Math.floor(((end - start) * right) / value.length),
        value: value.slice(left, right),
      });
    }
    at += value.length;
    if (at >= to) break;
  }
  return result;
}

function unescapeTableCode(parts: Part[]): Part[] {
  return parts.flatMap((part) => {
    if (!part.value.includes("\\|")) return [part];
    const result: Part[] = [];
    let at = 0;
    // GFM drops the backslash before a pipe, but keeps pairs of backslashes.
    for (const { index, 1: char } of part.value.matchAll(/\\([\\|])/g)) {
      if (char !== "|") continue;
      result.push(...sliceParts([part], at, index));
      result.push({ start: part.start + index, end: part.start + index + 2, value: "|" });
      at = index + 2;
    }
    return result.concat(sliceParts([part], at, part.value.length));
  });
}

function segmentsOf(parts: Part[], base: number): Segment[] {
  const segments: Segment[] = [];
  function append(start: number, end: number, length: number) {
    const last = segments.at(-1);
    if (length === end - start && last && last[1] === start && last[2] === last[1] - last[0]) {
      last[1] = end;
      last[2] += length;
    } else {
      segments.push([start, end, length]);
    }
  }
  for (const { start, end, value } of parts) {
    const shown = visibleBidi(value);
    if (shown === value) {
      append(start - base, end - base, value.length);
      continue;
    }
    // A bidi label occupies several DOM code units for one source character.
    for (let i = 0; i < value.length; i++) {
      const left = Math.floor(((end - start) * i) / value.length);
      const right = Math.floor(((end - start) * (i + 1)) / value.length);
      append(start - base + left, start - base + right, visibleBidi(value[i]!).length);
    }
  }
  return segments;
}

const TEXT_TOKENS = new Set([
  "data",
  "characterEscape",
  "characterReference",
  "lineEnding",
  "autolinkEmail",
  "autolinkProtocol",
  "literalAutolinkEmail",
  "literalAutolinkHttp",
  "literalAutolinkWww",
  "codeTextData",
  "codeFlowValue",
]);

function trackParts(partsOf: WeakMap<RunNode, Part[]>): Handle {
  const lengths = new WeakMap<Text, number>();
  return function (token) {
    const parent = this.stack.at(-1);
    const tail = parent && "children" in parent ? parent.children.at(-1) : undefined;
    if (!tail || tail.position?.end.offset !== token.end.offset) return;
    if (isCode(tail) && /^(codeText|codeIndented|codeFenced)$/.test(token.type)) {
      let parts = partsOf.get(tail) ?? [];
      if (token.type === "codeFenced" && /^(\r\n|\r|\n)$/.test(parts[0]?.value ?? "")) {
        parts = parts.slice(1);
      }
      if (tail.type === "inlineCode" && this.data.inTable) parts = unescapeTableCode(parts);
      partsOf.set(tail, sliceParts(parts, 0, tail.value.length));
      return;
    }
    if (!TEXT_TOKENS.has(token.type) || tail.type !== "text") return;
    const previous = lengths.get(tail) ?? 0;
    const value = tail.value.slice(previous);
    if (!value) return;
    lengths.set(tail, tail.value.length);
    const start = token.start.offset;
    // A line-ending token can also consume indentation on the next line.
    const end = token.type === "lineEnding" ? start + value.length : token.end.offset;
    const owner = parent?.type === "fragment" ? this.stack.at(-2) : undefined;
    const code = owner && isCode(owner) ? owner : undefined;
    // Code buffer fragments also hold the separate fence info and meta strings.
    if (code && !/^(codeTextData|codeFlowValue|lineEnding)$/.test(token.type)) return;
    const run = code ?? tail;
    const parts = partsOf.get(run);
    if (parts) parts.push({ start, end, value });
    else partsOf.set(run, [{ start, end, value }]);
  };
}

function visit(parent: Parent, callback: (parent: Parent) => void) {
  callback(parent);
  for (const child of parent.children) if ("children" in child) visit(child, callback);
}

// GFM task items trim the space after the checkbox and advance the mdast position.
function textParts(partsOf: WeakMap<RunNode, Part[]>, node: Text): Part[] {
  const parts = partsOf.get(node) ?? [];
  const first = parts[0];
  const start = node.position?.start.offset;
  if (first && start !== undefined && start > first.start) {
    const trim = start - first.start;
    return sliceParts(parts, trim, trim + node.value.length);
  }
  return parts;
}

// GFM autolinks can replace a positioned text node with several unpositioned pieces whose
// values concatenate to the original. Carry the corresponding parts over to those pieces.
function reconcileText(
  partsOf: WeakMap<RunNode, Part[]>,
  original: readonly RootContent[],
  rendered: readonly RootContent[],
) {
  let index = 0;
  for (const child of original) {
    if (rendered[index] === child || child.type !== "text") {
      index++;
      continue;
    }
    let at = 0;
    const parts = textParts(partsOf, child);
    while (at < child.value.length) {
      const replacement = rendered[index];
      const text = replacement?.type === "link" ? replacement.children[0] : replacement;
      if (
        text?.type !== "text" ||
        text.position ||
        !text.value ||
        !child.value.startsWith(text.value, at)
      )
        break;
      partsOf.set(text, sliceParts(parts, at, at + text.value.length));
      at += text.value.length;
      index++;
    }
  }
}

/** Record the source slices that emitted each run, using the parser's decoded token values. */
export function sourceRuns() {
  const partsOf = new WeakMap<RunNode, Part[]>();
  const original = new WeakMap<Parent, RootContent[]>();
  const capture: Extension = {
    afterExit: trackParts(partsOf),
    transforms: [
      (root) =>
        visit(root, (parent) => {
          if (parent.children.some((child) => child.type === "text")) {
            original.set(parent, [...parent.children]);
          }
        }),
    ],
  };
  const reconcile: Extension = {
    transforms: [
      (root) =>
        visit(root, (parent) => {
          const children = original.get(parent);
          if (children) reconcileText(partsOf, children, parent.children);
          original.delete(parent);
        }),
    ],
  };

  function attributes(node: RunNode): SourceRun | undefined {
    const parts = node.type === "text" ? textParts(partsOf, node) : (partsOf.get(node) ?? []);
    const start = node.position?.start.offset ?? parts[0]?.start;
    if (start === undefined || !parts.length) return undefined;
    const segments = segmentsOf(parts, start);
    const linear =
      segments.length === 1 && segments[0]![0] === 0 && segments[0]![1] === segments[0]![2];
    return { "data-src": start, "data-src-map": linear ? undefined : segments.join(",") };
  }

  return { capture, reconcile, attributes };
}

function segmentsAt(run: Element): Segment[] {
  const encoded = run.getAttribute("data-src-map");
  if (encoded) {
    const values = encoded.split(",").map(Number);
    const segments: Segment[] = [];
    for (let i = 0; i + 2 < values.length; i += 3) {
      segments.push([values[i]!, values[i + 1]!, values[i + 2]!]);
    }
    return segments;
  }
  const length = run.textContent?.length ?? 0;
  return length ? [[0, length, length]] : [];
}

/** Translate a DOM boundary within a source run to a UTF-16 source offset. */
export function offsetAt(node: Node, offset: number): number | null {
  const element = node.nodeType === Node.ELEMENT_NODE ? (node as Element) : node.parentElement;
  const run = element?.closest(RUN);
  if (!run || !Number.isInteger(offset) || offset < 0) return null;
  let remaining = offset;
  if (node !== run.firstChild || node.nodeType !== Node.TEXT_NODE) {
    const limit =
      node.nodeType === Node.TEXT_NODE ? node.textContent!.length : node.childNodes.length;
    if (
      offset > limit ||
      (node.nodeType !== Node.TEXT_NODE && node.nodeType !== Node.ELEMENT_NODE)
    ) {
      return null;
    }
    const range = run.ownerDocument.createRange();
    range.setStart(run, 0);
    range.setEnd(node, offset);
    remaining = range.toString().length;
  } else if (offset > node.textContent!.length) {
    return null;
  }
  const base = Number(run.getAttribute("data-src"));
  let last: number | null = null;
  for (const [start, end, length] of segmentsAt(run)) {
    if (remaining < length) return base + start + Math.floor((remaining * (end - start)) / length);
    remaining -= length;
    last = base + end;
  }
  return remaining === 0 ? last : null;
}

type Point = { node: Node; offset: number };

function textPoint(run: Element, offset: number): Point | null {
  const walker = run.ownerDocument.createTreeWalker(run, NodeFilter.SHOW_TEXT);
  let end: Point | null = null;
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const length = node.textContent!.length;
    if (offset < length) return { node, offset };
    offset -= length;
    end = { node, offset: length };
  }
  return offset === 0 ? end : null;
}

/** Translate a UTF-16 source offset to a DOM text boundary within the given root. */
export function pointAt(root: Element, sourceOffset: number): Point | null {
  if (!Number.isInteger(sourceOffset) || sourceOffset < 0) return null;
  const descendants = root.querySelectorAll(RUN);
  const runs = root.matches(RUN) ? [root, ...descendants] : descendants;
  let boundary: Point | null = null;
  for (const run of runs) {
    const relative = sourceOffset - Number(run.getAttribute("data-src"));
    if (relative < 0) continue;
    let at = 0;
    const segments = segmentsAt(run);
    for (const [start, end, length] of segments) {
      if (relative >= start && relative < end) {
        const width = end - start;
        const local = relative - start;
        const offset =
          width > length
            ? Math.floor(((local + 1) * length - 1) / width)
            : Math.ceil((local * length) / width);
        return textPoint(run, at + offset);
      }
      at += length;
    }
    if (relative === segments.at(-1)?.[1]) boundary ??= textPoint(run, at);
  }
  return boundary;
}
