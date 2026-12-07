import { useAtomValue } from "jotai";
import { Square } from "lucide-react";

import type { RoomSnapshot } from "@/plan/api/schema-rooms";
import { connectionPhaseAtom, hostedStoppingReasonAtom } from "@/plan/state/atoms";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { useRoomAction } from "./room-actions";
import { Untrusted } from "./visible-controls";

/**
 * Stop, while the chat's turn runs or waits on an answer: the solo composer's Stop (a secondary
 * hearth button with a filled square, stop-control.tsx) as a pill with its word, since here a
 * press stops the turn for everyone in the chat; the name and the tooltip say so. It stands among
 * the composer box's tools right before Send, and above the box's place for a reader who has no
 * composer (room-controls.tsx). A pending stop, a restart or a lost connection blocks a press.
 */
export function RoomStop({ chat }: { chat: Pick<RoomSnapshot["chat"], "id" | "state"> }) {
  const action = useRoomAction();
  const stopping = useAtomValue(hostedStoppingReasonAtom);
  const phase = useAtomValue(connectionPhaseAtom);
  if (chat.state !== "working" && chat.state !== "needs_answer") return null;
  const reason =
    stopping ??
    (phase !== "open" ? "Not connected" : action.busy ? "Stopping the current turn" : null);
  return (
    <div className="chat-composer-stop chat-room-stop">
      <DisabledReason
        reason={reason}
        reasonPlacement="inline"
        shape="pill"
        label="Stop for everyone"
        title="Stop Claude's turn for everyone in this chat"
        onClick={() => void action.run({ command: "interrupt", chat: chat.id })}
      >
        <Square size={15} fill="currentColor" strokeWidth={0} aria-hidden="true" />
        <span className="chat-room-stop-word">Stop</span>
      </DisabledReason>
      {action.error && (
        <p role="status" className="plan-fine">
          <Untrusted text={action.error} />
        </p>
      )}
    </div>
  );
}
