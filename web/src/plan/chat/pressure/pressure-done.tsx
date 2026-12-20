import { useSetAtom } from "jotai";
import { CircleDashed, X } from "lucide-react";
import { useLayoutEffect, useState, type JSX } from "react";
import { Link } from "react-router";

import { Button } from "@/components/ui/button";
import { compactTokens } from "@/lib/tokens";
import type { PressureEnd, PressureRunView } from "@/plan/api/schema-pressure";
import { openDiff } from "@/plan/diff/open-diff";
import { pressureDialogAtom } from "@/plan/offers/actions-pressure";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { OTHER_GLYPHS } from "@/plan/ui/glyphs";
import { plural } from "@/plan/ui/plural";
import { Untrusted } from "../visible-controls";
import { Elapsed, LiveElapsed } from "./elapsed";
import { editedPaths, RECORD_TEXT } from "./rail-model";
import { RailBlock, StopBody } from "./rail-step";
import { StepFiles } from "./step-output";
import { endWords, runEndMs } from "./steps";
import { usePressureOptions } from "./use-pressure";

/** The run's clock: counting while it runs, frozen at its last step's end once it has ended. */
export function RunElapsed({ run }: { run: PressureRunView }): JSX.Element {
  // The wire end has no time of its own; a run with no ended step froze when its end arrived, so
  // the time is taken when `ended` appears (at mount, for a run already over).
  const over = run.ended !== null;
  const [arrived, setArrived] = useState<number | null>(null);
  // The layout effect lands before paint, so the first frame of an ended run is never drawn.
  useLayoutEffect(() => setArrived((was) => (over ? (was ?? Date.now()) : null)), [over]);
  if (!over) return <LiveElapsed startMs={run.started_ms} />;
  return <Elapsed startMs={run.started_ms} untilMs={runEndMs(run, arrived ?? run.started_ms)} />;
}

function SummaryActions({ plan }: { plan: string }): JSX.Element {
  const options = usePressureOptions();
  const setDialog = useSetAtom(pressureDialogAtom);
  const nextPlan = options?.ok ? options.value.plans.find((path) => path !== plan) : undefined;
  return (
    <div className="rail-actions">
      <Button asChild data-look="secondary" data-shape="pill" className="plan-button">
        <Link to={openDiff("head", plan)}>Review the changes</Link>
      </Button>
      <DisabledReason
        reason={nextPlan === undefined ? "There is no other plan to pressure-test." : null}
        look="quiet"
        shape="pill"
        onClick={() => {
          if (nextPlan !== undefined) setDialog({ open: true, plan: nextPlan });
        }}
      >
        Test the next plan
      </DisabledReason>
    </div>
  );
}

/** What a recorded run came to, under the rail: the count, the files and what to do next. */
function RecordedSummary({ run }: { run: PressureRunView }): JSX.Element {
  const paths = editedPaths(run.steps);
  // A Claude-only run, or a round whose address step was skipped, was reviewed and no more.
  const verb =
    (run.codex || run.agy) &&
    run.steps.every((step) => step.kind !== "claude_address" || step.state === "done")
      ? "addressed"
      : "reviewed";
  const heading =
    run.rounds === 2 ? `Both rounds ${verb}` : `${plural(run.rounds, "round")} ${verb}`;
  return (
    <section role="region" aria-label="Pressure test summary" className="rail-close">
      <h3>{heading}</h3>
      <p className="rail-meta">
        <RunElapsed run={run} /> · {compactTokens(run.tokens_total)} tokens ·{" "}
        {plural(paths.length, "file")} edited
      </p>
      <StepFiles paths={paths} diffOf={(path) => openDiff("head", path)} />
      <SummaryActions plan={run.plan} />
    </section>
  );
}

/** A run that did not record: who or what ended it, the reason as written, the files it left. */
function EndedStop({ run, end }: { run: PressureRunView; end: PressureEnd }): JSX.Element {
  const words = endWords(end);
  const recorded = end.kind === "recorded";
  return (
    <RailBlock stretch part="end">
      <StopBody
        label="Run end"
        state={end.kind}
        glyph={
          recorded ? (
            <OTHER_GLYPHS.stepDone aria-hidden="true" className="text-(--tone-completed)" />
          ) : (
            <X
              aria-hidden="true"
              className={end.kind === "failed" ? "text-(--tone-blocked)" : ""}
            />
          )
        }
        title={<Untrusted text={words.title} />}
      >
        {words.detail !== null && (
          <p className="rail-meta rail-reason" data-record={recorded ? "" : undefined}>
            <Untrusted text={words.detail} />
          </p>
        )}
        {!recorded && (
          <StepFiles paths={editedPaths(run.steps)} diffOf={(path) => openDiff("head", path)} />
        )}
      </StopBody>
    </RailBlock>
  );
}

/**
 * The rail's last stop. While the run is live it is the record line still ahead; once the run has
 * ended it says how, and a recorded run closes with its summary and the two actions.
 */
export function RunEnding({ run }: { run: PressureRunView }): JSX.Element {
  if (run.ended === null) {
    return (
      <RailBlock ahead part="end">
        <StopBody
          label="Run end"
          state="queued"
          glyph={<CircleDashed aria-hidden="true" />}
          title={RECORD_TEXT}
        />
      </RailBlock>
    );
  }
  return (
    <>
      <EndedStop run={run} end={run.ended} />
      {run.ended.kind === "recorded" && <RecordedSummary run={run} />}
    </>
  );
}
