import { formatSpan } from "@/components/plan-overview/plan-math";
import { modelTotals } from "@/lib/statistics/breakdown";
import { hourName, plural, WEEKDAY_NAMES } from "@/lib/statistics/labels";
import type { StatsView } from "@/lib/statistics/view";

type Finding = StatsView["findings"][number];
type Inputs = Pick<StatsView, "window" | "kpis" | "models" | "unitLabel" | "heat" | "phaseTotals">;

/// "down 4.2 points on the 30 days before.", against the previous period.
function change(current: number, previous: number, days: number): string {
  const points = (current - previous) * 100;
  const before = `the ${plural(days, "day")} before.`;
  if (Math.abs(points) < 0.05) return `level with ${before}`;
  return `${points > 0 ? "up" : "down"} ${Math.abs(points).toFixed(1)} points on ${before}`;
}

function friction({ kpis, window, phaseTotals }: Inputs): Finding | null {
  const { current, previous } = kpis.friction;
  if (current <= 0) return null;
  return {
    tag: "Friction",
    lead: `${(current * 100).toFixed(1)}% of agent time went to adjudication and retry,`,
    rest:
      previous === null
        ? `${formatSpan(phaseTotals.adjudication + phaseTotals.retry)} in total.`
        : change(current, previous, window.days),
  };
}

function spend({ models, unitLabel }: Inputs): Finding | null {
  const top = modelTotals(models)[0];
  if (!top || top.share <= 0) return null;
  return {
    tag: "Spend",
    lead: `${top.model} carries ${Math.round(top.share * 100)}%`,
    rest: `of ${unitLabel.toLowerCase()} in this selection.`,
  };
}

function rhythm({ heat, kpis }: Inputs): Finding | null {
  if (!heat.peak || kpis.activeHours === 0) return null;
  const { day, hour } = heat.peak;
  const across = plural(kpis.activeHours, "active hour");
  return {
    tag: "Rhythm",
    lead: `Busiest hour is ${WEEKDAY_NAMES[day]} ${hourName(hour)},`,
    rest: `and agents ran ${kpis.parallel.toFixed(1)} wide across ${across}.`,
  };
}

/// At most three sentences, each from figures the view holds; one whose inputs are
/// zero is left out.
export function findingsOf(view: Inputs): Finding[] {
  return [friction(view), spend(view), rhythm(view)].filter((found) => found !== null);
}
