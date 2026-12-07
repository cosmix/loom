import { useStore } from "jotai/react";
import { atom } from "jotai/vanilla";
import { useEffect } from "react";

import { apiGet } from "@/plan/api/client";
import {
  inboxViewSchema,
  type InboxCounts,
  type InboxMessage,
  type InboxSummary,
} from "@/plan/api/schema-inbox";
import { applyChatMentionsAtom, watchChatMentions } from "@/plan/chat/mention-arrival";
import { watchHostedChanges } from "@/plan/review/changed-since-hosted";

export const inboxSummaryAtom = atom<InboxCounts>({ unread: 0, waiting: [], per_feature: [] });
export const inboxRefreshAtom = atom(0);
export const inboxChangedAtom = atom<ReadonlyMap<string, number>>(new Map());

/** Takes a summary, from a frame or a fetch: the counts, and the chats that mention the person. */
export const applyInboxSummaryAtom = atom(null, (_get, set, summary: InboxSummary) => {
  const { unread, waiting, per_feature, chat_mentions } = summary;
  set(inboxSummaryAtom, { unread, waiting, per_feature });
  set(
    applyChatMentionsAtom,
    chat_mentions.map(({ authors, ...mention }) => ({ ...mention, by: authors })),
  );
});

export const applyInboxMessageAtom = atom(null, (get, set, message: InboxMessage) => {
  if (message.event === "changed") {
    const changed = new Map(get(inboxChangedAtom));
    changed.set(message.feature, (changed.get(message.feature) ?? 0) + 1);
    set(inboxChangedAtom, changed);
  } else {
    set(applyInboxSummaryAtom, message);
    set(inboxRefreshAtom, (revision) => revision + 1);
  }
});

export function fetchInbox(signal?: AbortSignal) {
  return apiGet("/api/inbox", inboxViewSchema, signal);
}

/**
 * Watch the changed-since feed and the chat mentions the summary brings. The summary needs no
 * fetch: the server pushes one to every connection it opens, a reconnect included. The mentions go
 * when the feed stops (hosted off, or the planner unmounts on sign-out).
 */
export function useInboxFeed(hosted: boolean): void {
  const store = useStore();
  useEffect(() => {
    if (!hosted) return;
    const stopChanges = watchHostedChanges(store, inboxChangedAtom);
    const stopMentions = watchChatMentions(store);
    return () => {
      stopChanges();
      stopMentions();
    };
  }, [store, hosted]);
}
