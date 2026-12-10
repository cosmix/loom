import { atom, useAtomValue, useStore } from "jotai";
import { useEffect, useRef } from "react";

import { connectionPhaseAtom, planSocketAtom } from "@/plan/state/atoms";
import type { ChatRow } from "@/plan/api/schema-rooms";
import type { Store } from "@/state/store";
import { roomAudienceAtom } from "./room-audience";
import { roomListsAtom, roomSnapshotAtom, selectRoomAtom } from "./room-model";
import { screenAtom } from "./screen";
import { canStartChatHereAtom, panelSessionAtom } from "./session-home";
import { chatCollapsedAtom, chatSheetOpenAtom } from "./sheet-state";

export const roomFeatureAtom = atom((get) => get(screenAtom)?.feature ?? null);

/**
 * What a feature's panel shows. `chat`: the selected chat. `list`: the feature's chats, the panel
 * with no chat open. `new`: a chat that does not exist yet, its guide over the box its first
 * message is written in. `session`: a session that is no room (a pressure run, a kickoff), which
 * the panel's session body draws.
 */
export type RoomView = "chat" | "list" | "new" | "session";

/** The reader's own choice of what the panel shows with no chat open, on the feature it was made. */
const lobbyAtom = atom<{ feature: string; view: "list" | "new" } | null>(null);

/**
 * The solo default, from the feature's row list: the list while it holds an open chat or has not
 * arrived (so the new chat never flashes before it), else the new chat.
 */
function soloDefault(rows: ChatRow[] | undefined): "list" | "new" {
  return rows === undefined || rows.some((row) => row.state !== "ended") ? "list" : "new";
}

/**
 * The view of the feature's panel, null off a feature's screens. A selected chat is the view. With
 * none selected the reader's choice stands (`roomLobbyAtom`); without one, a session shown here
 * keeps the panel. The last default follows `roomAudienceAtom`: a hosted planner shows the list,
 * which says so itself when the feature has no chat yet (chat-list-empty.tsx), and the new chat
 * is only ever the reader's own choice; a solo planner shows the new chat once its list holds no
 * open one.
 */
export const roomViewAtom = atom((get): RoomView | null => {
  const feature = get(roomFeatureAtom);
  if (feature === null) return null;
  if (get(selectRoomAtom) !== null) return "chat";
  const lobby = get(lobbyAtom);
  const stands = lobby?.view === "list" || get(canStartChatHereAtom);
  if (lobby?.feature === feature && stands) return lobby.view;
  if (get(panelSessionAtom) !== null) return "session";
  if (get(roomAudienceAtom) === "people") return "list";
  return soloDefault(get(roomListsAtom).get(feature));
});

/**
 * Chooses the list or the new chat for the feature on screen; null hands the panel back to its
 * default (the session shown here, when there is one). It does not close a selected chat.
 */
export const roomLobbyAtom = atom(null, (get, set, view: "list" | "new" | null) => {
  const feature = get(roomFeatureAtom);
  set(lobbyAtom, view === null || feature === null ? null : { feature, view });
});

/**
 * Where the focus goes once the view the reader asked for is drawn: `{ chat }`, that chat's title;
 * `row`, the row of the chat they left; `new-chat`, the list's way into a new chat (Start a chat
 * in a list with no chat, else the bar's New chat). Set only by the reader's
 * own press (room-nav.ts): a chat opened by a mention, an offer or the person they follow leaves
 * the focus where it is, and a request for a chat ends when another one is selected.
 */
export const roomFocusAtom = atom<{ chat: string } | "row" | "new-chat" | null>(null);

/** The chat the reader last went back from: its row keeps the wash, so the eye finds it. */
export const lastRoomAtom = atom<string | null>(null);

/**
 * The chat a tab is in, as other tabs name it: the selected room, whose id outlives its sessions
 * (the panel session of a room is the bridge session once one starts), else the session that is no
 * room (a kickoff, a pressure run) the panel shows.
 */
export const openChatIdAtom = atom(
  (get) => get(selectRoomAtom) ?? get(panelSessionAtom)?.id ?? null,
);

/**
 * Whether `chat` is a room of `feature` as this tab knows it: listed for the feature, or open.
 * The id of a session that is no room is none, and selecting one as a room only gets it cleared.
 */
export function isKnownRoom(store: Store, feature: string, chat: string): boolean {
  const listed = store
    .get(roomListsAtom)
    .get(feature)
    ?.some((row) => row.id === chat);
  return listed === true || store.get(roomSnapshotAtom)?.chat.id === chat;
}

/**
 * Clears a selection that names no chat of the feature. Following a person or Go to can pass on
 * the id of a session that is no room, which no room list holds and no snapshot answers, so the
 * panel would wait on "Opening chat…" for good. The list in hand can be older than the selection
 * (a chat this tab has just started), so the list is asked for again and its answer decides: a
 * chat still missing from it is no room.
 */
function useKnownSelection(feature: string | null): void {
  const store = useStore();
  const selected = useAtomValue(selectRoomAtom);
  const rows = useAtomValue(roomListsAtom).get(feature ?? "");
  const snapshot = useAtomValue(roomSnapshotAtom);
  const socket = useAtomValue(planSocketAtom);
  const asked = useRef<{ chat: string; rows: ChatRow[] } | null>(null);
  useEffect(() => {
    if (
      selected === null ||
      feature === null ||
      rows === undefined ||
      isKnownRoom(store, feature, selected)
    ) {
      asked.current = null;
      return;
    }
    if (asked.current?.chat !== selected) {
      asked.current = { chat: selected, rows };
      socket?.send({ type: "chat", command: "list", feature });
    } else if (asked.current.rows !== rows) {
      asked.current = null;
      store.set(selectRoomAtom, null);
    }
  }, [store, socket, feature, selected, rows, snapshot]);
}

export function useRoomPanel(desktop: boolean): void {
  const store = useStore();
  const screen = useAtomValue(screenAtom);
  const feature = useAtomValue(roomFeatureAtom);
  const selected = useAtomValue(selectRoomAtom);
  const socket = useAtomValue(planSocketAtom);
  const phase = useAtomValue(connectionPhaseAtom);
  const collapsed = useAtomValue(chatCollapsedAtom);
  const sheetOpen = useAtomValue(chatSheetOpenAtom);
  const visible = desktop ? !collapsed : sheetOpen;
  const openFeature = useAtomValue(roomSnapshotAtom)?.chat.feature;
  const leftFeature = screen !== null && openFeature !== undefined && openFeature !== feature;
  const seen = useRef({ desktop, visible });
  // The sheet exists only where the panel does not dock: a window that widens drops it, so
  // narrowing again starts with it closed instead of reopening a modal the reader left behind.
  useEffect(() => {
    if (desktop && sheetOpen) store.set(chatSheetOpenAtom, false);
  }, [store, desktop, sheetOpen]);
  useEffect(() => {
    // The reader closes the sheet or collapses the panel: the layout stays and `visible` turns
    // false. Switching between the docked panel and the sheet is the window's doing, not theirs,
    // so the chat they had open stays open.
    const before = seen.current;
    seen.current = { desktop, visible };
    const closed = before.visible && !visible && before.desktop === desktop;
    // `selected` is what this render saw. A layout effect of the same commit (the follow mirror
    // taking the new feature's room) may have replaced it, and that choice stays.
    if (selected !== null && (closed || leftFeature) && store.get(selectRoomAtom) === selected) {
      store.set(selectRoomAtom, null);
    }
  }, [store, desktop, visible, selected, leftFeature]);
  // A chat opened from the new chat by any route (its first message, a mention, an offer) ends
  // that choice: going back from it shows the list, never an empty box.
  useEffect(() => {
    if (selected !== null && store.get(lobbyAtom)?.view === "new") store.set(lobbyAtom, null);
  }, [store, selected]);
  useEffect(() => {
    const request = store.get(roomFocusAtom);
    if (typeof request === "object" && request?.chat !== selected) store.set(roomFocusAtom, null);
  }, [store, selected]);
  useEffect(() => {
    if (phase === "open" && feature !== null)
      socket?.send({ type: "chat", command: "list", feature });
  }, [feature, phase, socket]);
  useKnownSelection(feature);
}
