import { sampleAt, targetFor, type ReadingAnchor, type TextPoint } from "./pointer-anchors";
import type { MouseSample } from "./pointer-frames";

/** The elements whose text an anchor can name, by reading mode. */
const TEXT_OWNERS = {
  document: "[data-src]",
  diff: "[data-pointer-side] [data-src]",
  concept: "[data-sentence-id]",
} as const;

type Caret = { offsetNode: Node; offset: number };

export function caretAt(root: HTMLElement, x: number, y: number): TextPoint | null {
  const doc = root.ownerDocument as Document & {
    caretPositionFromPoint?: (x: number, y: number) => Caret | null;
  };
  const caret = doc.caretPositionFromPoint?.(x, y);
  if (caret) return { node: caret.offsetNode, offset: caret.offset };
  const range = doc.caretRangeFromPoint?.(x, y);
  return range ? { node: range.startContainer, offset: range.startOffset } : null;
}

function firstText(owner: Element): Text | null {
  const walker = owner.ownerDocument.createTreeWalker(owner, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    // Whitespace between elements has no box to measure from.
    if (node.textContent?.trim()) return node as Text;
  }
  return null;
}

function distance(rect: DOMRect, x: number, y: number): number {
  const dx = Math.max(rect.left - x, 0, x - rect.right);
  const dy = Math.max(rect.top - y, 0, y - rect.bottom);
  return dx * dx + dy * dy;
}

/** The text owner nearest the point, for a pointer over margins, gaps or images. */
function nearestOwner(root: HTMLElement, view: ReadingAnchor, x: number, y: number) {
  let best: Element | null = null;
  let bestDistance = Infinity;
  for (const owner of root.querySelectorAll(TEXT_OWNERS[view.mode])) {
    const far = distance(owner.getBoundingClientRect(), x, y);
    if (far < bestDistance) [best, bestDistance] = [owner, far];
  }
  return best;
}

function ownerAt(root: HTMLElement, view: ReadingAnchor, x: number, y: number, hit: Element) {
  const selector = TEXT_OWNERS[view.mode];
  const over = root.contains(hit) ? hit.closest(selector) : null;
  if (over && root.contains(over)) return over;
  const caret = caretAt(root, x, y);
  const near = caret && (caret.node instanceof Element ? caret.node : caret.node.parentElement);
  const owner = near && root.contains(near) ? near.closest(selector) : null;
  return owner && root.contains(owner) ? owner : nearestOwner(root, view, x, y);
}

const clamp = (value: number, low: number, high: number) =>
  Math.min(Math.max(value, low), Math.max(low, high));

function textCaret(root: HTMLElement, view: ReadingAnchor, x: number, y: number) {
  const caret = caretAt(root, x, y);
  const text = caret?.node.nodeType === Node.TEXT_NODE && sampleAt(root, view, caret);
  return text ? caret : null;
}

/**
 * The anchorable text position under the mouse. Over margins, gaps and images, the position in
 * the nearest text owner closest to the mouse, or that owner's first character.
 */
function pointNear(root: HTMLElement, view: ReadingAnchor, x: number, y: number, hit: Element) {
  const under = textCaret(root, view, x, y);
  if (under) return under;
  const owner = ownerAt(root, view, x, y, hit);
  if (!owner) return null;
  const box = owner.getBoundingClientRect();
  const inside = textCaret(
    root,
    view,
    clamp(x, box.left, box.right - 1),
    clamp(y, box.top, box.bottom - 1),
  );
  if (inside && owner.contains(inside.node)) return inside;
  const text = firstText(owner);
  return text && { node: text, offset: 0 };
}

/** Where a mouse position is measured from: a character's top left, in its line's height. */
export type TextOrigin = { left: number; top: number; unit: number };

function characterRect(doc: Document, node: Node, start: number): DOMRect | undefined {
  const range = doc.createRange();
  range.setStart(node, start);
  range.setEnd(node, start + 1);
  const rect = range.getClientRects?.()[0];
  return rect && rect.height > 0 ? rect : undefined;
}

/**
 * The origin of the character at `point`: its top left, or the right edge of the character
 * before it at the end of a text node. Sender and receiver both measure from the same text
 * offset in units of its height, so the mouse lands on the same word however each wraps,
 * zooms or folds the document around it.
 */
export function textOrigin(doc: Document, { node, offset }: TextPoint): TextOrigin | null {
  const length = node.nodeType === Node.TEXT_NODE ? node.textContent!.length : 0;
  const after = offset < length ? characterRect(doc, node, offset) : undefined;
  if (after) return { left: after.left, top: after.top, unit: after.height };
  const before = offset > 0 && offset <= length ? characterRect(doc, node, offset - 1) : undefined;
  return before ? { left: before.right, top: before.top, unit: before.height } : null;
}

/**
 * The mouse at client `x`, `y` as a text position and the mouse's place beside its character.
 * Over whitespace, margins and images it measures from the nearest text, so the position stays
 * defined anywhere over the document.
 */
export function mouseSampleAt(
  root: HTMLElement,
  view: ReadingAnchor,
  x: number,
  y: number,
  hit: Element,
): MouseSample | null {
  const point = pointNear(root, view, x, y, hit);
  const sample = point && sampleAt(root, view, point);
  if (!sample) return null;
  // Measure from the text the receiver resolves the sample to, not the caret the browser gave.
  const target = targetFor(root, view, sample);
  const origin = textOrigin(root.ownerDocument, target && "point" in target ? target.point : point);
  if (!origin) return null;
  const at = { x: (x - origin.left) / origin.unit, y: (y - origin.top) / origin.unit };
  return { ...sample, at };
}
