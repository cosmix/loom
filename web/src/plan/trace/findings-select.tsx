import { useStore } from "jotai/react";
import { useId } from "react";

import { Untrusted } from "@/plan/chat/visible-controls";
import { discussFindings, PLAN_A_FIX_TEXT, scopeLabel } from "@/plan/findings-chat/discuss";
import { DisabledReason } from "@/plan/ui/disabled-reason";

import { overLimit, scopeGate, type MoveTarget } from "./findings-actions";
import { droppableIds } from "./findings-blocks";
import { sendMove, useLedgerWrite, type FindingsContext, type Send } from "./findings-context";
import { focused } from "./findings-focus";
import { ActionMenu, MoveItems } from "./findings-menu";
import type { Selection } from "./findings-selection";

import "./findings-select.css";

// The bar at the foot of the list while anything is ticked: Discuss in chat, Plan a fix, Drop and
// Move to group over the ticked findings, whichever blocks they sit in.

interface BarProps {
  ctx: FindingsContext;
  selection: Selection;
  send: Send;
  /** The element that says why the bar's actions are blocked. */
  reasonId: string;
}

function ChatButtons({ ctx, selection, reasonId }: BarProps) {
  const store = useStore();
  const { ids } = selection;
  const scope = { feature: ctx.feature, ids, group: null, label: scopeLabel(ids, null) };
  const shared = {
    size: "sm",
    ...scopeGate(ids.length, ctx.gate.reason, reasonId, reasonId),
  } as const;
  return (
    <>
      <DisabledReason {...shared} onClick={() => discussFindings(store, scope)}>
        Discuss in chat
      </DisabledReason>
      <DisabledReason
        {...shared}
        look="quiet"
        onClick={() => discussFindings(store, scope, { prefill: PLAN_A_FIX_TEXT })}
      >
        Plan a fix
      </DisabledReason>
    </>
  );
}

function MoveButton({ ctx, selection, send, reasonId }: BarProps) {
  const { ids, tooMany } = selection;
  const done = selection.clear;
  const move = async (to: MoveTarget) => {
    const { hash } = ctx.ledger;
    if (hash === null) return;
    if (await sendMove(ctx, send, { ids, hash, to })) done();
  };
  return (
    <ActionMenu
      face="Move to group"
      blocked={tooMany || ctx.gate.writeReason !== null}
      describedBy={reasonId}
    >
      {(handOff) => (
        <MoveItems
          ids={ids}
          groups={ctx.trace.finding_groups}
          onPick={(group) => void move({ group })}
          onNew={() => ctx.ask({ kind: "new-group", ids, send, done, from: handOff() })}
        />
      )}
    </ActionMenu>
  );
}

function Bar(props: BarProps & { failure: string | null }) {
  const { ctx, selection, send, reasonId, failure } = props;
  const { ids } = selection;
  const over = overLimit(ids.length);
  // Closed rows can be ticked beside open ones; a drop must not overwrite what closed them.
  const droppable = droppableIds(ctx.trace, ids);
  const drop = () =>
    ctx.ask({ kind: "drop", ids: droppable, send, done: selection.clear, from: focused() });
  const clear = () => {
    const settle = ctx.follow(ids);
    selection.clear();
    settle("Selection cleared");
  };
  // Over the limit the bar says so itself; any other block is the page's, drawn under its head.
  const described = over === null ? ctx.gate.reasonId : reasonId;
  const shared = { ...props, reasonId: described };
  return (
    <div className="maps-actions findings-bar" role="region" aria-label="Selected findings">
      <span className="findings-bar__count">{ids.length} selected</span>
      <ChatButtons {...shared} />
      {droppable.length > 0 && (
        <DisabledReason
          look="quiet"
          size="sm"
          {...scopeGate(droppable.length, ctx.gate.writeReason, ctx.gate.reasonId, reasonId)}
          onClick={drop}
        >
          Drop
        </DisabledReason>
      )}
      <MoveButton {...shared} />
      <DisabledReason look="quiet" size="sm" reason={null} onClick={clear}>
        Clear
      </DisabledReason>
      {over !== null && (
        <span id={reasonId} className="plan-fine findings-bar__line">
          {over}
        </span>
      )}
      <div role="status" className="findings-failure findings-bar__line">
        {failure !== null && <Untrusted text={failure} />}
      </div>
    </div>
  );
}

export function SelectionBar({ ctx, selection }: { ctx: FindingsContext; selection: Selection }) {
  const { failure, send, reset } = useLedgerWrite(ctx.feature);
  const reasonId = useId();
  const count = selection.ids.length;
  // The bar stays mounted: a failure belongs to the selection it was about, and goes with it.
  if (count === 0 && failure !== null) reset();
  return (
    <>
      {/* Mounted before the first tick, so "1 selected" is announced: a live region that appears
          with its text is not. The bar's own count is plain text, so it is not read twice. */}
      <span className="sr-only" aria-live="polite">
        {count > 0 ? `${count} selected` : ""}
      </span>
      {count > 0 && (
        <Bar ctx={ctx} selection={selection} send={send} reasonId={reasonId} failure={failure} />
      )}
    </>
  );
}
