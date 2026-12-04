import type { JSX } from "react";

import type { CodexStatus } from "@/plan/api/schema-pressure";
import { Untrusted } from "../visible-controls";

const OUTCOME: Record<CodexStatus["state"], string | null> = {
  running: null,
  review_written: "Review written",
  no_review: "No review",
  failed: "Codex failed",
};

/**
 * The detail line under the Codex stop's name: the model, then its outcome once Codex has
 * finished, or `note` (what the caller knows about a run still going); a failed run adds the log
 * tail. The stop carries the clock and the turning arrow, so the line holds neither, and the way
 * to a written review is the stop's own link.
 */
export function CodexStatusItem({
  status,
  note = null,
}: {
  status: CodexStatus;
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
          Codex is reviewing
        </span>
      )}
      {status.state === "failed" && status.log_tail !== null && (
        <pre className="rail-log font-mono">
          <code>
            <Untrusted text={status.log_tail} />
          </code>
        </pre>
      )}
    </div>
  );
}
