import { Link } from "react-router";

import { StatisticsError } from "@/api/statistics";
import { Skeleton } from "@/components/ui/skeleton";
import type { StatsView } from "@/lib/statistics/view";

// This module is also the route's loading fallback, shown before the page and its sheet load.
import "./statistics.css";
import "./statistics-lower.css";

/// The archive reader's `MAX_PLANS`: how many records a truncated payload holds.
const NEWEST_PLANS = 1000;

export function StatsEmpty() {
  return (
    <section className="st-card st-state" aria-labelledby="st-empty-title">
      <h3 id="st-empty-title" className="st-state-title">
        No finished plans yet
      </h3>
      <p className="st-state-text">
        Statistics fill in as plans finish. Each finished plan is archived under{" "}
        <code className="st-mono">~/.loom/stats/plans</code> and stays there after{" "}
        <code className="st-mono">loom clean</code>. The plan running now is on the graph and ledger
        views.
      </p>
      <Link to="/" className="st-btn st-btn-primary">
        Open the graph
      </Link>
      <p className="st-sub">
        Subscription headroom and planner upkeep still show below when they have data.
      </p>
    </section>
  );
}

function failureText(error: Error): string {
  return error instanceof StatisticsError
    ? `The dashboard answered with an error (HTTP ${error.status}).`
    : `The request failed: ${error.message}.`;
}

export function StatsError({
  error,
  onRetry,
}: {
  error: StatisticsError | Error;
  onRetry: () => void;
}) {
  const unauthorised = error instanceof StatisticsError && error.status === 401;
  return (
    <section className="st-card st-state st-state-error" role="alert">
      <h3 className="st-title">The archive could not be read</h3>
      <p className="st-sub">
        {failureText(error)} Nothing on this page is out of date; there is simply nothing to show
        yet.
      </p>
      {unauthorised && (
        <p className="st-state-text">
          Open the tokenized link loom printed when the dashboard started. Statistics span every
          project and are not served to an unauthenticated remote reader.
        </p>
      )}
      <button type="button" className="st-btn" onClick={onRetry}>
        Try again
      </button>
    </section>
  );
}

export function StatsLoading() {
  return (
    <div className="st-card st-state st-loading" aria-busy="true">
      <Skeleton className="h-4 w-2/5" />
      <div className="st-loading-tiles">
        <Skeleton className="h-18" />
        <Skeleton className="h-18" />
        <Skeleton className="h-18" />
      </div>
      <Skeleton className="h-36 w-full" />
      <p className="st-sub" role="status">
        Reading the archive.
      </p>
    </div>
  );
}

export function SkippedNotice({ view }: { view: StatsView }) {
  const { skipped, truncated } = view.coverage;
  if (skipped === 0 && !truncated) return null;
  const files = skipped === 1 ? "1 archive file was" : `${skipped} archive files were`;
  return (
    <p className="st-sub st-skipped">
      {skipped > 0 && `${files} skipped; skipped files are never deleted or rewritten. `}
      {truncated && `Only the newest ${NEWEST_PLANS} plans are shown.`}
    </p>
  );
}
