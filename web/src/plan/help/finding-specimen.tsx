import { useState, type JSX } from "react";

import type { NodeRef, TraceFinding, TraceView } from "@/plan/api/schema-trace";
import { Board } from "@/plan/trace/findings-cards";
import { boardLanes } from "@/plan/trace/findings-model";
import { ignoreAction, samplePath } from "@/plan/help/sample";

// The Findings board as the page draws it (`trace/findings-cards.tsx`), from a ledger written here:
// a help scene never requests live data. One finding sits in each lane: an unverified one, an open
// one that waits for the reader, an addressed one with what it changed, a dismissed one.

const FEATURE = "atlas";

/** The three headings the cards are about, under the docs root in force when the scene mounts. */
function specimenNodes(): { stops: NodeRef; owners: NodeRef; names: NodeRef } {
  return {
    stops: { path: samplePath("specs/stops.md"), anchor: "stops" },
    owners: { path: samplePath("specs/routes.md"), anchor: "ownership" },
    names: { path: samplePath("specs/routes.md"), anchor: "flag-names" },
  };
}

// Only what a card reads: the headings that name where it is about.
function specimenTrace({ stops, owners, names }: ReturnType<typeof specimenNodes>): TraceView {
  return {
    documents: [],
    headings: [
      { path: stops.path, anchor: "stops", title: "Stops", covered_by: [], findings: [] },
      { path: owners.path, anchor: "ownership", title: "Ownership", covered_by: [], findings: [] },
      { path: names.path, anchor: "flag-names", title: "Flag names", covered_by: [], findings: [] },
    ],
    entries: [],
    findings: [],
    gaps: [],
    frontier: [],
    problems: [],
  };
}

function entry(
  id: string,
  title: string,
  about: NodeRef,
  parts: Pick<TraceFinding, "check" | "changed"> & Pick<TraceFinding["finding"], "status">,
): TraceFinding {
  return {
    finding: {
      id,
      title,
      about: [`${about.path}#${about.anchor}`],
      evidence: null,
      severity: "high",
      source: null,
      status: parts.status,
      text: "",
    },
    about: [about],
    check: parts.check,
    changed: parts.changed,
  };
}

const VERIFIED = { kind: "verified", duplicate_of: null } as const;

function specimenFindings({
  stops,
  owners,
  names,
}: ReturnType<typeof specimenNodes>): TraceFinding[] {
  return [
    entry("F-5", "Flag names differ between the spec and the plan", names, {
      check: { kind: "unverified", duplicate_of: null },
      changed: [],
      status: { kind: "open", detail: null },
    }),
    entry("F-3", "Stops have no time window", stops, {
      check: VERIFIED,
      changed: [],
      status: { kind: "open", detail: null },
    }),
    entry("F-4", "Routes never say who owns a stop", owners, {
      check: VERIFIED,
      changed: [owners],
      status: { kind: "addressed", detail: null },
    }),
    entry("F-2", "Rename the flag", names, {
      check: VERIFIED,
      changed: [],
      status: { kind: "dismissed", detail: "code-level note" },
    }),
  ];
}

function specimen() {
  const nodes = specimenNodes();
  return { trace: specimenTrace(nodes), lanes: boardLanes(specimenFindings(nodes), false) };
}

export function FindingSpecimen(): JSX.Element {
  const [{ trace, lanes }] = useState(specimen);
  return (
    <div data-loom-plan inert>
      <Board
        trace={trace}
        feature={FEATURE}
        ledger={{ hash: "sample", problem: null }}
        addressing={false}
        lanes={lanes}
        onOpen={ignoreAction}
        actions={{}}
      />
    </div>
  );
}
