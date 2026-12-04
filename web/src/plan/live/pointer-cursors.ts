import { useStore } from "jotai/react";
import { useEffect, useState, type RefObject } from "react";

import { docRel } from "@/plan/files/address";
import type { Store } from "@/state/store";

import { CURSOR_FADE_MS, observeCursors, type RemoteCursor } from "./cursor-awareness";
import { followLiveDoc } from "./follow-live-doc";
import { targetFor, type ReadingAnchor, type Target } from "./pointer-anchors";
import { AnchorKind, type PointerSample } from "./pointer-frames";
import { openLiveDoc } from "./provider";
import { pointAt } from "./source-map";

const CURSOR_PASSAGE = "[data-passage][data-src-base]";
const HIDE_MS = 30_000;

export type CursorPointer = {
  person: string;
  source: string;
  cursor: RemoteCursor;
  sample: PointerSample;
  faded: boolean;
};

function passagePath(element: HTMLElement): string {
  return docRel(element.dataset.passage!.split("#")[0]);
}

export function cursorTarget(
  root: HTMLElement,
  view: ReadingAnchor,
  pointer: CursorPointer,
): Target | null {
  const { sample, source } = pointer;
  if (view.mode === "document") return targetFor(root, view, sample);
  if (view.mode === "diff") {
    const raw = (offset: number) => {
      for (const cr of view.carriageReturns ?? []) {
        if (cr > offset) break;
        offset++;
      }
      return offset;
    };
    return targetFor(root, view, {
      ...sample,
      offset: raw(sample.offset),
      selectionEnd: sample.selectionEnd === undefined ? undefined : raw(sample.selectionEnd),
    });
  }
  const passages = [...root.querySelectorAll<HTMLElement>(CURSOR_PASSAGE)];
  for (const passage of passages) {
    if (passagePath(passage) !== source) continue;
    const markdown = passage.querySelector(":scope > .md");
    if (!markdown) continue;
    const base = Number(passage.dataset.srcBase);
    const point = pointAt(markdown, sample.offset - base);
    if (!point) continue;
    const end =
      sample.selectionEnd === undefined ? null : pointAt(markdown, sample.selectionEnd - base);
    return { point, end: end ?? undefined };
  }
  return null;
}

function attachCursorDocument(
  store: Store,
  path: string,
  update: (cursors: RemoteCursor[], text: string) => void,
): () => void {
  let stop: (() => void) | undefined;
  const release = followLiveDoc(openLiveDoc(store, path), (handle, isCurrent) => {
    stop?.();
    update([], "");
    let ready = false;
    let pending = false;
    const publish = () => {
      if (!ready || pending) return;
      pending = true;
      queueMicrotask(() => {
        pending = false;
        if (isCurrent()) update(observer.read(), handle.ytext.toString());
      });
    };
    const observer = observeCursors(handle, publish);
    stop = observer.close;
    void handle.synced.then(
      () => {
        if (!isCurrent()) return;
        ready = true;
        publish();
      },
      () => {},
    );
  });
  return () => {
    stop?.();
    release();
  };
}

function sampleFor(view: ReadingAnchor, path: string, cursor: RemoteCursor): PointerSample {
  return {
    kind: view.mode === "diff" ? AnchorKind.Diff : AnchorKind.Document,
    key: view.mode === "diff" ? `diff:${path}:after` : `doc:${path}`,
    offset: cursor.head,
    selectionEnd: cursor.head === cursor.anchor ? undefined : cursor.anchor,
  };
}

type Snapshot = { cursors: RemoteCursor[]; text: string };

function pathsInView(root: HTMLElement, view: ReadingAnchor, hasSource: boolean) {
  if (view.mode === "concept") {
    return new Set([...root.querySelectorAll<HTMLElement>(CURSOR_PASSAGE)].map(passagePath));
  }
  return new Set(hasSource ? [view.path] : []);
}

function trackDocuments(
  store: Store,
  root: HTMLElement,
  view: ReadingAnchor,
  hasSource: boolean,
  receive: (snapshots: ReadonlyMap<string, Snapshot>) => void,
) {
  const handles = new Map<string, () => void>();
  const snapshots = new Map<string, Snapshot>();
  const refresh = () => {
    const paths = pathsInView(root, view, hasSource);
    for (const [path, close] of handles) {
      if (paths.has(path)) continue;
      close();
      handles.delete(path);
      snapshots.delete(path);
    }
    for (const path of paths) {
      if (handles.has(path)) continue;
      handles.set(
        path,
        attachCursorDocument(store, path, (cursors, text) => {
          snapshots.set(path, { cursors, text });
          receive(new Map(snapshots));
        }),
      );
    }
    receive(new Map(snapshots));
  };
  refresh();
  const observer = view.mode === "concept" ? new MutationObserver(refresh) : null;
  observer?.observe(root, {
    subtree: true,
    childList: true,
    attributes: true,
    attributeFilter: ["data-src-base"],
  });
  return () => {
    observer?.disconnect();
    for (const close of handles.values()) close();
  };
}

function nextCursorExpiry(snapshots: ReadonlyMap<string, Snapshot>, now: number): number {
  let next = Infinity;
  for (const { cursors } of snapshots.values()) {
    for (const { activeAt } of cursors) {
      if (activeAt + CURSOR_FADE_MS > now) next = Math.min(next, activeAt + CURSOR_FADE_MS);
      if (activeAt + HIDE_MS > now) next = Math.min(next, activeAt + HIDE_MS);
    }
  }
  return next;
}

export function useCursorPointers(
  root: RefObject<HTMLElement | null>,
  view: ReadingAnchor,
  source: string | null,
) {
  const store = useStore();
  const [{ snapshots, now }, setCursorState] = useState<{
    snapshots: ReadonlyMap<string, Snapshot>;
    now: number;
  }>({
    snapshots: new Map(),
    now: 0,
  });
  const { mode, path } = view;
  const hasSource = source !== null;
  useEffect(() => {
    const element = root.current;
    if (!element) return;
    return trackDocuments(store, element, { mode, path, column: null }, hasSource, (snapshots) => {
      setCursorState({ snapshots, now: Date.now() });
    });
  }, [store, root, mode, path, hasSource]);
  const next = nextCursorExpiry(snapshots, now);
  useEffect(() => {
    if (next === Infinity) return;
    const timeout = setTimeout(
      () => {
        const time = Date.now();
        setCursorState((current) => ({ ...current, now: time }));
      },
      Math.max(0, next - Date.now()),
    );
    return () => clearTimeout(timeout);
  }, [next, now]);
  const pointers: CursorPointer[] = [];
  for (const [doc, { cursors, text }] of snapshots) {
    if (mode !== "concept" && (doc !== path || source !== text)) continue;
    for (const cursor of cursors) {
      const idle = now - cursor.activeAt;
      if (idle >= HIDE_MS) continue;
      pointers.push({
        person: cursor.user.id,
        source: doc,
        cursor,
        sample: sampleFor(view, doc, cursor),
        faded: idle >= CURSOR_FADE_MS,
      });
    }
  }
  return pointers.sort((a, b) => b.cursor.activeAt - a.cursor.activeAt);
}
