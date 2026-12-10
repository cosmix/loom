import { sameAttachment } from "@/plan/attachments/atoms";
import type { FindingsDraft } from "@/plan/attachments/types";
import {
  attachTargetAtom,
  attachTo,
  draftAttachments,
  editDraftText,
} from "@/plan/chat/attach-target";
import { focusComposerAtom } from "@/plan/chat/composer-hooks";
import { ATTACHMENT_LIMIT_NOTE, MAX_ATTACHMENTS } from "@/plan/chat/drafts";
import { offerErrorAtom } from "@/plan/chat/offer-error";
import { elsewhereRefusal } from "@/plan/chat/offer-flow";
import type { RoomTarget } from "@/plan/chat/room-drafts";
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
 * Adds the chip unless the message already holds it. False when the message is full: a chat takes
 * no more, and in the session composer pending-draft.ts would cut the new chip without a word.
 */
function addScope(store: Store, chip: FindingsDraft, target: RoomTarget | null): boolean {
  const held = draftAttachments(store, target);
  if (held.some((item) => sameAttachment(item, chip))) return true;
  // The session composer is not written when full; a chat refuses on its own and says so.
  if (target === null && held.length >= MAX_ATTACHMENTS) return false;
  return attachTo(store, chip, target);
}

/** Opens the chat with the scope preloaded as one chip; nothing is sent. */
export function discussFindings(
  store: Store,
  scope: FindingsScope,
  options: { prefill?: string } = {},
): void {
  revealChat(store);
  const target = store.get(attachTargetAtom);
  // With no chat of a feature to write to, a chip added while the open session is on another
  // screen would wait unseen and ride the next send into that session (as for Discuss on a
  // document, files/doc-heading-view.tsx).
  const elsewhere = store.get(elsewhereSessionAtom);
  if (target === null && elsewhere) {
    store.set(offerErrorAtom, elsewhereRefusal(elsewhere));
    return;
  }
  const { feature, ids, group, label } = scope;
  if (!addScope(store, { kind: "findings", feature, ids: [...ids], group, label }, target)) {
    store.set(offerErrorAtom, ATTACHMENT_LIMIT_NOTE);
    return;
  }
  store.set(offerErrorAtom, null);
  // The prefill never overwrites words already typed.
  const { prefill } = options;
  if (prefill !== undefined) editDraftText(store, target, (text) => text || prefill);
  store.set(focusComposerAtom, true);
}
