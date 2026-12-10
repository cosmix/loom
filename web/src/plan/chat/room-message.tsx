import { useAtomValue } from "jotai";

import { useNow } from "@/components/hooks/use-now";
import type { MessageView } from "@/plan/api/schema-rooms";
import { Chip, useOpenChip } from "./chips";
import { FileChip } from "./file-chip";
import { MessagePassages } from "./items";
import { roomAudienceAtom } from "./room-audience";
import { RoomAvatar } from "./room-people";
import { Untrusted } from "./visible-controls";

const CLOCK = new Intl.DateTimeFormat(undefined, {
  hour: "2-digit",
  minute: "2-digit",
  hourCycle: "h23",
});
const DAY = new Intl.DateTimeFormat(undefined, { day: "numeric", month: "short" });
const FULL = new Intl.DateTimeFormat(undefined, { dateStyle: "long", timeStyle: "short" });

/** One person's messages inside this long read as one entry: the name is not repeated. */
const SAME_ENTRY_MS = 5 * 60_000;

/**
 * Whether `message` carries on the entry `previous` began: the same author, soon after, with
 * nothing of Claude's between them. A message to Claude, and one Claude answered (`answered`),
 * always stand alone: the thread line binds exactly one question to its reply.
 */
export function continuesEntry(
  previous: MessageView | undefined,
  answered: boolean,
  message: MessageView,
): boolean {
  if (!previous || answered || previous.to_claude || message.to_claude) return false;
  if (previous.author.id !== message.author.id) return false;
  const gap = Date.parse(message.at) - Date.parse(previous.at);
  // A message this tab has just sent has no recorded time yet; it follows what is on screen.
  return Number.isNaN(gap) || gap < SAME_ENTRY_MS;
}

/**
 * When a message was written: the clock for today's, the day before the clock for an older one,
 * and the full date as the tooltip. Nothing for a message whose time the server has yet to send.
 */
function MessageTime({ at }: { at: string }) {
  const now = useNow(60_000);
  const time = Date.parse(at);
  if (Number.isNaN(time)) return null;
  const date = new Date(time);
  const today = date.toDateString() === new Date(now).toDateString();
  return (
    <time
      className="chat-room-message-time"
      dateTime={date.toISOString()}
      title={FULL.format(date)}
    >
      {today ? CLOCK.format(date) : `${DAY.format(date)}, ${CLOCK.format(date)}`}
    </time>
  );
}

function MessageAttachments({ attachments }: Pick<MessageView, "attachments">) {
  const open = useOpenChip();
  if (!attachments.length) return null;
  return (
    <div role="group" aria-label="Sent attachments" className="chat-chips">
      {attachments.map((attachment, index) =>
        attachment.kind === "file" && attachment.file ? (
          <FileChip key={index} file={attachment.file} />
        ) : (
          <Chip
            key={index}
            attachment={attachment}
            quote={attachment.quote}
            changed={attachment.changed_since_selected}
            locked={attachment.locked !== null}
            onOpen={open(attachment)}
          />
        ),
      )}
    </div>
  );
}

/**
 * One message of a person's, hung from their avatar: the name, whom it addresses when that is
 * Claude, and the time, over the words. A message that carries on its author's entry (`continues`)
 * draws the words alone; its name stays in the markup for a screen reader. A solo planner has one
 * author, so its messages carry no avatar or name.
 */
export function RoomMessage({
  message,
  feature,
  continues,
}: {
  message: MessageView;
  feature: string;
  continues: boolean;
}) {
  const { author, attachments, to_claude, text, note, at } = message;
  const people = useAtomValue(roomAudienceAtom) === "people";
  return (
    <article
      className="chat-room-message"
      data-to-claude={to_claude || undefined}
      data-continues={continues || undefined}
      data-authorless={!people || undefined}
    >
      {people && !continues && <RoomAvatar person={author} feature={feature} />}
      <header className={continues ? "sr-only" : "chat-room-message-author"}>
        {people && (
          <strong>
            <Untrusted text={author.display_name} />
          </strong>
        )}
        {people && to_claude && <span className="chat-room-address">to Claude</span>}
        {!continues && <MessageTime at={at} />}
      </header>
      <div className="chat-room-message-body">
        <MessagePassages attachments={attachments} />
        {text && (
          <p className="whitespace-pre-wrap break-words">
            <Untrusted text={text} />
          </p>
        )}
        <MessageAttachments attachments={attachments} />
      </div>
      {note && (
        <p className="plan-fine chat-room-message-note">
          <Untrusted text={note} />
        </p>
      )}
    </article>
  );
}
