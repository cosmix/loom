import { useAtomValue } from "jotai";
import { AtSign, PenLine } from "lucide-react";
import type { ReactNode } from "react";

import type { ChatRow } from "@/plan/api/schema-rooms";
import { modifiedLabel } from "@/plan/home/standalone-order";
import { mentionCountWords, mentionedBy, type ChatMention } from "./chat-mentions";
import { roomAudienceAtom } from "./room-audience";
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
function RowTime({ row, now }: { row: ChatRow; now: number }) {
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

const listed = new Intl.ListFormat("en", { style: "long", type: "conjunction" });

/** What a message of attachments alone carried, by its first attachment's kind; else a passage. */
const SENT_WORDS: Partial<Record<string, string>> = { file: "a file", findings: "findings" };

/**
 * The quiet line of a row with no state to say: who ended an ended chat, else who spoke last and
 * what they said ("Dana: Can we split it?", "Claude: Done, see section 2"), else who started it.
 * A message of attachments only says what was sent, since it has no words. A solo chat
 * (`claude`) names no person: its own words stand alone, and a row with none has no line.
 */
export function quietLine(row: ChatRow, audience: "people" | "claude" = "people"): string {
  const people = audience === "people";
  if (people && row.state === "ended" && row.ended_by) {
    return "Ended by " + row.ended_by.display_name;
  }
  const said = row.last_message;
  if (said) {
    const person = people ? (said.author?.display_name ?? "Someone") : null;
    const who = said.by_claude ? "Claude" : person;
    if (said.excerpt) return who === null ? said.excerpt : `${who}: ${said.excerpt}`;
    if (said.attachment) {
      const sent = SENT_WORDS[said.attachment] ?? "a passage";
      return who === null ? `Sent ${sent}` : `${who} sent ${sent}`;
    }
  }
  return people ? "Started by " + row.started_by.display_name : "";
}

/**
 * What a row says under its title. A state with something to say is said (Working, Needs an
 * answer); an idle chat says its quiet line instead, and so does an ended one in the Ended group,
 * whose heading has said the state. The people in the chat now stand at the line's end, and are
 * named for a screen reader, whose row has no chat head beside it to name them.
 */
function RowStatus({ row, grouped }: { row: ChatRow; grouped: boolean }) {
  const audience = useAtomValue(roomAudienceAtom);
  const quiet = row.state === "idle" || (row.state === "ended" && grouped);
  const people = audience === "people" ? row.people : [];
  const names = people.map((person) => visibleControls(person.display_name));
  return (
    <span className="chat-room-row-line chat-room-row-status">
      {quiet ? (
        <span className="chat-room-row-by">
          <Untrusted text={quietLine(row, audience)} />
        </span>
      ) : (
        <RoomStateLabel state={row.state} />
      )}
      <RoomPeople people={people} feature={row.feature} decorative />
      {names.length > 0 && <span className="sr-only">Here now: {listed.format(names)}</span>}
    </span>
  );
}

/** Who mentioned the reader in a chat, and how often: the strongest mark a row carries. */
function MentionSignal({ mention }: { mention: ChatMention }) {
  return (
    <span className="chat-room-row-line chat-room-row-signal" data-signal="mention">
      <AtSign aria-hidden="true" />
      <span className="chat-room-mention-words">
        <Untrusted text={mentionedBy(mention.by)} />
      </span>
      <MentionCount count={mention.count} />
    </span>
  );
}

/** The reader's unsent words in a chat, on one line: what they left off writing. */
export function DraftLine({ text }: { text: string }) {
  return (
    <span className="chat-room-row-line chat-room-row-signal" data-signal="draft">
      <PenLine aria-hidden="true" />
      <span className="chat-room-row-draft">
        <strong>Draft</strong> <Untrusted text={text.replace(/\s+/g, " ").trim()} />
      </span>
    </span>
  );
}

/**
 * One chat as a row to choose by. The title, on two lines when it needs them, with the time of
 * its last message; under it the state or the last thing said, and the people in it now. Then what
 * concerns the reader alone, each on a line of its own: who mentioned them, with the count, and
 * the words they left unsent. `last` marks the chat the reader came back from, which keeps the
 * wash. Who started the chat is the row's tooltip too, for a row whose second line is something
 * else: a state, or what was said last.
 */
export function ChatListRow({
  row,
  now,
  mention,
  draft,
  last,
  grouped = false,
  open,
}: {
  row: ChatRow;
  now: number;
  mention: ChatMention | undefined;
  draft: string;
  last: boolean;
  grouped?: boolean;
  open: () => void;
}) {
  const people = useAtomValue(roomAudienceAtom) === "people";
  const startedBy = "Started by " + visibleControls(row.started_by.display_name);
  return (
    <li
      className="chat-room-row"
      data-state={row.state}
      data-mentioned={mention ? "" : undefined}
      data-last={last ? "" : undefined}
    >
      <button
        type="button"
        className="chat-room-row-choice"
        data-chat-row={row.id}
        title={people ? startedBy : undefined}
        onClick={open}
      >
        <span className="chat-room-row-line">
          <strong className="chat-room-row-title">
            <Untrusted text={row.name} />
          </strong>
          <RowTime row={row} now={now} />
        </span>
        <RowStatus row={row} grouped={grouped} />
        {mention && <MentionSignal mention={mention} />}
        {draft.trim() !== "" && <DraftLine text={draft} />}
      </button>
    </li>
  );
}

/**
 * A row that is no chat of the list, in the rows' own anatomy: the session shown on this feature
 * (a pressure run, a kickoff), or the new chat the reader has begun to write.
 */
export function PlaceRow({
  title,
  children,
  open,
  rowId,
}: {
  title: string;
  children: ReactNode;
  open: () => void;
  /** What `lastRoomAtom` holds once the reader has left this row's view, so Back finds the row. */
  rowId?: string;
}) {
  return (
    <li className="chat-room-row">
      <button type="button" className="chat-room-row-choice" data-chat-row={rowId} onClick={open}>
        <span className="chat-room-row-line">
          <strong className="chat-room-row-title">
            <Untrusted text={title} />
          </strong>
        </span>
        {children}
      </button>
    </li>
  );
}
