import { sampleAt, type ReadingAnchor, type TextPoint } from "./pointer-anchors";
import type { MouseSample, PointerSample } from "./pointer-frames";

/** The elements whose text an anchor can name, by reading mode. */
const TEXT_OWNERS = {
  document: "[data-src]",
  diff: "[data-pointer-side] [data-src]",
  concept: "[data-sentence-id]",
} as const;

type Caret = { offsetNode: Node; offset: number };
type Anchor = { sample: PointerSample; box: Element };

export function caretAt(root: HTMLElement, x: number, y: number): TextPoint | null {
  const doc = root.ownerDocument as Document & {
    caretPositionFromPoint?: (x: number, y: number) => Caret | null;
  };
  const caret = doc.caretPositionFromPoint?.(x, y);
  if (caret) return { node: caret.offsetNode, offset: caret.offset };
  const range = doc.caretRangeFromPoint?.(x, y);
  return range ? { node: range.startContainer, offset: range.startOffset } : null;
}

const isInline = (element: Element) =>
  /^(inline|contents)$/.test(getComputedStyle(element).display);

/**
 * The box a pointer position is measured against: the nearest element around `node` that lays
 * out as a box, never above `root`. Sender and receiver both call it on the same anchored text
 * node, so they measure against the same block even when their widths wrap it differently.
 */
export function blockOf(node: Node, root: Element): Element {
  let element = node instanceof Element ? node : node.parentElement;
  while (element && element !== root && root.contains(element) && isInline(element)) {
    element = element.parentElement;
  }
  return element && root.contains(element) ? element : root;
}

function firstText(owner: Element): Text | null {
  const walker = owner.ownerDocument.createTreeWalker(owner, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (node.textContent) return node as Text;
  }
  return null;
}

/** The first anchorable text at or after `owner`'s start inside `block`, and the box it names. */
function anchorFrom(root: HTMLElement, view: ReadingAnchor, block: Element): Anchor | null {
  const selector = TEXT_OWNERS[view.mode];
  const owners = block.matches(selector) ? [block] : [];
  owners.push(...block.querySelectorAll(selector));
  for (const owner of owners) {
    const text = firstText(owner);
    const sample = text && sampleAt(root, view, { node: text, offset: 0 });
    // The block start is the anchor, so the receiver finds the same box from the offset alone.
    if (sample) return { sample, box: blockOf(text, root) };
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

const fraction = (offset: number, size: number) => (size > 0 ? offset / size : 0);

/**
 * The mouse at client `x`, `y` as a point in the box of a nearby block, anchored on that block's
 * first text. Over whitespace, margins and images it measures against the nearest text, so the
 * position stays defined anywhere over the document.
 */
export function mouseSampleAt(
  root: HTMLElement,
  view: ReadingAnchor,
  x: number,
  y: number,
  hit: Element,
): MouseSample | null {
  const owner = ownerAt(root, view, x, y, hit);
  const anchor = owner && anchorFrom(root, view, blockOf(owner, root));
  if (!anchor) return null;
  const box = anchor.box.getBoundingClientRect();
  const at = { x: fraction(x - box.left, box.width), y: fraction(y - box.top, box.height) };
  return { ...anchor.sample, at };
}
