import { ChevronDown, ChevronUp, CircleDashed, FlaskConical } from "lucide-react";
import { useEffect, useRef, useState, type JSX } from "react";

import { compactTokens, sumTokens } from "@/lib/tokens";
import type { PressureRunView, PressureStepView } from "@/plan/api/schema-pressure";
import { openDiff } from "@/plan/diff/open-diff";
import { OTHER_GLYPHS } from "@/plan/ui/glyphs";
import { Untrusted, visibleControls } from "../visible-controls";
import { RunElapsed, RunEnding } from "./pressure-done";
import {
  editedPaths,
  isQueued,
  lastFinishedClaude,
  railRounds,
  type RailRound,
  type RailStop,
} from "./rail-model";
import { RailBlock, StepStop, StopBody, took, useLiveTokens } from "./rail-step";
import { StepFiles, StepReply } from "./step-output";
import { planFileName } from "./steps";

type DrawnRound = Extract<RailRound, { shape: "folded" | "open" }>;

/** The rail's first stop: the plan under test, the run's clock and the tokens used so far. */
function Intro({ run }: { run: PressureRunView }): JSX.Element {
  const tokens = run.tokens_total + useLiveTokens(run);
  return (
    <RailBlock part="intro">
      <div className="rail-body rail-intro">
        <span className="rail-node">
          <FlaskConical aria-hidden="true" />
        </span>
        <span className="rail-plan" title={visibleControls(run.plan)}>
          <Untrusted text={planFileName(run.plan)} />
        </span>
        <span className="rail-clock">
          <RunElapsed run={run} />
          {tokens > 0 && ` · ${compactTokens(tokens)}`}
        </span>
      </div>
    </RailBlock>
  );
}

/**
 * Opening a round swaps its folded stop for the open one, so the toggle is a new element; with
 * `focusOnMount` it takes the focus the old one held, and the reader keeps their place.
 */
function RoundToggle({
  round,
  open,
  onToggle,
  focusOnMount,
}: {
  round: number;
  open: boolean;
  onToggle: () => void;
  focusOnMount: boolean;
}): JSX.Element {
  const Chevron = open ? ChevronUp : ChevronDown;
  const button = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (focusOnMount) button.current?.focus();
  }, [focusOnMount]);
  return (
    <button
      ref={button}
      type="button"
      className="rail-toggle"
      aria-expanded={open}
      aria-label={`${open ? "Hide" : "Show"} the steps of round ${round}`}
      onClick={onToggle}
    >
      <Chevron aria-hidden="true" />
    </button>
  );
}

function aheadWords(run: PressureRunView): string {
  if (run.codex && run.agy) return "All reviews again, then Claude addresses them.";
  return run.codex || run.agy
    ? "Both reviews again, then Claude addresses them."
    : "The Claude review again.";
}

/** A round that has not started: one stop, with what the round before it took. */
function AheadRound({ run, round }: { run: PressureRunView; round: RailRound }): JSX.Element {
  const estimate = round.shape === "ahead" ? round.estimateMs : null;
  return (
    <RailBlock ahead>
      <StopBody
        label={`Round ${round.round}`}
        state="queued"
        glyph={<CircleDashed aria-hidden="true" />}
        title={`Round ${round.round} of ${run.rounds}`}
        clock={estimate !== null && <span className="rail-clock">~{took(estimate)}</span>}
      >
        <p className="rail-meta">{aheadWords(run)}</p>
      </StopBody>
    </RailBlock>
  );
}

/** What a round that is over came to, by the reviewers the run has and whether its address step ran. */
function foldWords(run: PressureRunView, round: DrawnRound): string {
  if (round.address === null) return "Claude reviewed the plan";
  const skipped = round.address.state === "skipped";
  if (run.codex && run.agy) {
    return skipped
      ? "Claude reviewed the plan; neither Codex nor Agy wrote a review"
      : "All reviews addressed";
  }
  const name = run.agy ? "Agy" : "Codex";
  return skipped ? `Claude reviewed the plan; ${name} wrote no review` : "Both reviews addressed";
}

/** A round that is over, as one stop: what its last step settled and the files it touched. */
function FoldedRound({
  run,
  round,
  onOpen,
  focusToggle,
}: {
  run: PressureRunView;
  round: DrawnRound;
  onOpen: () => void;
  focusToggle: boolean;
}): JSX.Element {
  const steps = [round.review, round.address].filter(
    (stop): stop is PressureStepView =>
      stop !== null && !isQueued(stop) && stop.state !== "skipped",
  );
  const tokens = steps.reduce((total, step) => total + sumTokens(step.tokens), 0);
  const reply = steps.at(-1)?.reply ?? null;
  return (
    <RailBlock part="fold">
      <StopBody
        label={`Round ${round.round}`}
        state="done"
        glyph={<OTHER_GLYPHS.stepDone aria-hidden="true" className="text-(--tone-completed)" />}
        title={`Round ${round.round}`}
        clock={
          <span className="rail-clock">
            {round.tookMs !== null && took(round.tookMs)}
            <RoundToggle
              round={round.round}
              open={false}
              onToggle={onOpen}
              focusOnMount={focusToggle}
            />
          </span>
        }
      >
        <p className="rail-meta">
          {foldWords(run, round)} · {compactTokens(tokens)} tokens
        </p>
        <div className="rail-out">
          {reply !== null && <StepReply markdown={reply} clamp more={false} />}
          <StepFiles paths={editedPaths(steps)} diffOf={(path) => openDiff("head", path)} />
        </div>
      </StopBody>
    </RailBlock>
  );
}

/** The round's name on the line; a past round opened from its fold carries the way back. */
function RoundName({
  run,
  round,
  onFold,
  focusToggle,
}: {
  run: PressureRunView;
  round: number;
  onFold: (() => void) | null;
  focusToggle: boolean;
}): JSX.Element {
  return (
    <RailBlock part="round">
      <div className="rail-body">
        <span className="rail-node" />
        <span className="rail-round-name">
          Round {round} <span>of {run.rounds}</span>
        </span>
        {onFold && <RoundToggle round={round} open onToggle={onFold} focusOnMount={focusToggle} />}
      </div>
    </RailBlock>
  );
}

/**
 * Reviews run side by side, so the line splits for every one that runs and joins before the
 * address step. A Claude-only run's one review, or the one that started before a run ended, is on
 * the line alone.
 */
function Reviews({
  run,
  stops,
  whole,
}: {
  run: PressureRunView;
  stops: RailStop[];
  whole: PressureStepView | null;
}): JSX.Element | null {
  if (stops.length === 0) return null;
  const drawn = stops.map((stop) => (
    <StepStop key={stop.kind} run={run} stop={stop} whole={stop === whole} />
  ));
  const ahead = stops.every(isQueued);
  if (stops.length === 1) return <RailBlock ahead={ahead}>{drawn}</RailBlock>;
  return (
    <RailBlock ahead={ahead}>
      <div className="rail-fork">
        <i className="rail-split" />
        {drawn}
        <i className="rail-join" />
      </div>
    </RailBlock>
  );
}

function Round({
  run,
  round,
  whole,
}: {
  run: PressureRunView;
  round: RailRound;
  whole: PressureStepView | null;
}): JSX.Element {
  const [opened, setOpened] = useState(false);
  // Set once the reader has used a toggle: the one that replaces it then takes the focus.
  const [touched, setTouched] = useState(false);
  if (round.shape === "ahead") return <AheadRound run={run} round={round} />;
  const flip = (to: boolean) => () => {
    setTouched(true);
    setOpened(to);
  };
  if (round.shape === "folded" && !opened) {
    return <FoldedRound run={run} round={round} onOpen={flip(true)} focusToggle={touched} />;
  }
  const reviews = [round.review, round.second, round.agy].filter((stop) => stop !== null);
  return (
    <>
      <RoundName
        run={run}
        round={round.round}
        onFold={round.shape === "folded" ? flip(false) : null}
        focusToggle={touched}
      />
      <Reviews run={run} stops={reviews} whole={whole} />
      {round.address && (
        <RailBlock ahead={isQueued(round.address)}>
          <StepStop run={run} stop={round.address} whole={round.address === whole} />
        </RailBlock>
      )}
    </>
  );
}

/**
 * The run as one rail in time order: the plan, each round (a past one folded, the current one
 * open, one ahead as a single stop), then how the run ends. The stops ahead share the free height.
 */
export function StepRail({ run }: { run: PressureRunView }): JSX.Element {
  const whole = lastFinishedClaude(run);
  return (
    <div data-pressure-timeline className="pressure-rail">
      <Intro run={run} />
      {railRounds(run).map((round) => (
        <section key={round.round} data-pressure-round={round.round} className="rail-round">
          <Round run={run} round={round} whole={whole} />
        </section>
      ))}
      <RunEnding run={run} />
    </div>
  );
}
