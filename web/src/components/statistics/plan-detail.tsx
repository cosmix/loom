import { useEffect, useState } from "react";

import type { PlanStats } from "@/api/schema";
import { StatisticsError, type StatisticsClient } from "@/api/statistics";
import { ModelsTable } from "@/components/plan-overview/models-table";
import { PlanTimeline } from "@/components/plan-overview/plan-timeline";
import { PlanKpis, TokenMix } from "@/components/plan-overview/plan-totals";
import { UNLABELLED } from "@/lib/statistics/view";

import "@/components/plan-overview/plan-overview.css";
import "@/components/plan-overview/plan-overview-data.css";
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

function DetailHead({
  id,
  record,
  onClose,
}: {
  id: string;
  record: PlanStats | null;
  onClose: () => void;
}) {
  return (
    <div className="st-lower-head">
      <div>
        {record && (
          <>
            <span className="eyebrow">
              {record.project ?? UNLABELLED} · {FINISHED.format(new Date(record.ended_at))} · whole
              plan
            </span>
            <h3 className="st-detail-name">{record.plan_name}</h3>
          </>
        )}
        <span className="st-mono">{id}</span>
      </div>
      <button type="button" className="st-btn" onClick={onClose}>
        Close
      </button>
    </div>
  );
}

export function PlanDetail({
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
    <section id="st-plan-detail" className="st-detail" aria-label="Plan breakdown">
      <DetailHead id={id} record={record} onClose={onClose} />
      {load.status === "loading" && (
        <p className="st-sub" role="status">
          Loading the plan record…
        </p>
      )}
      {load.status === "error" && (
        <div className="st-detail-error" role="alert">
          <p>{failureText(load.error)}</p>
          <button type="button" className="st-btn" onClick={retry}>
            Retry
          </button>
        </div>
      )}
      {record && (
        // The overview's sheets query the `plan-overview` container and read its phase colours.
        <div className="plan-overview st-detail-body">
          <PlanKpis record={record} />
          <TokenMix record={record} />
          <PlanTimeline record={record} />
          <ModelsTable record={record} />
        </div>
      )}
    </section>
  );
}
