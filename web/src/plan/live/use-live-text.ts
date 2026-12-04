import { useAtomValue, useStore } from "jotai/react";
import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";
import * as Y from "yjs";

import type { DocView } from "@/plan/api/schema-files";
import { getPlanSocket } from "@/plan/api/socket";
import { docRel } from "@/plan/files/address";
import { parseMarkdown } from "@/plan/markdown/markdown";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

import { followLiveDoc } from "./follow-live-doc";
import { keepPlace } from "./keep-place";
import { openLiveDoc, type LiveDocHandle } from "./provider";

type Snapshot = { handle: LiveDocHandle; view: DocView };

/** Follow the editor's handle from acquisition, including while offline recovery is pending. */
export function useLiveHandle(path: string | null): LiveDocHandle | undefined {
  const store = useStore();
  const socket = useAtomValue(planSocketAtom) ?? getPlanSocket(store);
  const [current, setCurrent] = useState<{ store: Store; handle: LiveDocHandle }>();
  const relative = path === null ? null : docRel(path);
  useEffect(() => {
    if (!socket || relative === null) return;
    return followLiveDoc(openLiveDoc(store, relative), (handle) => setCurrent({ store, handle }));
  }, [store, socket, relative]);
  return socket && current?.store === store && current.handle.path === relative
    ? current.handle
    : undefined;
}

function observeSyncedText(handle: LiveDocHandle, publish: () => void) {
  let active = true;
  let synced = false;
  let frame: number | undefined;
  const refresh = () => {
    if (!synced || frame !== undefined) return;
    frame = requestAnimationFrame(() => {
      frame = undefined;
      publish();
    });
  };
  handle.ytext.observe(refresh);
  void handle.synced.then(
    () => {
      if (!active) return;
      synced = true;
      refresh();
    },
    () => {},
  );
  return {
    refresh,
    stop() {
      active = false;
      handle.ytext.unobserve(refresh);
      if (frame !== undefined) cancelAnimationFrame(frame);
    },
  };
}

function watchText(
  initial: LiveDocHandle,
  baseline: RefObject<DocView | null>,
  publish: (snapshot: Snapshot) => void,
) {
  let observer: ReturnType<typeof observeSyncedText>;
  const release = followLiveDoc(initial, (handle) => {
    observer?.stop();
    const anchors = new Map<string, Y.RelativePosition>();
    observer = observeSyncedText(handle, () => {
      const doc = baseline.current;
      if (doc && docRel(doc.path) === handle.path) {
        publish({ handle, view: liveDocView(doc, handle, anchors) });
      }
    });
  });
  return {
    refresh: () => observer.refresh(),
    close() {
      observer.stop();
      release();
    },
  };
}

function useKeepPlace(
  current: Snapshot | null,
  root: RefObject<HTMLElement | null>,
  offsetOf?: (block: HTMLElement) => number,
) {
  const handle = current?.handle;
  const place = useRef<ReturnType<typeof keepPlace> | null>(null);
  useLayoutEffect(() => {
    const content = root.current;
    const scroller = content?.closest<HTMLElement>("[data-reading-scroll], main");
    if (!content || !scroller || !handle) return;
    const tracking = keepPlace(scroller, handle, { root: content, offsetOf });
    place.current = tracking;
    return () => {
      tracking();
      place.current = null;
    };
  }, [handle, root, offsetOf]);
  useLayoutEffect(() => {
    if (current && current.view.text === current.handle.ytext.toString()) place.current?.restore();
  }, [current]);
}

/** Returns the synced document view in hosted mode. */
export function useLiveText(
  doc: DocView | null,
  root: RefObject<HTMLElement | null>,
  offsetOf?: (block: HTMLElement) => number,
): DocView | undefined {
  const store = useStore();
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const socket = useAtomValue(planSocketAtom) ?? getPlanSocket(store);
  const path = hosted && socket && doc !== null ? docRel(doc.path) : null;
  const baseline = useRef(doc);
  const [snapshot, setSnapshot] = useState<(Snapshot & { store: Store }) | null>(null);
  const current =
    path !== null && snapshot?.handle.path === path && snapshot.store === store ? snapshot : null;
  const subscription = useRef<ReturnType<typeof watchText> | null>(null);

  useLayoutEffect(() => {
    baseline.current = doc;
    subscription.current?.refresh();
  }, [doc]);

  // Acquire the reader's reference before the retiring editor's passive cleanup.
  useLayoutEffect(() => {
    if (path === null) return;
    const tracking = watchText(openLiveDoc(store, path), baseline, (next) =>
      setSnapshot({ ...next, store }),
    );
    subscription.current = tracking;
    return () => {
      subscription.current = null;
      tracking.close();
    };
  }, [store, path]);

  useKeepPlace(current, root, offsetOf);
  return current?.view;
}

/** UTF-16 offset of a 1-based line in the full source. */
export function lineStart(text: string, line: number): number {
  let start = 0;
  for (let i = 1; i < line; i++) {
    const newline = text.indexOf("\n", start);
    if (newline < 0) return text.length;
    start = newline + 1;
  }
  return start;
}

type HeadingRange = { line: number; end: number; offset: number };

function headingLines(text: string, lines: string[]) {
  const headings = parseMarkdown(text).children.flatMap((node) =>
    node.type === "heading" && node.position?.start.offset !== undefined
      ? [{ line: node.position.start.line, level: node.depth, offset: node.position.start.offset }]
      : [],
  );
  const bySource = new Map<string, HeadingRange[]>();
  const byOffset = new Map<number, HeadingRange>();
  const ends = Array.from({ length: 6 }, () => lines.length + 1);
  for (const { line, level, offset } of headings.reverse()) {
    const end = ends[level - 1] - 1;
    ends.fill(line, level - 1);
    const key = lines[line - 1].trim();
    const matches = bySource.get(key) ?? [];
    const range = { line, end, offset };
    matches.push(range);
    bySource.set(key, matches);
    byOffset.set(offset, range);
  }
  return { bySource, byOffset };
}

function projectSections(
  doc: DocView,
  handle: LiveDocHandle,
  anchors: Map<string, Y.RelativePosition>,
  headings: ReturnType<typeof headingLines>,
) {
  const original = doc.text.split("\n");
  const tracked = new Map<string, HeadingRange>();
  const claimed = new Set<number>();
  // When a whole heading is deleted its position can resolve to the next surviving heading.
  for (const section of doc.sections.slice().reverse()) {
    const position = anchors.get(section.anchor);
    const at = position && Y.createAbsolutePositionFromRelativePosition(position, handle.ydoc);
    const range = at && headings.byOffset.get(at.index);
    if (range && !claimed.has(range.offset)) {
      tracked.set(section.anchor, range);
      claimed.add(range.offset);
    }
  }
  return doc.sections.flatMap((section) => {
    let range = tracked.get(section.anchor);
    if (!range) {
      const key = original[section.start_line - 1]?.trim() ?? "";
      const matches = headings.bySource.get(key);
      while (matches?.length) {
        const candidate = matches.pop();
        if (candidate && !claimed.has(candidate.offset)) {
          range = candidate;
          break;
        }
      }
    }
    if (!range) return [];
    claimed.add(range.offset);
    anchors.set(section.anchor, Y.createRelativePositionFromTypeIndex(handle.ytext, range.offset));
    return [{ ...section, start_line: range.line, end_line: range.end }];
  });
}

function liveDocView(
  doc: DocView,
  handle: LiveDocHandle,
  anchors: Map<string, Y.RelativePosition>,
): DocView {
  const text = handle.ytext.toString();
  const lines = text.split("\n");
  const sections = projectSections(doc, handle, anchors, headingLines(text, lines));
  if (text === doc.text) return doc;
  const marker = doc.plan
    ? lines.findIndex((line) => line.trim() === "<!-- loom METADATA -->")
    : -1;
  const plan = doc.plan && { ...doc.plan, metadata_line: marker < 0 ? null : marker + 1 };
  return { ...doc, text, sections, plan };
}
