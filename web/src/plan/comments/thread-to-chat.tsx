import { useAtomValue, useStore } from "jotai/react";
import { MessageSquareShare } from "lucide-react";

import type { ThreadView } from "@/plan/api/schema-comments";
import { addAttachmentAtom } from "@/plan/attachments/atoms";
import { sourceAttachment } from "@/plan/attachments/source-attachment";
import { revealChat } from "@/plan/chat/sheet-state";
import { repoRel } from "@/plan/files/address";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { serverInfoAtom } from "@/plan/state/atoms";
import { HEADING_BUTTON } from "@/plan/ui/doc-heading";

export function ThreadToChat({ thread, docPath }: { thread: ThreadView; docPath?: string }) {
  const store = useStore();
  const hosted = useAtomValue(serverInfoAtom)?.hosted;
  const role = useAtomValue(roleForFeatureAtom)(thread.feature);
  if (!hosted || !thread.feature || !canEditRole(role) || thread.placement === "document_removed") {
    return null;
  }

  const path = docPath ? repoRel(docPath) : thread.doc_path;
  const surviving = thread.anchors.filter(({ placement }) => placement !== "document_removed");
  const anchored = surviving.filter(({ placement }) => placement === "anchored");
  const passage = anchored.find(({ doc_path }) => doc_path === path) ?? anchored[0];
  const document = surviving.find(({ doc_path }) => doc_path === path) ?? surviving[0];
  const draft = sourceAttachment(
    passage?.doc_path ?? document?.doc_path ?? path,
    passage?.quote ?? "",
  );
  return (
    <button
      type="button"
      {...HEADING_BUTTON}
      onClick={() => {
        store.set(addAttachmentAtom, { ...draft, thread: thread.id });
        revealChat(store);
      }}
    >
      <MessageSquareShare aria-hidden="true" />
      Add to chat
    </button>
  );
}
