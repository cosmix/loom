import { Users } from "lucide-react";

import "./room-guide.css";

/**
 * The new chat before its first message: one line above the box, where the solo panel's greeting
 * stands, saying what sending does and who reads it. What chats here are, when Claude answers and
 * how a person is brought in are the empty list's to say (chat-list-empty.tsx) and the box's own
 * placeholder's (room-composer.tsx), so a person who came by Start a chat reads none of it twice.
 * Only a person who may start a chat sees it (room-panel-state.ts, `roomViewAtom`); the head above
 * it is titled "New chat", so the guide has no heading of its own.
 */
export function RoomGuide() {
  return (
    <p className="chat-empty chat-room-guide">
      <Users aria-hidden="true" />
      <span>Your first message starts the chat. Everyone on this feature can read it.</span>
    </p>
  );
}
