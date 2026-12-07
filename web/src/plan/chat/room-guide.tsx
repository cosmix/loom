import { AtSign, SquarePen, Users } from "lucide-react";
import { useId } from "react";

/** What every chat here is, said once: the guide's first point. */
export const CHATS_SHARED =
  "Everyone on this feature can read the chats here; commenters and above can write in them.";

/**
 * The hosted panel while no chat is open: who reads a chat here, when Claude answers and how to
 * bring a person in, above the box the first message is written in. It stands in the transcript's
 * place, as the solo panel's greeting does, and its title is the panel's one heading then, so it is
 * the focus fallback a head's title is elsewhere (`data-chat-heading`). `canStart`: an editor or
 * owner, whose first message starts a chat; the point's glyph is New chat's, the control that puts
 * the caret in the box.
 */
export function RoomGuide({ canStart }: { canStart: boolean }) {
  const heading = useId();
  return (
    <section className="chat-empty chat-room-guide" aria-labelledby={heading}>
      <h3 id={heading} className="chat-empty-title" tabIndex={-1} data-chat-heading>
        Chat with the people on this feature
      </h3>
      <ul className="chat-room-guide-points">
        <li>
          <Users aria-hidden="true" />
          <span>{CHATS_SHARED}</span>
        </li>
        {canStart && (
          <li>
            <SquarePen aria-hidden="true" />
            <span>
              Your first message starts a chat. Claude answers only when a message says{" "}
              <strong>@claude</strong>.
            </span>
          </li>
        )}
        <li>
          <AtSign aria-hidden="true" />
          <span>
            <strong>@name</strong> brings a person in: they are notified and the chat opens for
            them.
          </span>
        </li>
      </ul>
    </section>
  );
}
