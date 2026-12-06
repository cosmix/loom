import { useAtomValue } from "jotai/react";
import { useState } from "react";

import { useNow } from "@/components/hooks/use-now";
import { Dialog, DialogContent, DialogTitle, DialogTrigger } from "@/components/ui/dialog";
import type { ReviewPanelView } from "@/plan/api/schema-reviews";
import { Untrusted } from "@/plan/chat/visible-controls";
import { relativeTime } from "@/plan/files/heading-parts";
import { roleForFeatureAtom, type FeatureRole } from "@/plan/members/role-atoms";
import { serverInfoAtom } from "@/plan/state/atoms";
import { HEADING_BUTTON } from "@/plan/ui/doc-heading";
import { LoadState } from "@/plan/ui/load-state";

import { RequestPicker } from "./request-picker";
import { ReviewPanel } from "./review-panel";
import { useReviewPanel } from "./state";

type Props = { feature: string } & (
  | { panel: ReviewPanelView; docPath?: never }
  | { panel?: never; docPath: string }
);

function summary(panel: ReviewPanelView | undefined) {
  const reviewers = panel?.reviewers ?? [];
  if (reviewers.length === 0) return "Reviews";
  const approved = reviewers.filter(({ state }) => state === "approved").length;
  const stale = reviewers.filter(({ state }) => state === "stale").length;
  return `${approved} of ${reviewers.length} approved${stale ? ` · ${stale} stale` : ""}`;
}

export function ReviewSummary(props: Props) {
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const role = useAtomValue(roleForFeatureAtom)(props.feature);
  if (!hosted || !role) return null;
  const path = props.panel ? props.panel.doc_path : props.docPath;
  return (
    <ReviewEntry key={path} role={role} feature={props.feature} path={path} initial={props.panel} />
  );
}

function ReviewEntry({
  feature,
  role,
  path,
  initial,
}: {
  feature: string;
  role: FeatureRole;
  path: string;
  initial?: ReviewPanelView;
}) {
  const { panel: saved, error, refresh } = useReviewPanel(feature, path, !initial);
  const panel = saved ?? initial;
  if (role === "viewer" && !panel?.reviewers.length && !panel?.settled) return null;
  return (
    <>
      <ReviewsDialog {...{ feature, role, panel, error, refresh }} reload={!initial} />
      {role === "owner" && (
        <RequestPicker heading doc={{ feature, path, refresh }} onSaved={noop} />
      )}
    </>
  );
}

/** The heading's review status ("Reviews", or "N of M approved"), opening the Reviews dialog. */
function ReviewsDialog({
  feature,
  role,
  panel,
  error,
  refresh,
  reload,
}: {
  feature: string;
  role: FeatureRole;
  panel: ReviewPanelView | undefined;
  error: string | undefined;
  refresh: () => void;
  reload: boolean;
}) {
  const [open, setOpen] = useState(false);
  const now = useNow(60_000);
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        if (next && panel && reload) refresh();
      }}
    >
      <DialogTrigger asChild>
        <button type="button" {...HEADING_BUTTON}>
          <span aria-live="polite">{summary(panel)}</span>
        </button>
      </DialogTrigger>
      {panel?.settled && (
        <span className="text-muted-foreground" role="status">
          Settled by <Untrusted text={panel.settled.by.display_name} />
          {" · "}
          <time dateTime={panel.settled.at}>{relativeTime(panel.settled.at, now)}</time>
        </span>
      )}
      <DialogContent
        data-loom-plan
        aria-describedby={undefined}
        className="max-h-[85dvh] overflow-y-auto sm:max-w-xl"
      >
        <DialogTitle>Reviews</DialogTitle>
        {panel && <ReviewPanel panel={panel} feature={feature} role={role} refresh={refresh} />}
        {error && (
          <LoadState
            state="error"
            size="compact"
            title="Could not load reviews"
            message={error}
            action={{ label: "Retry", onClick: refresh }}
          />
        )}
        {!panel && !error && <LoadState state="loading" size="compact" title="Loading reviews" />}
      </DialogContent>
    </Dialog>
  );
}

/** The panel refreshes through the store when a request is sent, so the heading needs no status. */
function noop() {}
