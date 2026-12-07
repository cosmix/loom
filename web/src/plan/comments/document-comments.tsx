import { useAtomValue } from "jotai/react";
import { FileText } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Link } from "react-router";

import { DialogClose } from "@/components/ui/dialog";
import type { ThreadView } from "@/plan/api/schema-comments";
import { Untrusted } from "@/plan/chat/visible-controls";
import { sourceHref } from "@/plan/feature/source-href";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { ActionError } from "@/plan/ui/action-error";
import { LoadState } from "@/plan/ui/load-state";
import { plural } from "@/plan/ui/plural";

import { CommentsEmpty, CommentsNoMatch } from "./comments-empty";
import { CommentFilters, filterThreads, initialThreadFilters } from "./filters";
import { PanelProvider, usePanelState } from "./panel-state";
import { CommentThread, ThreadQuote } from "./thread";
import { groupThreads, type DocumentGroup, type PassageGroup } from "./thread-groups";

import "./comments.css";

type Props = {
  threads: ThreadView[];
  loading: boolean;
  error?: string;
  path?: string;
  focused?: boolean;
  posted?: boolean;
  readPassage?: (thread: ThreadView) => string | undefined;
  /** Whether the viewer may start a thread here: the empty state says how only to those who may. */
  canComment: boolean;
};

/** Only the feature-wide list (no `path`) shows headings, and it only stands in the feature's sheet. */
function DocumentHeading({ group }: { group: DocumentGroup }) {
  const name = <Untrusted text={group.path} />;
  return (
    <h3 className="comments-doc__heading" title={group.path}>
      <FileText aria-hidden="true" />
      {group.removed ? (
        <span className="comments-doc__path">{name}</span>
      ) : (
        // The sheet is a dialog over the page: following the link closes it.
        <DialogClose asChild>
          <Link to={sourceHref(group.path)} className="comments-doc__path">
            {name}
          </Link>
        </DialogClose>
      )}
    </h3>
  );
}

function Passage({
  group,
  path,
  readPassage,
}: {
  group: PassageGroup;
  path?: string;
  readPassage: Props["readPassage"];
}) {
  return (
    <li className="comments-passage">
      {group.quote === null ? (
        <p className="comments-passage__whole">On the whole document</p>
      ) : (
        <ThreadQuote quote={group.quote} />
      )}
      <ol className="comments-passage__threads">
        {group.threads.map((thread) => (
          <li key={thread.id}>
            <CommentThread
              thread={thread}
              docPath={path}
              quote={group.quote}
              passageText={readPassage?.(thread)}
            />
          </li>
        ))}
      </ol>
    </li>
  );
}

function ThreadGroups({
  threads,
  path,
  readPassage,
}: Pick<Props, "threads" | "path" | "readPassage">) {
  return (
    <ul className="comments-docs">
      {groupThreads(threads, path).map((group) => (
        <li key={group.path} className="comments-doc">
          {path === undefined && <DocumentHeading group={group} />}
          <ol className="comments-passages">
            {group.passages.map((passage) => (
              <Passage key={passage.key} group={passage} path={path} readPassage={readPassage} />
            ))}
          </ol>
        </li>
      ))}
    </ul>
  );
}

function shownStatus(count: number, loading: boolean, focused: boolean) {
  if (loading || count) return count ? `${plural(count, "thread")} shown` : "";
  return focused ? "This thread is no longer available" : "";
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
  canComment,
}: Props) {
  const info = useAtomValue(serverInfoAtom);
  const you = useAtomValue(youAtom) ?? info?.you;
  const person = you?.person?.id;
  const [filters, setFilters] = useState(initialThreadFilters);
  const shown = focused ? threads : filterThreads(threads, filters, person);
  const status = shownStatus(shown.length, loading, focused);
  const list = useRef<HTMLDivElement>(null);
  const { value: panel, announcement } = usePanelState(list, shown);
  useEffect(() => {
    if (posted) list.current?.focus({ preventScroll: true });
  }, [posted]);

  if (info?.hosted == null) return null;
  const settled = !loading && !error;
  return (
    <PanelProvider value={panel}>
      <div ref={list} tabIndex={-1} className="comments-panel">
        {!focused && threads.length > 0 && (
          <CommentFilters filters={filters} onChange={setFilters} signedIn={person !== undefined} />
        )}
        {error && <ActionError message={error} title="Could not load comments" />}
        <p role="status" className={focused && !shown.length ? "plan-empty" : "sr-only"}>
          {status}
        </p>
        <p role="status" className="sr-only">
          {announcement}
        </p>
        {loading && !shown.length && (
          <LoadState state="loading" size="compact" title="Loading comments" />
        )}
        {settled && !focused && threads.length === 0 && <CommentsEmpty canComment={canComment} />}
        {settled && threads.length > 0 && !shown.length && !focused && (
          <CommentsNoMatch clear={() => setFilters({ ...initialThreadFilters, state: "all" })} />
        )}
        {shown.length > 0 && <ThreadGroups threads={shown} path={path} readPassage={readPassage} />}
      </div>
    </PanelProvider>
  );
}
