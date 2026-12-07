import type { ReadingAnchor } from "./pointer-anchors";
import { mouseSampleAt } from "./pointer-box";
import { SAMPLE_INTERVAL_MS, type MouseSample, type SelectionSample } from "./pointer-frames";
import { watchPointerLayout } from "./pointer-layout";
import { selectionAt } from "./pointer-selection";

type Mouse = { x: number; y: number };

type Sinks = {
  /** The selection under this view, or `null` once it is gone. */
  selection?: (sample: SelectionSample | null) => void;
  /** The mouse left the document or has no text to measure from; the selection stays. */
  left?: () => void;
  /** The tab was hidden: the pointer and the selection stop showing. */
  gone?: () => void;
};

/**
 * Where the held mouse is measured, at most once per sample interval: at once when the interval
 * has passed, else once more when it has, so the last place the mouse came to rest is measured.
 */
function mouseSampler(root: HTMLElement, measure: (mouse: Mouse, hit: Element) => void) {
  const doc = root.ownerDocument;
  let mouse: Mouse | null = null;
  let measuredAt = -Infinity;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const stop = () => {
    clearTimeout(timer);
    timer = undefined;
  };
  const run = (hit: Element) => {
    stop();
    measuredAt = performance.now();
    if (mouse) measure(mouse, hit);
  };
  /** The element under the held mouse as of now: a mouse that moved on is read when measured. */
  const hitAtMouse = () => {
    const hit = mouse && doc.elementFromPoint?.(mouse.x, mouse.y);
    return hit && root.contains(hit) ? hit : root;
  };
  const settle = (hit: Element | undefined) => {
    const wait = measuredAt + SAMPLE_INTERVAL_MS - performance.now();
    if (wait <= 0) return run(hit ?? hitAtMouse());
    timer ??= setTimeout(() => run(hitAtMouse()), Math.ceil(wait));
  };
  return {
    moved(x: number, y: number, hit: Element) {
      mouse = { x, y };
      settle(hit);
    },
    /** The document moved under a still mouse: the fractions sent before are out of date. */
    relaid() {
      if (mouse) settle(undefined);
    },
    forget() {
      mouse = null;
      stop();
    },
    stop,
  };
}

/**
 * Offer where the mouse is over the document, always: a selection never stands in for it. The
 * position is re-measured when the layout changes under a still mouse (scroll, resize, a summary
 * opening or folding). The selection goes to `sinks.selection` as its own range whenever it
 * changes, and stays shown while the mouse is away; a hidden tab withdraws both and shows the
 * selection again when it is visible. Measuring reads layout, so a moving mouse or a changing
 * layout is measured once per sample interval (at once, then once more for where it came to
 * rest), the rate the sender transmits at, not on every pointer event.
 */
export function trackPointer(
  root: HTMLElement,
  readView: () => ReadingAnchor,
  offer: (sample: MouseSample) => void,
  sinks: Sinks = {},
): () => void {
  const doc = root.ownerDocument;
  const sampler = mouseSampler(root, (mouse, hit) => {
    const sample = mouseSampleAt(root, readView(), mouse.x, mouse.y, hit);
    if (sample) offer(sample);
    else sinks.left?.();
    sinks.selection?.(selectionAt(root, readView()));
  });
  const move = (event: PointerEvent) => {
    if (event.pointerType === "touch") return;
    sampler.moved(
      event.clientX,
      event.clientY,
      event.target instanceof Element ? event.target : root,
    );
  };
  const leave = (event: PointerEvent) => {
    if (event.pointerType === "touch") return;
    sampler.forget();
    sinks.left?.();
  };
  const selectionChanged = () => sinks.selection?.(selectionAt(root, readView()));
  const hidden = () => {
    if (doc.visibilityState !== "hidden") return selectionChanged();
    sampler.forget();
    sinks.gone?.();
  };
  root.addEventListener("pointermove", move, { passive: true });
  root.addEventListener("pointerleave", leave);
  const unwatch = watchPointerLayout(root, sampler.relaid);
  doc.addEventListener("visibilitychange", hidden);
  doc.addEventListener("selectionchange", selectionChanged);
  return () => {
    sampler.stop();
    unwatch();
    root.removeEventListener("pointermove", move);
    root.removeEventListener("pointerleave", leave);
    doc.removeEventListener("visibilitychange", hidden);
    doc.removeEventListener("selectionchange", selectionChanged);
  };
}
