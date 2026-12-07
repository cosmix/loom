import { AtSign } from "lucide-react";

import { useNow } from "@/components/hooks/use-now";
import type { ChatRow } from "@/plan/api/schema-rooms";
import { modifiedLabel } from "@/plan/home/standalone-order";
import { mentionCountWords, mentionedBy, type ChatMention } from "./chat-mentions";
import { RoomPeople } from "./room-people";
import { RoomStateLabel } from "./room-state";
import { Untrusted, visibleControls } from "./visible-controls";

/**
 * How many times a chat mentions the reader: the same filled count the header's Chat button
 * wears, so the eye carries it from the button to the row. The figure is drawn for sight and its
 * words ("2 mentions") are read out.
 */
export function MentionCount({ count }: { count: number }) {
  return (
    <span className="chat-mention-count" title={mentionCountWords(count)}>
      <span aria-hidden="true">{count}</span>
      <span className="sr-only">{mentionCountWords(count)}</span>
    </span>
  );
}

/**
 * When a chat last had a message (else when it started): "3 h ago" within a week, a date after
 * it, and the full date and time as the tooltip, with which of the two it is.
 */
function RowTime({ row }: { row: ChatRow }) {
  const now = useNow(60_000);
  const at = row.last_message_at ?? row.started_at;
  const label = modifiedLabel(at, now);
  return (
    <time
      className="chat-room-row-time"
      dateTime={at}
      title={label ? `${row.last_message_at ? "Last message" : "Started"}: ${label.title}` : at}
    >
      {label ? label.text : <Untrusted text={at} />}
    </time>
  );
}

/**
 * One chat as a row to scan: its title and time over its state and people. A chat that mentions
 * the reader says who did in the second line, with the count at its end, in place of the state:
 * that is what the reader acts on. Who started it is in the row's tooltip.
 */
export function ChatListRow({
  row,
  selected,
  mention,
  open,
}: {
  row: ChatRow;
  selected: boolean;
  mention: ChatMention | undefined;
  open: () => void;
}) {
  return (
    <li className="chat-room-row" data-state={row.state} data-mentioned={mention ? "" : undefined}>
      <button
        type="button"
        className="chat-room-row-choice"
        aria-current={selected || undefined}
        title={"Started by " + visibleControls(row.started_by.display_name)}
        onClick={open}
      >
        <span className="chat-room-row-line">
          <strong className="chat-room-row-title">
            <Untrusted text={row.name} />
          </strong>
          <RowTime row={row} />
        </span>
        {mention ? (
          <span className="chat-room-row-line">
            <span className="chat-room-mention-words">
              <AtSign aria-hidden="true" />
              <Untrusted text={mentionedBy(mention.by)} />
            </span>
            <MentionCount count={mention.count} />
          </span>
        ) : (
          <span className="chat-room-row-line">
            <RoomStateLabel state={row.state} />
            <RoomPeople people={row.people} feature={row.feature} decorative />
          </span>
        )}
      </button>
    </li>
  );
}

/**
 * A chat that mentions the reader, as the one line the folded list keeps for it: who mentioned
 * them and where, with the count. Pressing it opens that chat.
 */
export function MentionLine({ mention, open }: { mention: ChatMention; open: () => void }) {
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
