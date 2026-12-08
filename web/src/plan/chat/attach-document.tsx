import { useAtomValue, useSetAtom } from "jotai";
import { Paperclip } from "lucide-react";

import { addAttachmentAtom } from "@/plan/attachments";
import { DocumentStarter, type StarterDocument } from "@/plan/new/document-starter";
import { draftAtom, MAX_ATTACHMENTS } from "./drafts";

/**
 * The composer's Attach menu, the first of the box's tools: a document in this project, or a file
 * from this computer. Either adds a chip to the draft; an uploaded file arrives already stored and
 * travels by its id. `look="quiet"` draws it as a `.plan-button`; `.chat-attach` rounds it
 * (chat-composer.css), since `DocumentStarter` takes no shape.
 */
export function AttachDocument() {
  const add = useSetAtom(addAttachmentAtom);
  const room = Math.max(0, MAX_ATTACHMENTS - useAtomValue(draftAtom).attachments.length);
  const attach = ({ attachment, file }: StarterDocument) => {
    if (file) {
      add({ kind: "file", ...file });
      return;
    }
    // The starter picks documents and files; the other input kinds never come from it.
    if (attachment.kind === "file" || attachment.kind === "findings") return;
    add({
      kind: "source",
      path: attachment.path,
      anchor: null,
      lines: null,
      stageId: null,
      text: attachment.quote,
      hash: attachment.selected_hash,
    });
  };
  return (
    <DocumentStarter
      onPick={attach}
      variant="ghost"
      look="quiet"
      className="chat-attach"
      room={room}
    >
      <Paperclip aria-hidden="true" />
      <span className="sr-only">Attach a file or document</span>
    </DocumentStarter>
  );
}
