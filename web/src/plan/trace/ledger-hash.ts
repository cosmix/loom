import { useMemo } from "react";

import type { TraceView } from "@/plan/api/schema-trace";

// The findings ledger's save hash is the one the trace carries: the server reads it with the
// findings it sends, so a hash and the findings on screen always belong together. The status
// routes refuse a hash that no longer matches the file (409), which is how a ledger edited since
// the trace was read is caught. A hash fetched apart from the trace could be newer than the trace
// on screen and defeat that guard.

export interface LedgerHash {
  /** The ledger's hash as the trace on screen read it; null when the trace holds none. */
  hash: string | null;
  /** Why no change can be sent; null while the trace holds the hash. */
  problem: string | null;
}

const UNREAD = "The ledger could not be read";

/** The ledger hash that goes with `trace`. The Findings page draws only when findings exist. */
export function useLedgerHash(trace: TraceView): LedgerHash {
  const hash = trace.ledger_hash;
  return useMemo(() => ({ hash, problem: hash === null ? UNREAD : null }), [hash]);
}
