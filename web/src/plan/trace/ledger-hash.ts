import { useCallback, useEffect, useMemo, useState } from "react";

import type { TraceView } from "@/plan/api/schema-trace";
import { fetchDoc } from "@/plan/files/api";

import { ledgerPath } from "./findings-actions";

// The findings ledger's save hash as the page last read it. The status route refuses a hash that
// no longer matches the file (409). It is read when a trace loads, never when a button is pressed.
// While a later trace's hash is being read the earlier one stands: an old hash can only be refused,
// so it never overwrites a change the reader has not seen.

interface LedgerRead {
  /** The ledger document's hash; null while it is being read or when it could not be read. */
  hash: string | null;
  /** Why the ledger could not be read; null while reading and once read. */
  problem: string | null;
}

export interface LedgerHash extends LedgerRead {
  /** Reads the ledger again: after a change of ours, or after a failed read. */
  refresh: () => Promise<void>;
}

const READING: LedgerRead = { hash: null, problem: null };

/** The words that block a change until the page holds the ledger's hash; null when it does. */
export function ledgerBlock(ledger: LedgerRead): string | null {
  if (ledger.hash !== null) return null;
  return ledger.problem ?? "Reading the ledger";
}

async function read(feature: string): Promise<LedgerRead> {
  const result = await fetchDoc(ledgerPath(feature));
  return result.ok
    ? { hash: result.value.hash, problem: null }
    : { hash: null, problem: result.message };
}

/** The ledger hash that goes with `trace`. Each new trace object restarts the read. */
export function useLedgerHash(feature: string, trace: TraceView): LedgerHash {
  const [value, setValue] = useState(READING);
  const hasFindings = trace.findings.length > 0;
  useEffect(() => {
    // Without findings there is nothing to change, and a missing ledger would log a 404 each visit.
    if (!hasFindings) return;
    let current = true;
    void read(feature).then((next) => {
      if (current) setValue(next);
    });
    return () => {
      current = false;
    };
  }, [feature, trace, hasFindings]);
  const refresh = useCallback(async () => setValue(await read(feature)), [feature]);
  return useMemo(() => ({ ...value, refresh }), [value, refresh]);
}
