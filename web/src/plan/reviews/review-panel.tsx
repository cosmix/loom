import { useAtomValue } from "jotai/react";
import { useRef, useState, type MouseEvent } from "react";
import { Link } from "react-router";

import type { ReviewPanelView, ReviewerView } from "@/plan/api/schema-reviews";
import { Untrusted } from "@/plan/chat/visible-controls";
import { openHistoryDiff } from "@/plan/diff/open-diff";
import type { FeatureRole } from "@/plan/members/role-atoms";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { ActionError } from "@/plan/ui/action-error";
import { plural } from "@/plan/ui/plural";

import { AnswerDialog } from "./answer-dialog";
import { ChangedSinceHosted, type ReviewComparison } from "./changed-since-hosted";
import { RequestPicker } from "./request-picker";
import { QUIET_BUTTON, useReviewAction, type ReviewDocument } from "./review-action";

function VersionLink({ path, version }: { path: string; version: string }) {
  return (
    <Link
      to={openHistoryDiff(path, version, version)}
      title={version}
      className="font-mono underline"
    >
      <Untrusted text={version.slice(0, 12)} />
    </Link>
  );
}

function AnswerHistory({ reviewer, path }: { reviewer: ReviewerView; path: string }) {
  const [open, setOpen] = useState(false);
  if (!reviewer.history?.length) return null;
  return (
    <div>
      <button {...QUIET_BUTTON} aria-expanded={open} onClick={() => setOpen(!open)}>
        Answer history
      </button>
      {open && (
        <ol className="space-y-1 border-l border-hairline pl-3">
          {reviewer.history.map(({ verdict, version, at, note, thread }, index) => (
            <li key={JSON.stringify([version, at, thread, index])}>
              {verdict === "approve" ? "Approved on version" : "Requested changes on version"}{" "}
              <VersionLink path={path} version={version} /> · <ReviewTime at={at} />
              {note && (
                <p className="whitespace-pre-wrap">
                  <Untrusted text={note} />
                </p>
              )}
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}

function ReviewTime({ at }: { at: string }) {
  const time = new Date(at);
  return (
    <time dateTime={at} className="text-muted-foreground">
      {Number.isNaN(time.getTime()) ? <Untrusted text={at} /> : time.toLocaleString()}
    </time>
  );
}

const STATE_WORDS = {
  requested: "Requested",
  approved: "Approved on version",
  stale: "Approved on version",
  changes_requested: "Changes requested",
  withdrawn: "withdrawn",
} as const;

function ReviewState({ reviewer, path }: { reviewer: ReviewerView; path: string }) {
  const { state, version, withdrawn_reason } = reviewer;
  return (
    <p>
      {STATE_WORDS[state]}
      {state === "withdrawn" && withdrawn_reason === "cannot_comment" && ": can no longer comment"}
      {version && (
        <>
          {" "}
          {state === "changes_requested" && "on version "}
          <VersionLink path={path} version={version} />
        </>
      )}
      {state === "stale" && " · stale"}
      {state === "changes_requested" && reviewer.changed_since && " · document changed since"}
      {reviewer.at && (
        <>
          {" · "}
          <ReviewTime at={reviewer.at} />
        </>
      )}
    </p>
  );
}

function WithdrawReview({
  doc,
  reviewer,
  onSaved,
}: {
  doc: ReviewDocument;
  reviewer: ReviewerView;
  onSaved: () => void;
}) {
  const { busy, error, run } = useReviewAction(doc);
  function withdraw(event: MouseEvent<HTMLButtonElement>) {
    if (busy) return;
    const button = event.currentTarget;
    const row = button.closest("li");
    void run({ kind: "withdraw", reviewer: reviewer.person.id }).then((ok) => {
      if (!ok) return;
      if (document.activeElement === button || document.activeElement === document.body)
        row?.focus();
      onSaved();
    });
  }
  return (
    <div>
      <button
        {...QUIET_BUTTON}
        onClick={withdraw}
        aria-disabled={busy}
        aria-label={`Withdraw review request for ${reviewer.person.display_name}`}
      >
        {busy ? "Withdrawing…" : "Withdraw"}
      </button>
      {error && <ActionError message={error} />}
    </div>
  );
}

function ReviewerLine({
  doc,
  reviewer,
  to,
  openComparison,
  onWithdraw,
}: {
  doc: ReviewDocument;
  reviewer: ReviewerView;
  to: string;
  openComparison?: (comparison: ReviewComparison) => void;
  onWithdraw?: () => void;
}) {
  const { person, state, version } = reviewer;
  const canCompare = state === "stale" || (state === "changes_requested" && reviewer.changed_since);
  function compare(event: MouseEvent<HTMLAnchorElement>) {
    if (
      !openComparison ||
      !version ||
      event.metaKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.altKey ||
      event.button !== 0
    )
      return;
    event.preventDefault();
    openComparison({ from: version, to, reviewer: person.id, opener: event.currentTarget });
  }
  return (
    <li tabIndex={-1} className="space-y-1 border-b border-hairline pb-2">
      <p className="font-medium">
        <Untrusted text={person.display_name} />
        {reviewer.unrequested && (
          <span className="font-normal text-muted-foreground"> · unrequested</span>
        )}
      </p>
      <ReviewState reviewer={reviewer} path={doc.path} />
      {reviewer.note && (
        <p className="whitespace-pre-wrap">
          <Untrusted text={reviewer.note} />
        </p>
      )}
      {canCompare && version && (
        <Link className="underline" to={openHistoryDiff(doc.path, version, to)} onClick={compare}>
          See what changed
        </Link>
      )}
      <AnswerHistory reviewer={reviewer} path={doc.path} />
      {onWithdraw && state !== "withdrawn" && (reviewer.requested_by || state === "requested") && (
        <WithdrawReview doc={doc} reviewer={reviewer} onSaved={onWithdraw} />
      )}
    </li>
  );
}

export function ReviewPanel({
  panel,
  feature,
  role,
  refresh,
}: {
  panel: ReviewPanelView;
  feature: string;
  role: FeatureRole;
  refresh: () => void;
}) {
  const session = useAtomValue(youAtom);
  const server = useAtomValue(serverInfoAtom);
  const person = (session ?? server?.you)?.person?.id;
  const [comparison, setComparison] = useState<ReviewComparison>();
  const [status, setStatus] = useState("");
  const root = useRef<HTMLDivElement>(null);
  const doc = { feature, path: panel.doc_path, refresh };
  const canAnswer = role !== "viewer" && !!person;
  const approved = () => setStatus("Version approved.");
  return (
    <div ref={root} tabIndex={-1} className="space-y-4">
      <div className="flex flex-wrap gap-2">
        {role === "owner" && (
          <RequestPicker doc={doc} onSaved={() => setStatus("Review requested.")} />
        )}
        {canAnswer && (
          <AnswerDialog
            doc={doc}
            mode="approve"
            version={panel.current_version}
            onSaved={approved}
          />
        )}
        {canAnswer && (
          <AnswerDialog doc={doc} mode="changes" onSaved={() => setStatus("Changes requested.")} />
        )}
      </div>
      {!panel.reviewers.length ? (
        <p>No reviews yet.</p>
      ) : (
        <ul aria-label="Reviewers" aria-live="polite" className="space-y-2">
          {panel.reviewers.map((reviewer) => (
            <ReviewerLine
              key={reviewer.person.id}
              reviewer={reviewer}
              doc={doc}
              to={panel.current_version ?? "current"}
              openComparison={
                canAnswer && person === reviewer.person.id ? setComparison : undefined
              }
              onWithdraw={
                role === "owner" ? () => setStatus("Review request withdrawn.") : undefined
              }
            />
          ))}
        </ul>
      )}
      <p className="text-muted-foreground" role="status">
        {plural(panel.open_threads, "open thread")}
      </p>
      <div role="status">{status}</div>
      {comparison && (
        <ChangedSinceHosted
          doc={doc}
          comparison={comparison}
          canApprove={canAnswer && person === comparison.reviewer}
          onSaved={approved}
          onClose={() => setComparison(undefined)}
          restoreFocus={() => root.current?.focus()}
        />
      )}
    </div>
  );
}
