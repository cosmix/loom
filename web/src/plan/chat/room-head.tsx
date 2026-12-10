import { useAtomValue, useStore } from "jotai";
import { useEffect, useRef } from "react";

import type { ChatRow } from "@/plan/api/schema-rooms";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { sendChatCommand } from "./commands";
import { offerErrorAtom } from "./offer-error";
import { roomAudienceAtom } from "./room-audience";
import { roomEndedAtom, selectRoomAtom } from "./room-model";
import { roomFocusAtom } from "./room-panel-state";
import { RoomPeople } from "./room-people";
import { RoomStateLabel } from "./room-state";
import { soloReadOnlyAtom } from "./room-write";
import { Untrusted, visibleControls } from "./visible-controls";
import "./room-head.css";

/**
 * The open chat's head, under the panel's bar (room-head.css): the title, on two lines when it
 * needs them, then one quiet line of who is here (hosted), the state when it has something to say, and
 * End chat at its end. The title takes the focus when the reader opened the chat themselves
 * (`roomFocusAtom`), so a keyboard and a screen reader land on what was opened.
 */
export function RoomHead({ chat }: { chat: ChatRow }) {
  const store = useStore();
  const ended = useAtomValue(roomEndedAtom);
  const people = useAtomValue(roomAudienceAtom) === "people";
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    const request = store.get(roomFocusAtom);
    // Only the chat the reader asked for takes the focus: another one opened since does not.
    if (typeof request !== "object" || request?.chat !== chat.id) return;
    store.set(roomFocusAtom, null);
    title.current?.focus();
  }, [store, chat.id]);
  return (
    <header className="chat-head chat-room-head">
      <h2
        ref={title}
        className="chat-head-title"
        tabIndex={-1}
        data-chat-heading
        title={visibleControls(chat.name)}
      >
        <Untrusted text={chat.name} />
      </h2>
      <div className="chat-room-head-meta">
        {people && <RoomPeople feature={chat.feature} people={chat.people} />}
        <div role="status" className="chat-room-head-state">
          {people && chat.state === "ended" && ended?.by ? (
            <Untrusted text={"Ended by " + ended.by.display_name} />
          ) : (
            <RoomStateLabel state={chat.state} />
          )}
        </div>
        <EndRoomButton chat={chat} />
      </div>
    </header>
  );
}

const END_CONFIRM =
  "End this chat? Claude will write its open questions into the documents before it stops.";

function EndRoomButton({ chat }: { chat: ChatRow }) {
  const store = useStore();
  const canEdit = canEditRole(useAtomValue(roleForFeatureAtom)(chat.feature));
  const readOnly = useAtomValue(soloReadOnlyAtom);
  if (!canEdit || readOnly || chat.state === "ended" || chat.state === "wrapping_up") return null;
  const end = async () => {
    if (!window.confirm(END_CONFIRM)) return;
    try {
      await sendChatCommand(store, { command: "end", chat: chat.id });
    } catch (error) {
      if (store.get(selectRoomAtom) === chat.id)
        store.set(offerErrorAtom, error instanceof Error ? error.message : String(error));
    }
  };
  return (
    <button
      type="button"
      className="plan-button chat-room-end"
      data-look="quiet"
      data-size="sm"
      onClick={() => void end()}
    >
      End chat
    </button>
  );
}
