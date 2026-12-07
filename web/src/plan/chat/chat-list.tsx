import { useAtomValue, useSetAtom, useStore } from "jotai";
import { ChevronRight, SquarePen } from "lucide-react";
import { useEffect, useRef, type ReactNode, type RefObject } from "react";

import type { ChatRow } from "@/plan/api/schema-rooms";
import { roleForFeatureAtom } from "@/plan/members/role-atoms";
import { hostedStoppingReasonAtom, serverInfoAtom } from "@/plan/state/atoms";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { ChatListRow, MentionLine } from "./chat-list-row";
import { chatMentionsAtom, unseenMentions, type ChatMention } from "./chat-mentions";
import { composeAfterAtom, focusComposerAtom } from "./composer-hooks";
import { roomListsAtom, roomSnapshotAtom, selectRoomAtom } from "./room-model";
import { ROOM_START_ROLE_NOTE } from "./room-offer";
import { canStartChatHereAtom } from "./session-home";
import "./room.css";
import "./room-list.css";
import "./room-head.css";

function newestFirst(left: ChatRow, right: ChatRow): number {
  return (
    Number(left.state === "ended") - Number(right.state === "ended") ||
    right.started_at.localeCompare(left.started_at) ||
    left.id.localeCompare(right.id)
  );
}

// What a chat here is stays in the room guide (`CHATS_SHARED`), which says it once.
const NO_CHATS = "No chats yet.";

/** The most mention lines the folded list keeps; the rest are a count that unfolds it. */
const FOLDED_MENTIONS = 2;

/**
 * With chats to join and none open (`offered`), the list is what the panel has to offer, so it
 * opens. Keyed on that state alone: a list the reader closed stays closed until a chat was open
 * in between.
 */
function useOfferedList(details: RefObject<HTMLDetailsElement | null>, offered: boolean): void {
  useEffect(() => {
    if (offered && details.current) details.current.open = true;
  }, [details, offered]);
}

/**
 * An open chat gets the panel's height: the list folds when a chat opens, whichever way it was
 * opened (a row, an offer's Join, a restored selection). The reader can unfold it again; its rows
 * then scroll inside a capped height (room-list.css).
 */
function useClosedWhileOpen(details: RefObject<HTMLDetailsElement | null>, chat: string | null) {
  useEffect(() => {
    if (chat !== null && details.current) details.current.open = false;
  }, [details, chat]);
}

/**
 * What the folded list still says: a line for each chat that mentions the reader and is not the
 * one on screen, so a mention is never under a fold. Unfolded, the rows carry the same marks and
 * these lines are not drawn (room-list.css keys that on the disclosure's `open`).
 */
function FoldedMentions({
  mentions,
  open,
  unfold,
}: {
  mentions: ChatMention[];
  open: (chat: string) => void;
  unfold: () => void;
}) {
  if (!mentions.length) return null;
  const more = mentions.length - FOLDED_MENTIONS;
  return (
    <ul role="list" aria-label="Chats that mention you" className="chat-room-mentions">
      {mentions.slice(0, FOLDED_MENTIONS).map((mention) => (
        <MentionLine key={mention.chat} mention={mention} open={() => open(mention.chat)} />
      ))}
      {more > 0 && (
        <li>
          <button type="button" className="chat-room-mention-more" onClick={unfold}>
            {more === 1 ? "1 more chat mentions you" : `${more} more chats mention you`}
          </button>
        </li>
      )}
    </ul>
  );
}

/** The feature's chats, live ones first, behind the Chats disclosure with their count. */
function ChatRows({
  chats,
  selected,
  mentions,
  open,
}: {
  chats: ChatRow[];
  selected: string | null;
  mentions: ChatMention[];
  open: (chat: string) => void;
}) {
  return (
    <>
      <summary>
        <ChevronRight className="chat-room-list-chevron" aria-hidden="true" />
        Chats
        <span className="chat-room-list-count">{chats.length}</span>
      </summary>
      <ul role="list" aria-label="Feature chats">
        {chats.map((row) => (
          <ChatListRow
            key={row.id}
            row={row}
            selected={selected === row.id}
            mention={mentions.find((mention) => mention.chat === row.id)}
            open={() => open(row.id)}
          />
        ))}
      </ul>
    </>
  );
}

/** The feature's chats in time order, with the open one among them even before its row arrives. */
function useChats(feature: string) {
  const room = useAtomValue(roomSnapshotAtom);
  const rows = useAtomValue(roomListsAtom).get(feature);
  const current = room?.chat.feature === feature ? room.chat : null;
  const other = rows?.filter((row) => row.id !== current?.id) ?? [];
  const chats = (current ? [...other, current] : other).sort(newestFirst);
  return { chats, current, loaded: rows !== undefined };
}

/** New chat, for a person who may start one here: it clears the selection for a first message. */
function NewChat({ start }: { start: () => void }) {
  const canStart = useAtomValue(canStartChatHereAtom);
  const readOnly = (useAtomValue(serverInfoAtom)?.read_only.length ?? 0) > 0;
  const stopping = useAtomValue(hostedStoppingReasonAtom);
  if (!canStart || readOnly) return null;
  return (
    <DisabledReason reason={stopping} onClick={start} size="sm" look="quiet">
      <SquarePen aria-hidden="true" /> New chat
    </DisabledReason>
  );
}

/**
 * The panel's top bar on a feature: the Chats disclosure with the feature's chats under it, New
 * chat, and the panel's own control (`end`: Collapse chat, or Close chat in the sheet). With no
 * chat yet there is nothing to disclose, so the bar says so in the disclosure's place. The root's
 * class is the one live/follow-input.ts reads a reader's own choice of chat from.
 */
export function ChatList({ feature, end }: { feature: string; end?: ReactNode }) {
  const store = useStore();
  const select = useSetAtom(selectRoomAtom);
  const selected = useAtomValue(selectRoomAtom);
  const { chats, current, loaded } = useChats(feature);
  const role = useAtomValue(roleForFeatureAtom)(feature);
  const mentions = unseenMentions(useAtomValue(chatMentionsAtom), feature, current?.id ?? null);
  const details = useRef<HTMLDetailsElement>(null);
  useOfferedList(details, chats.length > 0 && selected === null && current === null);
  useClosedWhileOpen(details, current?.id ?? null);
  const choose = (chat: string | null) => {
    if (details.current) {
      details.current.open = false;
      details.current.querySelector("summary")?.focus();
    }
    select(chat);
    if (chat === null) {
      store.set(composeAfterAtom, null);
      store.set(focusComposerAtom, true);
    }
  };
  const unfold = () => {
    if (details.current) details.current.open = true;
  };
  return (
    <div className="chat-room-list">
      <details ref={details} className="chat-room-fold" hidden={chats.length === 0}>
        <ChatRows chats={chats} selected={selected} mentions={mentions} open={choose} />
      </details>
      <p role="status" className="chat-room-list-none" hidden={chats.length > 0}>
        {loaded ? NO_CHATS : "Loading chats…"}
      </p>
      <div className="chat-room-list-side">
        <NewChat start={() => choose(null)} />
        {end}
      </div>
      <FoldedMentions mentions={mentions} open={choose} unfold={unfold} />
      {role === "commenter" && (
        <p className="plan-fine chat-room-list-note">{ROOM_START_ROLE_NOTE}</p>
      )}
    </div>
  );
}
