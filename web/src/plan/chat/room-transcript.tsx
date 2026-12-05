import { useAtomValue } from "jotai";
import { useMemo } from "react";

import type { Turn } from "@/plan/api/schema-chat";
import type { MessageView, RoomSnapshot, TurnView } from "@/plan/api/schema-rooms";
import { personColour } from "@/plan/live/presence-atoms";
import { Chip, useOpenChip } from "./chips";
import { FileChip } from "./file-chip";
import { MessagePassages } from "./items";
import { turnsAtom } from "./model";
import { RoomPermission } from "./room-permission";
import { acknowledgedMessages, roomPostAttemptsAtom } from "./room-posts";
import { RoomAvatar } from "./room-people";
import { TurnFooter } from "./turn-footer";
import { TurnItems, TypingBubble } from "./turn-items";
import { useFollow } from "./use-follow";
import { Untrusted } from "./visible-controls";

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

function RoomMessage({ message, feature }: { message: MessageView; feature: string }) {
  const { author, attachments, to_claude, text, note } = message;
  return (
    <article className="chat-room-message" data-to-claude={to_claude || undefined}>
      <div className="chat-room-message-author" style={{ color: personColour(feature, author.id) }}>
        <RoomAvatar person={author} feature={feature} />
        <strong>
          <Untrusted text={author.display_name} />
        </strong>
        {to_claude && <span className="chat-room-address">to Claude</span>}
      </div>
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
        <p className="plan-fine">
          <Untrusted text={note} />
        </p>
      )}
    </article>
  );
}

function RoomTurn({ view, room }: { view: TurnView; room: RoomSnapshot }) {
  const { turn, asker, outcome, stopped_by, turn_key } = view;
  // The recorded room message is the turn's opening. Room permissions have their own cards.
  const prompts = room.prompts.filter((prompt) => prompt.turn === view.id);

  return (
    <section className="chat-turn" aria-label="Claude turn">
      {view.message && (
        <p className="plan-fine">
          <Untrusted text={asker.display_name + " asked"} />
        </p>
      )}
      <RoomReply turn={turn} room={room} />
      {prompts
        .filter(({ answer }) => answer != null)
        .map((prompt) => (
          <RoomPermission key={prompt.request_id} prompt={prompt} chat={room.chat} />
        ))}
      {outcome === "interrupted_by_restart" && (
        <p className="plan-fine">Interrupted by a restart</p>
      )}
      {stopped_by && (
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
  const byMessage = new Map(room.turns.map((turn) => [turn.message, turn]));
  const knownMessages = new Set(room.messages.map((message) => message.id));
  const acknowledged = acknowledgedMessages(attempts, room.chat.id, room.messages);
  const messages = [...room.messages, ...acknowledged]
    .filter(({ state }) => state === "posted" || state === "delivered")
    .sort((a, b) => a.seq - b.seq);
  return (
    <>
      {messages.map((message) => {
        const turn = byMessage.get(message.id);
        return (
          <div className="chat-turn" key={message.id}>
            <RoomMessage message={message} feature={room.chat.feature} />
            {turn && <RoomTurn view={turn} room={room} />}
          </div>
        );
      })}
      {room.turns
        .filter((turn) => !knownMessages.has(turn.message))
        .map((turn) => (
          <RoomTurn key={turn.id} view={turn} room={room} />
        ))}
      {live.map((turn) => (
        <section key={turn.id} className="chat-turn" aria-label="Claude turn">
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
    <div className="chat-transcript-frame">
      <div
        ref={scroll.scroller}
        onScroll={scroll.onScroll}
        role="log"
        aria-label="Chat transcript"
        aria-live="polite"
        aria-relevant="additions"
        tabIndex={0}
        className="chat-transcript min-h-0 flex-1 overflow-y-auto overscroll-contain font-sans"
        style={{ unicodeBidi: "plaintext", direction: "ltr", overflowAnchor: "none" }}
      >
        <div ref={scroll.content} className="chat-transcript-flow">
          <RoomConversation room={room} live={live} />
        </div>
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
      {scroll.activity && (
        <button type="button" onClick={scroll.follow} className="chat-follow">
          New activity
        </button>
      )}
    </div>
  );
}
