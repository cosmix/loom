import { Flag } from "lucide-react";
import type { JSX, ReactNode } from "react";
import { Link } from "react-router";

import { Button } from "@/components/ui/button";
import type { ApiResult } from "@/plan/api/client";
import type { SettlePreview } from "@/plan/api/schema-reviews";
import { Untrusted } from "@/plan/chat/visible-controls";
import { useKeptDoc } from "@/plan/concept/passage-doc";
import { featureSourceHref } from "@/plan/feature/source-href";
import { OTHER_GLYPHS } from "@/plan/ui/glyphs";
import { plural } from "@/plan/ui/plural";

import { settlePoints, type SettlePoint } from "./doc-model";
import {
  PreviewFailure,
  PreviewReviews,
  PreviewWarnings,
  previewAsks,
  useSettlePreview,
} from "./settle-preview";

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
        Settle anyway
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
  /** A hosted document's reviews, as the press loaded them; absent on a local server. */
  preview?: ApiResult<SettlePreview>;
  blocked?: boolean;
};

/** The My calls and open questions the text holds: their counts over each one quoted. */
function OpenItems({ feature, path, myCalls, openQuestions, onCancel }: ConfirmProps) {
  const { doc } = useKeptDoc(path);
  const points = doc ? settlePoints(doc) : [];
  if (myCalls === 0 && openQuestions === 0) return null;
  return (
    <section className="trace-confirm__group" aria-label="In the text">
      <h3 className="trace-confirm__label">{pointsText(myCalls, openQuestions)} in the text</h3>
      <ConfirmPoints points={points} feature={feature} path={path} onNavigate={onCancel} />
    </section>
  );
}

/** The panel's frame: the lede, the groups (the part that scrolls), then the two buttons. */
function ConfirmFrame(props: {
  children: ReactNode;
  disabled?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}): JSX.Element {
  return (
    <div className="trace-confirm">
      <p className="trace-confirm__lede">
        Settling says you agree with the document as it stands. What is listed here stays as it is;
        settle again once it is resolved.
      </p>
      <div className="trace-confirm__body">{props.children}</div>
      <ConfirmActions
        onConfirm={props.onConfirm}
        onCancel={props.onCancel}
        disabled={props.disabled}
      />
    </div>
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

function HostedConfirmation(
  props: ConfirmProps & { preview: ApiResult<SettlePreview> },
): JSX.Element {
  const { preview, retry } = useSettlePreview(props.feature, props.path, props.preview);
  // A retried preview that comes back clear leaves the text's own points, or nothing to ask.
  const clear = preview?.ok && !previewAsks(preview) && props.myCalls + props.openQuestions === 0;
  return (
    <ConfirmFrame
      disabled={!preview?.ok || props.blocked}
      onConfirm={props.onConfirm}
      onCancel={props.onCancel}
    >
      <p role="status" className={preview && !clear ? "sr-only" : "trace-confirm__lede"}>
        {!preview && "Loading settle preview…"}
        {preview?.ok && (clear ? "Nothing is open in the reviews." : "Settle preview loaded.")}
      </p>
      {preview?.ok && <PreviewWarnings warnings={preview.value.warnings} />}
      {preview?.ok === false && <PreviewFailure message={preview.message} onRetry={retry} />}
      {preview?.ok && <PreviewReviews preview={preview.value} />}
      <OpenItems {...props} />
    </ConfirmFrame>
  );
}

/**
 * What a settle asks before it writes, shown only when something is open: a hosted document's
 * review warnings, reviewers and open threads, and the My calls and open questions in the text.
 */
export function SettleConfirm(props: ConfirmProps): JSX.Element {
  if (props.preview) {
    return (
      <HostedConfirmation
        key={JSON.stringify([props.feature, props.path])}
        {...props}
        preview={props.preview}
      />
    );
  }
  return (
    <ConfirmFrame onConfirm={props.onConfirm} onCancel={props.onCancel}>
      <OpenItems {...props} />
    </ConfirmFrame>
  );
}
