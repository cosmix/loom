import { useStore } from "jotai/react";
import { atom } from "jotai/vanilla";
import { useEffect } from "react";

import { apiGet } from "@/plan/api/client";
import { inboxViewSchema, type InboxMessage, type InboxSummary } from "@/plan/api/schema-inbox";
import { watchHostedChanges } from "@/plan/review/changed-since-hosted";

export const inboxSummaryAtom = atom<InboxSummary>({ unread: 0, waiting: [], per_feature: [] });
export const inboxRefreshAtom = atom(0);
export const inboxChangedAtom = atom<ReadonlyMap<string, number>>(new Map());

export const applyInboxMessageAtom = atom(null, (get, set, message: InboxMessage) => {
  if (message.event === "changed") {
    const changed = new Map(get(inboxChangedAtom));
    changed.set(message.feature, (changed.get(message.feature) ?? 0) + 1);
    set(inboxChangedAtom, changed);
  } else {
    const { unread, waiting, per_feature } = message;
    set(inboxSummaryAtom, { unread, waiting, per_feature });
    set(inboxRefreshAtom, (revision) => revision + 1);
  }
});

export function fetchInbox(signal?: AbortSignal) {
  return apiGet("/api/inbox", inboxViewSchema, signal);
}

/**
 * Watch the changed-since feed. The summary needs no fetch: the server pushes one to every
 * connection it opens, a reconnect included.
 */
export function useInboxFeed(hosted: boolean): void {
  const store = useStore();
  useEffect(() => {
    if (hosted) return watchHostedChanges(store, inboxChangedAtom);
  }, [store, hosted]);
}
