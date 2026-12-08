import { useAtomValue } from "jotai/react";
import { useCallback, useEffect, useEffectEvent, useId, useMemo, useState } from "react";
import { useLocation } from "react-router";

import type { TraceView } from "@/plan/api/schema-trace";
import { Untrusted } from "@/plan/chat/visible-controls";
import { useFeature } from "@/plan/feature/use-feature";
import { hashAnchor } from "@/plan/files/address";
import { serverInfoAtom } from "@/plan/state/atoms";
import { LoadState } from "@/plan/ui/load-state";

import { FindingBlock } from "./findings-block";
import { blocksOf, tileOf, viewOf, type BlockView, type Tile } from "./findings-blocks";
import { useGate, type Ask, type FindingsContext, type OpenAsk } from "./findings-context";
import { FindingsDialogs } from "./findings-dialogs";
import { useFollowFocus } from "./findings-focus";
import { Summary, Tiles } from "./findings-head";
import { openCount } from "./findings-model";
import { SelectionBar } from "./findings-select";
import { useSelection, type Selection } from "./findings-selection";
import { SortLine, SortNow } from "./findings-sort";
import { useLedgerHash } from "./ledger-hash";
import { MapPage } from "./map-page";
import { useTrace } from "./state";
import { TraceGate } from "./trace-gate";

import "./maps.css";
import "./findings-page.css";

// `/f/<feature>/findings`: what the runs left undone, as groups on hairlines. The four tiles filter
// by what became of a finding. A group, a ticked selection or one finding takes the same actions:
// Discuss in chat and Plan a fix (which preload the chat and send nothing), Drop, and moving
// findings between groups. Every action depends on the ledger and the reader's role only. The look
// is `findings-page.css`.

const LEDE =
  "What the runs left undone, sorted by Claude. Discuss a group, plan a fix, or drop it.";
const LEDE_QUIET = "Nothing waits for you.";

/**
 * The chosen tile: Open on arrival, Planned when nothing is open. A `#finding-<id>` address
 * chooses the tile that holds the entry and scrolls to its row.
 */
function useTileFilter(trace: TraceView): [Tile, (tile: Tile) => void] {
  const { hash } = useLocation();
  const [filter, setFilter] = useState<Tile>(() => (openCount(trace) > 0 ? "open" : "planned"));
  const [reveal, setReveal] = useState<string | null>(null);
  // The address is the trigger: a refreshed trace must not move the reader back to it.
  const follow = useEffectEvent((address: string) => {
    const anchor = hashAnchor(address);
    const entry = trace.findings.find(({ finding }) => `finding-${finding.id}` === anchor);
    if (entry === undefined) return;
    setFilter(tileOf(entry));
    setReveal(anchor);
  });
  useEffect(() => follow(hash), [hash]);
  useEffect(() => {
    if (reveal === null) return;
    document.getElementById(reveal)?.scrollIntoView?.();
    setReveal(null);
  }, [reveal]);
  return [filter, setFilter];
}

/** The open dialog, which keeps the ledger hash of the moment it opened. */
function useAsk(hash: string | null) {
  const [ask, setAsk] = useState<OpenAsk | null>(null);
  const open = useCallback((next: Ask) => setAsk({ ...next, hash }), [hash]);
  return { ask, open, close: () => setAsk(null) };
}

/** The ids of every row on screen, in ledger order. */
function drawnIds(trace: TraceView, views: readonly BlockView[]): string[] {
  const drawn = new Set(
    views.flatMap(({ rows, claude }) => [...rows, ...claude].map(({ finding }) => finding.id)),
  );
  return trace.findings.map(({ finding }) => finding.id).filter((id) => drawn.has(id));
}

/** The blocks on screen; the one that holds what is not sorted yet has Sort now in its head. */
function Blocks(props: {
  ctx: FindingsContext;
  views: readonly BlockView[];
  selection: Selection;
  sortLineId: string;
}) {
  const { ctx, views, selection, sortLineId } = props;
  return views.map((view) => (
    <FindingBlock
      key={view.block.key}
      ctx={ctx}
      view={view}
      has={selection.has}
      onTick={selection.set}
      action={view.block.kind === "unsorted" && <SortNow ctx={ctx} lineId={sortLineId} />}
    />
  ));
}

function Findings({ trace, feature }: { trace: TraceView; feature: string }) {
  const sortLineId = useId();
  const ledger = useLedgerHash(trace);
  const gate = useGate(feature, ledger, useId());
  const { ask, open, close } = useAsk(ledger.hash);
  const [filter, setFilter] = useTileFilter(trace);
  const blocks = useMemo(() => blocksOf(trace), [trace]);
  // `views` and `ctx` change only with what they are made of, so a tick leaves the blocks alone.
  const views = useMemo(() => viewOf(blocks, filter), [blocks, filter]);
  const selection = useSelection(useMemo(() => drawnIds(trace, views), [trace, views]));
  const { notice, follow } = useFollowFocus(views);
  const ctx = useMemo<FindingsContext>(
    () => ({ trace, feature, ledger, gate, follow, ask: open }),
    [trace, feature, ledger, gate, follow, open],
  );
  return (
    <>
      <Summary ctx={ctx} blocks={blocks} />
      <SortLine
        ctx={ctx}
        id={sortLineId}
        blockDrawn={views.some(({ block }) => block.kind === "unsorted")}
      />
      <Tiles ctx={ctx} filter={filter} onChange={setFilter} />
      {/* Always in the DOM, so an emptied filter is announced when the words appear. */}
      <div role="status">
        {views.length === 0 && <p className="plan-empty">No finding matches this filter.</p>}
      </div>
      <Blocks ctx={ctx} views={views} selection={selection} sortLineId={sortLineId} />
      <SelectionBar ctx={ctx} selection={selection} />
      {/* Mounted before any change, so what became of one is announced. */}
      <span className="sr-only" role="status">
        <Untrusted text={notice} />
      </span>
      <FindingsDialogs ctx={ctx} ask={ask} onClose={close} />
    </>
  );
}

function Ledger({ trace, feature }: { trace: TraceView; feature: string }) {
  // A read-only server imports no run review (D5), so an empty ledger there says nothing about runs.
  const readOnly = (useAtomValue(serverInfoAtom)?.read_only.length ?? 0) > 0;
  if (trace.findings.length === 0) {
    return (
      <p className="plan-empty">
        {readOnly
          ? "Run reviews are not imported while the planner is read-only. What they flagged is listed here once it is not."
          : "Nothing left over. When a run finishes, what its reviewers flagged and nobody fixed is sorted and listed here."}
      </p>
    );
  }
  // The ticks, the filter and an open dialog belong to one feature.
  return <Findings key={feature} trace={trace} feature={feature} />;
}

/** `/f/:feature/findings`: the findings ledger, grouped. */
export function FindingsPage() {
  const { checklist } = useFeature();
  const { trace } = useTrace(checklist?.feature ?? "");
  if (!checklist) return <LoadState state="loading" title="Loading the feature" />;
  const quiet = trace !== null && trace.findings.length > 0 && openCount(trace) === 0;
  return (
    <MapPage
      feature={checklist.feature}
      page="findings"
      title="Findings"
      lede={quiet ? LEDE_QUIET : LEDE}
    >
      <div className="findings-page">
        <TraceGate noun="the findings">
          {(loaded, feature) => <Ledger trace={loaded} feature={feature} />}
        </TraceGate>
      </div>
    </MapPage>
  );
}
