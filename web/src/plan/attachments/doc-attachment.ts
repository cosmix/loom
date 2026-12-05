import type { DocView } from "@/plan/api/schema-files";
import { quoteLines } from "@/plan/chat/format-attachments";
import { sourceAttachment } from "./source-attachment";
import type { AttachmentDraft } from "./types";

/** A source attachment for the whole document, the draft that Discuss and the viewed page share. */
export function docAttachment(doc: Pick<DocView, "path" | "text" | "hash">): AttachmentDraft {
  // The server passes the quote through and never reads the file. The formatter leaves the
  // marked quote alone, so a reader sees the cut and the formatter cuts nothing twice.
  return sourceAttachment(doc.path, quoteLines(doc.text).join("\n"), { hash: doc.hash });
}
