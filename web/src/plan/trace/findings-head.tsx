import { useStore } from "jotai/react";
import { useId } from "react";

import { Untrusted } from "@/plan/chat/visible-controls";
import { discussFindings, scopeLabel } from "@/plan/findings-chat/discuss";
import { DisabledReason } from "@/plan/ui/disabled-reason";

import { overLimit, scopeGate } from "./findings-actions";
import {
  importantIds,
  ledgerLine,
  tileCounts,
  TILES,
  type Block,
  type Tile,
} from "./findings-blocks";
import type { FindingsContext } from "./findings-context";
import { loadTrace } from "./state";

// Under the standfirst: what the ledger holds, the page's one primary while an important group is
// open, and the four count tiles that filter the list (Coverage's tiles).

/** The primary over the important findings, and Retry while the trace holds no ledger hash. */
function HeadActions({ ctx }: { ctx: FindingsContext }) {
  const store = useStore();
  const overId = useId();
  const { trace, feature, gate, ledger } = ctx;
  const ids = importantIds(trace);
  const scope = { feature, ids, group: null, label: scopeLabel(ids, null) };
  const over = overLimit(ids.length);
  if (!gate.triage || (ids.length === 0 && ledger.problem === null)) return null;
  return (
    <div className="maps-actions">
      {ids.length > 0 && (
        <DisabledReason
          look="primary"
          size="sm"
          {...scopeGate(ids.length, gate.reason, gate.reasonId, overId)}
          onClick={() => discussFindings(store, scope)}
        >
          Discuss in chat
        </DisabledReason>
      )}
      {ledger.problem !== null && (
        <DisabledReason
          look="quiet"
          size="sm"
          reason={null}
          onClick={() => void loadTrace(store, feature)}
        >
          Retry
        </DisabledReason>
      )}
      {over !== null && (
        <span id={overId} className="plan-fine">
          {over}
        </span>
      )}
    </div>
  );
}

/** The ledger in one muted line; why actions are blocked follows on it. */
export function Summary({ ctx, blocks }: { ctx: FindingsContext; blocks: readonly Block[] }) {
  const { trace, gate } = ctx;
  return (
    <div className="findings-top">
      <p className="plan-fine findings-top__line">
        <span>{ledgerLine(trace, blocks)}</span>
        {gate.triage && gate.writeReason !== null && (
          <span id={gate.reasonId}>
            <Untrusted text={gate.writeReason} />
          </span>
        )}
      </p>
      <HeadActions ctx={ctx} />
    </div>
  );
}

export function Tiles(props: {
  ctx: FindingsContext;
  filter: Tile;
  onChange: (filter: Tile) => void;
}) {
  const counts = tileCounts(props.ctx.trace);
  // The visible count and word are the name ("3 Open").
  return (
    <div className="coverage-tiles" role="group" aria-label="Show findings">
      {TILES.map(({ id, label }) => (
        <button
          key={id}
          type="button"
          className="coverage-tile"
          data-tile={id}
          aria-pressed={props.filter === id}
          onClick={() => props.onChange(id)}
        >
          <span className="coverage-tile__count">{counts[id]}</span>{" "}
          <span className="coverage-tile__label">{label}</span>
        </button>
      ))}
    </div>
  );
}
