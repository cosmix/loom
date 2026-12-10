import { useEffect, useState } from "react";

import type { PlanStats } from "@/api/schema";
import { StatisticsError, type StatisticsClient } from "@/api/statistics";
import { countsText, stageCounts } from "@/components/plan-overview/plan-math";
import {
  OVERVIEW_FRAME,
  PlanOverviewSections,
} from "@/components/plan-overview/plan-overview-sections";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { UNLABELLED } from "@/lib/statistics/view";

import "./statistics.css";
import "./statistics-lower.css";

type Load =
  | { status: "loading" }
  | { status: "ready"; record: PlanStats }
  | { status: "error"; error: unknown };

const FINISHED = new Intl.DateTimeFormat(undefined, {
  day: "numeric",
  month: "short",
  year: "numeric",
});

/// The id of a plan's name button in the Plans table, where focus returns.
export const planButtonId = (planId: string) => `st-plan-${planId}`;

/// The record of `id`. The caller keys the component by id, so a new id starts from loading.
function usePlanRecord(id: string, client: StatisticsClient) {
  const [load, setLoad] = useState<Load>({ status: "loading" });
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    const controller = new AbortController();
    const settle = (next: Load) => {
      if (!controller.signal.aborted) setLoad(next);
    };
    client.plan(id, controller.signal).then(
      (record) => settle({ status: "ready", record }),
      (error: unknown) => settle({ status: "error", error }),
    );
    return () => controller.abort();
  }, [id, client, attempt]);
  const retry = () => {
    setLoad({ status: "loading" });
    setAttempt((count) => count + 1);
  };
  return { load, retry };
}

function failureText(error: unknown): string {
  if (error instanceof StatisticsError && error.status === 404) {
    return "This plan is no longer in the archive";
  }
  const detail = error instanceof Error ? error.message : String(error);
  return `The plan record could not be read: ${detail}`;
}

function DialogHead({
  id,
  record,
  onClose,
}: {
  id: string;
  record: PlanStats | null;
  onClose: () => void;
}) {
  return (
    <header className="po-head">
      <div className="po-head-main">
        {record && (
          <div className="eyebrow">
            {record.project ?? UNLABELLED} · {FINISHED.format(new Date(record.ended_at))} · whole
            plan
          </div>
        )}
        <DialogTitle className="po-title">{record?.plan_name ?? "Plan statistics"}</DialogTitle>
        <span className="st-mono">{id}</span>
      </div>
      <div className="st-dialog-actions">
        {record && (
          <span
            className="po-pill"
            data-tone={stageCounts(record).completed === 0 ? "dimmed" : undefined}
          >
            {countsText(record)}
          </span>
        )}
        <button type="button" className="st-btn" onClick={onClose}>
          Close
        </button>
      </div>
    </header>
  );
}

function Pending({
  load,
  onRetry,
}: {
  load: Exclude<Load, { status: "ready" }>;
  onRetry: () => void;
}) {
  return (
    <div className="po-body">
      {load.status === "loading" ? (
        <p className="st-sub" role="status">
          Loading the plan record…
        </p>
      ) : (
        <div className="st-dialog-error" role="alert">
          <p>{failureText(load.error)}</p>
          <button type="button" className="st-btn" onClick={onRetry}>
            Retry
          </button>
        </div>
      )}
    </div>
  );
}

/// Radix calls this on every unmount, Back included. The element it would restore itself is the
/// body after a click on a row cell. A plan whose row is not shown sends focus to the heading.
function returnFocus(event: Event, id: string) {
  event.preventDefault();
  const target =
    document.getElementById(planButtonId(id)) ?? document.getElementById("st-plans-title");
  target?.focus();
}

/// One archived plan's statistics, framed like the end-of-plan overview and closable. Modal like
/// the dashboard's other closable dialogs: Radix traps focus and an outside click closes it.
export function PlanDialog({
  id,
  client,
  onClose,
}: {
  id: string;
  client: StatisticsClient;
  onClose: () => void;
}) {
  const { load, retry } = usePlanRecord(id, client);
  const record = load.status === "ready" ? load.record : null;
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent
        showCloseButton={false}
        aria-describedby={undefined}
        className={OVERVIEW_FRAME}
        onCloseAutoFocus={(event) => returnFocus(event, id)}
      >
        <DialogHead id={id} record={record} onClose={onClose} />
        {load.status === "ready" ? (
          <PlanOverviewSections record={load.record} />
        ) : (
          <Pending load={load} onRetry={retry} />
        )}
      </DialogContent>
    </Dialog>
  );
}
