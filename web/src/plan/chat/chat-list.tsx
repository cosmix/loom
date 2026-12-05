import { useAtomValue, useSetAtom, useStore } from "jotai";
import {
  Circle,
  CircleCheck,
  CircleHelp,
  CirclePause,
  CirclePlay,
  Hourglass,
  SquarePen,
} from "lucide-react";
import { useRef } from "react";

import type { ChatRow, RoomState } from "@/plan/api/schema-rooms";
import { roleForFeatureAtom } from "@/plan/members/role-atoms";
import { hostedStoppingReasonAtom, serverInfoAtom } from "@/plan/state/atoms";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { composeAfterAtom, focusComposerAtom } from "./composer-hooks";
import { roomListsAtom, roomSnapshotAtom, selectRoomAtom } from "./room-model";
import { ROOM_START_ROLE_NOTE } from "./room-offer";
import { RoomPeople } from "./room-people";
import { canStartChatHereAtom } from "./session-home";
import { Untrusted } from "./visible-controls";
import "./room.css";

const states = {
  starting: ["Starting", Hourglass],
  idle: ["Idle", Circle],
  working: ["Working", CirclePlay],
  needs_answer: ["Needs an answer", CircleHelp],
  wrapping_up: ["Wrapping up", Hourglass],
  ended: ["Ended", CircleCheck],
  stopped: ["Stopped", CirclePause],
} as const;

export function RoomStateLabel({ state }: { state: RoomState }) {
  const [label, Glyph] = states[state];
  return (
    <span className="chat-room-state">
      <Glyph size={13} aria-hidden="true" />
      {label}
    </span>
  );
}

function Time({ at }: { at: string }) {
  const date = new Date(at);
  return (
    <time dateTime={at}>
      <Untrusted text={Number.isNaN(date.getTime()) ? at : date.toLocaleString()} />
    </time>
  );
}

function ChatListRow({
  row,
  selected,
  open,
}: {
  row: ChatRow;
  selected: boolean;
  open: () => void;
}) {
  return (
    <li className="chat-room-list-row">
      <button
        type="button"
        className="chat-room-list-choice"
        aria-current={selected || undefined}
        onClick={open}
      >
        <strong>
          <Untrusted text={row.name} />
        </strong>
        <RoomStateLabel state={row.state} />
        <span className="plan-fine">
          Started by <Untrusted text={row.started_by.display_name} /> · <Time at={row.started_at} />
        </span>
        {row.last_message_at && (
          <span className="plan-fine">
            Last message · <Time at={row.last_message_at} />
          </span>
        )}
      </button>
      <RoomPeople people={row.people} feature={row.feature} />
    </li>
  );
}

function newestFirst(left: ChatRow, right: ChatRow): number {
  return (
    Number(left.state === "ended") - Number(right.state === "ended") ||
    right.started_at.localeCompare(left.started_at) ||
    left.id.localeCompare(right.id)
  );
}

export function ChatList({ feature }: { feature: string }) {
  const store = useStore();
  const select = useSetAtom(selectRoomAtom);
  const selected = useAtomValue(selectRoomAtom);
  const room = useAtomValue(roomSnapshotAtom);
  const rows = useAtomValue(roomListsAtom).get(feature);
  const role = useAtomValue(roleForFeatureAtom)(feature);
  const canStart = useAtomValue(canStartChatHereAtom);
  const server = useAtomValue(serverInfoAtom);
  const stopping = useAtomValue(hostedStoppingReasonAtom);
  const details = useRef<HTMLDetailsElement>(null);
  const current = room?.chat.feature === feature ? room.chat : null;
  const other = rows?.filter((row) => row.id !== current?.id) ?? [];
  const chats = (current ? [...other, current] : other).sort(newestFirst);
  const choose = (chat: string | null) => {
    if (details.current) {
      details.current.open = false;
      details.current.querySelector("summary")?.focus();
    }
    select(chat);
    if (chat === null) {
      store.set(composeAfterAtom, null);
      store.set(focusComposerAtom, true);
    }
  };
  return (
    <div className="chat-room-list">
      <details ref={details}>
        <summary>Chats</summary>
        <ul role="list" aria-label="Feature chats">
          {chats.map((row) => (
            <ChatListRow
              key={row.id}
              row={row}
              selected={selected === row.id}
              open={() => choose(row.id)}
            />
          ))}
        </ul>
        <p role="status" hidden={chats.length > 0}>
          {rows ? "No chats yet" : "Loading chats…"}
        </p>
      </details>
      {canStart && (
        <DisabledReason
          reason={stopping ?? server?.read_only[0]?.message ?? null}
          onClick={() => choose(null)}
          size="sm"
          look="quiet"
        >
          <SquarePen size={15} aria-hidden="true" /> New chat
        </DisabledReason>
      )}
      {role === "commenter" && <span className="plan-fine">{ROOM_START_ROLE_NOTE}</span>}
    </div>
  );
}
