import * as Y from "yjs";

import type { LiveDocHandle } from "./provider";

const BLOCK = "[data-src-start][data-src-end]";

type View = {
  root: HTMLElement;
  offsetOf?: (block: HTMLElement) => number;
};

function visibleBlock(root: HTMLElement, top: number, bottom: number) {
  let first: HTMLElement | null = null;
  for (const block of root.querySelectorAll<HTMLElement>(BLOCK)) {
    if (first && !first.contains(block)) break;
    const rect = block.getBoundingClientRect();
    if (rect.bottom > top && rect.top < bottom && rect.bottom > rect.top) first = block;
  }
  return first;
}

function blockAt({ root, offsetOf }: View, index: number) {
  let covered: HTMLElement | undefined;
  let following: HTMLElement | undefined;
  let previous: HTMLElement | undefined;
  for (const block of root.querySelectorAll<HTMLElement>(BLOCK)) {
    const base = offsetOf?.(block) ?? 0;
    const start = base + Number(block.dataset.srcStart);
    const end = base + Number(block.dataset.srcEnd);
    if (start <= index) previous = block;
    if (start <= index && index < end) covered = block;
    else if (index < start) following ??= block;
  }
  return covered ?? following ?? previous;
}

function watchDom(scroller: HTMLElement, restore: () => void): MutationObserver {
  const observer = new MutationObserver(restore);
  observer.observe(scroller, {
    subtree: true,
    childList: true,
    attributes: true,
    characterData: true,
  });
  return observer;
}

/** Call restore after the view commits, or omit view to track DOM mutations in the scroller. */
export function keepPlace(
  scroller: HTMLElement,
  { ydoc, ytext }: Pick<LiveDocHandle, "ydoc" | "ytext">,
  view?: View,
): (() => void) & { restore(): void } {
  const scope = view ?? { root: scroller };
  let anchor: { position: Y.RelativePosition; pixels: number } | undefined;
  let sawTextChange = false;
  // Reading geometry forces a layout, so remote keystrokes inside one frame share one read.
  let frame: number | undefined;
  const capture = () => {
    if (anchor || frame !== undefined) return;
    frame = requestAnimationFrame(() => {
      frame = undefined;
    });
    const { top, bottom } = scroller.getBoundingClientRect();
    const block = visibleBlock(scroller, top, bottom);
    if (!block || !scope.root.contains(block)) return;
    const index = Number(block.dataset.srcStart) + (scope.offsetOf?.(block) ?? 0);
    if (index < 0 || index >= ytext.length) return;
    anchor = {
      position: Y.createRelativePositionFromTypeIndex(ytext, index),
      pixels: block.getBoundingClientRect().top - top,
    };
  };
  const mark = () => {
    sawTextChange = anchor !== undefined;
  };
  const after = () => {
    if (!sawTextChange) anchor = undefined;
  };
  const restore = () => {
    if (!anchor || !sawTextChange) return;
    const { position, pixels } = anchor;
    anchor = undefined;
    sawTextChange = false;
    const resolved = Y.createAbsolutePositionFromRelativePosition(position, ydoc);
    if (!resolved) return;
    const block = blockAt(scope, resolved.index);
    if (!block) return;
    const top = scroller.getBoundingClientRect().top;
    scroller.scrollTop += block.getBoundingClientRect().top - top - pixels;
  };
  const observer = view ? null : watchDom(scroller, restore);
  ydoc.on("beforeTransaction", capture);
  ytext.observe(mark);
  ydoc.on("afterTransaction", after);
  const dispose = () => {
    observer?.disconnect();
    if (frame !== undefined) cancelAnimationFrame(frame);
    ydoc.off("beforeTransaction", capture);
    ytext.unobserve(mark);
    ydoc.off("afterTransaction", after);
  };
  return Object.assign(dispose, { restore });
}
