import { useAtomValue } from "jotai";
import { useMemo } from "react";

import type { Turn } from "@/plan/api/schema-chat";
import type { RoomSnapshot, TurnView } from "@/plan/api/schema-rooms";
import { turnsAtom } from "./model";
import { roomAudienceAtom } from "./room-audience";
import { continuesEntry, RoomMessage } from "./room-message";
import { arrange } from "./room-order";
import { RoomPermission } from "./room-permission";
import { acknowledgedMessages, roomPostAttemptsAtom } from "./room-posts";
import { ClaudeAvatar } from "./room-people";
import { TurnFooter } from "./turn-footer";
import { TurnItems, TypingBubble } from "./turn-items";
import { useFollow } from "./use-follow";
import { Untrusted } from "./visible-controls";
import "./room-transcript.css";

/** Who a turn is from: Claude's mark and name, and whose question it answers when it has one. */
function TurnHead({ feature, asker }: { feature: string; asker: string | null }) {
  return (
    <header className="chat-room-turn-head">
      <ClaudeAvatar feature={feature} />
      <strong>Claude</strong>
      {asker !== null && (
        <span className="chat-room-address">
          <Untrusted text={"replying to " + asker} />
        </span>
      )}
    </header>
  );
}

function RoomTurn({ view, room }: { view: TurnView; room: RoomSnapshot }) {
  const { turn, asker, outcome, stopped_by, turn_key } = view;
  const people = useAtomValue(roomAudienceAtom) === "people";
  // The recorded room message is the turn's opening. Room permissions have their own cards.
  const prompts = room.prompts.filter((prompt) => prompt.turn === view.id);

  return (
    <section className="chat-turn chat-room-turn" aria-label="Claude turn">
      <TurnHead
        feature={room.chat.feature}
        asker={people && view.message ? asker.display_name : null}
      />
      <RoomReply turn={turn} room={room} />
      {prompts
        .filter(({ answer }) => answer != null)
        .map((prompt) => (
          <RoomPermission key={prompt.request_id} prompt={prompt} chat={room.chat} />
        ))}
      {outcome === "interrupted_by_restart" && (
        <p className="plan-fine">Interrupted by a restart</p>
      )}
      {people && stopped_by && (
        <p className="plan-fine">
          <Untrusted text={"Stopped by " + stopped_by.display_name} />
        </p>
      )}
      <TurnFooter turn={turn} turnKey={turn_key ?? null} />
      {room.chat.state === "working" && turn.open && <TypingBubble />}
    </section>
  );
}

function RoomReply({ turn, room }: { turn: Turn; room: RoomSnapshot }) {
  const promptIds = new Set(room.prompts.map(({ request_id }) => request_id));
  const items = turn.items.filter(
    (item) =>
      item.type !== "user" && (item.type !== "permission" || !promptIds.has(item.request_id)),
  );
  return <TurnItems turn={{ ...turn, items }} />;
}

function RoomConversation({ room, live }: { room: RoomSnapshot; live: Turn[] }) {
  const attempts = useAtomValue(roomPostAttemptsAtom);
  const acknowledged = acknowledgedMessages(attempts, room.chat.id, room.messages);
  const messages = [...room.messages, ...acknowledged]
    .filter(({ state }) => state === "posted" || state === "delivered")
    .sort((a, b) => a.seq - b.seq);
  const entries = arrange(messages, room.turns);
  return (
    <>
      {entries.map((entry, index) => {
        if (entry.kind === "turn") {
          return <RoomTurn key={entry.turn.id} view={entry.turn} room={room} />;
        }
        const { message, turn } = entry;
        // Nothing of Claude's stands between two messages that read as one entry.
        const before = entries[index - 1];
        const previous = before?.kind === "message" ? before : undefined;
        const continues = continuesEntry(previous?.message, previous?.turn !== undefined, message);
        return (
          // inbox/room-place.tsx finds a message by its place among these wrappers.
          <div className="chat-turn" data-continues={continues || undefined} key={message.id}>
            <RoomMessage message={message} feature={room.chat.feature} continues={continues} />
            {turn && <RoomTurn view={turn} room={room} />}
          </div>
        );
      })}
      {live.map((turn) => (
        <section key={turn.id} className="chat-turn chat-room-turn" aria-label="Claude turn">
          <TurnHead feature={room.chat.feature} asker={null} />
          <RoomReply turn={turn} room={room} />
          <TurnFooter turn={turn} turnKey={null} />
          {room.chat.state === "working" && turn.open && <TypingBubble />}
        </section>
      ))}
      {room.prompts
        .filter(
          (prompt) => prompt.answer != null && !room.turns.some((view) => view.id === prompt.turn),
        )
        .map((prompt) => (
          <RoomPermission key={prompt.request_id} prompt={prompt} chat={room.chat} />
        ))}
    </>
  );
}

export function RoomTranscript({ room }: { room: RoomSnapshot }) {
  const turns = useAtomValue(turnsAtom);
  // The projection appends turns whose records have yet to arrive after the recorded list.
  const live = useMemo(() => turns.slice(room.turns.length), [turns, room.turns.length]);
  const scroll = useFollow(turns, room.messages);
  return (
    <div className="chat-transcript-frame chat-room-frame">
      {/* The pill lies on the log, not on the frame, which scrolls between decisions. */}
      <div className="chat-room-log">
        <div
          ref={scroll.scroller}
          onScroll={scroll.onScroll}
          role="log"
          aria-label="Chat transcript"
          aria-live="polite"
          aria-relevant="additions"
          tabIndex={0}
          className="chat-transcript chat-room-transcript min-h-0 flex-1 overflow-y-auto overscroll-contain font-sans"
          style={{ unicodeBidi: "plaintext", direction: "ltr", overflowAnchor: "none" }}
        >
          <div ref={scroll.content} className="chat-transcript-flow">
            <RoomConversation room={room} live={live} />
          </div>
        </div>
        {scroll.activity && (
          <button type="button" onClick={scroll.follow} className="chat-follow">
            New activity
          </button>
        )}
      </div>
      {room.prompts
        .filter(({ answer }) => answer == null)
        .map((prompt) => (
          <RoomPermission
            key={prompt.request_id}
            chat={room.chat}
            prompt={prompt}
            showAsker={
              !room.turns.some(
                (view) => view.id === prompt.turn && view.asker.id === prompt.asker.id,
              )
            }
          />
        ))}
    </div>
  );
}
