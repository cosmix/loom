import { useEffect, useState } from "react";

import { useMediaQuery } from "@/lib/use-media-query";

/**
 * How far the app bar's cluster has folded (DESIGN.md, Header). Words give way to glyphs with
 * tooltips in this order, and below `WIDE_QUERY` everything but the place, the activity and the
 * chat moves into the More menu:
 *
 * 1. Settings and Help
 * 2. Roles and the account's name
 * 3. Inbox and the activity
 */
export type Fold = 0 | 1 | 2 | 3;

/** Below this the bar keeps the place, the activity, More and Chat; the rest is in the menu. */
export const WIDE_QUERY = "(min-width: 1024px)";

/**
 * The viewport widths under which each fold starts while nobody stands in the cluster's people
 * slot. Each is the width the fullest cluster of the fold before it needs: a long account name, a
 * busy activity word and every count showing, with the place's name cut to its floor. A solo
 * planner has neither Roles nor an account, so it stops at the first fold. Revisit when a control
 * joins or leaves the cluster.
 */
const FOLD_BELOW = {
  solo: [1124, 0, 0],
  hosted: [1408, 1304, 1104],
} as const;

/**
 * Under this a hosted planner's people stand on their own row under the bar. A fixed width, never
 * a measured one: the row holds a longer stack than the cluster, so its width says nothing about
 * what the cluster would need.
 */
const PEOPLE_ROW_BELOW = 1280;

/** People widths count in steps, so a face joining or leaving rarely moves a query. */
const WIDTH_STEP = 32;

const below = (width: number) => `(max-width: ${width - 0.02}px)`;

/**
 * `people` is the width of the hosted people stack in the cluster (`usePeopleWidth`): each fold
 * starts that much sooner. Every query is a `max-width`, so a window that answers none of them
 * draws every word.
 */
export function useHeaderFold(hosted: boolean, people: number): Fold {
  const [first, second, third] = FOLD_BELOW[hosted ? "hosted" : "solo"];
  const one = useMediaQuery(below(first + people));
  const two = useMediaQuery(below(second + people));
  const three = useMediaQuery(below(third + people));
  if (three) return 3;
  if (two) return 2;
  return one ? 1 : 0;
}

/**
 * The width the people slot draws at, rounded up to a step, and 0 without a slot. The stack's own
 * width answers to the viewport and to who is here, never to the fold, so the two cannot chase
 * each other.
 */
export function usePeopleWidth(slot: HTMLElement | null): number {
  const [width, setWidth] = useState(0);
  useEffect(() => {
    if (!slot) return;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setWidth(Math.ceil(entry.contentRect.width / WIDTH_STEP) * WIDTH_STEP);
    });
    observer.observe(slot);
    return () => observer.disconnect();
  }, [slot]);
  return slot ? width : 0;
}

/** Whether a hosted planner's people leave the cluster for the row under the bar. */
export function usePeopleRow(narrow: boolean): boolean {
  const tight = useMediaQuery(below(PEOPLE_ROW_BELOW));
  return narrow || tight;
}
