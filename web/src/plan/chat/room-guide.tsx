import { useId } from "react";

/** What every chat here is, said once: the guide's first point and the empty list's note. */
export const CHATS_SHARED =
  "Everyone on this feature can read the chats here; commenters and above can write in them.";

/**
 * The hosted panel while no chat is open: who reads a chat here, when Claude answers and how to
 * bring a person in, above the box the first message is written in. It stands in the transcript's
 * place, as the solo panel's greeting does. `canStart`: an editor or owner, whose first message
 * starts a chat with Claude; the panel head's New chat puts the caret in the box. With no chat
 * open there is no "to Claude" switch; it and @claude apply in an open chat.
 */
export function RoomGuide({ canStart }: { canStart: boolean }) {
  const heading = useId();
  return (
    <section className="chat-empty chat-room-guide" aria-labelledby={heading}>
      <h3 id={heading} className="chat-empty-title">
        Chat with the people on this feature
      </h3>
      <ul className="chat-room-guide-points">
        <li>{CHATS_SHARED}</li>
        <li>
          {canStart && "Your first message starts a chat with Claude. "}In an open chat, Claude
          answers only when <strong>to Claude</strong> is on, or when you write{" "}
          <strong>@claude</strong>.
        </li>
        <li>
          <strong>@name</strong> brings a person in: the message lands in their inbox.
        </li>
      </ul>
    </section>
  );
}
