import { useAtomValue, useStore } from "jotai/react";
import { useCallback, useMemo, useState } from "react";

import type { ApiResult } from "@/plan/api/client";
import type { SaveResult } from "@/plan/api/schema-files";
import type { FindingGroup, TraceView } from "@/plan/api/schema-trace";
import { scopeLabel } from "@/plan/findings-chat/discuss";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { useOfferGate } from "@/plan/offers/offer-button";
import type { Store } from "@/state/store";

import { failureOf, moveFindings, type MoveTarget } from "./findings-actions";
import type { Follow } from "./findings-focus";
import type { LedgerHash } from "./ledger-hash";
import { loadTrace } from "./state";

// What the Findings page hands its blocks, rows and bar: who may act and why not, how a change is
// sent, and the questions that open a dialog.

export interface Gate {
  /** Whether the reader may act on findings at all; false draws no control. */
  triage: boolean;
  /** Why nothing can run (read-only server, someone else authoring); blocks the chat actions too. */
  reason: string | null;
  /** `reason`, else why a ledger change cannot be sent: the trace holds no ledger hash. */
  writeReason: string | null;
  /** The element that draws `writeReason`, which every blocked button is described by. */
  reasonId: string;
}

/** Depends on the ledger and the reader's role only, never on checklist offers or plans. */
export function useGate(feature: string, ledger: LedgerHash, reasonId: string): Gate {
  const roleForFeature = useAtomValue(roleForFeatureAtom);
  const { reason } = useOfferGate(undefined);
  const triage = canEditRole(roleForFeature(feature));
  const writeReason = reason ?? ledger.problem;
  return useMemo(
    () => ({ triage, reason, writeReason, reasonId }),
    [triage, reason, writeReason, reasonId],
  );
}

/** Posts one change; resolves true once the ledger accepted it. */
export type Send = (post: () => Promise<ApiResult<SaveResult>>) => Promise<boolean>;

const STILL_SAVING = "Still saving the last change. Try again in a moment.";

/** The stores with a change under way: every block and the bar share one ledger, so one at a time. */
const saving = new WeakSet<Store>();

/**
 * The changes one block or the bar sends. Saved or refused, the trace is read again before the next
 * one, which would otherwise be refused for the change just made: the new ledger hash comes with it.
 */
export function useLedgerWrite(feature: string): {
  failure: string | null;
  send: Send;
  reset: () => void;
} {
  const store = useStore();
  const [failure, setFailure] = useState<string | null>(null);
  const reset = useCallback(() => setFailure(null), []);
  // Stable, because every row of a block holds it.
  const send = useCallback<Send>(
    async (post) => {
      if (saving.has(store)) {
        setFailure(STILL_SAVING);
        return false;
      }
      saving.add(store);
      try {
        const failed = failureOf(await post());
        setFailure(failed);
        await loadTrace(store, feature);
        return failed === null;
      } finally {
        saving.delete(store);
      }
    },
    [store, feature],
  );
  return { failure, send, reset };
}

/** What opens a dialog; `from` takes focus back when it closes. */
export type Ask = { send: Send; from: HTMLElement | null } & (
  | { kind: "drop" | "new-group"; ids: readonly string[]; done?: () => void }
  | { kind: "rename"; group: FindingGroup }
);

/** An ask as its dialog holds it: with the ledger hash it sends, the one held when it opened. */
export type OpenAsk = Ask & { hash: string | null };

export interface FindingsContext {
  trace: TraceView;
  feature: string;
  /** The ledger hash the trace carries; a change is sent only with it. */
  ledger: LedgerHash;
  gate: Gate;
  /** Opens a dialog, which keeps the ledger hash of this moment. */
  ask: (ask: Ask) => void;
  follow: Follow;
}

/** Moves `ids`, then says where they went and keeps focus with them. */
export async function sendMove(
  ctx: FindingsContext,
  send: Send,
  move: { ids: readonly string[]; hash: string; to: MoveTarget },
): Promise<boolean> {
  const { ids, hash, to } = move;
  const named = ctx.trace.finding_groups.find((group) => group.id === to.group)?.title;
  const title = "title" in to ? to.title : (named ?? to.group);
  const settle = ctx.follow(ids);
  if (!(await send(() => moveFindings(ctx.feature, ids, hash, to)))) return false;
  settle(`Moved ${scopeLabel(ids, null)} to ${title}`);
  return true;
}
