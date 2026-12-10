import { atom, useAtomValue } from "jotai";

import { connectionPhaseAtom, planSocketAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";
import { roomAudienceAtom } from "./room-audience";
import { roomTypingAtom } from "./room-model";
import { Untrusted } from "./visible-controls";

const lastTypingAtom = atom<number | null>(null);
const formatNames = new Intl.ListFormat("en", { type: "conjunction" });

export function reportRoomTyping(store: Store, chat: string): void {
  if (store.get(connectionPhaseAtom) !== "open") return;
  const now = Date.now();
  const last = store.get(lastTypingAtom);
  if (last !== null && now - last < 2000) return;
  if (store.get(planSocketAtom)?.send({ type: "chat", command: "typing", chat })) {
    store.set(lastTypingAtom, now);
  }
}

export function RoomTypingLine() {
  const typing = useAtomValue(roomTypingAtom);
  if (useAtomValue(roomAudienceAtom) === "claude") return null;
  const names = typing?.names ?? [];
  const label =
    typing?.several || names.length > 3
      ? "Several people are typing"
      : names.length > 0
        ? `${formatNames.format(names)} ${names.length === 1 ? "is" : "are"} typing`
        : "";
  return (
    <p className="chat-room-typing plan-fine" aria-live="polite">
      {label && <Untrusted text={label} />}
    </p>
  );
}
