import { useAtomValue, useStore } from "jotai/react";
import { useEffect, useRef } from "react";

import type { RoomSnapshot } from "@/plan/api/schema-rooms";
import { roomSnapshotAtom, selectRoomAtom } from "@/plan/chat/room-model";
import { screenAtom } from "@/plan/chat/screen";
import { revealChat } from "@/plan/chat/sheet-state";

function messageTarget(panel: HTMLElement, room: RoomSnapshot, id: string) {
  // The transcript renders recorded messages in sequence, then Claude-only turns. Local
  // acknowledgements append after the recorded messages until their server frame arrives.
  const messages = room.messages
    .filter(({ state }) => state === "posted" || state === "delivered")
    .sort((a, b) => a.seq - b.seq);
  const index = messages.findIndex((message) => message.id === id);
  if (index >= 0)
    return panel.querySelectorAll<HTMLElement>(".chat-transcript-flow > div.chat-turn")[index];
  const queued = room.queue.findIndex((message) => message.id === id);
  return panel.querySelectorAll<HTMLElement>(".chat-queue-row")[queued];
}

function roomTarget(room: RoomSnapshot, message: string | null, prompt: string | null) {
  const panel = document.querySelector<HTMLElement>(".chat-panel:not([hidden])");
  if (!panel) return;
  if (message) return messageTarget(panel, room, message);
  const pending = room.prompts.filter(({ answer }) => answer == null);
  const index = pending.findIndex(({ request_id }) => request_id === prompt);
  return index < 0
    ? panel.querySelector<HTMLElement>(".chat-transcript")
    : panel.querySelectorAll<HTMLElement>(".chat-transcript-frame > .chat-decision")[index];
}

export function InboxRoomPlace({
  feature,
  chat,
  message,
  prompt,
}: {
  feature: string;
  chat: string;
  message: string | null;
  prompt: string | null;
}) {
  const store = useStore();
  const screenFeature = useAtomValue(screenAtom)?.feature;
  const room = useAtomValue(roomSnapshotAtom);
  const arrived = useRef(false);

  useEffect(() => {
    // ScreenSync closes the previous feature's room before we select the destination.
    if (screenFeature !== feature) return;
    revealChat(store);
    store.set(selectRoomAtom, chat);
  }, [store, screenFeature, feature, chat]);

  useEffect(() => {
    if (room?.chat.id !== chat || arrived.current) return;
    const move = () => {
      const target = roomTarget(room, message, prompt);
      if (!target || arrived.current) return;
      arrived.current = true;
      observer.disconnect();
      if (!target.hasAttribute("tabindex")) target.tabIndex = -1;
      target.focus({ preventScroll: true });
      target.scrollIntoView?.({ block: "center", behavior: "instant" });
    };
    // A mobile sheet is portaled, and may commit after the room snapshot.
    const observer = new MutationObserver(move);
    observer.observe(document.body, { childList: true, subtree: true });
    const frame = requestAnimationFrame(move);
    return () => {
      observer.disconnect();
      cancelAnimationFrame(frame);
    };
  }, [chat, room, message, prompt]);

  return null;
}
