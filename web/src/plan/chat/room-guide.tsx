import { useAtomValue } from "jotai";
import { MessageSquare, Users } from "lucide-react";

import { roomAudienceAtom } from "./room-audience";
import "./room-guide.css";

const SOLO_POINTS = [
  "Your first message starts the chat.",
  "Every message goes to Claude.",
  "Your other chats on this feature keep running.",
];

/**
 * The new chat before its first message, where the solo session's greeting stands, saying what
 * sending does: on a hosted planner one line that also says who reads it, on a solo one three
 * points. What chats here are, when Claude answers and how a person is brought in are the empty
 * list's to say (chat-list-empty.tsx) and the box's own placeholder's (room-composer.tsx), so a
 * person who came by Start a chat reads none of it twice. Only a person who may start a chat sees
 * it (room-panel-state.ts, `roomViewAtom`); the head above it is titled "New chat", so the guide
 * has no heading of its own.
 */
export function RoomGuide() {
  if (useAtomValue(roomAudienceAtom) === "claude") {
    return (
      <div className="chat-empty chat-room-guide">
        <MessageSquare aria-hidden="true" />
        <ul className="chat-room-guide-points">
          {SOLO_POINTS.map((point) => (
            <li key={point}>{point}</li>
          ))}
        </ul>
      </div>
    );
  }
  return (
    <p className="chat-empty chat-room-guide">
      <Users aria-hidden="true" />
      <span>Your first message starts the chat. Everyone on this feature can read it.</span>
    </p>
  );
}
