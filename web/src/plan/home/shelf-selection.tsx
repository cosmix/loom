import { useAtomValue } from "jotai";
import { FolderInput } from "lucide-react";
import { useState } from "react";

import { standaloneAtom } from "@/plan/state/atoms";
import { DisabledReason } from "@/plan/ui/disabled-reason";

/** What selecting does, in the table's foot slot while nothing is selected. */
export const SELECTION_HINT = (
  <p className="shelf-foot__hint">Select plans to move them into a feature together.</p>
);

/**
 * The bar docked under the rows while plans are selected: "<n> selected", Move to a feature… and
 * Clear. It sticks to the foot of the view, so the action stays in reach while the list scrolls.
 */
export function SelectionBar({
  count,
  reason,
  onMove,
  onClear,
}: {
  count: number;
  reason: string | null;
  onMove: () => void;
  onClear: () => void;
}) {
  return (
    <div role="group" aria-label="Selected plans" className="shelf-bar">
      <span className="shelf-bar__count">{`${count} selected`}</span>
      <DisabledReason reason={reason} onClick={onMove}>
        <FolderInput aria-hidden="true" />
        Move to a feature…
      </DisabledReason>
      <DisabledReason reason={null} look="quiet" onClick={onClear}>
        Clear
      </DisabledReason>
    </div>
  );
}

/** The selected paths that still name a listed plan, in the list's order. */
export function useSelection() {
  const plans = useAtomValue(standaloneAtom);
  const [picked, setPicked] = useState<ReadonlySet<string>>(() => new Set());
  const selected = new Set(plans.filter((plan) => picked.has(plan.path)).map((plan) => plan.path));
  const toggle = (path: string) =>
    setPicked((current) => {
      const next = new Set(current);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  const select = (paths: string[], on: boolean) =>
    setPicked((current) => {
      const next = new Set(current);
      for (const path of paths) {
        if (on) next.add(path);
        else next.delete(path);
      }
      return next;
    });
  return { plans, selected, toggle, select, clear: () => setPicked(new Set()) };
}
