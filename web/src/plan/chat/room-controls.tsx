import { useAtomValue, useStore } from "jotai";
import { useEffect } from "react";

import type { RoomSnapshot } from "@/plan/api/schema-rooms";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { connectionPhaseAtom, planSocketAtom } from "@/plan/state/atoms";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { useRoomAction } from "./room-actions";
import { readerIdAtom, roomAudienceAtom } from "./room-audience";
import { useRoomComposerShown } from "./room-composer";
import { forgetGiven } from "./context-attach";
import { refillRoomDraftAtom } from "./room-drafts";
import { roomStoppedAtom } from "./room-model";
import { RoomAvatar } from "./room-people";
import { RoomStop } from "./room-stop";
import { RoomTypingLine } from "./room-typing";
import { soloReadOnlyAtom } from "./room-write";
import { Untrusted } from "./visible-controls";

type Queued = RoomSnapshot["queue"][number];

/**
 * One queued message: its first line (after its author on a hosted planner) with the author's own two actions at the line's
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
  const people = useAtomValue(roomAudienceAtom) === "people";
  return (
    <li className="chat-queue-row">
      {people && <RoomAvatar person={item.author} feature={feature} />}
      <span className="chat-room-queue-line">
        {people && (
          <>
            <strong>
              <Untrusted text={item.author.display_name} />
            </strong>{" "}
          </>
        )}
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
  const reader = useAtomValue(readerIdAtom);
  const readOnly = useAtomValue(soloReadOnlyAtom);
  const mayEdit = canEditRole(useAtomValue(roleForFeatureAtom)(chat.feature)) && !readOnly;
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
            actions={mayEdit && item.author.id === reader ? actionsFor(item) : null}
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

function useReturnRefill(room: RoomSnapshot): void {
  const store = useStore();
  const reader = useAtomValue(readerIdAtom);
  const readOnly = useAtomValue(soloReadOnlyAtom);
  const { chat, returned } = room;
  useEffect(() => {
    if (readOnly || !reader || !returned.some((item) => item.person === reader)) return;
    store.set(refillRoomDraftAtom, { feature: chat.feature, chat: chat.id }, reader, returned);
  }, [store, chat.feature, chat.id, reader, readOnly, returned]);
}

export function RoomControls({ room }: { room: RoomSnapshot }) {
  const recentStop = useAtomValue(roomStoppedAtom);
  const people = useAtomValue(roomAudienceAtom) === "people";
  const namedInTurn = room.turns.at(-1)?.stopped_by?.id === recentStop?.by.id;
  // Stop stands among the composer's tools; a reader with no composer still gets it, here.
  const composer = useRoomComposerShown(room.chat, room.chat.feature);
  useReturnRefill(room);
  return (
    <div className="chat-room-controls">
      <RoomTypingLine />
      <div role="status" className="plan-fine chat-room-status">
        {recentStop && (
          <>
            {people && !namedInTurn && (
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
      {!composer && <RoomStop chat={room.chat} />}
    </div>
  );
}
