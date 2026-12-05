import { useAtomValue, useStore } from "jotai/react";
import { useEffect, useReducer, useRef, useState } from "react";

import { apiPost } from "@/plan/api/client";
import { inboxOkSchema, type InboxItemView } from "@/plan/api/schema-inbox";

import { fetchInbox, inboxRefreshAtom, inboxSummaryAtom, summarizeInbox } from "./state";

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
          store.set(inboxSummaryAtom, summarizeInbox(result.value));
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

function readSummary(items: InboxItemView[], action: ReadAction) {
  const keys = new Set(action?.keys);
  const updated = items.map((item) =>
    action === null || keys.has(item.key) ? { ...item, unread: action?.read === false } : item,
  );
  return summarizeInbox({
    items: updated,
    unread: updated.filter((item) => item.unread).length,
  });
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
      store.set(inboxSummaryAtom, readSummary(items, action));
    store.set(inboxRefreshAtom, (revision) => revision + 1);
    onSuccess?.();
  }
  return { busy, failure, mark };
}
