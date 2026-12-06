import { useEffect, useState } from "react";

import { BULK_MAX } from "./findings-actions";
import type { Lane, LaneKey } from "./findings-model";

// Which cards of the board are ticked. Only the lanes that wait on the reader can be dismissed, so
// only they offer a checkbox. The ticked ids are kept as a set and read through the lanes drawn
// now, so a finding that left its lane (dismissed, verified, gone from a reloaded ledger) is no
// longer counted, and `ids` always runs in board order. A tick for a finding that left is also
// dropped, so one that comes back later is not ticked.

/** The lanes whose cards can be ticked. */
export const SELECTABLE_LANES: readonly LaneKey[] = ["verify", "decide"];

export interface Selection {
  /** The ticked findings that are still in a selectable lane, in board order. */
  ids: string[];
  /** Whether more are ticked than one request takes. */
  tooMany: boolean;
  has: (id: string) => boolean;
  /** Ticks or unticks every finding in `ids`. */
  set: (ids: readonly string[], on: boolean) => void;
  clear: () => void;
}

export function useSelection(lanes: readonly Lane[]): Selection {
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set());
  const drawn = lanes
    .filter(({ key }) => SELECTABLE_LANES.includes(key))
    .flatMap(({ entries }) => entries.map(({ finding }) => finding.id));
  const ids = drawn.filter((id) => ticked.has(id));
  const drawnKey = drawn.join("\n");
  useEffect(() => {
    const present = new Set(drawnKey.split("\n"));
    setTicked((held) => {
      const kept = [...held].filter((id) => present.has(id));
      return kept.length === held.size ? held : new Set(kept);
    });
  }, [drawnKey]);
  return {
    ids,
    tooMany: ids.length > BULK_MAX,
    has: (id) => ticked.has(id),
    set: (changed, on) =>
      setTicked((held) => {
        const next = new Set(held);
        for (const id of changed) {
          if (on) next.add(id);
          else next.delete(id);
        }
        return next;
      }),
    clear: () => setTicked(new Set()),
  };
}
