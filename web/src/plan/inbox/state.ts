import { useAtomValue, useStore } from "jotai/react";
import { atom } from "jotai/vanilla";
import { useEffect } from "react";

import { apiGet } from "@/plan/api/client";
import {
  inboxViewSchema,
  type InboxMessage,
  type InboxSummary,
  type InboxView,
} from "@/plan/api/schema-inbox";
import { watchHostedChanges } from "@/plan/review/changed-since-hosted";
import { connectionEpochAtom } from "@/plan/state/atoms";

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

export function summarizeInbox({
  items,
  unread,
}: Pick<InboxView, "items" | "unread">): InboxSummary {
  const counts = new Map<string, number>();
  for (const item of items) {
    if (item.unread && item.feature !== null) {
      counts.set(item.feature, (counts.get(item.feature) ?? 0) + 1);
    }
  }
  return {
    unread,
    waiting: items.filter((item) => item.waiting?.kind === "waiting"),
    per_feature: Array.from(counts, ([feature, count]) => ({ feature, unread: count })),
  };
}

export function useInboxFeed(hosted: boolean): void {
  const store = useStore();
  const epoch = useAtomValue(connectionEpochAtom);
  useEffect(() => {
    if (hosted) return watchHostedChanges(store, inboxChangedAtom);
  }, [store, hosted]);
  useEffect(() => {
    if (!hosted) return;
    const controller = new AbortController();
    const before = store.get(inboxSummaryAtom);
    void fetchInbox(controller.signal).then((result) => {
      // A newer push already has the summary this request was meant to recover.
      if (controller.signal.aborted || store.get(inboxSummaryAtom) !== before || !result.ok) return;
      store.set(inboxSummaryAtom, summarizeInbox(result.value));
      store.set(inboxRefreshAtom, (revision) => revision + 1);
    });
    return () => controller.abort();
  }, [store, hosted, epoch]);
}
