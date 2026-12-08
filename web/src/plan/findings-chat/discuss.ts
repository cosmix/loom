import {
  addAttachmentAtom,
  pendingAttachmentsAtom,
  sameAttachment,
} from "@/plan/attachments/atoms";
import type { FindingsDraft } from "@/plan/attachments/types";
import { focusComposerAtom } from "@/plan/chat/composer-hooks";
import {
  ATTACHMENT_LIMIT_NOTE,
  draftAtom,
  MAX_ATTACHMENTS,
  mergeAttachments,
} from "@/plan/chat/drafts";
import { offerErrorAtom } from "@/plan/chat/offer-error";
import { elsewhereRefusal } from "@/plan/chat/offer-flow";
import { roomDraftsAtom } from "@/plan/chat/room-drafts";
import { selectRoomAtom } from "@/plan/chat/room-model";
import { roomFeatureAtom, roomViewAtom } from "@/plan/chat/room-panel-state";
import { elsewhereSessionAtom } from "@/plan/chat/session-home";
import { revealChat } from "@/plan/chat/sheet-state";
import { plural } from "@/plan/ui/plural";
import type { Store } from "@/state/store";

export const PLAN_A_FIX_TEXT = "Write a follow-up plan that fixes these.";

export interface FindingsScope {
  feature: string;
  ids: readonly string[];
  group: string | null;
  label: string;
}

/** `G-3 · 6 findings` for a group, the id for one finding, else `n findings`. */
export function scopeLabel(ids: readonly string[], group: string | null): string {
  if (group !== null) return `${group} · ${plural(ids.length, "finding")}`;
  return ids.length === 1 ? ids[0] : plural(ids.length, "finding");
}

/**
 * Adds the chip unless the message already holds it. False when the message is full, since
 * pending-draft.ts would cut the new chip without a word. What a send will hold is the saved draft
 * joined with the pending chips, the join pending-draft.ts makes when the composer mounts.
 */
function addScope(store: Store, chip: FindingsDraft): boolean {
  const held = mergeAttachments(
    store.get(draftAtom).attachments,
    store.get(pendingAttachmentsAtom),
  );
  if (held.some((item) => sameAttachment(item, chip))) return true;
  if (held.length >= MAX_ATTACHMENTS) return false;
  store.set(addAttachmentAtom, chip);
  return true;
}

/**
 * Puts `text` in the box the panel shows, unless something is typed there. A hosted chat's box
 * keeps its words per room (room-drafts.ts); a solo chat's, and a hosted panel showing a solo
 * session, keep them in the draft.
 */
function prefillComposer(store: Store, text: string): void {
  const fill = <Draft extends { text: string }>(draft: Draft): Draft =>
    draft.text === "" ? { ...draft, text } : draft;
  const feature = store.get(roomFeatureAtom);
  if (feature === null || store.get(roomViewAtom) === "session") {
    // Writing an unchanged draft would still save it again.
    if (store.get(draftAtom).text === "") store.set(draftAtom, fill);
    return;
  }
  store.set(roomDraftsAtom, { feature, chat: store.get(selectRoomAtom) }, fill);
}

/** Opens the chat with the scope preloaded as one chip; nothing is sent. */
export function discussFindings(
  store: Store,
  scope: FindingsScope,
  options: { prefill?: string } = {},
): void {
  revealChat(store);
  // A chip added while the open session is on another screen would wait unseen and ride the next
  // send into that session (as for Discuss on a document, files/doc-heading-view.tsx).
  const elsewhere = store.get(elsewhereSessionAtom);
  if (elsewhere) {
    store.set(offerErrorAtom, elsewhereRefusal(elsewhere));
    return;
  }
  const { feature, ids, group, label } = scope;
  if (!addScope(store, { kind: "findings", feature, ids: [...ids], group, label })) {
    store.set(offerErrorAtom, ATTACHMENT_LIMIT_NOTE);
    return;
  }
  store.set(offerErrorAtom, null);
  if (options.prefill !== undefined) prefillComposer(store, options.prefill);
  store.set(focusComposerAtom, true);
}
