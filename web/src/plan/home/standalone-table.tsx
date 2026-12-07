import { ArrowDown, ArrowUp, ChevronsUpDown } from "lucide-react";
import { useId, useMemo, useState, type ReactNode } from "react";

import type { StandalonePlanView } from "@/plan/api/schema";
import { Untrusted } from "@/plan/chat/visible-controls";
import { PlanRow } from "@/plan/home/standalone-row";
import {
  DEFAULT_SORT,
  firstDirection,
  shownPlans,
  type PlanState,
  type Sort,
  type SortKey,
} from "@/plan/home/standalone-order";
import { DisabledReason } from "@/plan/ui/disabled-reason";

import "./standalone-table.css";

/** The search field appears from this many plans; below it the whole list reads at a glance. */
export const FILTER_FROM = 10;

function SortHeader({
  label,
  column,
  sort,
  onSort,
}: {
  label: string;
  column: SortKey;
  sort: Sort;
  onSort: (sort: Sort) => void;
}) {
  const direction = sort.key === column ? sort.direction : undefined;
  const Icon =
    direction === "ascending" ? ArrowUp : direction === "descending" ? ArrowDown : ChevronsUpDown;
  const next =
    direction === undefined
      ? firstDirection(column)
      : direction === "ascending"
        ? "descending"
        : "ascending";
  return (
    <th role="columnheader" scope="col" aria-sort={direction} className={`shelf-table__${column}`}>
      <button
        type="button"
        className="shelf-table__sort"
        data-sorted={direction !== undefined || undefined}
        onClick={() => onSort({ key: column, direction: next })}
      >
        {label}
        <Icon aria-hidden="true" />
      </button>
    </th>
  );
}

function SelectAll({
  plans,
  selected,
  onChange,
}: {
  plans: StandalonePlanView[];
  selected: ReadonlySet<string>;
  onChange: (paths: string[], on: boolean) => void;
}) {
  const count = plans.filter((plan) => selected.has(plan.path)).length;
  const all = plans.length > 0 && count === plans.length;
  return (
    <input
      type="checkbox"
      aria-label="Select all shown plans"
      checked={all}
      disabled={plans.length === 0}
      ref={(input) => {
        if (input) input.indeterminate = count > 0 && !all;
      }}
      onChange={() =>
        onChange(
          plans.map((plan) => plan.path),
          !all,
        )
      }
    />
  );
}

interface StandaloneTableProps {
  plans: StandalonePlanView[];
  selected: ReadonlySet<string>;
  /** The text filter in force ("" shows every plan); the shelf's search field owns it. */
  query: string;
  /** The states in force (empty means every state); the shelf's state instrument owns them. */
  states: ReadonlySet<PlanState>;
  /** The way back from a text filter that matches no plan of the states in force. */
  onShowAll: () => void;
  onToggle: (path: string) => void;
  onSelect: (paths: string[], on: boolean) => void;
  /** What selecting does, in the foot slot while nothing is selected. */
  hint?: ReactNode;
  /** The selection bar, in the foot slot; the host passes it while plans are selected. */
  actions: ReactNode;
  /** The plan path while a row is hovered or holds focus, else null: the thread strip's link. */
  onHot?: (path: string | null) => void;
}

/**
 * Every standalone plan, uncapped: a select box, the state (glyph and word), the plan (the title
 * as the link covering the row, the flask, the file name after it) and when the plan file last
 * changed. Headers sort, newest first until the reader picks another order. The shelf's state
 * instrument and search field choose the rows (`states`, `query`); selection survives the text
 * filter, and a plan the state filter hides is unselected (`useStateFilter`). The header box acts
 * on the plans shown. The foot holds the selection hint, or the selection bar while plans are
 * selected.
 */
export function StandaloneTable({
  plans,
  selected,
  query,
  states,
  onShowAll,
  onToggle,
  onSelect,
  hint,
  actions,
  onHot,
}: StandaloneTableProps) {
  const [sort, setSort] = useState<Sort>(DEFAULT_SORT);
  const shown = useMemo(() => shownPlans(plans, query, sort, states), [plans, query, sort, states]);
  const picking = selected.size > 0;
  return (
    <div className="shelf-table-wrap">
      <PlanTable
        shown={shown}
        selected={selected}
        query={query}
        sort={sort}
        onSort={setSort}
        onSelect={onSelect}
        onToggle={onToggle}
        onHot={onHot}
        onShowAll={states.size > 0 ? onShowAll : undefined}
      />
      {/* One slot, so the hint and the bar take the same room and the rows never jump. */}
      {(hint || actions) && (
        <div className="shelf-foot" data-picking={picking || undefined}>
          {picking ? actions : hint}
        </div>
      )}
    </div>
  );
}

/** What an empty table says: the query matched no plan, and with a state filter in force, the way back. */
function NoMatchRow({ query, onShowAll }: { query: string; onShowAll?: () => void }) {
  return (
    <tr role="row">
      <td role="cell" colSpan={4} className="plan-empty shelf-table__none">
        <div className="shelf-table__none-line">
          <span>
            No plan matches “<Untrusted text={query.trim()} />
            ”.
          </span>
          {onShowAll && (
            <DisabledReason reason={null} look="quiet" size="sm" onClick={onShowAll}>
              Show all states
            </DisabledReason>
          )}
        </div>
      </td>
    </tr>
  );
}

interface PlanTableProps {
  shown: StandalonePlanView[];
  selected: ReadonlySet<string>;
  query: string;
  sort: Sort;
  onSort: (sort: Sort) => void;
  onSelect: (paths: string[], on: boolean) => void;
  onToggle: (path: string) => void;
  onHot?: (path: string | null) => void;
  /** Set while a state filter is in force: the no-match row then offers the way back. */
  onShowAll?: () => void;
}

/** The table itself: the sortable header and a row per shown plan. */
function PlanTable(props: PlanTableProps) {
  const { shown, selected, query, sort, onSort, onSelect, onToggle, onHot, onShowAll } = props;
  const selectLabel = useId();
  // One clock per mount: every row's relative date is measured from the same moment.
  const [now] = useState(() => Date.now());
  return (
    <>
      <span id={selectLabel} hidden>
        Select
      </span>
      {/* The rows are grids, which WebKit reads as dropping the table parts' semantics; the
          explicit roles keep them. */}
      <table role="table" className="shelf-table" data-sort={sort.key}>
        <TableHead
          shown={shown}
          selected={selected}
          onSelect={onSelect}
          sort={sort}
          onSort={onSort}
        />
        <tbody role="rowgroup">
          {shown.map((plan) => (
            <PlanRow
              key={plan.path}
              plan={plan}
              checked={selected.has(plan.path)}
              selectLabel={selectLabel}
              now={now}
              onToggle={onToggle}
              onHot={onHot}
            />
          ))}
          {shown.length === 0 && <NoMatchRow query={query} onShowAll={onShowAll} />}
        </tbody>
      </table>
    </>
  );
}

function TableHead({
  shown,
  selected,
  onSelect,
  sort,
  onSort,
}: {
  shown: StandalonePlanView[];
  selected: ReadonlySet<string>;
  onSelect: (paths: string[], on: boolean) => void;
  sort: Sort;
  onSort: (sort: Sort) => void;
}) {
  return (
    <thead role="rowgroup">
      <tr role="row">
        <th role="columnheader" scope="col" className="shelf-table__select">
          <SelectAll plans={shown} selected={selected} onChange={onSelect} />
        </th>
        <SortHeader label="State" column="state" sort={sort} onSort={onSort} />
        <SortHeader label="Plan" column="title" sort={sort} onSort={onSort} />
        <SortHeader label="Modified" column="modified" sort={sort} onSort={onSort} />
      </tr>
    </thead>
  );
}
