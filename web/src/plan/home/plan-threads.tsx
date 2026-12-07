import type { StandalonePlanView } from "@/plan/api/schema";
import { STATE_TONE, type PlanState, type ThreadGroup } from "@/plan/home/standalone-order";

import "./plan-threads.css";

/** A group longer than this stops drawing here; the count under the group is the figure. */
export const THREAD_CAP = 30;

/** Open work (running, written) is a tall thread, closed work (done, retired) a short one. */
const OPEN: Record<PlanState, boolean> = {
  running: true,
  written: true,
  done: false,
  retired: false,
};
/** A plan that has run (running, done) is a solid thread, one that has not a hollow one. */
const RAN: Record<PlanState, boolean> = {
  running: true,
  written: false,
  done: true,
  retired: false,
};

/** Whether `path` has a thread in any group (a plan past the cap has none). */
export function hasThread(groups: readonly ThreadGroup[], path: string): boolean {
  return groups.some((group) => group.plans.slice(0, THREAD_CAP).some((p) => p.path === path));
}

/**
 * One group's threads, one vertical mark per plan, standing on the group's baseline rule
 * (`.threads` in plan-threads.css). Height and fill carry the state without hue (open or closed,
 * run or not run); the tone class repeats it in colour. `hot` is the plan path of a hovered or
 * focused table row: its thread stays at full strength. Pure presentation: hidden from assistive
 * technology, no stop.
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
  return (
    <span className="threads" aria-hidden="true">
      {plans.slice(0, THREAD_CAP).map((plan) => (
        <span
          key={plan.path}
          className={["thread", STATE_TONE[state]].filter(Boolean).join(" ")}
          data-open={OPEN[state] || undefined}
          data-ran={RAN[state] || undefined}
          data-slug={plan.slug}
          data-hot={plan.path === hot || undefined}
        />
      ))}
    </span>
  );
}
