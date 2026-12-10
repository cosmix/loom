import { useAtomValue, useStore } from "jotai";
import { useEffect, useId, useRef, useState } from "react";

import { apiGet } from "@/plan/api/client";
import { docViewSchema, type TreeEntry } from "@/plan/api/schema-files";
import { docAttachment } from "@/plan/attachments/doc-attachment";
import { docRel } from "@/plan/files/address";
import { treeAtom } from "@/plan/files/atoms";
import { treeDocs } from "@/plan/files/tree-docs";
import { BusyText } from "@/plan/ui/busy-text";
import { attachTo } from "./attach-target";
import type { RoomTarget } from "./room-drafts";
import { Untrusted, visibleControls } from "./visible-controls";

type ProjectDocument = TreeEntry & { path: string };

function useProjectDocuments(): ProjectDocument[] {
  const tree = useAtomValue(treeAtom);
  if (!tree) return [];
  return treeDocs(tree).filter(
    (entry): entry is ProjectDocument =>
      !!entry.path && !entry.gap && entry.kind !== "feature" && !entry.kind.endsWith("_folder"),
  );
}

function matches(entry: ProjectDocument, query: string): boolean {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const text = `${entry.title} ${entry.path}`.toLowerCase();
  return words.every((word) => text.includes(word));
}

function DocumentRow({
  entry,
  busy,
  onPick,
}: {
  entry: ProjectDocument;
  busy: boolean;
  onPick: (entry: ProjectDocument) => void;
}) {
  const id = useId();
  return (
    <li>
      <button
        type="button"
        className="chat-room-document"
        aria-labelledby={`${id}-title`}
        aria-describedby={`${id}-path`}
        aria-disabled={busy || undefined}
        onClick={() => onPick(entry)}
      >
        <span id={`${id}-title`}>
          <Untrusted text={entry.title} />
        </span>
        <span id={`${id}-path`} className="chat-room-document-path font-mono">
          <Untrusted text={entry.path} />
        </span>
      </button>
    </li>
  );
}

/**
 * Fetches the picked document and adds it to `target`'s draft as a chip, then calls `onDone`. Closing the
 * picker (it unmounts) aborts a fetch still in flight, so a document the reader gave up on never
 * turns up as a chip. Local, not `fetchDoc`: that one takes no abort signal (files/api.ts).
 */
function usePick(target: RoomTarget, onDone: () => void) {
  const store = useStore();
  const [state, setState] = useState<{ busy: boolean; error?: string }>({ busy: false });
  const request = useRef<AbortController | null>(null);
  useEffect(() => () => request.current?.abort(), []);
  const pick = async (entry: ProjectDocument) => {
    if (request.current) return;
    const controller = new AbortController();
    request.current = controller;
    setState({ busy: true });
    const result = await apiGet(
      `/api/doc?path=${encodeURIComponent(docRel(entry.path))}`,
      docViewSchema,
      controller.signal,
    );
    if (controller.signal.aborted) return;
    request.current = null;
    if (!result.ok) {
      setState({ busy: false, error: result.message });
      return;
    }
    attachTo(store, docAttachment(result.value), target);
    setState({ busy: false });
    onDone();
  };
  return { ...state, pick: (entry: ProjectDocument) => void pick(entry) };
}

/**
 * The project's documents as a list narrowed by what is typed: a title or a path, every word of
 * it. Enter in the search field picks the first match.
 */
export function RoomDocumentPicker({ target, onDone }: { target: RoomTarget; onDone: () => void }) {
  const documents = useProjectDocuments();
  const [query, setQuery] = useState("");
  const { busy, error, pick } = usePick(target, onDone);
  const shown = documents.filter((entry) => matches(entry, query));
  return (
    <div className="chat-room-documents">
      <input
        type="search"
        className="chat-room-documents-search"
        aria-label="Search project documents"
        placeholder="Search by title or path"
        autoComplete="off"
        spellCheck={false}
        value={query}
        onChange={(event) => setQuery(event.currentTarget.value)}
        onKeyDown={(event) => {
          if (event.key !== "Enter" || event.nativeEvent.isComposing || !shown[0]) return;
          event.preventDefault();
          pick(shown[0]);
        }}
      />
      <ul aria-label="Project documents" aria-busy={busy}>
        {shown.map((entry) => (
          <DocumentRow key={entry.path} entry={entry} busy={busy} onPick={pick} />
        ))}
      </ul>
      {shown.length === 0 && (
        <p className="chat-room-documents-note">
          {documents.length === 0
            ? "This project has no documents to attach yet."
            : `No document matches “${visibleControls(query.trim())}”.`}
        </p>
      )}
      <p role="status" className="chat-room-documents-note">
        {busy && <BusyText>Attaching…</BusyText>}
        {error && (
          <>
            Could not attach the document: <Untrusted text={error} />
          </>
        )}
      </p>
    </div>
  );
}
