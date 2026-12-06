import { atom } from "jotai";

import type { Attachment, CommandResult } from "@/plan/api/schema-chat";
import type { PersonView } from "@/plan/api/schema-person";
import type { MessageView, RoomCommand, RoomFrame } from "@/plan/api/schema-rooms";
import { planSocketAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

export type RoomPost = Extract<RoomCommand, { command: "post" }>;
type Receipt = Extract<RoomFrame, { room: "accepted" | "not_sent" }>;
type AttemptState =
  | { kind: "pending"; timer: number }
  | { kind: "failed"; reason?: string }
  | { kind: "accepted"; chat: string; id: string };
type Attempt = {
  post: RoomPost;
  author: PersonView;
  addressed: boolean;
  /** The post's attachments as the transcript draws them until the room's record arrives. */
  shown: Attachment[];
  state: AttemptState;
};

export const roomPostAttemptsAtom = atom<ReadonlyMap<string, Attempt>>(new Map());

function writeAttempt(store: Store, attempt: Attempt): void {
  store.set(roomPostAttemptsAtom, (attempts) =>
    new Map(attempts).set(attempt.post.client_id, attempt),
  );
}

export function sendRoomPost(
  store: Store,
  post: RoomPost,
  author: PersonView,
  addressed: boolean,
  shown: Attachment[],
): void {
  const prior = store.get(roomPostAttemptsAtom).get(post.client_id);
  if (prior && prior.state.kind !== "failed") return;

  const timer = window.setTimeout(() => {
    writeAttempt(store, { post, author, addressed, shown, state: { kind: "failed" } });
  }, 5000);
  writeAttempt(store, { post, author, addressed, shown, state: { kind: "pending", timer } });
  try {
    if (store.get(planSocketAtom)?.send({ ...post, type: "chat" })) return;
  } catch {
    // The socket can close after its writable check.
  }
  settleRoomPost(store, {
    room: "not_sent",
    chat: post.chat ?? "",
    client_id: post.client_id,
    reason: "Not connected; the message is kept",
  });
}

export function settleRoomPost(store: Store, result: Receipt): RoomPost | undefined {
  const attempt = store.get(roomPostAttemptsAtom).get(result.client_id);
  if (!attempt || attempt.state.kind === "accepted") return;
  if (attempt.state.kind === "pending") window.clearTimeout(attempt.state.timer);
  const state: AttemptState =
    result.room === "accepted"
      ? { kind: "accepted", chat: result.chat, id: result.id }
      : { kind: "failed", reason: result.reason };
  writeAttempt(store, { ...attempt, state });
  return attempt.post;
}

export function receiveRoomPostFailure(store: Store, result: CommandResult): void {
  if (result.ok || result.client_id === null) return;
  settleRoomPost(store, {
    room: "not_sent",
    chat: "",
    client_id: result.client_id,
    reason: result.error ?? "Command refused",
  });
}

/** An acknowledgement can arrive before its broadcast or after a reconnect. */
export function acknowledgedMessages(
  attempts: ReadonlyMap<string, Attempt>,
  chat: string,
  recorded: MessageView[],
): MessageView[] {
  const known = new Set(recorded.map(({ id }) => id));
  const messages: MessageView[] = [];
  for (const { state, post, author, addressed, shown } of attempts.values()) {
    if (state.kind !== "accepted" || state.chat !== chat || known.has(state.id) || addressed)
      continue;
    messages.push({
      id: state.id,
      chat,
      author,
      text: post.text,
      attachments: shown,
      to_claude: false,
      seq: Number.MAX_SAFE_INTEGER,
      note: null,
      state: "posted",
      turn: null,
      at: "",
    });
  }
  return messages;
}

export function clearRecordedPosts(store: Store, chat: string, recorded: MessageView[]): void {
  const attempts = store.get(roomPostAttemptsAtom);
  const next = new Map(attempts);
  const known = new Set(recorded.map(({ id }) => id));
  for (const [id, { state }] of attempts) {
    if (state.kind === "accepted" && state.chat === chat && known.has(state.id)) next.delete(id);
  }
  if (next.size !== attempts.size) store.set(roomPostAttemptsAtom, next);
}
