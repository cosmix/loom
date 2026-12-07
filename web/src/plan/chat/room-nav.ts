import { useStore } from "jotai";

import { composeAfterAtom, focusComposerAtom } from "./composer-hooks";
import { selectRoomAtom } from "./room-model";
import { lastRoomAtom, roomFocusAtom, roomLobbyAtom, roomViewAtom } from "./room-panel-state";
import { panelSessionAtom } from "./session-home";

/**
 * The class live/follow-input.ts reads a reader's own choice of chat from: a click inside an
 * element that carries it ends a follow, so the followed person's view does not take the choice
 * back. Every control that changes which chat the panel shows (a row, Chats, New chat, a mention
 * line) stands inside one.
 */
export const OWN_CHOICE = "chat-room-list";

/**
 * The reader's own moves between the panel's views (room-panel-state.ts, `roomViewAtom`). Each
 * says where the focus goes once the view is drawn, so a keyboard is never left on a control that
 * has gone.
 */
export function useRoomNav() {
  const store = useStore();
  return {
    /** Into a chat: its title takes the focus. */
    open(chat: string) {
      store.set(roomFocusAtom, { chat });
      store.set(selectRoomAtom, chat);
    },
    /**
     * To the list: from a chat or a session the focus returns to its row, from the new chat to New
     * chat.
     */
    list() {
      const session = store.get(roomViewAtom) === "session" ? store.get(panelSessionAtom) : null;
      const left = store.get(selectRoomAtom) ?? session?.id ?? null;
      if (left !== null) store.set(lastRoomAtom, left);
      store.set(roomFocusAtom, left !== null ? "row" : "new-chat");
      store.set(roomLobbyAtom, "list");
      store.set(selectRoomAtom, null);
    },
    /** To a chat that does not exist yet: the box its first message is written in takes the focus. */
    startNew() {
      store.set(roomLobbyAtom, "new");
      store.set(selectRoomAtom, null);
      store.set(composeAfterAtom, null);
      store.set(focusComposerAtom, true);
    },
    /** From the list to the session shown on this feature (a pressure run, a kickoff). */
    session() {
      store.set(roomLobbyAtom, null);
      store.set(selectRoomAtom, null);
    },
  };
}
