import { sampleAt, type ReadingAnchor, type TextPoint } from "./pointer-anchors";
import { mouseSampleAt } from "./pointer-box";
import { SAMPLE_INTERVAL_MS, type MouseSample, type PointerSample } from "./pointer-frames";
import { watchPointerLayout } from "./pointer-layout";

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
  /** The pointer left the document, the tab was hidden, or the document has no text. */
  gone?: () => void;
};

/**
 * Offer where the mouse is over the document, always: a selection never stands in for it. The
 * position is re-measured when the layout changes under a still mouse (scroll, resize, a summary
 * opening or folding). The selection goes to `sinks.selection` as its own range whenever it
 * changes. Measuring reads layout, so a moving mouse or a changing layout is measured once per
 * sample interval (at once, then once more for where it came to rest), the rate the sender
 * transmits at, not on every pointer event.
 */
export function trackPointer(
  root: HTMLElement,
  readView: () => ReadingAnchor,
  offer: (sample: MouseSample) => void,
  sinks: Sinks = {},
): () => void {
  const doc = root.ownerDocument;
  let mouse: { x: number; y: number } | null = null;
  const place = (x: number, y: number, hit: Element) => {
    const sample = mouseSampleAt(root, readView(), x, y, hit);
    if (sample) offer(sample);
    else sinks.gone?.();
  };
  let measuredAt = -Infinity;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const stopTimer = () => {
    clearTimeout(timer);
    timer = undefined;
  };
  const measure = (hit: Element) => {
    stopTimer();
    measuredAt = performance.now();
    if (!mouse) return;
    place(mouse.x, mouse.y, hit);
    sinks.selection?.(selectionAt(root, readView()));
  };
  /** The element under the held mouse as of now: a mouse that moved on is read when measured. */
  const hitAtMouse = () => {
    const hit = mouse && doc.elementFromPoint?.(mouse.x, mouse.y);
    return hit && root.contains(hit) ? hit : root;
  };
  /** Measure at once when the interval has passed, else once more when it has. */
  const settle = (hit: Element | undefined) => {
    const wait = measuredAt + SAMPLE_INTERVAL_MS - performance.now();
    if (wait <= 0) return measure(hit ?? hitAtMouse());
    timer ??= setTimeout(() => measure(hitAtMouse()), Math.ceil(wait));
  };
  const move = (event: PointerEvent) => {
    if (event.pointerType === "touch") return;
    mouse = { x: event.clientX, y: event.clientY };
    settle(event.target instanceof Element ? event.target : root);
  };
  // The document moved under a still mouse (scroll, resize, a run opening or folding): the
  // fractions sent before refer to a layout that is gone.
  const relaid = () => {
    if (mouse) settle(undefined);
  };
  const leave = (event: PointerEvent) => {
    if (event.pointerType === "touch") return;
    mouse = null;
    stopTimer();
    sinks.gone?.();
  };
  const hidden = () => {
    if (doc.visibilityState !== "hidden") return;
    mouse = null;
    stopTimer();
    sinks.gone?.();
  };
  const selectionChanged = () => sinks.selection?.(selectionAt(root, readView()));
  root.addEventListener("pointermove", move, { passive: true });
  root.addEventListener("pointerleave", leave);
  const unwatch = watchPointerLayout(root, relaid);
  doc.addEventListener("visibilitychange", hidden);
  doc.addEventListener("selectionchange", selectionChanged);
  return () => {
    stopTimer();
    unwatch();
    root.removeEventListener("pointermove", move);
    root.removeEventListener("pointerleave", leave);
    doc.removeEventListener("visibilitychange", hidden);
    doc.removeEventListener("selectionchange", selectionChanged);
  };
}
