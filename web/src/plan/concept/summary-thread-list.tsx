import { MessageSquare } from "lucide-react";

import { featureOfKey } from "@/plan/api/page-key";
import type { ThreadView } from "@/plan/api/schema-comments";
import { useMarginThreads } from "@/plan/comments/margin-threads";
import { newestThreads } from "@/plan/comments/state";
import { CommentThread, useCommentAccess } from "@/plan/comments/thread";
import { repoRel } from "@/plan/files/address";
import { ActionError } from "@/plan/ui/action-error";

import { SummaryCommentPopup } from "./summary-comment-popup";
import { useSummaryReads } from "./summary-comment-state";

export function SummaryThreadList({ threads }: { threads: ThreadView[] }) {
  return (
    <div className="grid gap-3">
      <span role="status" className={threads.length > 0 ? "sr-only" : undefined}>
        {threads.length === 0 ? "No open threads" : `${threads.length} open`}
      </span>
      {threads.map((thread) => (
        <CommentThread key={thread.id} thread={thread} />
      ))}
    </div>
  );
}

function SummaryThreadGroup({ title, threads }: { title: string; threads: ThreadView[] }) {
  return (
    <SummaryCommentPopup
      label={title}
      trigger={
        threads.length > 0 ? (
          <>
            <MessageSquare aria-hidden="true" size={13} />
            {title} ({threads.length})
          </>
        ) : null
      }
    >
      {() => <SummaryThreadList threads={threads} />}
    </SummaryCommentPopup>
  );
}

function DocumentThreadGroup({ feature, path }: { feature: string; path: string }) {
  const { threads } = useMarginThreads(feature, path);
  const documents = threads.filter(
    (thread) => thread.kind !== "passage" && thread.state === "open",
  );
  return <SummaryThreadGroup title="Document comments" threads={documents} />;
}

export function SummaryCommentGroups({ pageKey, path }: { pageKey: string; path: string | null }) {
  const feature = featureOfKey(pageKey) ?? "";
  const { hosted } = useCommentAccess(feature);
  const read = useSummaryReads().get(pageKey);
  if (!hosted) return null;
  const data = read && "data" in read ? read.data : undefined;
  const unplaced = new Set(data?.not_in_summary);
  const home = path ? repoRel(path) : null;
  const threads = newestThreads(
    (data?.threads ?? []).filter(
      (thread) =>
        thread.state === "open" &&
        unplaced.has(thread.id) &&
        (thread.doc_path !== home || thread.kind === "passage"),
    ),
  );
  return (
    <>
      {read && "error" in read && (
        <ActionError title="Could not load summary comments" message={read.error} />
      )}
      {path && <DocumentThreadGroup feature={feature} path={path} />}
      <SummaryThreadGroup title="Not in the summary" threads={threads} />
    </>
  );
}
