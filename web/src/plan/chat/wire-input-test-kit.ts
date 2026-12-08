import type { Attachment, AttachmentInput } from "@/plan/api/schema-chat";

/**
 * The composer-side wire form of a document chip: the delivered flags (`locked`,
 * `changed_since_selected`), `file` and `findings` are the server's to compute, so they are
 * dropped. A file or findings chip has no document form, so a test that passes one is wrong.
 */
export function toWire(chip: Attachment, selected_hash: string | null = null): AttachmentInput {
  const { changed_since_selected: _c, locked: _l, file: _f, findings: _m, kind, ...rest } = chip;
  if (kind === "file" || kind === "findings") {
    throw new Error(`A ${kind} chip has no document wire form`);
  }
  return { ...rest, kind, selected_hash };
}
