import { plural, spanText } from "@/lib/statistics/labels";
import type { StatsView } from "@/lib/statistics/view";

/// Under the controls and above the totals: which period the totals' changes are measured
/// against, or why none are shown while the comparison is on and a period before exists.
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
  // State "all" says nothing here: the disabled compare toggle already gives its reason.
  return null;
}
