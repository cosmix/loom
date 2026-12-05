import { atom } from "jotai";

import type { PersonView } from "@/plan/api/schema-person";
import type { ReturnedText } from "@/plan/api/schema-rooms";

type RoomDraft = { text: string; toClaude: boolean; mentions: PersonView[] };
export type RoomTarget = { feature: string; chat: string | null };

const emptyDraft: RoomDraft = { text: "", toClaude: false, mentions: [] };
const draftsAtom = atom<ReadonlyMap<string, RoomDraft>>(new Map());
const seenReturnsAtom = atom<ReadonlySet<string>>(new Set<string>());

export function roomTargetKey({ feature, chat }: RoomTarget): string {
  return JSON.stringify([feature, chat]);
}

export const roomDraftsAtom = atom(
  (get) => get(draftsAtom),
  (get, set, target: RoomTarget, update: (draft: RoomDraft) => RoomDraft) => {
    const key = roomTargetKey(target);
    const drafts = get(draftsAtom);
    set(draftsAtom, new Map(drafts).set(key, update(drafts.get(key) ?? emptyDraft)));
  },
);

export function roomDraft(drafts: ReadonlyMap<string, RoomDraft>, target: RoomTarget): RoomDraft {
  return drafts.get(roomTargetKey(target)) ?? emptyDraft;
}

export const refillRoomDraftAtom = atom(
  null,
  (get, set, target: RoomTarget, person: string, returned: ReturnedText[]) => {
    const seen = new Set(get(seenReturnsAtom));
    const texts: string[] = [];
    for (const item of returned) {
      if (item.person !== person || seen.has(item.message)) continue;
      seen.add(item.message);
      texts.push(item.text);
    }
    if (!texts.length) return;
    set(seenReturnsAtom, seen);
    set(roomDraftsAtom, target, (draft) => ({
      ...draft,
      text: [draft.text, ...texts].filter(Boolean).join("\n\n"),
    }));
  },
);
