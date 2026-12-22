import type { PlanStats } from "@/api/schema";
import { compactTokens } from "@/lib/tokens";

import {
  allTokens,
  countsText,
  formatSpan,
  freshText,
  hitText,
  planConcurrency,
} from "./plan-math";

/// The one-line summary the Copy summary button puts on the clipboard.
export function summaryText(record: PlanStats): string {
  const agents = planConcurrency(record);
  return [
    `${record.plan_name}: ${countsText(record)}`,
    `${formatSpan(record.wall_secs)} wall`,
    `${formatSpan(record.execution_secs)} execution`,
    ...(agents
      ? [`peak of ${agents.peak} concurrent ${agents.peak === 1 ? "agent" : "agents"}`]
      : []),
    ...(agents?.meanWhileWorking != null
      ? [`${agents.meanWhileWorking.toFixed(1)} agents on average while active`]
      : []),
    `${freshText(record)} fresh tokens`,
    `${hitText(record)} cache hit`,
    `${compactTokens(allTokens(record))} tokens total`,
  ].join(", ");
}
