import type { AttachmentDraft } from "./types";

type SourceDraft = Extract<AttachmentDraft, { kind: "source" }>;

export function sourceAttachment(
  path: string,
  text: string,
  provenance: Partial<Pick<SourceDraft, "anchor" | "stageId" | "hash">> = {},
): SourceDraft {
  return {
    kind: "source",
    path,
    anchor: provenance.anchor ?? null,
    text,
    lines: null,
    stageId: provenance.stageId ?? null,
    hash: provenance.hash ?? null,
  };
}
