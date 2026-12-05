import { useAtomValue } from "jotai/react";
import { useEffect, useId, useRef, useState } from "react";

import type { DocView, FileTree, TreeEntry } from "@/plan/api/schema-files";
import { treeDocs } from "@/plan/files/tree-docs";
import { returnFocusTo } from "@/plan/review/focus-return";
import { serverInfoAtom } from "@/plan/state/atoms";

import { fetchComparison } from "./api";

function containsBrief(entry: TreeEntry, path: string): boolean {
  return entry.path === path || entry.children.some((child) => containsBrief(child, path));
}

function hasScope(doc: DocView, tree: FileTree | null): boolean {
  switch (doc.kind) {
    case "plan":
      return true;
    case "brief":
      return (
        !!tree &&
        treeDocs(tree).some((entry) => entry.kind === "plan" && containsBrief(entry, doc.path))
      );
    case "vision":
    case "section":
    case "note":
    case "metaplan":
      return doc.feature !== null && !doc.misplaced;
    default:
      return false;
  }
}

type Snapshot = { path: string; text: string };
type Saved = Snapshot & { version: string };

// Each read is a full comparison on the server (text read, diff, contributors), so a reader
// makes at most one per document in this window however fast the text changes. A text that
// goes unread has no saved version, and the "changed just now" link falls back to the two texts
// seen while open. Revisit when the server offers a light route for the newest version.
const READ_GAP_MS = 10_000;

function useReadVersion(doc: DocView | null, previous: Snapshot | null, enabled: boolean) {
  const [saved, setSaved] = useState<Saved[]>([]);
  const lastRead = useRef<{ path: string; at: number }>({ path: "", at: 0 });
  const path = doc?.path;
  const text = doc?.text;
  useEffect(() => {
    if (!enabled || path === undefined || text === undefined) return;
    const controller = new AbortController();
    const snapshot = { path, text };
    const visible = text.replace(/\r\n?/g, "\n");
    let timer: ReturnType<typeof setTimeout>;
    async function read(retries: number) {
      // Nobody is reading a hidden tab, and its next visible text starts a new read.
      if (document.visibilityState === "hidden") return;
      lastRead.current = { path: snapshot.path, at: Date.now() };
      const result = await fetchComparison(snapshot.path, {}, controller.signal);
      if (controller.signal.aborted || !result.ok) return;
      const { from, before, after } = result.value;
      // The newest saved version may already have moved past the text on screen.
      if (from && before === visible) {
        setSaved((known) => [
          { ...snapshot, version: from },
          ...known.filter((entry) => entry.path === path && entry.text !== text).slice(0, 1),
        ]);
      } else if (retries > 0 && after === visible) {
        // A write can reach the reading column before its version is published.
        timer = setTimeout(() => void read(retries - 1), 800);
      }
    }
    const last = lastRead.current;
    const wait = last.path === path ? Math.max(0, last.at + READ_GAP_MS - Date.now()) : 0;
    timer = setTimeout(() => void read(2), wait);
    return () => {
      controller.abort();
      clearTimeout(timer);
    };
  }, [enabled, path, text]);
  return saved.find(
    (entry) => entry.path === path && entry.path === previous?.path && entry.text === previous.text,
  )?.version;
}

export function useDocumentHistory(
  doc: DocView | null,
  tree: FileTree | null,
  previous: Snapshot | null,
) {
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const available = hosted && doc !== null && hasScope(doc, tree);
  const from = useReadVersion(doc, previous, available && !doc?.truncated);
  const [path, setPath] = useState<string>();
  const trigger = useRef<HTMLButtonElement>(null);
  const id = useId();
  const open = available && path === doc?.path;
  function close() {
    setPath(undefined);
    returnFocusTo(trigger.current);
  }
  function toggle() {
    if (open) close();
    else if (available) setPath(doc.path);
  }
  return { available, hosted, from, open, id, trigger, toggle, close };
}

export type DocumentHistory = ReturnType<typeof useDocumentHistory>;
