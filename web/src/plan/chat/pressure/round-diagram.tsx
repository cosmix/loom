import { cn } from "cn";
import { CircleDashed, Repeat } from "lucide-react";
import type { CSSProperties, JSX, ReactNode } from "react";

import { ActivityGlyph, type ActivityKind } from "@/plan/ui/activity-glyphs";

export interface RoundDiagramProps {
  rounds: number;
  /** A missing Codex draws the second review as a step that will not run. */
  codexSkipped: boolean;
  /** A missing agy draws the agy review as a step that will not run. */
  agySkipped: boolean;
  review: ReactNode;
  secondReview: ReactNode;
  agyReview: ReactNode;
  address: ReactNode;
}

function roundsLegend(rounds: number): string {
  return rounds === 1 ? "Each round, once" : `Each round, ${rounds} times`;
}

/**
 * Review, Second review and Agy review stack in column 1, their wires merge in the 46px middle
 * column, and Address spans all rows in column 3. Below 600px it is one column and the wires go,
 * as they do for a Claude-only round (both reviewers missing: Address will not run either).
 */
export function RoundDiagram(props: RoundDiagramProps): JSX.Element {
  const claudeOnly = props.codexSkipped && props.agySkipped;
  return (
    <fieldset
      role="group"
      aria-label="One pressure-test round"
      className="relative m-0 min-w-0 rounded-[14px] border-[1.5px] border-dashed border-[color-mix(in_oklch,var(--ring)_55%,var(--border))] px-4 pt-[26px] pb-4"
    >
      <RoundsLegend rounds={props.rounds} />
      <div className="grid grid-cols-[minmax(0,1fr)_46px_minmax(0,1fr)] grid-rows-[1fr_1fr_1fr] gap-y-2.5 max-[600px]:grid-cols-1 max-[600px]:grid-rows-none">
        <ReviewNodes {...props} />
        {!claudeOnly && <Wires codex={!props.codexSkipped} agy={!props.agySkipped} />}
        <div className="col-start-3 row-span-3 row-start-1 min-w-0 self-center max-[600px]:col-start-1 max-[600px]:row-span-1 max-[600px]:row-start-auto">
          <RoundNode
            title="Address"
            kind="drafting"
            tile="--doc-5"
            line={<AgentLine agent="Claude" command="/address" />}
            skipped={claudeOnly}
          >
            {props.address}
          </RoundNode>
        </div>
      </div>
    </fieldset>
  );
}

/** The reviews, stacked in column 1. */
function ReviewNodes(props: RoundDiagramProps): JSX.Element {
  return (
    <>
      <div className="col-start-1 row-start-1 min-w-0">
        <RoundNode
          title="Review"
          kind="pressure"
          tile="--doc-8"
          line={
            <>
              <AgentLine agent="Claude" command="/pressure" /> · a team of 3
            </>
          }
        >
          {props.review}
        </RoundNode>
      </div>
      <div className="col-start-1 row-start-2 min-w-0 max-[600px]:row-start-auto">
        <RoundNode
          title="Second review"
          kind="codex"
          tile="--doc-3"
          line={<AgentLine agent="Codex" command="$pressure" />}
          background
          skipped={props.codexSkipped}
        >
          {props.secondReview}
        </RoundNode>
      </div>
      <div className="col-start-1 row-start-3 min-w-0 max-[600px]:row-start-auto">
        <RoundNode
          title="Agy review"
          kind="agy"
          tile="--doc-6"
          line={<AgentLine agent="Agy" command="read-only" />}
          background
          skipped={props.agySkipped}
        >
          {props.agyReview}
        </RoundNode>
      </div>
    </>
  );
}

function RoundsLegend({ rounds }: { rounds: number }): JSX.Element {
  return (
    <span className="absolute -top-[11px] left-3.5 inline-flex h-[22px] items-center gap-1.5 rounded-full border border-hairline bg-card px-2.5 text-[13px] font-medium text-muted-foreground">
      <Repeat aria-hidden="true" className="size-3" />
      {roundsLegend(rounds)}
    </span>
  );
}

function AgentLine({ agent, command }: { agent: string; command: string }): JSX.Element {
  return (
    <>
      {agent} <code className="font-mono text-[13px]">{command}</code>
    </>
  );
}

function RoundNode({
  title,
  kind,
  tile,
  line,
  background = false,
  skipped = false,
  children,
}: {
  title: string;
  kind: ActivityKind;
  /** The `--doc-n` token that tints the icon tile. */
  tile: string;
  line: ReactNode;
  background?: boolean;
  /** A step that will not run: a still dashed circle, dimmed text and no pickers. */
  skipped?: boolean;
  children: ReactNode;
}): JSX.Element {
  return (
    <section
      aria-label={title}
      data-skipped={skipped ? "" : undefined}
      className="grid h-full min-w-0 content-start gap-2 rounded-[12px] border border-border bg-card px-3 py-2.5"
    >
      <div className={cn("flex items-center gap-2", skipped && "text-muted-foreground")}>
        <RoundTile kind={kind} tile={tile} skipped={skipped} />
        <span className="text-[13px] font-semibold">{title}</span>
        {skipped && <span className="sr-only">will not run</span>}
        {background && !skipped && (
          <span className="ml-auto rounded-full border border-hairline px-2 py-0.5 text-[13px] text-muted-foreground">
            background
          </span>
        )}
      </div>
      <p
        className={cn("text-[13px] text-muted-foreground", !skipped && "[&_code]:text-foreground")}
      >
        {line}
      </p>
      {!skipped && <div className="min-w-0">{children}</div>}
    </section>
  );
}

function RoundTile({
  kind,
  tile,
  skipped,
}: {
  kind: ActivityKind;
  tile: string;
  skipped: boolean;
}): JSX.Element {
  const box = "inline-flex size-[26px] shrink-0 items-center justify-center rounded-[8px]";
  if (skipped) {
    return (
      <span aria-hidden="true" className={cn(box, "text-muted-foreground")}>
        <CircleDashed className="size-[15px]" />
      </span>
    );
  }
  return (
    <span
      aria-hidden="true"
      className={cn(
        box,
        "bg-[color-mix(in_oklch,var(--tile)_16%,transparent)] text-[13px] text-(--tile) dark:bg-[color-mix(in_oklch,var(--tile)_20%,transparent)]",
      )}
      style={{ "--tile": `var(${tile})` } as CSSProperties}
    >
      <ActivityGlyph kind={kind} paused className="size-[15px]" />
    </span>
  );
}

// A bezier from the row of each review that runs merges into one arrowhead that points at Address.
// The three rows are equal, so their centres sit at 1/6, 1/2 and 5/6 of the height; the Claude
// review always runs.
function Wires({ codex, agy }: { codex: boolean; agy: boolean }): JSX.Element {
  const rows = [17, codex ? 50 : null, agy ? 83 : null].filter((row) => row !== null);
  return (
    <svg
      aria-hidden="true"
      focusable="false"
      viewBox="0 0 46 100"
      preserveAspectRatio="none"
      className="col-start-2 row-span-3 row-start-1 h-full w-full overflow-visible text-muted-foreground max-[600px]:hidden"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      opacity={0.7}
    >
      {rows.map((row) => (
        <path key={row} d={`M0 ${row}C22 ${row} 20 50 40 50`} vectorEffect="non-scaling-stroke" />
      ))}
      <path d="M35 45L42 50L35 55" vectorEffect="non-scaling-stroke" strokeLinecap="round" />
    </svg>
  );
}
