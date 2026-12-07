import { useAtomValue } from "jotai/react";
import type { JSX } from "react";

import type { ConceptPage } from "@/plan/api/schema-concept";
import { summaryIdOfKey } from "@/plan/concept/column-context";
import { isRebuilding } from "@/plan/files/heading-parts";
import { ApprovalAnswer, ApprovalSentence } from "@/plan/summaries/approval-notice";
import { RebuildButton } from "@/plan/summaries/rebuild-button";
import { summaryQuestionAtom } from "@/plan/summaries/state";

/**
 * The action at the end of the summary status row: "Rebuild all" while an above-budget rebuild
 * waits for approval, otherwise "Rebuild" for this page's summary; quiet, as every control of
 * the heading is. A page without a source path has nothing to rebuild, and a page without a
 * summary draws its one build action in its body (`SummaryBuildNotice`).
 */
export function SummaryAction({ page }: { page: ConceptPage }): JSX.Element | null {
  const question = useAtomValue(summaryQuestionAtom);
  if (page.path === null || page.empty !== null) return null;
  if (question !== null) return <ApprovalAnswer look="quiet" />;
  return (
    <RebuildButton ids={[summaryIdOfKey(page.key)]} look="quiet" rebuilding={isRebuilding(page)} />
  );
}

/**
 * The detail line under the summary status: the pending rebuild's one sentence (the count, the
 * reason, the estimate) while an approval is waiting; nothing otherwise.
 */
export function SummaryDetail({ page }: { page: ConceptPage }): JSX.Element | null {
  const question = useAtomValue(summaryQuestionAtom);
  if (page.path === null || page.empty !== null || question === null) return null;
  return <ApprovalSentence question={question} />;
}
