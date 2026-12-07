import { useAtomValue, useStore } from "jotai";
import { useEffect } from "react";

import type { RoomSnapshot } from "@/plan/api/schema-rooms";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import {
  connectionPhaseAtom,
  hostedStoppingReasonAtom,
  planSocketAtom,
  youAtom,
} from "@/plan/state/atoms";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { useRoomAction } from "./room-actions";
import { forgetGiven } from "./context-attach";
import { refillRoomDraftAtom } from "./room-drafts";
import { roomStoppedAtom } from "./room-model";
import { RoomAvatar } from "./room-people";
import { RoomTypingLine } from "./room-typing";
import { Untrusted } from "./visible-controls";

type Queued = RoomSnapshot["queue"][number];

/**
 * One queued message: its author and first line with the author's own two actions at the line's
 * end and, under them, what it waits for. `actions` is null for a message that is not the
 * reader's to withdraw or edit.
 */
function QueueRow({
  item,
  feature,
  actions,
}: {
  item: Queued;
  feature: string;
  actions: { reason: string | null; withdraw: () => void; edit: () => void } | null;
}) {
  return (
    <li className="chat-queue-row">
      <RoomAvatar person={item.author} feature={feature} />
      <span className="chat-room-queue-line">
        <strong>
          <Untrusted text={item.author.display_name} />
        </strong>{" "}
        <Untrusted text={item.first_line} />
      </span>
      {item.waiting_for_claude && (
        <span className="chat-room-queue-note">Waiting for Claude to be free</span>
      )}
      {actions && (
        <span className="chat-room-queue-actions">
          <DisabledReason size="sm" look="quiet" reason={actions.reason} onClick={actions.withdraw}>
            Withdraw
          </DisabledReason>
          <DisabledReason size="sm" look="quiet" reason={actions.reason} onClick={actions.edit}>
            Edit
          </DisabledReason>
        </span>
      )}
    </li>
  );
}

function RoomQueue({ room }: { room: RoomSnapshot }) {
  const store = useStore();
  const { chat, queue } = room;
  const person = useAtomValue(youAtom)?.person?.id;
  const mayEdit = canEditRole(useAtomValue(roleForFeatureAtom)(chat.feature));
  const phase = useAtomValue(connectionPhaseAtom);
  const action = useRoomAction();
  const reason =
    phase !== "open" ? "Not connected" : action.busy ? "A queue change is pending" : null;
  if (!queue.length) return null;
  const actionsFor = ({ id }: Queued) => ({
    reason,
    withdraw: () => {
      forgetGiven(store);
      void action.run({ command: "withdraw", chat: chat.id, queue_id: id });
    },
    edit: () => {
      store
        .get(planSocketAtom)
        ?.send({ type: "chat", command: "reclaim", chat: chat.id, message: id });
    },
  });
  return (
    <section aria-label="Queued messages" className="chat-queue">
      <p>Queued ({queue.length})</p>
      <ul>
        {queue.map((item) => (
          <QueueRow
            key={item.id}
            item={item}
            feature={chat.feature}
            actions={mayEdit && item.author.id === person ? actionsFor(item) : null}
          />
        ))}
      </ul>
      {action.error && (
        <p role="status">
          <Untrusted text={action.error} />
        </p>
      )}
    </section>
  );
}

function RoomStop({ chat }: { chat: RoomSnapshot["chat"] }) {
  const action = useRoomAction();
  const stopping = useAtomValue(hostedStoppingReasonAtom);
  const phase = useAtomValue(connectionPhaseAtom);
  if (chat.state !== "working" && chat.state !== "needs_answer") return null;
  const reason =
    stopping ??
    (phase !== "open" ? "Not connected" : action.busy ? "Stopping the current turn" : null);
  return (
    <div className="chat-room-stop">
      <DisabledReason
        reason={reason}
        size="sm"
        onClick={() => void action.run({ command: "interrupt", chat: chat.id })}
      >
        Stop for everyone
      </DisabledReason>
      {action.error && (
        <p role="status" className="plan-fine">
          <Untrusted text={action.error} />
        </p>
      )}
    </div>
  );
}

function useReturnRefill(room: RoomSnapshot): void {
  const store = useStore();
  const person = useAtomValue(youAtom)?.person?.id;
  const { chat, returned } = room;
  useEffect(() => {
    if (!person || !returned.some((item) => item.person === person)) return;
    store.set(refillRoomDraftAtom, { feature: chat.feature, chat: chat.id }, person, returned);
  }, [store, chat.feature, chat.id, person, returned]);
}

export function RoomControls({ room }: { room: RoomSnapshot }) {
  const recentStop = useAtomValue(roomStoppedAtom);
  const namedInTurn = room.turns.at(-1)?.stopped_by?.id === recentStop?.by.id;
  useReturnRefill(room);
  return (
    <div className="chat-room-controls">
      <RoomTypingLine />
      <div role="status" className="plan-fine chat-room-status">
        {recentStop && (
          <>
            {!namedInTurn && (
              <p>
                <Untrusted text={"Stopped by " + recentStop.by.display_name} />
              </p>
            )}
            {recentStop.returned > 0 && (
              <p>
                {recentStop.returned === 1
                  ? "1 queued message returned to its author"
                  : `${recentStop.returned} queued messages returned to their authors`}
              </p>
            )}
          </>
        )}
      </div>
      <RoomQueue room={room} />
      <RoomStop chat={room.chat} />
    </div>
  );
}
