import { asDelivered } from "@/plan/chat/composer-hooks";
import { readerIdAtom } from "@/plan/chat/room-audience";
import { selectRoomAtom } from "@/plan/chat/room-model";
import { roomPostAttemptsAtom, sendRoomPost, type RoomPost } from "@/plan/chat/room-posts";
import { screenAtom } from "@/plan/chat/screen";
import { newId } from "@/plan/id";
import { PLAN_FOLLOW_UPS_ID } from "@/plan/new/follow-up-features";
import { youAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

const NOT_SENT = "The conversation did not start. Please try again.";

/**
 * The first message of a follow-up chat. A retry of the same words reuses `prior`, so its client id
 * makes a post the server already took answer with the chat it started.
 */
export function followUpPost(
  prior: RoomPost | null,
  feature: string,
  text: string,
  attachments: RoomPost["attachments"],
): RoomPost {
  const retry =
    prior?.feature === feature &&
    prior.text === text &&
    JSON.stringify(prior.attachments) === JSON.stringify(attachments);
  if (retry) return prior;
  return {
    command: "post",
    chat: null,
    feature,
    plan: null,
    offer: PLAN_FOLLOW_UPS_ID,
    client_id: newId(),
    text,
    attachments,
  };
}

/** Posts a new chat's first message; resolves with its room id, or null once `signal` aborts. */
export function postFollowUp(
  store: Store,
  post: RoomPost,
  signal: AbortSignal,
): Promise<string | null> {
  const you = store.get(youAtom);
  if (!you) return Promise.reject(new Error(NOT_SENT));
  // The server stores a solo message under the reader id, so the echo reads as the reader's.
  const author = you.person ?? {
    id: store.get(readerIdAtom) ?? you.public_id,
    display_name: you.name,
  };
  sendRoomPost(store, post, author, true, post.attachments.map(asDelivered));
  return new Promise((resolve, reject) => {
    let stop = () => {};
    const abort = () => {
      stop();
      resolve(null);
    };
    const check = () => {
      const state = store.get(roomPostAttemptsAtom).get(post.client_id)?.state;
      if (!state || state.kind === "pending") return;
      stop();
      signal.removeEventListener("abort", abort);
      if (state.kind === "accepted") resolve(state.chat);
      else reject(new Error(state.reason ?? NOT_SENT));
    };
    stop = store.sub(roomPostAttemptsAtom, check);
    signal.addEventListener("abort", abort, { once: true });
    check();
  });
}

/**
 * Opens `chat` once the panel reaches `feature`'s screen. Selecting it before the route changes
 * would lose it: a screen change closes the selected room.
 */
export function openChatOnArrival(store: Store, feature: string, chat: string): void {
  const stop = store.sub(screenAtom, () => {
    stop();
    if (store.get(screenAtom)?.feature === feature) store.set(selectRoomAtom, chat);
  });
}
