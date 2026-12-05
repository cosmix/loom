import { Flag } from "lucide-react";
import { useEffect, useState, type JSX } from "react";
import { Link } from "react-router";

import { Button } from "@/components/ui/button";
import { apiGet, type ApiResult } from "@/plan/api/client";
import { settlePreviewSchema, type SettlePreview } from "@/plan/api/schema-reviews";
import { Untrusted } from "@/plan/chat/visible-controls";
import { useKeptDoc } from "@/plan/concept/passage-doc";
import { featureSourceHref } from "@/plan/feature/source-href";
import { OTHER_GLYPHS } from "@/plan/ui/glyphs";
import { plural } from "@/plan/ui/plural";

import { settlePoints, type SettlePoint } from "./doc-model";

/** The most quotes the confirmation lists; the counts above them still say how many there are. */
const MAX_POINTS = 6;

/** "1 My call and 2 open questions": only the kinds the document holds. */
function pointsText(myCalls: number, openQuestions: number): string {
  const points = [
    ...(myCalls > 0 ? [plural(myCalls, "My call")] : []),
    ...(openQuestions > 0 ? [plural(openQuestions, "open question")] : []),
  ];
  return points.join(" and ");
}

function Where({
  point,
  feature,
  path,
  onNavigate,
}: {
  point: SettlePoint;
  feature: string;
  path: string;
  onNavigate: () => void;
}): JSX.Element {
  if (point.kind === "question") {
    return <>{`Open question ${point.index}`}</>;
  }
  if (!point.where) return <>Your call</>;
  const to = featureSourceHref(feature, path, { anchor: point.where.anchor });
  return (
    <>
      Your call · in{" "}
      <Link to={to} onClick={onNavigate}>
        <Untrusted text={point.where.title} />
      </Link>
    </>
  );
}

function PointRow(props: {
  point: SettlePoint;
  feature: string;
  path: string;
  onNavigate: () => void;
}): JSX.Element {
  const { point } = props;
  // The same glyphs as the heading's open-question and My call chips.
  const Icon = point.kind === "call" ? Flag : OTHER_GLYPHS.openQuestions;
  return (
    <li className="trace-confirm__point" data-kind={point.kind}>
      <span className="trace-confirm__icon" aria-hidden="true">
        <Icon />
      </span>
      <q className="trace-confirm__quote">
        <Untrusted text={point.quote} />
      </q>
      <span className="trace-confirm__where">
        <Where {...props} />
      </span>
    </li>
  );
}

/** The quoted points, capped at `MAX_POINTS`, and a line for how many more the text holds. */
function ConfirmPoints(props: {
  points: SettlePoint[];
  feature: string;
  path: string;
  onNavigate: () => void;
}): JSX.Element {
  const { points, feature, path, onNavigate } = props;
  const shown = points.slice(0, MAX_POINTS);
  return (
    <>
      {shown.length > 0 && (
        <ul className="trace-confirm__points">
          {shown.map((point, position) => (
            <PointRow
              // Every My call has index 0, so two with the same quote need their position.
              key={`${position}:${point.kind}:${point.index}:${point.quote}`}
              point={point}
              feature={feature}
              path={path}
              onNavigate={onNavigate}
            />
          ))}
        </ul>
      )}
      {points.length > shown.length && (
        <p className="trace-confirm__more">and {points.length - shown.length} more in the text</p>
      )}
    </>
  );
}

function ConfirmActions(props: {
  onConfirm: () => void;
  onCancel: () => void;
  hosted?: boolean;
  disabled?: boolean;
}): JSX.Element {
  return (
    <div className="trace-confirm__actions">
      <Button
        type="button"
        size="sm"
        data-look="primary"
        className="plan-button"
        onClick={props.onConfirm}
        disabled={props.disabled}
      >
        {props.hosted ? "Mark settled" : "Settle anyway"}
      </Button>
      <Button
        type="button"
        size="sm"
        data-look="secondary"
        className="plan-button"
        onClick={props.onCancel}
      >
        Not yet
      </Button>
    </div>
  );
}

type ConfirmProps = {
  feature: string;
  path: string;
  myCalls: number;
  openQuestions: number;
  onConfirm: () => void;
  onCancel: () => void;
  hosted?: boolean;
  blocked?: boolean;
};

function OpenItems({ feature, path, myCalls, openQuestions, onCancel }: ConfirmProps) {
  const { doc } = useKeptDoc(path);
  const points = doc ? settlePoints(doc) : [];
  return (
    <>
      <p className="trace-confirm__counts">{pointsText(myCalls, openQuestions)} still open.</p>
      <p className="trace-confirm__lede">
        Settling says you agree with the document as it stands. These stay in the text; settle again
        once they are resolved.
      </p>
      <ConfirmPoints points={points} feature={feature} path={path} onNavigate={onCancel} />
    </>
  );
}

const reviewState = {
  approved: "Approved",
  stale: "Stale approval",
  changes_requested: "Changes requested",
  requested: "Requested",
  withdrawn: "Withdrawn",
} as const;

/** The same counts and reviewer states are shown before settling and in the recorded history. */
export function SettlementReviews({
  reviewers,
  open_threads: openThreads,
}: Pick<SettlePreview, "reviewers" | "open_threads">) {
  return (
    <>
      <p>{plural(openThreads, "open thread")}</p>
      {reviewers.length === 0 ? (
        <p>No reviewers</p>
      ) : (
        <ul className="list-disc space-y-1 pl-5">
          {reviewers.map(({ person, state, unrequested, withdrawn_reason }) => (
            <li key={person.id}>
              <Untrusted text={person.display_name} /> · {reviewState[state]}
              {withdrawn_reason === "cannot_comment" && " · can no longer comment"}
              {unrequested && " · unrequested"}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function useSettlePreview(feature: string, path: string) {
  const [preview, setPreview] = useState<ApiResult<SettlePreview>>();
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    const controller = new AbortController();
    const query = new URLSearchParams({ feature, doc: path });
    void apiGet(
      `/api/reviews/settle-preview?${query}`,
      settlePreviewSchema,
      controller.signal,
    ).then((result) => {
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

function HostedConfirmation(props: ConfirmProps): JSX.Element {
  const { preview, retry } = useSettlePreview(props.feature, props.path);
  return (
    <div className="trace-confirm">
      <p role="status" className={preview ? "sr-only" : undefined}>
        {!preview ? "Loading settle preview…" : preview.ok && "Settle preview loaded."}
      </p>
      {preview?.ok && (
        <div className="space-y-2">
          <SettlementReviews {...preview.value} />
          {preview.value.warnings.length > 0 && (
            <ul className="list-disc space-y-1 pl-5">
              {preview.value.warnings.map((warning) => (
                <li key={warning}>
                  <Untrusted text={warning} />
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
      {preview?.ok === false && (
        <div>
          <p role="alert">
            Could not load settle preview. <Untrusted text={preview.message} />
          </p>
          <Button type="button" className="plan-button" data-look="secondary" onClick={retry}>
            Retry
          </Button>
        </div>
      )}
      {(props.myCalls > 0 || props.openQuestions > 0) && <OpenItems {...props} />}
      <ConfirmActions {...props} disabled={!preview?.ok || props.blocked} />
    </div>
  );
}

export function SettleConfirm(props: ConfirmProps): JSX.Element {
  if (props.hosted) {
    return <HostedConfirmation key={JSON.stringify([props.feature, props.path])} {...props} />;
  }
  return (
    <div className="trace-confirm">
      <OpenItems {...props} />
      <ConfirmActions onConfirm={props.onConfirm} onCancel={props.onCancel} />
    </div>
  );
}
