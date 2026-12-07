import { useState } from "react";

import type { StatisticsClient } from "@/api/statistics";
import { formatSpan } from "@/components/plan-overview/plan-math";
import type { SortKey, StatsParams } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

import { UNIT_HEADS, formatShare, measureText } from "./format";
import { PHASES } from "./phases";
import { PlanDetail } from "./plan-detail";
import "./statistics-lower.css";

type PlanRow = StatsView["plans"][number];

const FIRST_ROWS = 10;

/// What each sortable column orders by. A `null` figure sorts last in either direction.
const SORT_VALUE: Record<SortKey, (row: PlanRow) => number | string | null> = {
  finished: (row) => row.finishedAt.getTime(),
  name: (row) => row.name,
  project: (row) => row.project,
  share: (row) => row.share,
  hours: (row) => row.activeHours,
  agent: (row) => row.agentSecs,
  parallel: (row) => row.parallel,
  value: (row) => row.value,
  cacheHit: (row) => row.cacheHit,
};

function sortRows(rows: readonly PlanRow[], params: StatsParams): PlanRow[] {
  const read = SORT_VALUE[params.sort];
  const sign = params.dir === "asc" ? 1 : -1;
  return [...rows].sort((a, b) => {
    const left = read(a);
    const right = read(b);
    if (left === null || right === null) return Number(left === null) - Number(right === null);
    if (typeof left === "string") return sign * left.localeCompare(String(right));
    return sign * (left - Number(right));
  });
}

const buttonId = (planId: string) => `st-plan-${planId}`;

function columns(measure: string): { key: SortKey; label: string; numeric: boolean }[] {
  return [
    { key: "finished", label: "Last active", numeric: false },
    { key: "name", label: "Plan", numeric: false },
    { key: "project", label: "Project", numeric: false },
    { key: "share", label: "In selection", numeric: true },
    { key: "hours", label: "Active hours", numeric: true },
    { key: "agent", label: "Agent time", numeric: true },
    { key: "parallel", label: "Parallel", numeric: true },
    { key: "value", label: measure, numeric: true },
    { key: "cacheHit", label: "Cache hit", numeric: true },
  ];
}

function HeaderRow({
  measure,
  params,
  onParams,
}: {
  measure: string;
  params: StatsParams;
  onParams: (next: StatsParams) => void;
}) {
  const pick = (key: SortKey) => {
    const flipped = params.dir === "desc" ? "asc" : "desc";
    onParams({ ...params, sort: key, dir: params.sort === key ? flipped : "desc" });
  };
  return (
    <tr>
      {columns(measure).map(({ key, label, numeric }) => {
        const active = params.sort === key;
        const direction = params.dir === "asc" ? "ascending" : "descending";
        return (
          <th
            key={key}
            scope="col"
            className={numeric ? "st-num" : undefined}
            aria-sort={active ? direction : "none"}
          >
            <button
              type="button"
              className={active ? "st-sort st-sort-on" : "st-sort"}
              onClick={() => pick(key)}
            >
              {label}
              {active && <span aria-hidden="true">{params.dir === "asc" ? " ↑" : " ↓"}</span>}
            </button>
          </th>
        );
      })}
      <th scope="col">Phases</th>
    </tr>
  );
}

function PhaseBar({ row }: { row: PlanRow }) {
  const spent = PHASES.filter((phase) => row.phaseSecs[phase.key] > 0);
  const text = spent
    .map((phase) => `${phase.label.toLowerCase()} ${formatSpan(row.phaseSecs[phase.key])}`)
    .join(", ");
  return (
    <div
      className="st-hbar st-hbar-thin"
      role="img"
      aria-label={`Phases of ${row.name} in the selection: ${text || "no time"}`}
      title={text}
    >
      {spent.map((phase) => (
        <span
          key={phase.key}
          style={{ flexGrow: row.phaseSecs[phase.key], background: phase.color }}
        />
      ))}
    </div>
  );
}

/// The cells that count the selection only.
function FigureCells({ row, view }: { row: PlanRow; view: StatsView }) {
  return (
    <>
      <td className="st-num" data-label="In selection">
        {formatShare(row.share)}
      </td>
      <td className="st-num" data-label="Active hours">
        {row.activeHours}
      </td>
      <td className="st-num" data-label="Agent time">
        {formatSpan(row.agentSecs)}
      </td>
      <td className="st-num" data-label="Parallel">
        {row.parallel.toFixed(1)}×
      </td>
      <td className="st-num st-strong" data-label={UNIT_HEADS[view.unit]}>
        {measureText(view)(row.value)}
      </td>
      <td className="st-num" data-label="Cache hit">
        {formatShare(row.cacheHit)}
      </td>
    </>
  );
}

function BodyRow({
  row,
  view,
  open,
  onToggle,
}: {
  row: PlanRow;
  view: StatsView;
  open: boolean;
  onToggle: () => void;
}) {
  const year =
    row.finishedAt.getFullYear() === view.window.to.getFullYear() ? undefined : "numeric";
  return (
    <tr>
      <td className="st-sub" data-label="Last active">
        {row.finishedAt.toLocaleDateString(undefined, { day: "numeric", month: "short", year })}
      </td>
      <td data-span="">
        <button
          type="button"
          id={buttonId(row.id)}
          className="st-plan-name"
          aria-expanded={open}
          aria-controls={open ? "st-plan-detail" : undefined}
          onClick={onToggle}
        >
          {row.name}
        </button>
      </td>
      <td className="st-sub" data-label="Project">
        {row.project}
      </td>
      <FigureCells row={row} view={view} />
      <td className="st-phase-cell" data-label="Phases" data-span="">
        <PhaseBar row={row} />
      </td>
    </tr>
  );
}

function PhaseLegend() {
  return (
    <ul className="st-legend" aria-label="Phase colours">
      {PHASES.map((phase) => (
        <li key={phase.key}>
          <i className="st-swatch" style={{ background: phase.color }} aria-hidden="true" />
          {phase.label}
        </li>
      ))}
    </ul>
  );
}

function SortedTable({
  rows,
  view,
  params,
  onParams,
  onToggle,
}: {
  rows: readonly PlanRow[];
  view: StatsView;
  params: StatsParams;
  onParams: (next: StatsParams) => void;
  onToggle: (id: string) => void;
}) {
  return (
    <div className="ledger st-scroll st-plans">
      <table className="st-table" aria-labelledby="st-plans-title">
        <thead>
          <HeaderRow measure={UNIT_HEADS[view.unit]} params={params} onParams={onParams} />
        </thead>
        <tbody>
          {rows.map((row) => (
            <BodyRow
              key={row.id}
              row={row}
              view={view}
              open={params.plan === row.id}
              onToggle={() => onToggle(row.id)}
            />
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function PlansTable({
  view,
  params,
  onParams,
  client,
}: {
  view: StatsView;
  params: StatsParams;
  onParams: (next: StatsParams) => void;
  client: StatisticsClient;
}) {
  const [all, setAll] = useState(false);
  const sorted = sortRows(view.plans, params);
  const shown = all ? sorted : sorted.slice(0, FIRST_ROWS);
  const toggle = (id: string) => onParams({ ...params, plan: params.plan === id ? null : id });
  const close = () => {
    // The Close button goes away with the breakdown, so focus returns to the plan that opened it.
    if (params.plan !== null) document.getElementById(buttonId(params.plan))?.focus();
    onParams({ ...params, plan: null });
  };
  return (
    <section className="st-card" aria-labelledby="st-plans-title">
      <h3 id="st-plans-title" className="st-title">
        Plans
      </h3>
      <p className="st-sub">
        Showing {shown.length} of {sorted.length} plans with activity in the selection. Figures
        count the selected hours only. Select a plan name for its breakdown.
      </p>
      <SortedTable rows={shown} view={view} params={params} onParams={onParams} onToggle={toggle} />
      <PhaseLegend />
      {shown.length < sorted.length && (
        <button type="button" className="st-btn st-show-all" onClick={() => setAll(true)}>
          Show all {sorted.length} plans
        </button>
      )}
      {params.plan !== null && (
        <PlanDetail key={params.plan} id={params.plan} client={client} onClose={close} />
      )}
    </section>
  );
}
