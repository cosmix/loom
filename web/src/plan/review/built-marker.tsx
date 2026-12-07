import type { JSX } from "react";

import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import { Untrusted, visibleControls } from "@/plan/chat/visible-controls";
import { LoadState } from "@/plan/ui/load-state";

import { useBuiltNotes, type BuiltNote } from "./built-notes";

const LIMITS =
  "Running loom run again on a done plan regenerates its review and moves the build date later. A done plan without a review shows no marker.";

function MarkerNote({ note }: { note: BuiltNote }): JSX.Element {
  if (note.kind === "running") {
    return (
      <p role="note" className="text-[13px]">
        This plan is running; changes here do not reach it{" "}
        <span className="font-mono">
          (<Untrusted text={note.slug} />)
        </span>
      </p>
    );
  }
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span tabIndex={0} className="text-[13px] text-muted-foreground" title={LIMITS}>
          <Untrusted text={`Changed after ${note.slug} was built`} />
        </span>
      </TooltipTrigger>
      <TooltipContent className="motion-reduce:animate-none">{LIMITS}</TooltipContent>
    </Tooltip>
  );
}

/**
 * What changed in a product section after a plan built from it, as words under the heading's
 * row: a statement of state with no press target. The heading's See what changed holds the
 * comparison with each build date (`SeeWhatChanged`, `builds`).
 */
export function BuiltMarker({ section }: { section: string }): JSX.Element | null {
  const { load, retry } = useBuiltNotes(section);
  if (!load) return <LoadState state="loading" size="compact" title="Loading build markers" />;
  if (!load.ok)
    return (
      <LoadState
        state="error"
        size="compact"
        title="Build markers did not load"
        message={visibleControls(load.message)}
        action={{ label: "Retry", onClick: retry }}
      />
    );
  if (load.value.notes.length === 0) return null;
  return (
    <TooltipProvider>
      <div className="flex flex-col gap-1">
        {load.value.notes.map((note) => (
          <MarkerNote key={`${section}:${note.kind}:${note.slug}`} note={note} />
        ))}
      </div>
    </TooltipProvider>
  );
}
