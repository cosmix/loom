import { atom, useAtomValue, useStore } from "jotai";
import { useEffect, useRef } from "react";

import { connectionPhaseAtom, planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import type { ChatRow } from "@/plan/api/schema-rooms";
import type { Store } from "@/state/store";
import { roomListsAtom, roomSnapshotAtom, selectRoomAtom } from "./room-model";
import { screenAtom } from "./screen";
import { panelSessionAtom } from "./session-home";
import { chatCollapsedAtom, chatSheetOpenAtom } from "./sheet-state";

export const roomFeatureAtom = atom((get) =>
  get(serverInfoAtom)?.hosted ? (get(screenAtom)?.feature ?? null) : null,
);

/**
 * The chat a tab is in, as other people's tabs name it: the selected room, whose id outlives its
 * sessions (the panel session of a room is the bridge session once one starts), else the solo
 * session or kickoff the panel shows.
 */
export const openChatIdAtom = atom(
  (get) => get(selectRoomAtom) ?? get(panelSessionAtom)?.id ?? null,
);

/**
 * Whether `chat` is a room of `feature` as this tab knows it: listed for the feature, or open.
 * A kickoff or solo session id is none, and selecting one as a room only gets it cleared again.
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
 * the id of a kickoff or a solo session, which no room list holds and no snapshot answers, so the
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
  useEffect(() => {
    // `selected` is what this render saw. A layout effect of the same commit (the follow mirror
    // taking the new feature's room) may have replaced it, and that choice stays.
    if (selected !== null && (!visible || leftFeature) && store.get(selectRoomAtom) === selected) {
      store.set(selectRoomAtom, null);
    }
  }, [store, visible, selected, leftFeature]);
  useEffect(() => {
    if (phase === "open" && feature !== null)
      socket?.send({ type: "chat", command: "list", feature });
  }, [feature, phase, socket]);
  useKnownSelection(feature);
}
