import { MessageSquare } from "lucide-react";
import { useState } from "react";

import { featureOfKey } from "@/plan/api/page-key";
import type { SummaryComments, ThreadView } from "@/plan/api/schema-comments";
import type { Sentence } from "@/plan/api/schema-concept";
import { visibleControls } from "@/plan/chat/visible-controls";
import { newestThreads } from "@/plan/comments/state";
import { useCommentAccess } from "@/plan/comments/thread";
import { plural } from "@/plan/ui/plural";

import { firstWords, useColumn, type SentenceSite } from "./column-context";
import { fragmentMembers } from "./fragments";
import { pageKeyOfSummary } from "./page-state";
import { type CommentTarget, SummaryCommentComposer } from "./summary-comment-composer";
import { SummaryCommentPopup } from "./summary-comment-popup";
import { useSummaryReads } from "./summary-comment-state";
import { SummaryThreadList } from "./summary-thread-list";

type Member = {
  sentence: Sentence;
  summary: string;
  pageKey: string;
  read?: { data: SummaryComments; threads: ReadonlyMap<string, ThreadView> };
};

function selectedTarget(button: HTMLButtonElement, targets: CommentTarget[]) {
  const selection = window.getSelection();
  if (!selection || selection.isCollapsed || !selection.toString().trim()) return undefined;
  const wrap = button.closest(".concept-sentence-wrap");
  const owner = (node: Node | null) => {
    const element = node instanceof Element ? node : node?.parentElement;
    return element?.closest("[data-sentence-id][data-summary]");
  };
  const start = owner(selection.anchorNode);
  if (!start || !wrap?.contains(start) || start !== owner(selection.focusNode)) return undefined;
  return targets.find(
    (target) =>
      target.id === start.getAttribute("data-sentence-id") &&
      target.sourceSummary ===
        (start.getAttribute("data-comment-summary") ?? start.getAttribute("data-summary")),
  );
}

function sentenceThreads(members: Member[]) {
  const distinct = new Map<string, ThreadView>();
  for (const { sentence, read } of members) {
    if (!read) continue;
    for (const id of read.data.by_sentence[sentence.id] ?? []) {
      const thread = read.threads.get(id);
      if (thread?.state === "open") distinct.set(id, thread);
    }
  }
  return newestThreads(distinct.values());
}

export function SentenceThreads({
  site,
  summaries,
}: {
  site: SentenceSite;
  summaries?: ReadonlyMap<Sentence, string>;
}) {
  const column = useColumn();
  const reads = useSummaryReads();
  const feature = featureOfKey(column.pageKey) ?? "";
  const access = useCommentAccess(feature);
  if (!access.hosted) return null;
  const members = fragmentMembers(site.sentence).map((sentence): Member => {
    const summary = summaries?.get(sentence) ?? site.summary;
    const pageKey = site.parent === null ? column.pageKey : pageKeyOfSummary(column.page, summary);
    const read = reads.get(pageKey);
    return { sentence, summary, pageKey, read: read && "data" in read ? read : undefined };
  });
  const targets = members.flatMap(({ sentence, summary, pageKey, read }): CommentTarget[] => {
    const passages = read?.data.passages[sentence.id];
    return passages?.length
      ? [
          {
            summary: pageKey,
            sourceSummary: summary,
            id: sentence.id,
            text: sentence.text,
            passages,
          },
        ]
      : [];
  });
  return (
    <SentenceCommentControls
      feature={feature}
      targets={access.canComment ? targets : []}
      threads={sentenceThreads(members)}
      label={visibleControls(firstWords(site.sentence.text))}
    />
  );
}

function SentenceCommentControls({
  feature,
  targets,
  threads,
  label,
}: {
  feature: string;
  targets: CommentTarget[];
  threads: ThreadView[];
  label: string;
}) {
  const [draft, setDraft] = useState<{ targets: CommentTarget[]; selected?: CommentTarget }>();
  const [status, setStatus] = useState("");
  const count = threads.length;
  return (
    <>
      <SummaryCommentPopup
        label={`${plural(count, "open thread")} · ${label}`}
        trigger={
          count > 0 ? (
            <>
              <MessageSquare aria-hidden="true" size={13} />
              {count}
            </>
          ) : null
        }
      >
        {() => <SummaryThreadList threads={threads} />}
      </SummaryCommentPopup>
      <SummaryCommentPopup
        label={`Comment · ${label}`}
        trigger={targets.length > 0 ? "Comment" : null}
        onOpen={(button) => {
          setStatus("");
          setDraft({ targets, selected: selectedTarget(button, targets) });
        }}
      >
        {(close) =>
          draft && (
            <SummaryCommentComposer
              feature={feature}
              targets={draft.targets}
              selected={draft.selected}
              close={close}
              posted={() => {
                setStatus("Comment posted");
                close();
              }}
            />
          )
        }
      </SummaryCommentPopup>
      <span className="sr-only" role="status">
        {status}
      </span>
    </>
  );
}
