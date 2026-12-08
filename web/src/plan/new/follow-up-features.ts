import type { CandidateView, ChecklistView } from "@/plan/api/schema";
import { allPlansDone, livePlans } from "@/plan/feature/run-scope";
import { plural } from "@/plan/ui/plural";

/** The offer id of Plan follow-ups: what a follow-up start sends as its offer. */
export const PLAN_FOLLOW_UPS_ID = "plan-follow-ups";

export interface FollowUpFeature {
  name: string;
  /** Every plan is done (`isBuilt`). */
  built: boolean;
  /** Live plan rows in state done. */
  done: number;
  /** Live plan rows. */
  total: number;
  status: string;
  /** What waits in its findings ledger: the important open groups and ungrouped findings. */
  candidates: CandidateView[];
}

/**
 * Every plan is done: the server says the feature is ready and all done, and every live plan row
 * is done (a row still written or running is not built, and a feature with no live plan is not).
 */
function isBuilt(checklist: ChecklistView): boolean {
  return checklist.current.kind === "ready_all_done" && allPlansDone(checklist);
}

/** "done · 13 plans", "in progress · 4 of 6 plans", or "no plans yet". */
export function featureStatus(built: boolean, done: number, total: number): string {
  if (total === 0) return "no plans yet";
  return built
    ? `done · ${plural(total, "plan")}`
    : `in progress · ${done} of ${plural(total, "plan")}`;
}

/**
 * The line a candidate puts in the follow-up field: its ledger id, its title and what it is, so
 * the session finds the entries in the ledger.
 */
export function followUpSeed(candidate: CandidateView): string {
  const title = candidate.title.split("\n", 1)[0];
  const what =
    candidate.kind === "group" ? plural(candidate.count, "open finding") : "open finding";
  return `${candidate.id}: ${title} (${what} in the findings ledger)`;
}

function followUpFeature(checklist: ChecklistView): FollowUpFeature {
  const live = livePlans(checklist);
  const done = live.filter((row) => row.state === "done").length;
  const built = isBuilt(checklist);
  return {
    name: checklist.feature,
    built,
    done,
    total: live.length,
    status: featureStatus(built, done, live.length),
    candidates: checklist.candidates ?? [],
  };
}

/** The features a follow-up can be for: every feature with a metaplan, done or not, in order. */
export function followUpFeatures(checklists: ChecklistView[]): FollowUpFeature[] {
  return checklists.filter((checklist) => checklist.metaplans.length > 0).map(followUpFeature);
}
