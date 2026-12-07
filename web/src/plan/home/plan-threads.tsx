import type { StandalonePlanView } from "@/plan/api/schema";
import { STATE_TONE, type PlanState, type ThreadGroup } from "@/plan/home/standalone-order";

import "./plan-threads.css";

/**
 * A group longer than this stops drawing here and ends in "+N" for the rest. 120 marks are two
 * rows of the section at a phone's width; revisit if a tally that long stops being readable.
 */
export const THREAD_CAP = 120;

/** Whether `path` has a thread in any group (a plan past the cap has none). */
export function hasThread(groups: readonly ThreadGroup[], path: string): boolean {
  return groups.some((group) => group.plans.slice(0, THREAD_CAP).some((p) => p.path === path));
}

/** A written plan with a pressure-test record: its thread is solid, an untested one hollow. */
export function isTested(plan: StandalonePlanView): boolean {
  return plan.pressure_date !== null;
}

/** The plans a group draws: those inside the cap, a written group's pressure-tested ones first. */
function drawn(state: PlanState, plans: readonly StandalonePlanView[]): StandalonePlanView[] {
  const shown = plans.slice(0, THREAD_CAP);
  if (state !== "written") return shown;
  return [...shown.filter(isTested), ...shown.filter((plan) => !isTested(plan))];
}

/**
 * One group's threads: one mark per plan, every mark the same size and pitch in every group, so a
 * group's length is its count (`.threads` in plan-threads.css). The tone class colours the marks;
 * the glyph and the word under the group name the state. A written plan not yet pressure-tested is
 * a hollow mark (`data-untested`), and the tested ones lead the group. `hot` is the plan path of a
 * hovered or focused table row: its thread stays at full strength. Pure presentation: hidden from
 * assistive technology, no stop.
 */
export function GroupThreads({
  state,
  plans,
  hot,
}: {
  state: PlanState;
  plans: readonly StandalonePlanView[];
  hot: string | null;
}) {
  const more = plans.length - THREAD_CAP;
  return (
    <span className="threads" aria-hidden="true">
      {drawn(state, plans).map((plan) => (
        <span
          key={plan.path}
          className={["thread", STATE_TONE[state]].filter(Boolean).join(" ")}
          data-untested={(state === "written" && !isTested(plan)) || undefined}
          data-slug={plan.slug}
          data-hot={plan.path === hot || undefined}
        />
      ))}
      {more > 0 && <span className="threads__more">+{more}</span>}
    </span>
  );
}
