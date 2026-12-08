import { useStore } from "jotai/react";
import { CircleAlert } from "lucide-react";
import { useState } from "react";

import { z } from "@/api/zod";
import { apiPost } from "@/plan/api/client";
import type { TraceView } from "@/plan/api/schema-trace";
import { Untrusted } from "@/plan/chat/visible-controls";
import { BusyText } from "@/plan/ui/busy-text";
import { DisabledReason } from "@/plan/ui/disabled-reason";

import { awaitsSort } from "./findings-blocks";
import type { FindingsContext } from "./findings-context";
import { loadTrace } from "./state";

// Where the background sort stands: one line under the standfirst, and Sort now in the head of the
// entries not sorted yet, or beside the line when the page draws no such block. The queue
// broadcasts `trace_changed` on every phase change, so all follow the loaded trace. ui/DESIGN.md,
// Status.

type SortView = TraceView["findings_sort"];

const isSorting = (state: SortView["state"]) => state === "queued" || state === "running";

/** The words for the sort's state; null at rest, where the ledger's line has the unsorted count. */
function words(sort: SortView) {
  if (isSorting(sort.state)) return <BusyText>Sorting</BusyText>;
  if (sort.state === "off") {
    // A detail says the setting could not be read, which is not the same as switched off.
    if (sort.detail === null) return <span>Sorting is off in settings</span>;
    return <Untrusted text={`Sorting is off: ${sort.detail}`} />;
  }
  if (sort.state === "failed") {
    return (
      <span className="inline-flex items-start gap-1 text-foreground">
        <CircleAlert
          aria-hidden="true"
          className="mt-0.5 size-3.5 shrink-0 text-[var(--tone-blocked)]"
        />
        <span className="min-w-0 [overflow-wrap:anywhere]">
          {sort.detail === null ? (
            "Last sort failed"
          ) : (
            <Untrusted text={`Last sort failed: ${sort.detail}`} />
          )}
        </span>
      </span>
    );
  }
  return null;
}

/** What to announce when a sort comes to rest. A failed one is announced by the line itself. */
function useSortEnd(state: SortView["state"]): string {
  const [seen, setSeen] = useState({ state, said: "" });
  if (seen.state !== state) {
    const finished = isSorting(seen.state) && (state === "idle" || state === "manual");
    setSeen({ state, said: finished ? "Sorting finished" : "" });
  }
  return seen.said;
}

/** Whether there is a Sort now to draw: something to sort or under way, for a reader who may. */
function offersSort({ gate, trace }: FindingsContext): boolean {
  const { state, unsorted } = trace.findings_sort;
  return gate.triage && state !== "off" && (unsorted > 0 || isSorting(state));
}

/**
 * The sort's state in one muted line. `id` describes Sort now while a sort is on its way.
 * `blockDrawn` says the "Not sorted yet" block is on screen and holds Sort now; without it the
 * button stands beside the line.
 */
export function SortLine(props: { ctx: FindingsContext; id: string; blockDrawn: boolean }) {
  const { ctx, id, blockDrawn } = props;
  const sort = ctx.trace.findings_sort;
  const said = words(sort);
  const ended = useSortEnd(sort.state);
  const beside = !blockDrawn && sort.unsorted > 0 && offersSort(ctx);
  const drawn = said !== null || beside;
  return (
    <div className={drawn ? "mb-4 flex flex-wrap items-center gap-x-4 gap-y-2" : undefined}>
      {/* Always in the DOM, so a change of state is announced. */}
      <div id={id} role="status" className={said === null ? "sr-only" : undefined}>
        {said !== null && <p className="plan-fine findings-top__line">{said}</p>}
      </div>
      {beside && <SortNow ctx={ctx} lineId={id} />}
      <span className="sr-only" role="status">
        {ended}
      </span>
    </div>
  );
}

/**
 * Why the last press started no sort, until the sort moves on from the state first drawn with it.
 * Nothing when the sort line already says the same.
 */
function useStartFailure(sort: SortView) {
  const [held, setHeld] = useState<{ message: string; against: string | null } | null>(null);
  const now = JSON.stringify(sort);
  if (held !== null && held.against !== now) {
    setHeld(held.against === null ? { ...held, against: now } : null);
  }
  const said = sort.state === "failed" && sort.detail === held?.message;
  const fail = (message: string | null) =>
    setHeld(message === null ? null : { message, against: null });
  return { failure: said ? null : (held?.message ?? null), fail };
}

/** Asks for a sort, then reads the trace again, which holds what the queue made of it. */
function useSortNow({ feature, trace, follow }: FindingsContext) {
  const store = useStore();
  const [pending, setPending] = useState(false);
  const { failure, fail } = useStartFailure(trace.findings_sort);
  const start = async () => {
    setPending(true);
    fail(null);
    // The sort's end takes this button away; focus then goes to the findings it was pressed over.
    follow(trace.findings.filter(awaitsSort).map(({ finding }) => finding.id));
    // The answer's body is not read: the sort's state arrives with the trace.
    const result = await apiPost("/api/findings/sort", { feature }, z.unknown(), {
      contentType: "json",
    });
    await loadTrace(store, feature);
    // Held after the read, so it is measured against the state the refusal left behind.
    if (!result.ok) fail(result.message);
    setPending(false);
  };
  return { pending, failure, start };
}

/**
 * Sort now. A reader who cannot triage findings gets no button, and neither does anyone while
 * sorting is off or with nothing to sort.
 */
export function SortNow({ ctx, lineId }: { ctx: FindingsContext; lineId: string }) {
  const { pending, failure, start } = useSortNow(ctx);
  const { gate, trace } = ctx;
  if (!offersSort(ctx)) return null;
  const sorting = isSorting(trace.findings_sort.state);
  const blocked =
    gate.reason !== null
      ? { reason: gate.reason, reasonId: gate.reasonId }
      : { reason: sorting ? "A sort is on its way" : null, reasonId: lineId };
  return (
    <div className="maps-actions">
      <div role="status" className="findings-failure">
        {failure !== null && <Untrusted text={failure} />}
      </div>
      <DisabledReason {...blocked} size="sm" busy={pending} onClick={() => void start()}>
        Sort now
      </DisabledReason>
    </div>
  );
}
