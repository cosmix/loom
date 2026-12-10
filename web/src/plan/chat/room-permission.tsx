import { atom, useAtom, useAtomValue } from "jotai";
import { TriangleAlert } from "lucide-react";
import { useMemo } from "react";

import { HazardRail } from "@/aurora-ui/feedback/HazardPanel";
import type { ChatRow, PromptView } from "@/plan/api/schema-rooms";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { connectionPhaseAtom } from "@/plan/state/atoms";
import { DecisionControls, PermissionBody, TimeLeft } from "./permission-card";
import { useRoomAction } from "./room-actions";
import { readerIdAtom, roomAudienceAtom } from "./room-audience";
import { soloReadOnlyAtom } from "./room-write";
import { Untrusted, visibleControls } from "./visible-controls";

function RoomPermissionOutcome({ prompt }: { prompt: PromptView }) {
  const { card, answer, answered_by, note } = prompt;
  const people = useAtomValue(roomAudienceAtom) === "people";
  const verb = answer === "allowed" ? "Allowed" : "Denied";
  let label = `${verb}: ${card.tool}`;
  if (answered_by != null) {
    if (people) label = `${verb} by ${answered_by.display_name}: ${card.tool}`;
  } else if (answer === "timeout") label = `Denied automatically after one hour: ${card.tool}`;
  else if (answer === "stopped") label = `Denied when the turn was stopped: ${card.tool}`;
  return (
    <div
      role="group"
      aria-label={`Permission: ${visibleControls(card.tool)}`}
      className="chat-decision-outcome"
    >
      <Untrusted text={note ? `${label} · ${note}` : label} />
    </div>
  );
}

function usePromptControls(prompt: PromptView, chat: ChatRow) {
  const reader = useAtomValue(readerIdAtom);
  const people = useAtomValue(roomAudienceAtom) === "people";
  const readOnly = useAtomValue(soloReadOnlyAtom);
  const canEdit = canEditRole(useAtomValue(roleForFeatureAtom)(chat.feature));
  const phase = useAtomValue(connectionPhaseAtom);
  const action = useRoomAction();
  const denyOpenAtom = useMemo(() => atom(false), []);
  const [denyOpen, setDenyOpen] = useAtom(denyOpenAtom);
  const own = prompt.asker.id === reader;
  const present = chat.people.some(({ id }) => id === prompt.asker.id);
  const name = prompt.asker.display_name;
  const seatNote =
    !people || !canEdit || own
      ? null
      : present
        ? `Waiting for ${name} to decide`
        : `${name} has left. You can answer.`;
  const answer = (allow: boolean, note: string | null = null) =>
    action.run({
      command: "permission",
      chat: chat.id,
      request_id: prompt.request_id,
      allow,
      note,
    });
  return {
    action,
    denyOpen,
    setDenyOpen,
    answer,
    seatNote,
    allowed: !readOnly && canEdit && (own || !present),
    phase,
  };
}

function OpenRoomPermission({
  prompt,
  chat,
  showAsker,
}: {
  prompt: PromptView;
  chat: ChatRow;
  showAsker: boolean;
}) {
  const { card } = prompt;
  const people = useAtomValue(roomAudienceAtom) === "people";
  const { action, denyOpen, setDenyOpen, answer, seatNote, allowed, phase } = usePromptControls(
    prompt,
    chat,
  );
  return (
    <div
      role="region"
      aria-label={`Permission: ${visibleControls(card.tool)}`}
      className="chat-decision"
    >
      <HazardRail tone="warning" className="chat-decision-rail" />
      <div className="chat-decision-body">
        {showAsker && people && (
          <p className="plan-fine">
            <Untrusted text={prompt.asker.display_name + " asked"} />
          </p>
        )}
        <p className="chat-decision-title">
          <TriangleAlert size={16} aria-hidden="true" />
          <span>
            Needs a decision: <Untrusted text={card.tool} />
          </span>
        </p>
        <PermissionBody item={card} />
        <TimeLeft expiresAt={card.expires_at} />
        {seatNote && (
          <p className="plan-fine" aria-live="polite">
            <Untrusted text={seatNote} />
          </p>
        )}
        {allowed && (
          <DecisionControls
            item={card}
            chat={chat.id}
            busy={action.busy || phase !== "open"}
            {...{ denyOpen, setDenyOpen, answer }}
            send={action.send}
          />
        )}
        {action.error && (
          <p role="status">
            <Untrusted text={action.error} />
          </p>
        )}
      </div>
    </div>
  );
}

export function RoomPermission({
  prompt,
  chat,
  showAsker = false,
}: {
  prompt: PromptView;
  chat: ChatRow;
  showAsker?: boolean;
}) {
  return prompt.answer == null ? (
    <OpenRoomPermission prompt={prompt} chat={chat} showAsker={showAsker} />
  ) : (
    <RoomPermissionOutcome prompt={prompt} />
  );
}
