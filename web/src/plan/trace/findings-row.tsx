import { CircleCheck, CircleDot, CircleSlash, Copy, X } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { memo, useId } from "react";
import { Link } from "react-router";

import type { FindingState, TraceFinding } from "@/plan/api/schema-trace";
import { Untrusted } from "@/plan/chat/visible-controls";
import { ImportanceGlyph } from "@/plan/ui/glyphs";

import { placeOf } from "./findings-blocks";
import type { FindingsContext, Send } from "./findings-context";
import { IMPORTANCE_WORDS, sourceLine, stateWord } from "./findings-model";
import { RowActions } from "./findings-row-actions";
import type { Selection } from "./findings-selection";
import { coverageHref } from "./model";

// One finding: the tick, its whole text, the sort's note, its importance, where it points, where it
// came from and what became of it. Every string from the ledger is agent-written and drawn as text.

const STATE_ICONS: Record<Exclude<FindingState, "open">, LucideIcon> = {
  planned: CircleDot,
  done: CircleCheck,
  dropped: X,
  closed: CircleSlash,
  duplicate: Copy,
};

/**
 * The `Where:` line: a spec passage links to its Coverage row, any other path is copyable text. A
 * `<plan> › <stage>` fallback names no path; the source line beside it says the same.
 */
function Where({ entry, feature }: { entry: TraceFinding; feature: string }) {
  const { where } = entry.finding;
  if (where === null || placeOf(where) === null) return null;
  return (
    <span className="findings-row__where">
      Where:{" "}
      {entry.heading === null ? (
        <code className="findings-path">
          <Untrusted text={where} />
        </code>
      ) : (
        <Link
          className="findings-path"
          to={coverageHref(feature, entry.heading.path, entry.heading.anchor)}
        >
          <Untrusted text={where} />
        </Link>
      )}
    </span>
  );
}

/** What became of a finding that is no longer open, with the reason or the plan. */
function State({ entry }: { entry: TraceFinding }) {
  const { state, plan, finding } = entry;
  if (state === "open") return null;
  const Icon = STATE_ICONS[state];
  const planned = state === "planned" || state === "done";
  return (
    <span className="findings-state" data-state={state}>
      <Icon aria-hidden="true" />
      <span>{stateWord(state)}</span>
      {planned && plan !== null && (
        <span className="findings-state__reason">
          <Untrusted text={`in ${plan}`} />
        </span>
      )}
      {!planned && finding.status.detail !== null && finding.status.detail !== "" && (
        <span className="findings-state__reason">
          <Untrusted text={finding.status.detail} />
        </span>
      )}
    </span>
  );
}

function Body(props: { entry: TraceFinding; feature: string; nameId: string }) {
  const { entry, feature, nameId } = props;
  const { finding } = entry;
  const source = sourceLine(finding.source, feature);
  return (
    <div className="findings-row__body">
      <p className="findings-row__text">
        <Untrusted text={finding.text} />
      </p>
      {finding.note !== null && (
        <p className="findings-row__note">
          Claude's note: <Untrusted text={finding.note} />
        </p>
      )}
      <p className="findings-row__meta">
        <span id={nameId} className="findings-row__id">
          <Untrusted text={finding.id} />
        </span>
        <span className="findings-row__importance">
          <ImportanceGlyph importance={finding.importance} />
          {IMPORTANCE_WORDS[finding.importance]}
        </span>
        <State entry={entry} />
        <Where entry={entry} feature={feature} />
        {source !== null && (
          <span>
            <Untrusted text={source} />
          </span>
        )}
      </p>
    </div>
  );
}

/** Memoized: a ledger holds hundreds of rows, and a tick redraws only its own. */
export const FindingRow = memo(function FindingRow(props: {
  ctx: FindingsContext;
  entry: TraceFinding;
  checked: boolean;
  onTick: Selection["set"];
  send: Send;
}) {
  const { ctx, entry, checked, onTick, send } = props;
  const { id } = entry.finding;
  const { triage, reason, reasonId } = ctx.gate;
  const nameId = useId();
  return (
    <li id={`finding-${id}`} className="findings-row">
      {triage && (
        <label className="findings-pick">
          <input
            type="checkbox"
            aria-label={`Select ${id}`}
            aria-describedby={reason === null ? undefined : reasonId}
            disabled={reason !== null}
            checked={checked}
            onChange={(event) => onTick(id, event.currentTarget.checked)}
          />
        </label>
      )}
      <Body entry={entry} feature={ctx.feature} nameId={nameId} />
      {triage && <RowActions ctx={ctx} entry={entry} send={send} nameId={nameId} />}
    </li>
  );
});
