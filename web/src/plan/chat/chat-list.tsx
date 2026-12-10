import { useAtomValue, useStore } from "jotai";
import { useEffect, useId, useRef, type KeyboardEvent, type RefObject } from "react";

import { useNow } from "@/components/hooks/use-now";
import type { ChatRow } from "@/plan/api/schema-rooms";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { LoadState } from "@/plan/ui/load-state";
import { ChatListEmpty } from "./chat-list-empty";
import { ChatListRow, DraftLine, PlaceRow } from "./chat-list-row";
import { PendingTray } from "./chat-list-tray";
import { shownMentionsAtom, unseenMentions, type ChatMention } from "./chat-mentions";
import { STATE_NAME } from "./chat-state-glyph";
import { focusComposerAtom } from "./composer-hooks";
import { useSessionTitle } from "./panel-head";
import { roomDraft, roomDraftsAtom } from "./room-drafts";
import { roomListsAtom } from "./room-model";
import { OWN_CHOICE, useRoomNav } from "./room-nav";
import { ROOM_START_ROLE_NOTE } from "./room-offer";
import { lastRoomAtom, roomFocusAtom, roomLobbyAtom } from "./room-panel-state";
import { canStartChatHereAtom, panelSessionAtom } from "./session-home";
import "./room-list.css";

const activity = (row: ChatRow) => row.last_message_at ?? row.started_at;

/**
 * The order the rows are read in. First the chats that mention the reader, newest mention first
 * (`mentions` comes in that order), so a mention is never under the scroll; then the other live
 * chats by their last message, newest first. Ended chats that mention nobody follow in a group of
 * their own, in the same order.
 */
export function orderChats(rows: ChatRow[], mentions: ChatMention[]) {
  const rank = new Map(mentions.map((mention, index) => [mention.chat, index]));
  const place = (row: ChatRow) => rank.get(row.id) ?? mentions.length;
  const sorted = [...rows].sort(
    (left, right) =>
      place(left) - place(right) ||
      activity(right).localeCompare(activity(left)) ||
      left.id.localeCompare(right.id),
  );
  const tail = (row: ChatRow) => row.state === "ended" && !rank.has(row.id);
  return { live: sorted.filter((row) => !tail(row)), ended: sorted.filter(tail) };
}

/**
 * Lands the focus the reader's own move asked for (room-nav.ts): back from a chat, its row; back
 * from the new chat, the way into it (Start a chat in a list with no chat, else the bar's New
 * chat). The list's title stands in for a target that has gone.
 */
function useListFocus(root: RefObject<HTMLElement | null>): void {
  const store = useStore();
  useEffect(() => {
    const request = store.get(roomFocusAtom);
    if (request !== "row" && request !== "new-chat") return;
    store.set(roomFocusAtom, null);
    const panel = root.current?.closest<HTMLElement>(".chat-panel") ?? document.body;
    const last = store.get(lastRoomAtom);
    const find = (selector: string) => panel.querySelector<HTMLElement>(selector);
    const target =
      request === "row"
        ? [...panel.querySelectorAll<HTMLElement>("[data-chat-row]")].find(
            (row) => row.dataset.chatRow === last,
          )
        : (find(".chat-list-start button") ?? find(".chat-bar-new button"));
    (target ?? find("[data-chat-heading]"))?.focus();
  }, [store, root]);
}

/**
 * A request for the box's focus while the list is showing (the `c` key, Mention in chat, Discuss)
 * takes a person who may start a chat to the new chat, whose box answers it. Anyone else has no
 * box here, so the request ends: left set, it would pull the focus into the next chat they open.
 */
function useComposeRequest(): void {
  const store = useStore();
  const requested = useAtomValue(focusComposerAtom);
  const canStart = useAtomValue(canStartChatHereAtom);
  useEffect(() => {
    if (!requested) return;
    if (canStart) store.set(roomLobbyAtom, "new");
    else store.set(focusComposerAtom, false);
  }, [store, requested, canStart]);
}

const STEPS: Record<string, (at: number, count: number) => number> = {
  ArrowDown: (at, count) => Math.min(at + 1, count - 1),
  ArrowUp: (at) => Math.max(at - 1, 0),
  Home: () => 0,
  End: (_at, count) => count - 1,
};

/** The arrow keys, Home and End move between the rows; Tab still visits each one. */
function moveBetweenRows(event: KeyboardEvent<HTMLElement>): void {
  const step = STEPS[event.key];
  const rows = [...event.currentTarget.querySelectorAll<HTMLElement>(".chat-room-row-choice")];
  const at = rows.indexOf(document.activeElement as HTMLElement);
  if (!step || at < 0) return;
  event.preventDefault();
  rows[step(at, rows.length)]?.focus();
}

/** The rows that are no chat: the session shown on this feature and the new chat being written. */
function usePlaces(feature: string) {
  const session = useAtomValue(panelSessionAtom);
  const title = useSessionTitle(session);
  const canStart = useAtomValue(canStartChatHereAtom);
  const text = roomDraft(useAtomValue(roomDraftsAtom), { feature, chat: null }).text;
  return { session, title, draft: canStart && text.trim() !== "" ? text : null };
}

type Places = ReturnType<typeof usePlaces>;

function PlaceRows({ session, title, draft }: Places) {
  const nav = useRoomNav();
  return (
    <>
      {session && (
        <PlaceRow title={title} open={nav.session} rowId={session.id}>
          <span className="chat-room-row-line chat-room-row-status">
            <span className="chat-room-row-by">{STATE_NAME[session.state]}</span>
          </span>
        </PlaceRow>
      )}
      {draft !== null && (
        <PlaceRow title="New chat" open={nav.startNew}>
          <DraftLine text={draft} />
        </PlaceRow>
      )}
    </>
  );
}

type Rows = { feature: string; rows: ChatRow[]; mentions: ChatMention[] };

/** The feature's chats as rows, the ended ones under their own heading. */
function ChatRows({ feature, rows, mentions }: Rows) {
  const nav = useRoomNav();
  const now = useNow(60_000);
  const drafts = useAtomValue(roomDraftsAtom);
  const last = useAtomValue(lastRoomAtom);
  const heading = useId();
  const places = usePlaces(feature);
  const { live, ended } = orderChats(rows, mentions);
  // A list with no rows at all is no list: the empty state stands where it would be.
  if (rows.length === 0 && !places.session && places.draft === null) return null;
  const row = (chat: ChatRow, grouped: boolean) => (
    <ChatListRow
      key={chat.id}
      row={chat}
      now={now}
      mention={mentions.find((mention) => mention.chat === chat.id)}
      draft={roomDraft(drafts, { feature, chat: chat.id }).text}
      last={last === chat.id}
      grouped={grouped}
      open={() => nav.open(chat.id)}
    />
  );
  return (
    <ul role="list" aria-label="Feature chats" className="chat-list">
      <PlaceRows {...places} />
      {live.map((chat) => row(chat, false))}
      {ended.length > 0 && (
        <li className="chat-list-ended">
          <h3 id={heading} className="chat-list-group">
            Ended <span className="chat-list-group-count">{ended.length}</span>
          </h3>
          <ul role="list" aria-labelledby={heading} className="chat-list">
            {ended.map((chat) => row(chat, true))}
          </ul>
        </li>
      )}
    </ul>
  );
}

/**
 * Under the rows, outside their scroll: the attachments the reader holds with no chat open
 * (chat-list-tray.tsx), and, for a person whose role starts no chat (`explain`), who does. The
 * empty list says that itself. With neither, the foot is absent.
 */
function ListFoot(props: { feature: string; rows: ChatRow[] | undefined; explain: boolean }) {
  const { feature, rows, explain } = props;
  return (
    <div className="chat-list-foot">
      <PendingTray feature={feature} rows={rows} />
      {explain && <p className="plan-fine">{ROOM_START_ROLE_NOTE}</p>}
    </div>
  );
}

/**
 * The feature's chats: the panel's body while no chat is open (room-content.tsx), under the bar
 * that titles it. It takes the height the transcript takes and scrolls inside itself. A feature
 * with no chat draws the empty state where its rows would stand (chat-list-empty.tsx), under the
 * rows that are no chat when it has any. The scroller carries the class live/follow-input.ts reads
 * a reader's own choice of chat from.
 */
export function ChatList({ feature }: { feature: string }) {
  const rows = useAtomValue(roomListsAtom).get(feature);
  const mentions = unseenMentions(useAtomValue(shownMentionsAtom), feature, null);
  const outranked = !canEditRole(useAtomValue(roleForFeatureAtom)(feature));
  const root = useRef<HTMLDivElement>(null);
  useListFocus(root);
  useComposeRequest();
  const empty = rows?.length === 0;
  return (
    <div ref={root} className="chat-list-view">
      <div className={`chat-list-scroll ${OWN_CHOICE}`} onKeyDown={moveBetweenRows}>
        {rows === undefined && <LoadState state="loading" title="Loading chats…" size="compact" />}
        {rows !== undefined && <ChatRows feature={feature} rows={rows} mentions={mentions} />}
        {empty && <ChatListEmpty feature={feature} />}
      </div>
      <ListFoot feature={feature} rows={rows} explain={outranked && !empty} />
    </div>
  );
}
