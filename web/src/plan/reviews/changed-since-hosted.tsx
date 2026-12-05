import { useEffect, useState } from "react";

import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { DiffView } from "@/plan/diff/diff-view";
import { fetchComparison } from "@/plan/history/api";
import { ActionError } from "@/plan/ui/action-error";
import { LoadState } from "@/plan/ui/load-state";

import { QUIET_BUTTON, useReviewAction, type ReviewDocument } from "./review-action";

export type ReviewComparison = { from: string; to: string; reviewer: string; opener: HTMLElement };

function useComparison(path: string, from: string, to: string) {
  const [result, setResult] = useState<Awaited<ReturnType<typeof fetchComparison>>>();
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    const controller = new AbortController();
    void fetchComparison(path, { from, to }, controller.signal).then((reply) => {
      if (!controller.signal.aborted) setResult(reply);
    });
    return () => controller.abort();
  }, [path, from, to, attempt]);
  function retry() {
    setResult(undefined);
    setAttempt((n) => n + 1);
  }
  return { result, retry };
}

function ApproveComparedVersion({
  doc,
  version,
  onSaved,
}: {
  doc: ReviewDocument;
  version: string;
  onSaved: () => void;
}) {
  const { busy, error, run } = useReviewAction(doc);
  const [approved, setApproved] = useState(false);
  return (
    <div>
      <button
        {...QUIET_BUTTON}
        aria-disabled={busy || approved}
        onClick={() => {
          if (busy || approved) return;
          void run({ kind: "answer", verdict: "approve", version }).then((ok) => {
            if (!ok) return;
            setApproved(true);
            onSaved();
          });
        }}
      >
        {busy ? "Approving…" : "Approve this version"}
      </button>
      {error && <ActionError message={error} />}
      <p role="status">{approved && "Version approved."}</p>
    </div>
  );
}

function ComparedChanges({
  doc,
  comparison,
  canApprove,
  onSaved,
}: {
  doc: ReviewDocument;
  comparison: ReviewComparison;
  canApprove: boolean;
  onSaved: () => void;
}) {
  const { result, retry } = useComparison(doc.path, comparison.from, comparison.to);
  if (!result) return <LoadState state="loading" title="Loading the comparison" />;
  if (!result.ok) {
    return (
      <LoadState
        state="error"
        title="The comparison did not load"
        message={result.message}
        action={{ label: "Retry", onClick: retry }}
      />
    );
  }
  const view = result.value;
  return (
    <DiffView
      path={doc.path}
      {...view}
      allowSourceAttachment={false}
      actions={
        canApprove &&
        view.from === comparison.from &&
        view.to === comparison.to &&
        view.to !== "current" && (
          <ApproveComparedVersion doc={doc} version={view.to} onSaved={onSaved} />
        )
      }
    />
  );
}

export function ChangedSinceHosted({
  doc,
  comparison,
  canApprove,
  onClose,
  onSaved,
  restoreFocus,
}: {
  doc: ReviewDocument;
  comparison: ReviewComparison;
  canApprove: boolean;
  onClose: () => void;
  onSaved: () => void;
  restoreFocus: () => void;
}) {
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent
        data-loom-plan
        aria-describedby={undefined}
        className="max-h-[90dvh] overflow-y-auto sm:max-w-5xl"
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          const opener = comparison.opener;
          if (opener.isConnected) opener.focus();
          else restoreFocus();
        }}
      >
        <DialogTitle>What changed</DialogTitle>
        <ComparedChanges
          doc={doc}
          comparison={comparison}
          canApprove={canApprove}
          onSaved={onSaved}
        />
      </DialogContent>
    </Dialog>
  );
}
