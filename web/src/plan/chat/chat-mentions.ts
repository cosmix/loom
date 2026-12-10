import { atom } from "jotai";

import type { Store } from "@/state/store";
import { roomAudienceAtom } from "./room-audience";

/**
 * The unread mentions of the signed-in person in one chat: how many, who wrote them and when the
 * newest was written (an ISO time). One entry per chat; a chat with none has no entry.
 */
export type ChatMention = {
  feature: string;
  chat: string;
  title: string;
  count: number;
  by: string[];
  at: string;
};

/** Every chat that holds an unread mention of the signed-in person. Fed by the inbox's data. */
export const chatMentionsAtom = atom<ChatMention[]>([]);

const NO_MENTIONS: ChatMention[] = [];

/** The mentions the panel draws: none on a solo planner, whose chats name nobody. */
export const shownMentionsAtom = atom((get) =>
  get(roomAudienceAtom) === "people" ? get(chatMentionsAtom) : NO_MENTIONS,
);

/** How many unread mentions a feature's chats hold together: the Chat button's count. */
export const mentionCountForFeatureAtom = atom((get) => {
  const counts = new Map<string, number>();
  for (const { feature, count } of get(chatMentionsAtom))
    counts.set(feature, (counts.get(feature) ?? 0) + count);
  return (feature: string | null): number => (feature === null ? 0 : (counts.get(feature) ?? 0));
});

/**
 * A feature's chats with a mention the reader has not seen, newest first. The chat that is open
 * (`seen`) is left out: its mentions are on screen.
 */
export function unseenMentions(
  mentions: ChatMention[],
  feature: string,
  seen: string | null,
): ChatMention[] {
  return mentions
    .filter((mention) => mention.feature === feature && mention.chat !== seen && mention.count > 0)
    .sort((left, right) => right.at.localeCompare(left.at) || left.chat.localeCompare(right.chat));
}

const counted = new Intl.PluralRules("en");

/** "1 mention", "2 mentions": the words for a count, in a name or a tooltip. */
export function mentionCountWords(count: number): string {
  return `${count} ${counted.select(count) === "one" ? "mention" : "mentions"}`;
}

/** "Salata mentioned you", "Salata and Ada mentioned you", "Salata and 2 others mentioned you". */
export function mentionedBy(by: string[]): string {
  const [first, second, ...rest] = [...new Set(by)];
  if (first === undefined) return "Someone mentioned you";
  if (second === undefined) return `${first} mentioned you`;
  if (rest.length === 0) return `${first} and ${second} mentioned you`;
  return `${first} and ${rest.length + 1} others mentioned you`;
}

/** One arriving mention, as the notice says it: who, and in which chat. */
export type MentionNotice = { feature: string; chat: string; title: string; by: string };

/** The notice on screen, or null. One at a time: a newer mention replaces the one shown. */
export const mentionNoticeAtom = atom<MentionNotice | null>(null);

/** Shows "<by> mentioned you in <title>" beside the Chat button until it is opened or dismissed. */
export function raiseMentionNotice(store: Store, notice: MentionNotice): void {
  store.set(mentionNoticeAtom, notice);
}
