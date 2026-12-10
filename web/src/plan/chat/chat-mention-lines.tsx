import { useAtomValue } from "jotai";
import { AtSign } from "lucide-react";

import { MentionCount } from "./chat-list-row";
import { shownMentionsAtom, mentionedBy, unseenMentions, type ChatMention } from "./chat-mentions";
import { OWN_CHOICE, useRoomNav } from "./room-nav";
import { Untrusted, visibleControls } from "./visible-controls";

/** The most mention lines a chat's head keeps; the rest are a count that leads to the list. */
const SHOWN = 2;

/** A chat that mentions the reader, as one line: who mentioned them and where, with the count. */
function MentionLine({ mention, open }: { mention: ChatMention; open: () => void }) {
  const words = mentionedBy(mention.by);
  return (
    <li>
      <button
        type="button"
        className="chat-room-mention-line"
        title={visibleControls(`${words} in ${mention.title}`)}
        onClick={open}
      >
        <AtSign aria-hidden="true" />
        <span className="chat-room-mention-text">
          <Untrusted text={words} /> in{" "}
          <strong>
            <Untrusted text={mention.title} />
          </strong>
        </span>
        <MentionCount count={mention.count} />
      </button>
    </li>
  );
}

/**
 * What an open chat's head says of the other chats: a line for each one that mentions the reader,
 * newest first, so a mention is never a view away unseen. Pressing a line opens that chat; past
 * two, a last line counts the rest and leads to the list, whose rows carry the same marks. The
 * chat on screen (`seen`) has no line: its mentions are in its transcript.
 */
export function MentionLines({ feature, seen }: { feature: string; seen: string | null }) {
  const nav = useRoomNav();
  const mentions = unseenMentions(useAtomValue(shownMentionsAtom), feature, seen);
  if (!mentions.length) return null;
  const more = mentions.length - SHOWN;
  return (
    <ul
      role="list"
      aria-label="Chats that mention you"
      className={`chat-room-mentions ${OWN_CHOICE}`}
    >
      {mentions.slice(0, SHOWN).map((mention) => (
        <MentionLine key={mention.chat} mention={mention} open={() => nav.open(mention.chat)} />
      ))}
      {more > 0 && (
        <li>
          <button type="button" className="chat-room-mention-more" onClick={nav.list}>
            {more === 1 ? "1 more chat mentions you" : `${more} more chats mention you`}
          </button>
        </li>
      )}
    </ul>
  );
}
