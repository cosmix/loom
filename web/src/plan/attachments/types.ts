export type AttachmentDraft =
  | {
      kind: "source";
      path: string;
      anchor: string | null;
      text: string;
      lines: { start: number; end: number } | null;
      stageId: string | null;
      hash: string | null;
      thread?: string;
    }
  | {
      kind: "summary";
      summary: string;
      sentence: string;
      text: string;
      restsOn: { path: string; anchor: string }[];
      hash: string | null;
    };

/**
 * An uploaded file in the chat's chip list. It is separate from `AttachmentDraft` because that type
 * is read for `text`, `path`, `anchor` and `lines` by the reading and review screens. Only the
 * metadata is kept; the bytes live on the server and the chip travels by `id`.
 */
export type FileDraft = {
  kind: "file";
  id: string;
  name: string;
  media_type: string;
  bytes: number;
};

/** A findings scope preloaded by Discuss in chat: the ids travel, the server resolves the text. */
export type FindingsDraft = {
  kind: "findings";
  feature: string;
  ids: string[];
  group: string | null;
  label: string;
};

/** What the chat's chip list and saved draft hold. */
export type ChatAttachment = AttachmentDraft | FileDraft | FindingsDraft;

/** Whether a chip is a passage of a document, the one family that has a path and a quote. */
export function isDocumentDraft(item: ChatAttachment): item is AttachmentDraft {
  return item.kind === "source" || item.kind === "summary";
}
