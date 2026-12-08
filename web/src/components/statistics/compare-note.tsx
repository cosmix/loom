import { plural, spanText } from "@/lib/statistics/labels";
import type { StatsView } from "@/lib/statistics/view";

/// Under the controls and above the totals: which period the totals' changes are measured
/// against, or why none are shown while the comparison is on.
export function CompareNote({ view }: { view: StatsView }) {
  const { state, before } = view.comparison;
  const days = plural(view.window.days, "day");
  if (state === "ready" && before) {
    return (
      <p className="st-compare st-sub">
        Changes compare with the {days} before, {spanText(before)}.
      </p>
    );
  }
  if (state === "empty") {
    return (
      <p className="st-compare" role="status">
        No activity in the {days} before, so there is nothing to compare.
      </p>
    );
  }
  if (state === "all") {
    return (
      <p className="st-compare" role="status">
        All dates start at the first activity, so there is no period before to compare with.
      </p>
    );
  }
  return null;
}
