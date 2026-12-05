import { atom, useAtom, useAtomValue, useStore } from "jotai";
import { useMemo } from "react";

import { addAttachmentAtom } from "@/plan/attachments";
import { docAttachment } from "@/plan/attachments/doc-attachment";
import { fetchDoc } from "@/plan/files/api";
import { treeAtom } from "@/plan/files/atoms";
import { treeDocs } from "@/plan/files/tree-docs";
import { draftAtom, MAX_ATTACHMENTS } from "./drafts";
import { Untrusted, visibleControls } from "./visible-controls";

export function RoomAttachDocument() {
  const store = useStore();
  const tree = useAtomValue(treeAtom);
  const draft = useAtomValue(draftAtom);
  const stateAtom = useMemo(() => atom<{ busy: boolean; error?: string }>({ busy: false }), []);
  const [state, setState] = useAtom(stateAtom);
  const paths = tree
    ? treeDocs(tree).flatMap(({ path, gap, kind }) =>
        path && !gap && kind !== "feature" && !kind.endsWith("_folder") ? [path] : [],
      )
    : [];
  const attach = async (path: string) => {
    setState({ busy: true });
    const result = await fetchDoc(path);
    if (result.ok) {
      store.set(addAttachmentAtom, docAttachment(result.value));
      setState({ busy: false });
    } else {
      setState({ busy: false, error: result.message });
    }
  };
  if (!paths.length) return null;
  return (
    <div>
      <select
        aria-label="Attach a document"
        className="plan-button chat-room-attach"
        value=""
        disabled={state.busy || draft.attachments.length >= MAX_ATTACHMENTS}
        onChange={(event) => {
          if (event.currentTarget.value) void attach(event.currentTarget.value);
        }}
      >
        <option value="">{state.busy ? "Attaching…" : "Attach a document"}</option>
        {paths.map((path) => (
          <option key={path} value={path}>
            {visibleControls(path)}
          </option>
        ))}
      </select>
      {state.error && (
        <p role="status">
          <Untrusted text={state.error} />
        </p>
      )}
    </div>
  );
}
