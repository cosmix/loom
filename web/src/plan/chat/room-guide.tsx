import { AtSign, MessageSquare, Users } from "lucide-react";

import "./room-guide.css";

/**
 * The new chat before its first message: what starts it and who reads it, when Claude answers and
 * how to bring a person in, three short points above the box, where the solo panel's greeting
 * stands.
 * Only a person who may start a chat sees it (room-panel-state.ts, `roomViewAtom`); the head
 * above it is titled "New chat", so the guide has no heading of its own.
 */
export function RoomGuide() {
  return (
    <section className="chat-empty chat-room-guide" aria-label="About chats here">
      <ul className="chat-room-guide-points">
        <li>
          <Users aria-hidden="true" />
          <span>Your first message starts the chat. Everyone on this feature can read it.</span>
        </li>
        <li>
          <MessageSquare aria-hidden="true" />
          <span>
            Claude answers only messages that say <strong>@claude</strong>.
          </span>
        </li>
        <li>
          <AtSign aria-hidden="true" />
          <span>
            <strong>@name</strong> notifies a person and opens the chat for them.
          </span>
        </li>
      </ul>
    </section>
  );
}
