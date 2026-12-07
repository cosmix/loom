import { useAtomValue, useStore } from "jotai/react";
import { useEffect, useReducer, useRef, useState } from "react";

import { apiPost } from "@/plan/api/client";
import { inboxOkSchema, type InboxCounts, type InboxItemView } from "@/plan/api/schema-inbox";

import { applyInboxSummaryAtom, fetchInbox, inboxRefreshAtom, inboxSummaryAtom } from "./state";

export function useInboxList() {
  const store = useStore();
  const revision = useAtomValue(inboxRefreshAtom);
  const [attempt, retry] = useReducer((current: number) => current + 1, 0);
  const [state, setState] = useState<{
    items?: InboxItemView[];
    revision?: number;
    error?: string;
  }>({});
  useEffect(() => {
    const controller = new AbortController();
    const before = store.get(inboxSummaryAtom);
    void fetchInbox(controller.signal).then((result) => {
      if (controller.signal.aborted || revision !== store.get(inboxRefreshAtom)) return;
      if (result.ok) {
        setState({ items: result.value.items, revision });
        if (store.get(inboxSummaryAtom) === before)
          store.set(applyInboxSummaryAtom, result.value.summary);
      } else {
        setState((current) => ({ ...current, error: result.message }));
      }
    });
    return () => controller.abort();
  }, [store, revision, attempt]);
  return { ...state, retry };
}

type ReadAction = { keys: string[]; read: boolean } | null;
type Failure = { message: string; retry: () => void };

/**
 * The summary as the server will push it once this mark commits. Items past the listed newest
 * ones are unknown here, so only listed items move the counts; the pushed summary settles the rest.
 */
export function readSummary(
  summary: InboxCounts,
  items: InboxItemView[],
  action: ReadAction,
): InboxCounts {
  const keys = new Set(action?.keys);
  const changes = (item: InboxItemView) => action === null || keys.has(item.key);
  const unread = action !== null && !action.read;
  const waiting = summary.waiting.map((item) => (changes(item) ? { ...item, unread } : item));
  if (action === null) return { unread: 0, waiting, per_feature: [] };
  const counts = new Map(summary.per_feature.map(({ feature, unread }) => [feature, unread]));
  let total = summary.unread;
  for (const item of items.filter((item) => changes(item) && item.unread !== unread)) {
    const step = unread ? 1 : -1;
    total += step;
    // The server counts no feature for standalone documents (empty name).
    if (item.feature) counts.set(item.feature, (counts.get(item.feature) ?? 0) + step);
  }
  const per_feature = Array.from(counts, ([feature, count]) => ({ feature, unread: count }))
    .filter((entry) => entry.unread > 0)
    .sort((a, b) => a.feature.localeCompare(b.feature));
  return { unread: Math.max(total, 0), waiting, per_feature };
}

export function useInboxRead(items: InboxItemView[] | undefined, revision: number | undefined) {
  const store = useStore();
  const inFlight = useRef(false);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<Failure>();
  async function mark(action: ReadAction, onSuccess?: () => void) {
    if (inFlight.current) return;
    inFlight.current = true;
    setBusy(true);
    setFailure(undefined);
    const before = store.get(inboxSummaryAtom);
    const path = action ? "/api/inbox/read" : "/api/inbox/read-all";
    const result = await apiPost(path, action ?? {}, inboxOkSchema, { contentType: "json" });
    inFlight.current = false;
    setBusy(false);
    if (!result.ok) {
      setFailure({ message: result.message, retry: () => void mark(action, onSuccess) });
      return;
    }
    if (items && store.get(inboxSummaryAtom) === before && store.get(inboxRefreshAtom) === revision)
      store.set(inboxSummaryAtom, readSummary(before, items, action));
    store.set(inboxRefreshAtom, (revision) => revision + 1);
    onSuccess?.();
  }
  return { busy, failure, mark };
}
