import { useStore } from "jotai/react";
import { useLocation, useNavigate } from "react-router";

import type { LiveLocation, LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { focusComposerAtom } from "@/plan/chat/composer-hooks";
import { roomDraftsAtom } from "@/plan/chat/room-drafts";
import { roomSnapshotAtom, selectRoomAtom } from "@/plan/chat/room-model";
import { screenOfPath } from "@/plan/chat/session-home";
import { revealChat } from "@/plan/chat/sheet-state";
import { sourceHref } from "@/plan/feature/source-href";
import { summaryPathnameOfSource } from "@/plan/feature/spine-model";
import { featureHref } from "@/plan/feature/use-feature";
import { kickoffHref } from "@/plan/new/kickoff-state";
import { featuresAtom, kickoffAtom, kickoffDraftsAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

import { followTargetAtom, sendPresence } from "./presence-atoms";
import { presenceName } from "./person-place";

const PAGE_HREFS = new Map([
  ["Product overview", "product"],
  ["Vision", "vision"],
  ["Plans", "metaplan"],
  ["Coverage", "coverage"],
  ["Findings", "findings"],
]);

function goToDocument(store: Store, feature: string, path: string, summary?: boolean) {
  if (path.split("/").some((part) => !part || part === "." || part === "..")) return null;
  const source = sourceHref(path);
  const checklist = store.get(featuresAtom).find((item) => item.feature === feature);
  return (summary && checklist && summaryPathnameOfSource(checklist, source)) || source;
}

/** Takes the reader to where a person is: their page, their document, or their chat. */
export function useGoTo(feature: string, place: LiveLocation): () => void {
  const store = useStore();
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const home = `/f/${encodeURIComponent(feature)}`;

  return () => {
    if (place.kind === "page") {
      const page = PAGE_HREFS.get(place.label);
      void navigate(page ? featureHref(feature, page) : place.label === "Files" ? "/files" : home);
    } else if (place.kind === "document") {
      const href = goToDocument(store, feature, place.path, place.summary);
      if (href) void navigate(href);
    } else {
      const kickoff =
        store.get(kickoffAtom)?.session === place.id ||
        store.get(kickoffDraftsAtom).some(({ session }) => session === place.id);
      if (kickoff) {
        void navigate(kickoffHref(place.id));
        return;
      }
      if (screenOfPath(pathname).feature !== feature) void navigate(home);
      revealChat(store);
    }
  };
}

/** Follow a person, or stop following them when they are the one followed. */
export function toggleFollow(store: Store, person: string): void {
  const following = store.get(followTargetAtom) === person;
  if (following) store.set(followTargetAtom, null);
  sendPresence(store, {
    type: "live_presence",
    command: "follow",
    target: following ? null : person,
  });
}

/**
 * Starts the open chat's draft with `@<name> ` (a new chat's draft when no chat on this feature is
 * open), addresses the person through the draft's mentions, shows the chat and asks its composer
 * for focus.
 */
export function mentionInChat(store: Store, feature: string, entry: LivePresenceEntry): void {
  const open = store.get(roomSnapshotAtom)?.chat;
  const chat = open && open.feature !== feature ? null : store.get(selectRoomAtom);
  const name = presenceName(entry);
  const mention = `@${name} `;
  const person = { id: entry.person, display_name: name, avatar: entry.avatar };
  store.set(roomDraftsAtom, { feature, chat }, (draft) => ({
    ...draft,
    text: draft.text.startsWith(mention) ? draft.text : mention + draft.text,
    mentions: [...draft.mentions.filter(({ id }) => id !== person.id), person],
  }));
  revealChat(store);
  store.set(focusComposerAtom, true);
}
