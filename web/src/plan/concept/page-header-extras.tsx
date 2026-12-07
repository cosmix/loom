import { useAtomValue } from "jotai/react";
import type { JSX } from "react";

import { parsePageKey } from "@/plan/api/page-key";
import type { ConceptPage } from "@/plan/api/schema-concept";
import { summaryIdOfKey } from "@/plan/concept/column-context";
import { isRebuilding } from "@/plan/files/heading-parts";
import { BuiltMarker } from "@/plan/review/built-marker";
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

/**
 * What the header's status grid cannot hold: a product section's build marker, words only (the
 * comparisons are in the heading's See what changed; `.doc-heading-extras`, `ui/doc-heading.css`).
 * Open questions, "Built by", the summary status with its action and a plan's Pressure-test are
 * chips in `page-heading.tsx`.
 */
export function PageHeaderExtras({ page }: { page: ConceptPage }): JSX.Element | null {
  if (page.path === null) return null;
  const parts = parsePageKey(page.key);
  const isProductSection =
    parts?.kind === "summary" && parts.scope === "product" && /^section_\d+$/.test(parts.doc);
  if (!isProductSection) return null;
  return (
    <div className="doc-heading-extras">
      <div className="doc-heading-extras__marker">
        <BuiltMarker section={page.path} />
      </div>
    </div>
  );
}
