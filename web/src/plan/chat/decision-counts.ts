import { atom } from "jotai/vanilla";

import { pendingPermissionsAtom } from "./model";
import { roomAudienceAtom } from "./room-audience";
import { roomListsAtom, selectRoomAtom } from "./room-model";
import { roomFeatureAtom } from "./room-panel-state";

/**
 * How many other chats of the screen's feature need an answer, by their list rows. The open chat is
 * never counted through its row: its own prompts are what the panel shows.
 */
export const otherChatsWaitingAtom = atom((get) => {
  const feature = get(roomFeatureAtom);
  if (feature === null) return 0;
  const open = get(selectRoomAtom);
  const rows = get(roomListsAtom).get(feature) ?? [];
  return rows.filter((row) => row.id !== open && row.state === "needs_answer").length;
});

/**
 * The decisions the Chat button counts: the shown chat's prompts and, for the `claude` audience,
 * one per other waiting chat. Among people a prompt waits on its asker alone, which a row does not
 * name.
 */
export const waitingDecisionsAtom = atom((get) => {
  const others = get(roomAudienceAtom) === "claude" ? get(otherChatsWaitingAtom) : 0;
  return get(pendingPermissionsAtom).length + others;
});
