import { useEffect, useMemo, useState, type ReactNode, type Ref } from "react";

import type { StandalonePlanView } from "@/plan/api/schema";
import { GroupThreads, hasThread, isTested } from "@/plan/home/plan-threads";
import {
  activeStates,
  STATE_TONE,
  stateCounts,
  threadGroups,
  toggleState,
  type PlanState,
  type ThreadGroup,
} from "@/plan/home/standalone-order";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { OTHER_GLYPHS, PLAN_STATE_WORD_GLYPHS } from "@/plan/ui/glyphs";

import "./state-filter.css";

/**
 * One state's column: its threads on the baseline rule, and under the rule the glyph, the count and
 * the state word. The text is set twice in one grid cell, the second copy hidden and at the pressed
 * weight, so pressing a group never moves its neighbours. A written group with pressure-tested
 * plans adds their count after the flask, the solid threads' key.
 */
function GroupBody({ group, hot }: { group: ThreadGroup; hot: string | null }) {
  const { state, plans } = group;
  const Glyph = PLAN_STATE_WORD_GLYPHS[state];
  const Flask = OTHER_GLYPHS.pressureTested;
  const tested = state === "written" ? plans.filter(isTested).length : 0;
  return (
    <>
      <GroupThreads state={state} plans={plans} hot={hot} />
      <span className="state-group__label">
        <Glyph aria-hidden="true" className={STATE_TONE[state]} />
        <span className="state-group__text" data-text={`${plans.length} ${state}`}>
          <span>
            <span className="state-group__count">{plans.length}</span> {state}
          </span>
        </span>
        {tested > 0 && (
          <span className="state-group__tested">
            <Flask aria-hidden="true" className="tone-completed" />
            <span>
              <span className="state-group__count">{tested}</span>{" "}
              <span className="sr-only">pressure-</span>tested
            </span>
          </span>
        )}
      </span>
    </>
  );
}

/** One state's column: a toggle with two states or more, else a plain column. */
function StateColumn({
  group,
  toggles,
  picked,
  hot,
  onToggle,
}: {
  group: ThreadGroup;
  toggles: boolean;
  picked: ReadonlySet<PlanState>;
  hot: string | null;
  onToggle: (state: PlanState) => void;
}) {
  if (!toggles) {
    return (
      <div className="state-group" data-state={group.state}>
        <GroupBody group={group} hot={hot} />
      </div>
    );
  }
  return (
    <button
      type="button"
      className="state-group"
      data-state={group.state}
      data-dimmed={(picked.size > 0 && !picked.has(group.state)) || undefined}
      aria-pressed={picked.has(group.state)}
      onClick={() => onToggle(group.state)}
    >
      <GroupBody group={group} hot={hot} />
    </button>
  );
}

interface StateInstrumentProps {
  plans: readonly StandalonePlanView[];
  hot: string | null;
  picked: ReadonlySet<PlanState>;
  onToggle: (state: PlanState) => void;
  onAll: () => void;
  ref?: Ref<HTMLDivElement>;
  children?: ReactNode;
}

/**
 * The state strip, its legend and the state filter as one instrument: a column per state the list
 * holds, in running-first order, each plan a thread on the column's rule with the glyph, count and
 * state word under it. With two states or more each column is a toggle (aria-pressed): toggles
 * combine, none pressed shows every plan, and "Show all" clears them. Fewer than two states draws
 * plain columns. While a table row is hovered or focused (`hot`, its plan path) its thread keeps
 * full strength and the rest dim. `children` (the search field) stand at the row's end.
 */
export function StateInstrument(props: StateInstrumentProps) {
  const { plans, hot, picked, onToggle, onAll, ref, children } = props;
  const groups = useMemo(() => threadGroups(plans), [plans]);
  if (groups.length === 0) return null;
  const toggles = groups.length >= 2;
  // A hot plan with no thread (past the cap) dims nothing.
  const linked = hot !== null && hasThread(groups, hot);
  const columns = groups.map((group) => (
    <StateColumn
      key={group.state}
      group={group}
      toggles={toggles}
      picked={picked}
      hot={hot}
      onToggle={onToggle}
    />
  ));
  return (
    <div ref={ref} className="state-ruler" data-linked={linked || undefined}>
      {toggles ? (
        <div role="group" aria-label="Filter by state" className="state-ruler__groups">
          {columns}
          {picked.size > 0 && (
            <DisabledReason reason={null} onClick={onAll}>
              Show all
            </DisabledReason>
          )}
        </div>
      ) : (
        <div className="state-ruler__groups">{columns}</div>
      )}
      {children}
    </div>
  );
}

/** The field that narrows the table by title or slug; it ends the instrument's row. */
export function PlanSearch({
  query,
  onQuery,
}: {
  query: string;
  onQuery: (query: string) => void;
}) {
  return (
    <input
      type="search"
      className="shelf-filter"
      aria-label="Filter plans"
      placeholder="Filter by title or slug"
      value={query}
      onChange={(event) => onQuery(event.target.value)}
    />
  );
}

const EVERY_STATE: ReadonlySet<PlanState> = new Set();

/**
 * Where focus goes when a press that clears the filter unmounts its own button ("Show all", or
 * "Show all states" in the table): the search field when asked for and drawn, else the first state
 * toggle of the instrument `ruler`.
 */
export function focusStateFilter(ruler: HTMLElement | null, search: boolean) {
  const field = search ? ruler?.querySelector<HTMLElement>(".shelf-filter") : null;
  (field ?? ruler?.querySelector<HTMLElement>("button.state-group"))?.focus();
}

/**
 * The state filter's state: the counts of the whole list, the states in force (none, meaning
 * every state, while the list holds fewer than two), and the toggles. A pressed state the list
 * stops holding is dropped from the presses, so it does not come back pressed when the list holds
 * it again. A selected plan the filter hides is unselected, when a toggle hides it or when the
 * list changes under the filter, so the selection bar never acts on a row the reader cannot see.
 */
export function useStateFilter(
  plans: readonly StandalonePlanView[],
  selected: ReadonlySet<string>,
  onSelect: (paths: string[], on: boolean) => void,
) {
  const [picked, setPicked] = useState<ReadonlySet<PlanState>>(EVERY_STATE);
  const counts = useMemo(() => stateCounts(plans), [plans]);
  const states = useMemo(
    () => (counts.length < 2 ? EVERY_STATE : activeStates(picked, counts)),
    [picked, counts],
  );
  // Adjusting state while rendering: React re-renders at once, before anything is drawn.
  if (states.size !== picked.size) setPicked(states);
  const hidden = plans
    .filter((plan) => states.size > 0 && !states.has(plan.state) && selected.has(plan.path))
    .map((plan) => plan.path)
    .join("\n");
  useEffect(() => {
    if (hidden !== "") onSelect(hidden.split("\n"), false);
  }, [hidden, onSelect]);
  return {
    states,
    toggle: (state: PlanState) => setPicked(toggleState(states, state)),
    all: () => setPicked(EVERY_STATE),
  };
}
