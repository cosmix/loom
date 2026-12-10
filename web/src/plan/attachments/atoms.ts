import { atom } from "jotai/vanilla";

import { forgetPreview } from "./previews";
import type { ChatAttachment } from "./types";

export const pendingAttachmentsAtom = atom<ChatAttachment[]>([]);

function sameIdSet(a: string[], b: string[]): boolean {
  const left = new Set(a);
  const right = new Set(b);
  return left.size === right.size && [...left].every((id) => right.has(id));
}

/** Whether two chips stand for the same thing, so that the list holds it once. */
export function sameAttachment(a: ChatAttachment, b: ChatAttachment): boolean {
  if (a.kind === "file" || b.kind === "file") {
    return a.kind === "file" && b.kind === "file" && a.id === b.id;
  }
  if (a.kind === "findings" || b.kind === "findings") {
    return (
      a.kind === "findings" &&
      b.kind === "findings" &&
      a.feature === b.feature &&
      a.group === b.group &&
      sameIdSet(a.ids, b.ids)
    );
  }
  if (a.kind !== b.kind || a.text !== b.text || a.hash !== b.hash) return false;
  if (a.kind === "source" && b.kind === "source") {
    return (
      a.path === b.path &&
      a.anchor === b.anchor &&
      a.stageId === b.stageId &&
      a.thread === b.thread &&
      (a.lines === null
        ? b.lines === null
        : b.lines !== null && a.lines.start === b.lines.start && a.lines.end === b.lines.end)
    );
  }
  if (a.kind === "summary" && b.kind === "summary") {
    return (
      a.summary === b.summary &&
      a.sentence === b.sentence &&
      a.restsOn.length === b.restsOn.length &&
      a.restsOn.every((ref, index) => {
        const other = b.restsOn[index];
        return other != null && ref.path === other.path && ref.anchor === other.anchor;
      })
    );
  }
  return false;
}

/**
 * `held` with `draft` added; `held` itself when it already stands in the list, whose chip keeps
 * the one hold on its thumbnail.
 */
export function withAttachment(held: ChatAttachment[], draft: ChatAttachment): ChatAttachment[] {
  if (!held.some((existing) => sameAttachment(existing, draft))) return [...held, draft];
  // The upload took a hold on the thumbnail for a chip that is already there.
  if (draft.kind === "file") forgetPreview(draft.id);
  return held;
}

/** Adds to the session composer's chips; `chat/attach-target.ts` picks that or a chat's. */
export const addAttachmentAtom = atom(null, (get, set, draft: ChatAttachment) => {
  const pending = get(pendingAttachmentsAtom);
  const next = withAttachment(pending, draft);
  if (next !== pending) set(pendingAttachmentsAtom, next);
});
