import { HazardPanel } from "@/aurora-ui/feedback/HazardPanel";
import { Button } from "@/components/ui/button";
import type { DocView } from "@/plan/api/schema-files";
import { openDiff, openHistoryDiff } from "@/plan/diff/open-diff";
import type { StaleRefresh } from "@/plan/files/open-doc";
import type { DocumentHistory } from "@/plan/history/document-history";
import { StatusNote, StatusNoteAction } from "@/plan/ui/status-note";

function StaleNotice({ refresh }: { refresh: StaleRefresh }) {
  return (
    <div role="alert" className="px-6 pb-4">
      <HazardPanel tone="warning" title="Showing an earlier version">
        <p className="text-sm leading-relaxed">
          This document changed, but the new text could not be loaded ({refresh.message}). The text
          below is the earlier version.
        </p>
        <Button variant="outline" size="sm" className="mt-3" onClick={refresh.retry}>
          Retry
        </Button>
      </HazardPanel>
    </div>
  );
}

export function Notices({
  doc,
  anchor,
  missingAnchor,
  previous,
  refresh,
  history,
}: {
  doc: DocView;
  anchor: string | null;
  missingAnchor: boolean;
  previous: { path: string } | null;
  refresh: StaleRefresh | null;
  history: DocumentHistory;
}) {
  const comparison =
    history.hosted && history.from
      ? openHistoryDiff(doc.path, history.from, "current", "open")
      : openDiff("open", doc.path);
  return (
    <>
      {refresh && <StaleNotice refresh={refresh} />}
      {previous?.path === doc.path && (
        <div className="px-6 pb-4">
          <StatusNote action={<StatusNoteAction to={comparison}>Compare</StatusNoteAction>}>
            Changed just now
          </StatusNote>
        </div>
      )}
      {missingAnchor && (
        <div className="px-6 pb-4">
          <StatusNote>Section #{anchor} is not in this document any more</StatusNote>
        </div>
      )}
    </>
  );
}
