import {
  CircleAlert,
  CircleCheck,
  CircleDashed,
  CircleDot,
  MessagesSquare,
  Minus,
  TriangleAlert,
  type LucideIcon,
} from "lucide-react";
import { useEffect, useState, type JSX } from "react";

import { Button } from "@/components/ui/button";
import { apiGet, type ApiResult } from "@/plan/api/client";
import {
  settlePreviewSchema,
  type ReviewerView,
  type SettlePreview,
} from "@/plan/api/schema-reviews";
import { Untrusted } from "@/plan/chat/visible-controls";
import { plural } from "@/plan/ui/plural";

/** What a hosted document's reviews hold against a settle: reviewers, open threads, warnings. */
export function fetchSettlePreview(
  feature: string,
  path: string,
  signal?: AbortSignal,
): Promise<ApiResult<SettlePreview>> {
  const query = new URLSearchParams({ feature, doc: path });
  return apiGet(`/api/reviews/settle-preview?${query}`, settlePreviewSchema, signal);
}

/**
 * Whether the reviews leave something to confirm: a warning the server wrote (a stale approval,
 * requested changes, open threads), or a preview that did not load, which cannot be read as clear.
 */
export function previewAsks(preview: ApiResult<SettlePreview>): boolean {
  return !preview.ok || preview.value.warnings.length > 0;
}

/** The preview the press loaded, and the one a Retry asks for after a failed load. */
export function useSettlePreview(feature: string, path: string, first: ApiResult<SettlePreview>) {
  const [preview, setPreview] = useState<ApiResult<SettlePreview> | undefined>(first);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (attempt === 0) return;
    const controller = new AbortController();
    void fetchSettlePreview(feature, path, controller.signal).then((result) => {
      if (!controller.signal.aborted) setPreview(result);
    });
    return () => controller.abort();
  }, [feature, path, attempt]);
  return {
    preview,
    retry: () => {
      setPreview(undefined);
      setAttempt((previous) => previous + 1);
    },
  };
}

type Tone = "completed" | "warning" | "muted";

const REVIEW_ROWS: Record<ReviewerView["state"], { words: string; icon: LucideIcon; tone: Tone }> =
  {
    approved: { words: "Approved", icon: CircleCheck, tone: "completed" },
    stale: { words: "Stale approval", icon: CircleDashed, tone: "warning" },
    changes_requested: { words: "Changes requested", icon: CircleAlert, tone: "warning" },
    requested: { words: "Requested", icon: CircleDot, tone: "muted" },
    withdrawn: { words: "Withdrawn", icon: Minus, tone: "muted" },
  };

function ReviewerRow({ reviewer }: { reviewer: ReviewerView }): JSX.Element {
  const { words, icon: Icon, tone } = REVIEW_ROWS[reviewer.state];
  return (
    <li className="trace-confirm__review" data-tone={tone}>
      <span className="trace-confirm__icon" aria-hidden="true">
        <Icon />
      </span>
      <span className="trace-confirm__who">
        <Untrusted text={reviewer.person.display_name} />
      </span>
      <span className="trace-confirm__state">
        {words}
        {reviewer.withdrawn_reason === "cannot_comment" && " · can no longer comment"}
        {reviewer.unrequested && " · unrequested"}
      </span>
    </li>
  );
}

/** The server's warnings, each a line led by the amber triangle: why the press asks first. */
export function PreviewWarnings({ warnings }: { warnings: string[] }): JSX.Element | null {
  if (warnings.length === 0) return null;
  return (
    <ul className="trace-confirm__warnings">
      {warnings.map((warning) => (
        <li key={warning}>
          <TriangleAlert aria-hidden="true" />
          <Untrusted text={warning} />
        </li>
      ))}
    </ul>
  );
}

/** The reviews as rows: each reviewer with their state at the end, then the open threads. */
export function PreviewReviews({ preview }: { preview: SettlePreview }): JSX.Element | null {
  const { reviewers, open_threads: openThreads } = preview;
  if (reviewers.length === 0 && openThreads === 0) return null;
  return (
    <section className="trace-confirm__group" aria-label="Reviews">
      <h3 className="trace-confirm__label">Reviews</h3>
      <ul className="trace-confirm__reviews">
        {reviewers.map((reviewer) => (
          <ReviewerRow key={reviewer.person.id} reviewer={reviewer} />
        ))}
        {openThreads > 0 && (
          <li className="trace-confirm__review" data-tone="warning">
            <span className="trace-confirm__icon" aria-hidden="true">
              <MessagesSquare />
            </span>
            <span className="trace-confirm__who">{plural(openThreads, "open thread")}</span>
          </li>
        )}
      </ul>
    </section>
  );
}

/** A preview that did not load: the reason, and a second try. Settling waits for it. */
export function PreviewFailure(props: { message: string; onRetry: () => void }): JSX.Element {
  return (
    <div className="trace-confirm__failure">
      <p role="alert">
        Could not load settle preview. <Untrusted text={props.message} />
      </p>
      <Button
        type="button"
        size="sm"
        className="plan-button"
        data-look="secondary"
        onClick={props.onRetry}
      >
        Retry
      </Button>
    </div>
  );
}
