import { atom } from "jotai/vanilla";

import { followTargetAtom } from "@/plan/live/presence-atoms";
import { connectionEpochAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";
import { chatMentionsAtom, raiseMentionNotice, type ChatMention } from "./chat-mentions";
import { draftAtom } from "./drafts";
import { roomDraft, roomDraftsAtom } from "./room-drafts";
import { selectRoomAtom } from "./room-model";
import { roomViewAtom } from "./room-panel-state";
import { screenAtom } from "./screen";
import { panelSessionAtom } from "./session-home";
import { chatCollapsedAtom, chatSheetOpenAtom, DESKTOP } from "./sheet-state";

/**
 * The mentions of the summary before the latest one, or null while none has arrived on this
 * connection. The first summary of a connection (a page load or a reconnect) only fills the badge
 * and the rows: what it holds is not news.
 */
const baselineAtom = atom<ChatMention[] | null>(null);
const NONE: ChatMention[] = [];

/** The chats whose entry is new or whose count grew in the latest summary. */
const arrivalsAtom = atom<ChatMention[]>(NONE);

function grown(before: ChatMention[], after: ChatMention[]): ChatMention[] {
  const counts = new Map(before.map(({ feature, chat, count }) => [`${feature}/${chat}`, count]));
  const news = after.filter(
    (mention) => mention.count > (counts.get(`${mention.feature}/${mention.chat}`) ?? 0),
  );
  return news.length > 0 ? news : NONE;
}

/** Takes a summary's unread chat mentions: fills `chatMentionsAtom` and notes what is new in it. */
export const applyChatMentionsAtom = atom(null, (get, set, mentions: ChatMention[]) => {
  const before = get(baselineAtom);
  set(baselineAtom, mentions);
  set(chatMentionsAtom, mentions);
  set(arrivalsAtom, before === null ? NONE : grown(before, mentions));
});

function panelVisible(store: Store): boolean {
  return window.matchMedia(DESKTOP).matches
    ? !store.get(chatCollapsedAtom)
    : store.get(chatSheetOpenAtom);
}

/** Whether the person has typed or attached anything toward a new chat on this feature. */
function composing(store: Store, feature: string): boolean {
  const draft = roomDraft(store.get(roomDraftsAtom), { feature, chat: null });
  const solo = store.get(draftAtom);
  return (
    draft.text !== "" ||
    draft.mentions.length > 0 ||
    draft.attachments.length > 0 ||
    solo.text !== "" ||
    solo.attachments.length > 0
  );
}

/**
 * Opening a chat sends `chat open`, which marks its mentions read for the person on every device,
 * so only a tab the person is looking at may do it: visible, in the window that has focus.
 */
function watching(): boolean {
  return document.visibilityState === "visible" && document.hasFocus();
}

/** Whether the chat sheet of a narrow screen is open: it covers the page, and the notice with it. */
function sheetOpen(store: Store): boolean {
  return !window.matchMedia(DESKTOP).matches && store.get(chatSheetOpenAtom);
}

/**
 * A watched, idle, open chat panel on the mention's feature opens the chat by itself: no chat
 * chosen, no new chat opened, no solo, kickoff or concluded session shown, nothing being typed. Anything else (a typed
 * draft, another chat or session being read, a closed panel, another feature, a view mirrored from
 * the followed person, a tab nobody is looking at) gets the notice, except while the chat sheet of
 * a narrow screen is open: the notice would sit behind its overlay, and the panel's own "Chats
 * that mention you" lines show the mention.
 */
function open(store: Store, mention: ChatMention): void {
  const idle =
    watching() &&
    store.get(screenAtom)?.feature === mention.feature &&
    panelVisible(store) &&
    store.get(selectRoomAtom) === null &&
    // The new chat the reader just opened is a choice, though its box is still empty.
    store.get(roomViewAtom) !== "new" &&
    store.get(panelSessionAtom) === null &&
    store.get(followTargetAtom) === null &&
    !composing(store, mention.feature);
  if (idle) {
    store.set(selectRoomAtom, mention.chat);
    return;
  }
  if (sheetOpen(store)) return;
  const { feature, chat, title, by } = mention;
  raiseMentionNotice(store, { feature, chat, title, by: by.at(-1) ?? "Someone" });
}

function react(store: Store): void {
  for (const mention of store.get(arrivalsAtom)) {
    if (store.get(selectRoomAtom) !== mention.chat) open(store, mention);
  }
}

/**
 * Reacts to each new mention as its summary arrives, and ends with the mentions gone: sign-out and
 * hosted-off unmount or stop the watch. A reconnect starts a new baseline. Returns the stop.
 */
export function watchChatMentions(store: Store): () => void {
  const stopArrivals = store.sub(arrivalsAtom, () => react(store));
  const stopEpoch = store.sub(connectionEpochAtom, () => store.set(baselineAtom, null));
  return () => {
    stopArrivals();
    stopEpoch();
    store.set(baselineAtom, null);
    store.set(arrivalsAtom, NONE);
    store.set(chatMentionsAtom, NONE);
  };
}
