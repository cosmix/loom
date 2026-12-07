import { useLayoutEffect } from "react";

import type { Store } from "@/state/store";

import { applyView, leaderEdge, loadEditorLookup, watchReadingRoot } from "./follow-scroll";
import type { FollowView } from "./follow-wire";
import { followTargetAtom } from "./presence-atoms";

/**
 * The quiet line that marks where the leader's view ends in a follower's taller view, in the
 * banner's colour frame. It takes no pointer input and is hidden from assistive technology: the
 * banner already says whom this tab follows.
 */
function edgeMarker(colour: string) {
  let line: HTMLElement | null = null;
  return {
    place(end: FollowView["end"]) {
      const edge = leaderEdge(end);
      if (!edge) {
        line?.remove();
        line = null;
        return;
      }
      if (!line) {
        line = document.createElement("div");
        line.className = "live-follow-edge";
        line.setAttribute("aria-hidden", "true");
        line.style.setProperty("--follow-colour", colour);
        document.body.append(line);
      }
      line.style.top = `${edge.top}px`;
      line.style.left = `${edge.left}px`;
      line.style.width = `${edge.width}px`;
    },
    remove() {
      line?.remove();
      line = null;
    },
  };
}

/** Calls `onResize` when the window or the reading region changes size. */
function watchSize(onResize: () => void): () => void {
  window.addEventListener("resize", onResize);
  const region = document.querySelector("[data-reading-scroll]") ?? document.querySelector("main");
  const observer = typeof ResizeObserver === "function" ? new ResizeObserver(onResize) : null;
  if (region) observer?.observe(region);
  return () => {
    window.removeEventListener("resize", onResize);
    observer?.disconnect();
  };
}

/**
 * Shows the followed view's span once the page can show it (`applyView` holds the rule), and
 * again whenever the reading root changes under it until the next view (cited pages and runs load
 * after the first apply and move the text) or this tab's own window or reading region changes
 * size. At most one apply runs per animation frame. The editor scrolls itself as its document
 * loads, so it is applied once. Other scrolls only move the edge marker: a scroll of the
 * follower's own ends the follow (follow-input.ts), and one the page makes is not fought.
 */
function mirror(store: Store, target: string, view: FollowView, colour: string): () => void {
  const { editor, end } = view;
  const edge = edgeMarker(colour);
  let active = true;
  let frame = 0;
  let editorReady = !editor;
  let reapplying = false;
  const schedule = (reapply = true) => {
    reapplying ||= reapply;
    if (!active || !editorReady || frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      const apply = reapplying;
      reapplying = false;
      if (store.get(followTargetAtom) !== target) return edge.remove();
      if (apply && applyView(view, editor) && editor) stopWatching();
      edge.place(end);
    });
  };
  const reapply = () => schedule();
  const moved = () => schedule(false);
  const stopWatching = watchReadingRoot(editor, reapply);
  const stopSizing = watchSize(reapply);
  document.addEventListener("scroll", moved, { capture: true, passive: true });
  if (editor) {
    void loadEditorLookup().then(
      () => {
        editorReady = true;
        reapply();
      },
      () => undefined,
    );
  }
  reapply();
  return () => {
    active = false;
    stopWatching();
    stopSizing();
    document.removeEventListener("scroll", moved, true);
    cancelAnimationFrame(frame);
    edge.remove();
  };
}

export function useViewMirror(
  store: Store,
  target: string | null,
  view: FollowView | null,
  colour: string,
) {
  useLayoutEffect(
    () => (target && view ? mirror(store, target, view, colour) : undefined),
    [colour, store, target, view],
  );
}
