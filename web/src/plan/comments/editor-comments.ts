import { useEffect, useRef, type RefObject } from "react";

import type { ThreadView } from "@/plan/api/schema-comments";
import type { watchCommentEditor } from "@/plan/editor/codemirror";
import { loadCodeMirror } from "@/plan/editor/load";
import { docRel } from "@/plan/files/address";

function editorRanges(threads: ThreadView[], path: string) {
  return threads.flatMap(({ id, anchors, state }) =>
    state === "open"
      ? anchors.flatMap(({ doc_path, placement, start, end, quote }) =>
          doc_path === path && placement === "anchored" && start !== null && end !== null
            ? [{ id, from: start, to: end, quote }]
            : [],
        )
      : [],
  );
}

export function useEditorComments(
  container: RefObject<HTMLElement | null> | undefined,
  path: string,
  threads: ThreadView[],
  onOpen: (id: string, marker: HTMLElement) => void,
) {
  const connection = useRef<ReturnType<typeof watchCommentEditor>>(null);
  const latest = useRef({ threads, onOpen });
  latest.current = { threads, onOpen };

  useEffect(() => {
    const root = container?.current;
    if (!root) return;
    let active = true;
    void loadCodeMirror()
      .then((module) => {
        if (!active) return;
        connection.current = module.watchCommentEditor(root, docRel(path), (id, marker) =>
          latest.current.onOpen(id, marker),
        );
        connection.current.setRanges(editorRanges(latest.current.threads, path));
      })
      .catch(() => {
        // The source editor reports its own load failure.
      });
    return () => {
      active = false;
      connection.current?.close();
      connection.current = null;
    };
  }, [container, path]);

  const previous = useRef<{ path: string; threads: ThreadView[] }>(null);
  useEffect(() => {
    const prior = previous.current;
    if (
      prior?.path === path &&
      prior.threads.length === threads.length &&
      threads.every((thread, index) => thread === prior.threads[index])
    )
      return;
    previous.current = { path, threads };
    connection.current?.setRanges(editorRanges(threads, path));
  }, [path, threads]);
  return (id: string) => connection.current?.readPassage(id);
}
