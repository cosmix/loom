import { PHASE_LABEL } from "@/components/plan-overview/timeline-layout";
import type { Phase } from "@/lib/statistics/view";

const phase = (key: Phase, color: string) => ({ key, label: PHASE_LABEL[key], color });

/// The phases in the order the page draws them.
export const PHASES: readonly { key: Phase; label: string; color: string }[] = [
  phase("executing", "var(--tone-executing)"),
  phase("contract", "var(--tone-contract)"),
  phase("adjudication", "var(--tone-warning)"),
  phase("retry", "var(--tone-blocked)"),
  phase("waiting", "var(--tone-dimmed)"),
];
