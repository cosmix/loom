/**
 * The one way an attachment from outside a composer reaches a message: into the open chat of the
 * feature on screen (or its new chat), else into the session composer.
 */
import { atom } from "jotai/vanilla";

import {
  addAttachmentAtom,
  pendingAttachmentsAtom,
  withAttachment,
} from "@/plan/attachments/atoms";
import { forgetPreview } from "@/plan/attachments/previews";
import type { ChatAttachment } from "@/plan/attachments/types";
import type { Store } from "@/state/store";
import { draftAtom, MAX_ATTACHMENTS, mergeAttachments } from "./drafts";
import { roomDraftAtom, roomDraftsAtom, roomTargetKey, type RoomTarget } from "./room-drafts";
import { roomListsAtom, roomSnapshotAtom, selectRoomAtom } from "./room-model";
import { roomFeatureAtom, roomLobbyAtom, roomViewAtom } from "./room-panel-state";

/** Whether the selected chat has ended: it draws no composer, so nothing can be sent in it. */
const openChatEndedAtom = atom((get) => {
  const id = get(selectRoomAtom);
  if (id === null) return false;
  const room = get(roomSnapshotAtom);
  if (room?.chat.id === id) return room.chat.state === "ended";
  const rows = get(roomListsAtom).get(get(roomFeatureAtom) ?? "") ?? [];
  return rows.some((row) => row.id === id && row.state === "ended");
});

/**
 * The chat the panel's open view writes to; null for the session composer's draft. A handler that
 * waits before it fills a draft reads this first, so what arrives later stays with that chat.
 */
export const attachTargetAtom = atom<RoomTarget | null>((get) => {
  const feature = get(roomFeatureAtom);
  if (feature === null || get(roomViewAtom) === "session") return null;
  return { feature, chat: get(openChatEndedAtom) ? null : get(selectRoomAtom) };
});

/** The target key of a chat that refused an attachment because its message is full. */
export const cappedTargetAtom = atom<string | null>(null);

/** What the next message to `target` carries; the session composer's two lists joined. */
export function draftAttachments(store: Store, target: RoomTarget | null): ChatAttachment[] {
  if (target) return store.get(roomDraftAtom(target)).attachments;
  return mergeAttachments(store.get(draftAtom).attachments, store.get(pendingAttachmentsAtom));
}

/**
 * An ended chat shows no chips, so a chip for the new chat opens it in its place. A list stays:
 * its tray shows what the new chat holds.
 */
function showNewChat(store: Store, target: RoomTarget): void {
  if (target.chat !== null || store.get(roomFeatureAtom) !== target.feature) return;
  if (!store.get(openChatEndedAtom)) return;
  store.set(selectRoomAtom, null);
  store.set(roomLobbyAtom, "new");
}

/**
 * Adds `draft` to the chips of `target`. False when a chat's message is full and nothing was
 * added; the session composer cuts its own list and says so (pending-draft.ts).
 */
export function attachTo(
  store: Store,
  draft: ChatAttachment,
  target: RoomTarget | null = store.get(attachTargetAtom),
): boolean {
  if (target === null) {
    store.set(addAttachmentAtom, draft);
    return true;
  }
  showNewChat(store, target);
  const held = store.get(roomDraftAtom(target)).attachments;
  const next = withAttachment(held, draft);
  if (next === held) return true;
  if (held.length >= MAX_ATTACHMENTS) {
    if (draft.kind === "file") forgetPreview(draft.id);
    store.set(cappedTargetAtom, roomTargetKey(target));
    return false;
  }
  store.set(roomDraftsAtom, target, (current) => ({ ...current, attachments: next }));
  return true;
}

/** Rewrites the words of `target`'s box; an edit that changes nothing saves nothing. */
export function editDraftText(
  store: Store,
  target: RoomTarget | null,
  edit: (text: string) => string,
): void {
  const apply = <Draft extends { text: string }>(draft: Draft): Draft => {
    const text = edit(draft.text);
    return text === draft.text ? draft : { ...draft, text };
  };
  if (target) store.set(roomDraftsAtom, target, apply);
  else if (apply(store.get(draftAtom)) !== store.get(draftAtom)) store.set(draftAtom, apply);
}
