import { atom } from "jotai/vanilla";
import { useAtomValue, useSetAtom } from "jotai/react";
import { selectAtom } from "jotai/vanilla/utils";
import { useEffect, useMemo } from "react";

import type { CommentsMessage, DocCount, ThreadView } from "@/plan/api/schema-comments";
import { repoRel } from "@/plan/files/address";
import { connectionEpochAtom, serverInfoAtom } from "@/plan/state/atoms";

import { getComments } from "./api";

type PendingRead = {
  epoch: number;
  touched: ReadonlySet<string>;
  hasPushedCounts: boolean;
};

type FeatureCommentsState = {
  threads: ReadonlyMap<string, ThreadView>;
  counts: ReadonlyMap<string, number>;
  loadedEpoch?: number;
  pending?: PendingRead;
  error?: string;
};

const empty: FeatureCommentsState = { threads: new Map(), counts: new Map() };
export const commentsByFeatureAtom = atom<ReadonlyMap<string, FeatureCommentsState>>(new Map());

const storeFeatureAtom = atom(null, (get, set, feature: string, value: FeatureCommentsState) => {
  const features = new Map(get(commentsByFeatureAtom));
  features.set(feature, value);
  set(commentsByFeatureAtom, features);
});

function countsByPath(counts: DocCount[]) {
  return new Map(counts.map(({ doc_path, open }) => [doc_path, open]));
}

export const applyCommentsMessageAtom = atom(null, (get, set, message: CommentsMessage) => {
  const { feature } = message;
  const current = get(commentsByFeatureAtom).get(feature) ?? empty;
  const pending = current.pending;
  if (message.event === "counts") {
    set(storeFeatureAtom, feature, {
      ...current,
      counts: countsByPath(message.docs),
      pending: pending && { ...pending, hasPushedCounts: true },
    });
    return;
  }
  const id = message.event === "thread" ? message.thread.id : message.id;
  const threads = new Map(current.threads);
  if (message.event === "thread") threads.set(id, message.thread);
  else threads.delete(id);
  set(storeFeatureAtom, feature, {
    ...current,
    threads,
    pending: pending && { ...pending, touched: new Set([...pending.touched, id]) },
  });
});

export const loadCommentsAtom = atom(null, async (get, set, feature: string) => {
  const epoch = get(connectionEpochAtom);
  const current = get(commentsByFeatureAtom).get(feature) ?? empty;
  if (current.loadedEpoch === epoch || current.pending?.epoch === epoch) return;
  const pending = { epoch, touched: new Set<string>(), hasPushedCounts: false };
  set(storeFeatureAtom, feature, { ...current, pending, error: undefined });
  const result = await getComments(feature);
  const latest = get(commentsByFeatureAtom).get(feature);
  if (latest?.pending?.epoch !== epoch) return;
  if (!result.ok) {
    set(storeFeatureAtom, feature, { ...latest, pending: undefined, error: result.message });
    return;
  }

  const threads = new Map(result.value.threads.map((thread) => [thread.id, thread]));
  // Keep the latest value of each thread touched by a push, including deletions.
  for (const id of latest.pending.touched) {
    const pushed = latest.threads.get(id);
    if (pushed) threads.set(id, pushed);
    else threads.delete(id);
  }
  set(storeFeatureAtom, feature, {
    threads,
    counts: latest.pending.hasPushedCounts ? latest.counts : countsByPath(result.value.counts),
    loadedEpoch: epoch,
  });
});

/** Counts and panels share a feature read on first use and after the socket resyncs. */
export function useLoadComments(feature: string | null | undefined) {
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const epoch = useAtomValue(connectionEpochAtom);
  const load = useSetAtom(loadCommentsAtom);
  useEffect(() => {
    if (hosted && feature != null) void load(feature);
  }, [epoch, feature, hosted, load]);
  return hosted && feature != null;
}

export function newestThreads(threads: Iterable<ThreadView>) {
  return Array.from(threads).sort(
    (a, b) => Date.parse(b.last_activity_at) - Date.parse(a.last_activity_at),
  );
}

export function useFeatureComments(feature: string | null | undefined) {
  const hosted = useLoadComments(feature);
  const featureAtom = useMemo(
    () => selectAtom(commentsByFeatureAtom, (features) => features.get(feature ?? "") ?? empty),
    [feature],
  );
  const current = useAtomValue(featureAtom);
  const threads = useMemo(
    () => (hosted ? newestThreads(current.threads.values()) : []),
    [current.threads, hosted],
  );
  return {
    threads,
    loading: hosted && current.loadedEpoch === undefined && current.error === undefined,
    error: hosted ? current.error : undefined,
  };
}

export function threadsForDocument(threads: ThreadView[], docPath: string): ThreadView[] {
  const path = repoRel(docPath);
  return threads.filter(
    (thread) =>
      thread.doc_path === path || thread.anchors.some((anchor) => anchor.doc_path === path),
  );
}

export function useDocumentThreads(feature: string | null | undefined, docPath: string) {
  const comments = useFeatureComments(feature);
  const threads = useMemo(
    () => threadsForDocument(comments.threads, docPath),
    [comments.threads, docPath],
  );
  return { ...comments, threads };
}

export function useCommentCount(feature: string | null | undefined, docPath: string) {
  const hosted = useLoadComments(feature);
  const path = repoRel(docPath);
  const countAtom = useMemo(
    () =>
      selectAtom(commentsByFeatureAtom, (features) =>
        features.get(feature ?? "")?.counts.get(path),
      ),
    [feature, path],
  );
  const count = useAtomValue(countAtom);
  return hosted ? (count ?? 0) : null;
}
