import { useAtomValue } from "jotai";
import { useId } from "react";

import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { StartChatButton, useMayStartChat } from "./chat-bar";
import { roomAudienceAtom } from "./room-audience";
import { ROOM_START_ROLE_NOTE } from "./room-offer";
import { ClaudeAvatar } from "./room-people";
import "./chat-list-empty.css";

/**
 * The place of the first message: the dashed circle the planner draws for what has not happened
 * yet (ui/DESIGN.md, Status), at an avatar's size. `pathLength` makes the dashes divide the circle
 * evenly, so no short one closes it.
 */
function OpenSeat() {
  return (
    <svg className="chat-list-empty-seat" viewBox="0 0 28 28" aria-hidden="true">
      <circle cx="14" cy="14" r="13.25" pathLength="28" />
    </svg>
  );
}

/**
 * How the state ends. A person who may start a chat gets the view's one primary, which opens the
 * new chat (the bar's New chat stays the secondary it is in every view). A commenter or a viewer
 * is told who starts chats and what they do once one exists: a commenter writes in it, a viewer
 * reads it. An editor or owner on a server that takes no chat (Claude is absent; the page banner
 * says why) is told when they can.
 */
function NextStep({ feature }: { feature: string }) {
  const mayStart = useMayStartChat();
  const role = useAtomValue(roleForFeatureAtom)(feature);
  if (mayStart) {
    return (
      <span className="chat-list-start">
        <StartChatButton look="primary">Start a chat</StartChatButton>
      </span>
    );
  }
  if (canEditRole(role)) {
    return (
      <p className="chat-list-empty-who">
        You can start a chat once Claude is available on this planner.
      </p>
    );
  }
  return (
    <p className="chat-list-empty-who">
      <strong>{ROOM_START_ROLE_NOTE}.</strong>{" "}
      {role === "commenter"
        ? "Once one exists, you can read it and join in."
        : "Once one exists, you can read it."}
    </p>
  );
}

/**
 * The list of a feature with no chat yet: the transcript's own anatomy before anything is said.
 * The words hang from two marks as a message hangs from its avatar, the open seat of the first
 * message and Claude's mark, joined by the rail that joins a question to Claude's answer, dashed
 * because none has been asked. It says what chats here are; the new chat's guide (room-guide.tsx)
 * says only what the first message does.
 */
export function ChatListEmpty({ feature }: { feature: string }) {
  const heading = useId();
  const people = useAtomValue(roomAudienceAtom) === "people";
  return (
    <section className="chat-list-empty" aria-labelledby={heading}>
      <div className="chat-list-empty-stop">
        <OpenSeat />
        <h3 id={heading} className="chat-empty-title">
          No chats yet
        </h3>
        {people && (
          <p>
            Chats here are shared with everyone on this feature. <strong>@name</strong> brings a
            person in.
          </p>
        )}
      </div>
      <div className="chat-list-empty-stop">
        <ClaudeAvatar feature={feature} />
        <p>
          Claude answers your messages.
          {people && (
            <>
              {" "}
              In talk between people, <strong>@claude</strong> asks Claude.
            </>
          )}
        </p>
      </div>
      <div className="chat-list-empty-next">
        <NextStep feature={feature} />
      </div>
    </section>
  );
}
