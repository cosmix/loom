import { useEffect, useState } from "react";

import { apiGet, type ApiResult } from "@/plan/api/client";
import { settledVersionSchema, type SettledVersion } from "@/plan/api/schema-trace";
import { visibleControls } from "@/plan/chat/visible-controls";
import { docRel } from "@/plan/files/address";
import { featureOfDocPath } from "@/plan/feature/source-href";
import { fetchComparison, type ComparisonView } from "@/plan/history/api";

import { docOfPath } from "./model";
import { useSettleCommits } from "./settle-commits";
import { useTrace } from "./state";

/**
 * What asking for the settled version came to: not yet, something to compare, or why not. A
 * hosted document keeps versions of its own, so it is answered with the comparison itself; any
 * other asks which git commit holds the settled line.
 */
export type Lookup =
  | { kind: "asking" }
  | { kind: "commit"; commit: string }
  | { kind: "comparison"; view: ComparisonView }
  | { kind: "uncommitted" }
  | { kind: "failed"; message: string };

export type Found = Extract<Lookup, { kind: "commit" | "comparison" }>;

export function isFound(lookup: Lookup): lookup is Found {
  return lookup.kind === "commit" || lookup.kind === "comparison";
}

/** Why a settle that was never committed has nothing to compare: in full beside the settle
 *  control, where settling again is at hand, and short inside a sentence. */
const NEVER_COMMITTED = {
  button:
    "The settled version was never committed, so there is nothing to compare. Settle again to record it.",
  inline: "Nothing to compare: the settled version was never committed.",
} as const;

/** Why the settled version cannot be compared, or null while it can be, is being asked for or failed. */
export function lookupReason(lookup: Lookup, look: "button" | "inline"): string | null {
  return lookup.kind === "uncommitted" ? NEVER_COMMITTED[look] : null;
}

/**
 * What a failed lookup says and how to ask again: `control` names what the reader selects (a
 * choice or the button), whose press runs the lookup again. Null for any other answer.
 */
export function failedLine(lookup: Lookup, control: string): string | null {
  if (lookup.kind !== "failed") return null;
  return `The settled version did not load: ${visibleControls(lookup.message)}. Select ${control} to try again.`;
}

function lookupOf(result: ApiResult<SettledVersion>): Lookup {
  if (!result.ok) return { kind: "failed", message: result.message };
  const { commit } = result.value;
  return commit === null ? { kind: "uncommitted" } : { kind: "commit", commit };
}

/** The server's answer when a hosted document has no settled version to compare with. */
const NO_SETTLED_VERSION = "No settled version.";

function comparisonLookupOf(result: ApiResult<ComparisonView>): Lookup {
  if (result.ok) return { kind: "comparison", view: result.value };
  if (result.status === 404 && result.message === NO_SETTLED_VERSION) {
    return { kind: "uncommitted" };
  }
  return { kind: "failed", message: result.message };
}

function askSettled(path: string, versions: boolean): Promise<Lookup> {
  if (versions) {
    return fetchComparison(path, { from: "settled", to: "current" }).then(comparisonLookupOf);
  }
  const query = `/api/settled-version?path=${encodeURIComponent(docRel(path))}`;
  return apiGet(query, settledVersionSchema).then(lookupOf);
}

/**
 * What `settled`'s Settled line compares with (a git commit, or for a hosted document the
 * comparison from its settle version), asked on mount and again when the trace shows the
 * document's settle state or text change (a settle or an edit can move it), when a settle commit
 * of the document ends (`settle_commit`: the commit runs after the settle answers), and on
 * `retry`. Only the latest request's answer shows: one overtaken by a later request is dropped
 * whenever it arrives, and an answer for another path or the other mode never shows. A null `settled` asks nothing
 * and has no lookup.
 */
export function useSettledVersion(
  settled: string | null,
  versions: boolean,
): { lookup: Lookup | null; retry: () => void } {
  const path = settled ?? "";
  const { trace } = useTrace(featureOfDocPath(path) ?? "");
  const doc = trace ? docOfPath(trace, path) : undefined;
  const stamp = doc ? `${doc.settle} ${doc.current.body}` : "";
  const [attempt, setAttempt] = useState(0);
  const [commits, setCommits] = useState(0);
  const [answer, setAnswer] = useState<{ path: string; versions: boolean; lookup: Lookup } | null>(
    null,
  );
  useSettleCommits(path, () => setCommits((count) => count + 1));
  useEffect(() => {
    if (settled === null) return;
    let ignore = false;
    void askSettled(settled, versions).then((lookup) => {
      if (!ignore) setAnswer({ path: settled, versions, lookup });
    });
    return () => {
      ignore = true;
    };
  }, [settled, versions, stamp, attempt, commits]);
  const retry = () => {
    setAnswer(null);
    setAttempt((count) => count + 1);
  };
  if (settled === null) return { lookup: null, retry };
  const held = answer?.path === settled && answer.versions === versions;
  return { lookup: held ? answer.lookup : { kind: "asking" }, retry };
}
