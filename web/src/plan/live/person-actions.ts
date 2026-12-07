import { useStore } from "jotai/react";
import { useLocation, useNavigate } from "react-router";

import type { LiveLocation, LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { focusComposerAtom } from "@/plan/chat/composer-hooks";
import { roomDraftsAtom } from "@/plan/chat/room-drafts";
import { roomListsAtom, roomSnapshotAtom, selectRoomAtom } from "@/plan/chat/room-model";
import { screenAtom } from "@/plan/chat/screen";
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

/** How long a Go to waits for its navigation and the feature's room list before giving up. */
const ROOM_WAIT_MS = 10_000;

/** The one pending `openRoom` watch of each store: stops it. */
const pendingWatches = new WeakMap<Store, () => void>();

/**
 * Opens `chat` as a room once this tab's screen is `feature`'s and the feature's room list holds
 * it: the screen closes the previous feature's room when a route lands, so a selection made before
 * that is lost. A list that does not hold the chat yet may be older than it (a chat started
 * moments ago), so the watch goes on until the list does; a chat it never holds is a kickoff or a
 * solo session, no room. The watch ends when the room is selected, when the screen lands on another
 * feature, when the reader selects another chat themselves, when a later `openRoom` replaces it, or
 * after `ROOM_WAIT_MS`, so a navigation that never happens (a leave guard refusing it) leaves no
 * subscription behind. The feature switch this waits for clears the selection to null; only a
 * different chat selected counts as the reader's own choice, a null does not.
 */
export function openRoom(store: Store, feature: string, chat: string): void {
  pendingWatches.get(store)?.();
  revealChat(store);
  const settled = (): boolean => {
    if (store.get(screenAtom)?.feature !== feature) return false;
    const held = store
      .get(roomListsAtom)
      .get(feature)
      ?.some((room) => room.id === chat);
    if (held) store.set(selectRoomAtom, chat);
    return held === true;
  };
  if (settled()) return;
  const stops: Array<() => void> = [];
  const end = () => {
    clearTimeout(timer);
    for (const stop of stops) stop();
    if (pendingWatches.get(store) === end) pendingWatches.delete(store);
  };
  const timer = setTimeout(end, ROOM_WAIT_MS);
  pendingWatches.set(store, end);
  stops.push(
    store.sub(selectRoomAtom, () => {
      const selected = store.get(selectRoomAtom);
      if (selected !== null && selected !== chat) end();
    }),
    store.sub(screenAtom, () => {
      if (store.get(screenAtom)?.feature !== feature || settled()) end();
    }),
    store.sub(roomListsAtom, () => {
      if (settled()) end();
    }),
  );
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
      openRoom(store, feature, place.id);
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
