import { useAtomValue, useStore } from "jotai/react";
import { atom } from "jotai/vanilla";
import { useEffect, useMemo, useState } from "react";

import { connectionEpochAtom } from "@/plan/state/atoms";

import { getComments } from "./api";
import {
  applyCommentsMessageAtom,
  commentsByFeatureAtom,
  newestThreads,
  threadsForDocument,
  useDocumentThreads,
} from "./state";

const standaloneThreadsAtom = atom((get) => get(commentsByFeatureAtom).get("")?.threads);
type ReadState = { loading: boolean; error?: string };

function useStandaloneThreads(path: string | null) {
  const store = useStore();
  const epoch = useAtomValue(connectionEpochAtom);
  const current = useAtomValue(standaloneThreadsAtom);
  const [state, setState] = useState<ReadState>({ loading: true });
  const threads = useMemo(
    () => (path && current ? threadsForDocument(newestThreads(current.values()), path) : []),
    [current, path],
  );

  useEffect(() => {
    if (path === null) return;
    const controller = new AbortController();
    async function read(docPath: string) {
      // This route needs the document path to identify a standalone target.
      while (!controller.signal.aborted) {
        const before = store.get(standaloneThreadsAtom);
        const result = await getComments("", docPath, controller.signal);
        if (controller.signal.aborted) return;
        if (before !== store.get(standaloneThreadsAtom)) continue;
        if (!result.ok) {
          setState({ loading: false, error: result.message });
          return;
        }
        const { threads } = result.value;
        const ids = new Set(threads.map((thread) => thread.id));
        const old = before ? threadsForDocument([...before.values()], docPath) : [];
        for (const { id } of old) {
          if (!ids.has(id)) {
            store.set(applyCommentsMessageAtom, {
              type: "comments",
              event: "thread_gone",
              feature: "",
              id,
            });
          }
        }
        for (const thread of threads) {
          store.set(applyCommentsMessageAtom, {
            type: "comments",
            event: "thread",
            feature: "",
            thread,
          });
        }
        setState({ loading: false });
        return;
      }
    }
    void read(path);
    return () => controller.abort();
  }, [epoch, path, store]);
  return { ...state, threads };
}

export function useMarginThreads(feature: string, path: string) {
  const comments = useDocumentThreads(feature || null, path);
  const standalone = useStandaloneThreads(feature === "" ? path : null);
  return feature === "" ? standalone : comments;
}
