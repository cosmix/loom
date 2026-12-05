import { useAtomValue, useStore } from "jotai";

import type { ChatRow } from "@/plan/api/schema-rooms";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { RoomStateLabel } from "./chat-list";
import { sendChatCommand } from "./commands";
import { offerErrorAtom } from "./offer-error";
import { roomEndedAtom, selectRoomAtom } from "./room-model";
import { RoomPeople } from "./room-people";
import { Untrusted, visibleControls } from "./visible-controls";

export function RoomHead({ chat }: { chat: ChatRow }) {
  const ended = useAtomValue(roomEndedAtom);
  return (
    <div className="chat-head-text">
      <h2
        className="chat-head-title"
        tabIndex={-1}
        data-chat-heading
        title={visibleControls(chat.name)}
      >
        <Untrusted text={chat.name} />
      </h2>
      <div role="status" className="chat-room-head-state">
        {chat.state === "ended" && ended?.by ? (
          <Untrusted text={"Ended by " + ended.by.display_name} />
        ) : (
          <RoomStateLabel state={chat.state} />
        )}
      </div>
      <RoomPeople feature={chat.feature} people={chat.people} />
    </div>
  );
}

const END_CONFIRM =
  "End this chat? Claude will write its open questions into the documents before it stops.";

export function EndRoomButton({ chat }: { chat: ChatRow }) {
  const store = useStore();
  const canEnd = canEditRole(useAtomValue(roleForFeatureAtom)(chat.feature));
  if (!canEnd || chat.state === "ended" || chat.state === "wrapping_up") return null;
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
      className="plan-button"
      data-look="quiet"
      data-size="sm"
      onClick={() => void end()}
    >
      End chat
    </button>
  );
}
