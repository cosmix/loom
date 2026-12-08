import { useCallback, useEffect, useState } from "react";

import { overLimit } from "./findings-actions";

// Which rows are ticked, across blocks. The ticked ids are read through the rows drawn now, in
// ledger order, so a finding that left the view (dropped, moved to another tile) is never acted on
// unseen. A tick for a row that left is dropped, so one that comes back later is not ticked.

export interface Selection {
  /** The ticked findings that are still drawn, in ledger order. */
  ids: string[];
  /** Whether more are ticked than one request takes. */
  tooMany: boolean;
  has: (id: string) => boolean;
  /** `set` and `clear` keep their identity, so a memoized row is not redrawn by another's tick. */
  set: (id: string, on: boolean) => void;
  clear: () => void;
}

/** `drawn` is the ids of the rows on screen, in ledger order. */
export function useSelection(drawn: readonly string[]): Selection {
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set());
  const ids = drawn.filter((id) => ticked.has(id));
  const drawnKey = drawn.join("\n");
  useEffect(() => {
    const present = new Set(drawnKey.split("\n"));
    setTicked((held) => {
      const kept = [...held].filter((id) => present.has(id));
      return kept.length === held.size ? held : new Set(kept);
    });
  }, [drawnKey]);
  const set = useCallback((id: string, on: boolean) => {
    setTicked((held) => {
      const next = new Set(held);
      if (on) next.add(id);
      else next.delete(id);
      return next;
    });
  }, []);
  const clear = useCallback(() => setTicked(new Set()), []);
  return { ids, tooMany: overLimit(ids.length) !== null, has: (id) => ticked.has(id), set, clear };
}
