import type { PointerSample } from "./pointer-frames";
import { sampleAt, type ReadingAnchor, type TextPoint } from "./pointer-anchors";

type Caret = { offsetNode: Node; offset: number };

function caretAt(root: HTMLElement, x: number, y: number): TextPoint | null {
  const doc = root.ownerDocument as Document & {
    caretPositionFromPoint?: (x: number, y: number) => Caret | null;
  };
  const caret = doc.caretPositionFromPoint?.(x, y);
  if (caret) return { node: caret.offsetNode, offset: caret.offset };
  const range = doc.caretRangeFromPoint?.(x, y);
  return range ? { node: range.startContainer, offset: range.startOffset } : null;
}

function selectionBoundary(root: HTMLElement, view: ReadingAnchor, point: TextPoint) {
  const sample = sampleAt(root, view, point);
  if (sample || !(point.node instanceof Element) || !root.contains(point.node)) return sample;
  // A browser selection can end between element children instead of inside a text node.
  const next = point.node.childNodes[point.offset];
  const previous = point.node.childNodes[point.offset - 1];
  for (const [child, forward] of [
    [next, true],
    [previous, false],
  ] as const) {
    let node = child;
    while (node?.hasChildNodes()) node = forward ? node.firstChild! : node.lastChild!;
    if (node?.nodeType !== Node.TEXT_NODE) continue;
    const anchored = sampleAt(root, view, { node, offset: forward ? 0 : node.textContent!.length });
    if (anchored) return anchored;
  }
  return null;
}

/** The selection as one range inside a single anchor; a range across anchors has no wire form. */
function selectionAt(root: HTMLElement, view: ReadingAnchor): PointerSample | null {
  const selection = root.ownerDocument.getSelection();
  if (!selection?.anchorNode || !selection.focusNode || selection.isCollapsed) return null;
  const focus = selectionBoundary(root, view, {
    node: selection.focusNode,
    offset: selection.focusOffset,
  });
  const anchor = selectionBoundary(root, view, {
    node: selection.anchorNode,
    offset: selection.anchorOffset,
  });
  if (!focus || !anchor || anchor.key !== focus.key || anchor.offset === focus.offset) return null;
  return { ...anchor, selectionEnd: focus.offset };
}

type Sinks = {
  /** The selection under this view, or `null` once it is gone. */
  selection?: (sample: PointerSample | null) => void;
  /** The pointer left the document or is over a part without text. */
  gone?: () => void;
};

/**
 * Offer the caret under the pointer, always: a selection never stands in for it. The selection
 * goes to `sinks.selection` as its own range whenever it changes.
 */
export function trackPointer(
  root: HTMLElement,
  readView: () => ReadingAnchor,
  offer: (sample: PointerSample) => void,
  sinks: Sinks = {},
): () => void {
  const move = (event: PointerEvent) => {
    if (event.pointerType === "touch") return;
    const view = readView();
    const point = caretAt(root, event.clientX, event.clientY);
    const sample = point && sampleAt(root, view, point);
    if (sample) offer(sample);
    else sinks.gone?.();
    sinks.selection?.(selectionAt(root, view));
  };
  const selectionChanged = () => sinks.selection?.(selectionAt(root, readView()));
  const leave = (event: PointerEvent) => {
    if (event.pointerType !== "touch") sinks.gone?.();
  };
  root.addEventListener("pointermove", move, { passive: true });
  root.addEventListener("pointerleave", leave);
  root.ownerDocument.addEventListener("selectionchange", selectionChanged);
  return () => {
    root.removeEventListener("pointermove", move);
    root.removeEventListener("pointerleave", leave);
    root.ownerDocument.removeEventListener("selectionchange", selectionChanged);
  };
}
