import { useAtomValue } from "jotai/react";
import { useEffect, useRef, useState } from "react";
import { Link } from "react-router";

import type { ThreadView } from "@/plan/api/schema-comments";
import { Untrusted } from "@/plan/chat/visible-controls";
import { toAddress } from "@/plan/files/address";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { ActionError } from "@/plan/ui/action-error";
import { plural } from "@/plan/ui/plural";

import { CommentFilters, filterThreads, initialThreadFilters } from "./filters";
import { CommentThread } from "./thread";

type Props = {
  threads: ThreadView[];
  loading: boolean;
  error?: string;
  path?: string;
  focused?: boolean;
  posted?: boolean;
  readPassage?: (thread: ThreadView) => string | undefined;
};

function ThreadDocument({ thread }: { thread: ThreadView }) {
  if (thread.placement === "document_removed") {
    return (
      <p className="text-sm text-muted-foreground">
        <Untrusted text={thread.doc_path} />
      </p>
    );
  }
  return (
    <Link to={toAddress(thread.doc_path)} className="text-sm underline">
      <Untrusted text={thread.doc_path} />
    </Link>
  );
}

function listStatus(count: number, loading: boolean, error: string | undefined, focused: boolean) {
  if (loading) return "Loading comments";
  if (count) return `${plural(count, "thread")} shown`;
  if (error) return "";
  return focused ? "This thread is no longer available" : "No matching threads";
}

/** The document's panel, also used without a path for the feature-wide view. */
export function CommentsPanel({
  threads,
  loading,
  error,
  path,
  focused = false,
  posted = false,
  readPassage,
}: Props) {
  const info = useAtomValue(serverInfoAtom);
  const you = useAtomValue(youAtom) ?? info?.you;
  const person = you?.person?.id;
  const [filters, setFilters] = useState(initialThreadFilters);
  const shown = focused ? threads : filterThreads(threads, filters, person);
  const status = listStatus(shown.length, loading, error, focused);
  const statusClass =
    status && (loading || shown.length === 0) ? "text-sm text-muted-foreground" : "sr-only";
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (posted) list.current?.focus({ preventScroll: true });
  }, [posted]);

  if (info?.hosted == null) return null;
  return (
    <div ref={list} tabIndex={posted ? -1 : undefined} className="grid gap-4">
      {!focused && (
        <CommentFilters filters={filters} onChange={setFilters} signedIn={person !== undefined} />
      )}
      {error && <ActionError message={error} title="Could not load comments" />}
      <p role="status" className={statusClass}>
        {status}
      </p>
      {shown.length > 0 && (
        <ul className="grid gap-4">
          {shown.map((thread) => (
            <li key={thread.id} className="grid min-w-0 gap-2 [overflow-wrap:anywhere]">
              {path === undefined && <ThreadDocument thread={thread} />}
              <CommentThread thread={thread} docPath={path} passageText={readPassage?.(thread)} />
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
