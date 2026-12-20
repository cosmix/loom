import type { JSX } from "react";

import type { AgyStatus } from "@/plan/api/schema-pressure";
import { Untrusted } from "../visible-controls";

const OUTCOME: Record<AgyStatus["state"], string | null> = {
  running: null,
  review_written: "Review written",
  no_review: "No review",
  failed: "Agy failed",
};

/**
 * The detail line under the Agy stop's name, set as the Codex line is: the model, then its outcome
 * once agy has finished, or `note` (what the caller knows about a run still going); a failed run
 * adds its error. The stop carries the clock and the turning arrow, and the way to a written
 * review is the stop's own link.
 */
export function AgyStatusItem({
  status,
  note = null,
}: {
  status: AgyStatus;
  note?: string | null;
}): JSX.Element {
  const running = status.state === "running";
  const after = OUTCOME[status.state] ?? note;
  return (
    <div className="rail-meta min-w-0 [overflow-wrap:anywhere]">
      <p>
        <Untrusted text={status.model} />
        {after !== null && ` · ${after}`}
      </p>
      {running && (
        <span role="status" aria-live="polite" className="sr-only">
          Agy is reviewing
        </span>
      )}
      {status.state === "failed" && status.error !== null && (
        <pre className="rail-log font-mono">
          <code>
            <Untrusted text={status.error} />
          </code>
        </pre>
      )}
    </div>
  );
}
