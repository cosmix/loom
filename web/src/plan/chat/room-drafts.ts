import { atom, type Atom, type Getter } from "jotai/vanilla";

import { z } from "@/api/zod";
import { personViewSchema, type PersonView } from "@/plan/api/schema-person";
import type { ReturnedText } from "@/plan/api/schema-rooms";
import type { ChatAttachment } from "@/plan/attachments/types";
import { draftProjectKeyAtom } from "@/plan/state/atoms";
import { attachmentDraftSchema, storedDraft } from "./drafts";
import { storageKey, validatedStorage } from "./storage";

/** One chat's unsent message. `returned` names the returned messages already put back in `text`. */
export type RoomDraft = {
  text: string;
  mentions: PersonView[];
  attachments: ChatAttachment[];
  returned: string[];
};
type RoomDraftUpdate = Pick<RoomDraft, "text" | "mentions"> &
  Partial<Pick<RoomDraft, "attachments" | "returned">>;
export type RoomTarget = { feature: string; chat: string | null };

const emptyDraft: RoomDraft = { text: "", mentions: [], attachments: [], returned: [] };
const draftStorage = validatedStorage<RoomDraft>(
  z.strictObject({
    text: z.string(),
    mentions: z.array(personViewSchema),
    attachments: z.array(attachmentDraftSchema),
    returned: z.array(z.string()),
  }),
);
const isEmpty = (draft: RoomDraft) =>
  draft.text === "" &&
  draft.mentions.length === 0 &&
  draft.attachments.length === 0 &&
  draft.returned.length === 0;

export function roomTargetKey({ feature, chat }: RoomTarget): string {
  return JSON.stringify([feature, chat]);
}

const storageName = (project: string, key: string) => storageKey(project, `draft:${key}`);

const saved = new Map<string, ReturnType<typeof storedDraft<RoomDraft>>>();

function savedDraft(name: string) {
  let value = saved.get(name);
  if (!value) {
    value = storedDraft(name, emptyDraft, draftStorage, isEmpty);
    saved.set(name, value);
  }
  return value;
}

/** Drafts written before the first hello, when there is no project key (as `drafts.ts` holds one). */
const unkeyedAtom = atom<ReadonlyMap<string, RoomDraft>>(new Map());
/** Targets written by this tab, which reading local storage's keys alone would not notice. */
const writtenAtom = atom<ReadonlySet<string>>(new Set<string>());

function joined(stored: RoomDraft, held: RoomDraft): RoomDraft {
  if (isEmpty(stored)) return held;
  return {
    text: [stored.text, held.text].filter(Boolean).join("\n\n"),
    mentions: [...stored.mentions, ...held.mentions],
    attachments: [...stored.attachments, ...held.attachments],
    returned: [...stored.returned, ...held.returned],
  };
}

function readDraft(get: Getter, key: string): RoomDraft {
  const project = get(draftProjectKeyAtom);
  const held = get(unkeyedAtom).get(key);
  if (project == null) return held ?? emptyDraft;
  const stored = get(savedDraft(storageName(project, key)));
  return held ? joined(stored, held) : stored;
}

const targets = new Map<string, Atom<RoomDraft>>();

function targetAtom(key: string): Atom<RoomDraft> {
  let value = targets.get(key);
  if (!value) {
    value = atom((get) => readDraft(get, key));
    targets.set(key, value);
  }
  return value;
}

/** One target's draft: its text, mentions and attachments. */
export function roomDraftAtom(target: RoomTarget): Atom<RoomDraft> {
  return targetAtom(roomTargetKey(target));
}

/** The targets of `project` that local storage holds a draft for. */
function savedTargets(project: string): string[] {
  const prefix = storageName(project, "");
  try {
    return Array.from({ length: localStorage.length }, (_, at) => localStorage.key(at) ?? "")
      .filter((name) => name.startsWith(prefix))
      .map((name) => name.slice(prefix.length));
  } catch {
    return [];
  }
}

function allDrafts(get: Getter): ReadonlyMap<string, RoomDraft> {
  const project = get(draftProjectKeyAtom);
  const keys = new Set([
    ...(project == null ? [] : savedTargets(project)),
    ...get(writtenAtom),
    ...get(unkeyedAtom).keys(),
  ]);
  return new Map([...keys].map((key) => [key, get(targetAtom(key))]));
}

const normalised = (draft: RoomDraftUpdate): RoomDraft => ({
  ...draft,
  attachments: draft.attachments ?? [],
  returned: draft.returned ?? [],
});

/**
 * Every draft by target, in local storage under `loom-plan:<project key>:draft:<target key>`. A
 * write that hands back the draft it was given writes nothing.
 */
export const roomDraftsAtom = atom(
  (get) => allDrafts(get),
  (get, set, target: RoomTarget, update: (draft: RoomDraft) => RoomDraftUpdate) => {
    const key = roomTargetKey(target);
    const current = get(targetAtom(key));
    const next = update(current);
    if (next === current) return;
    const project = get(draftProjectKeyAtom);
    const held = new Map(get(unkeyedAtom));
    if (project == null) {
      set(unkeyedAtom, held.set(key, normalised(next)));
      return;
    }
    set(savedDraft(storageName(project, key)), normalised(next));
    if (held.delete(key)) set(unkeyedAtom, held);
    if (!get(writtenAtom).has(key)) set(writtenAtom, new Set(get(writtenAtom)).add(key));
  },
);

export function roomDraft(drafts: ReadonlyMap<string, RoomDraft>, target: RoomTarget): RoomDraft {
  return drafts.get(roomTargetKey(target)) ?? emptyDraft;
}

export const refillRoomDraftAtom = atom(
  null,
  (get, set, target: RoomTarget, person: string, returned: ReturnedText[]) => {
    const seen = new Set(get(roomDraftAtom(target)).returned);
    const fresh = returned.filter((item) => item.person === person && !seen.has(item.message));
    if (!fresh.length) return;
    set(roomDraftsAtom, target, (draft) => ({
      ...draft,
      text: [draft.text, ...fresh.map((item) => item.text)].filter(Boolean).join("\n\n"),
      returned: [...draft.returned, ...new Set(fresh.map((item) => item.message))],
    }));
  },
);
