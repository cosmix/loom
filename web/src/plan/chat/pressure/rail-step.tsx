import { useAtomValue } from "jotai";
import { CircleDashed, X } from "lucide-react";
import type { JSX, ReactNode } from "react";

import { formatElapsed } from "@/lib/format";
import { compactTokens, sumTokens } from "@/lib/tokens";
import type { ChatSnapshot, Item, Turn } from "@/plan/api/schema-chat";
import type { PressureRunView, PressureStepView } from "@/plan/api/schema-pressure";
import { openDiff } from "@/plan/diff/open-diff";
import { OTHER_GLYPHS } from "@/plan/ui/glyphs";
import { ArrowSpinner } from "@/plan/ui/spinner";
import { ItemView } from "../items";
import { snapshotAtom } from "../model";
import { PendingDecision } from "../transcript";
import { Untrusted } from "../visible-controls";
import { AgyStatusItem } from "./agy-status";
import { CodexStatusItem } from "./codex-status";
import { Elapsed, LiveElapsed } from "./elapsed";
import {
  isQueued,
  latestWrittenReview,
  previousTook,
  rowText,
  skippedText,
  willText,
  type RailStop,
} from "./rail-model";
import { LiveTail, ReviewExcerpt, StepFiles, StepReply } from "./step-output";
import { stepLabel } from "./steps";

type ToolItem = Extract<Item, { type: "tool" }>;

/** A duration as the rail writes it. */
export function took(ms: number): string {
  return formatElapsed(Math.max(0, Math.floor(ms / 1000)));
}

/** The turns of the step's session, while the chat snapshot still holds them. */
function sessionTurns(snapshot: ChatSnapshot, sessionId: string | null): Turn[] | null {
  if (sessionId === null) return null;
  return snapshot.session?.id === sessionId ? snapshot.turns : null;
}

function turnTokens(turns: Turn[]): number {
  return turns.reduce((total, turn) => total + sumTokens(turn.tokens), 0);
}

/** The tokens a running Claude step has used so far; the run's total counts it only at its end. */
export function useLiveTokens(run: PressureRunView): number {
  const snapshot = useAtomValue(snapshotAtom);
  const running = run.steps.find((step) => step.state === "running" && step.session_id !== null);
  return turnTokens((running && sessionTurns(snapshot, running.session_id)) ?? []);
}

// A running step is an operation that will finish: the turning arrows (ui/DESIGN.md, Status, rule
// 2), one per running step however many run side by side. A finished step shows its done check,
// a step ahead or one that will not run the dashed circle, a failed or stopped one a muted cross.
export function StopGlyph({ stop }: { stop: RailStop }): JSX.Element {
  if (stop.state === "running") {
    return <ArrowSpinner data-kind={stop.kind} size={16} className="text-(--tone-executing)" />;
  }
  if (stop.state === "queued" || stop.state === "skipped") {
    return <CircleDashed aria-hidden="true" />;
  }
  if (stop.state === "done") {
    return <OTHER_GLYPHS.stepDone aria-hidden="true" className="text-(--tone-completed)" />;
  }
  return <X aria-hidden="true" />;
}

function StopClock({ run, stop }: { run: PressureRunView; stop: RailStop }): JSX.Element | null {
  if (isQueued(stop)) {
    const was = previousTook(run, stop);
    return was === null ? null : <span className="rail-clock">~{took(was)}</span>;
  }
  return (
    <span className="rail-clock">
      {stop.ended_ms === null ? (
        <LiveElapsed startMs={stop.started_ms} />
      ) : (
        <Elapsed startMs={stop.started_ms} untilMs={stop.ended_ms} />
      )}
    </span>
  );
}

/** What the same step took a round earlier, as a running step's meta says it. */
function wasNote(run: PressureRunView, step: PressureStepView): string | null {
  const was = previousTook(run, step);
  return was === null ? null : `${took(was)} in round ${step.round - 1}`;
}

/**
 * What the holder wrote to the step and what it answered: every item from their first message on.
 * The opening prompt and the work before it are the tail's.
 */
function exchange(turns: Turn[]): { item: Item; turn: Turn }[] {
  const all = turns.flatMap((turn) => turn.items.map((item) => ({ item, turn })));
  const first = all.findIndex(({ item }) => item.type === "user" && item.origin === null);
  if (first < 0) return [];
  return all
    .slice(first)
    .filter(({ item }) => item.type === "text" || item.type === "notice" || item.type === "user");
}

/** A running Claude step: its live tail, the holder's exchange with it, and a pending decision. */
function ClaudeRunning({ run, step }: { run: PressureRunView; step: PressureStepView }) {
  const snapshot = useAtomValue(snapshotAtom);
  const turns = sessionTurns(snapshot, step.session_id) ?? [];
  const tokens = turnTokens(turns);
  const open = turns.findLast((turn) => turn.open) ?? turns.at(-1);
  const tools = (open?.items ?? []).filter(
    (item): item is ToolItem => item.type === "tool" && item.parent === null,
  );
  const meta = [tokens > 0 ? `${compactTokens(tokens)} tokens` : null, wasNote(run, step)].filter(
    (part) => part !== null,
  );
  return (
    <>
      <p className="rail-meta">
        <Untrusted text={step.model} />
        {meta.map((part) => ` · ${part}`).join("")}
      </p>
      <div className="rail-out">
        <LiveTail tools={tools} />
        {/* The feed is no live region (its clocks tick); the holder's exchange is. */}
        <div aria-live="polite" aria-relevant="additions">
          {exchange(turns).map(({ item, turn }) => (
            <ItemView key={item.id} item={item} turn={turn} />
          ))}
        </div>
        {snapshot.session?.id === step.session_id && <PendingDecision />}
      </div>
    </>
  );
}

/** The step's own diff of a file when its turn is still known, else the file against HEAD. */
function stepDiff(snapshot: ChatSnapshot, step: PressureStepView, path: string): string {
  const turn = sessionTurns(snapshot, step.session_id)?.findLast((item) =>
    item.changed_files.some((file) => file.path === path),
  );
  return turn && !turn.open
    ? openDiff("turn", path, `${step.session_id}/${turn.id}`)
    : openDiff("head", path);
}

/** A Claude step that ended: what it used, its closing reply and the files it edited. */
function ClaudeEnded({ step, whole }: { step: PressureStepView; whole: boolean }) {
  const snapshot = useAtomValue(snapshotAtom);
  const tokens = step.tokens;
  return (
    <>
      <p
        className="rail-meta"
        title={
          tokens
            ? `Input: ${tokens.input}; cache write: ${tokens.cache_write}; cache read: ${tokens.cache_read}; output: ${tokens.output}`
            : undefined
        }
      >
        <Untrusted text={step.model} />
        {tokens && ` · ${compactTokens(sumTokens(tokens))} tokens`}
      </p>
      {(step.reply !== null || step.edits.length > 0) && (
        <div className="rail-out">
          {step.reply !== null && <StepReply markdown={step.reply} clamp={!whole} />}
          <StepFiles paths={step.edits} diffOf={(path) => stepDiff(snapshot, step, path)} />
        </div>
      )}
    </>
  );
}

/** A reviewer's stop: its status line and, once it wrote one, the opening of its review. */
function ReviewerStop({
  run,
  step,
  kind,
}: {
  run: PressureRunView;
  step: PressureStepView;
  kind: "codex" | "agy";
}) {
  const status = kind === "codex" ? step.codex : step.agy;
  if (status === null)
    return (
      <p className="rail-meta">
        <Untrusted text={step.model} />
      </p>
    );
  const note = wasNote(run, step) ?? "its review appears here";
  const written = status.state === "review_written" && status.report_path !== null;
  return (
    <>
      {kind === "codex" ? (
        <CodexStatusItem status={step.codex!} note={note} />
      ) : (
        <AgyStatusItem status={step.agy!} note={note} />
      )}
      {written && (
        <ReviewExcerpt
          path={status.report_path!}
          readKey={`${run.started_ms}/${step.round}/${status.report_path}`}
          current={latestWrittenReview(run, kind) === step}
        />
      )}
    </>
  );
}

function StopDetail({
  run,
  stop,
  whole,
}: {
  run: PressureRunView;
  stop: RailStop;
  whole: boolean;
}) {
  if (isQueued(stop)) return <p className="rail-meta">{willText(run, stop.kind)}</p>;
  if (stop.kind === "codex" || stop.kind === "agy") {
    return <ReviewerStop run={run} step={stop} kind={stop.kind} />;
  }
  return stop.state === "running" ? (
    <ClaudeRunning run={run} step={stop} />
  ) : (
    <ClaudeEnded step={stop} whole={whole} />
  );
}

/**
 * One stretch of the rail. A block that is `ahead` draws its line dashed, and one that stretches
 * leads with a gap that takes its share of the free height, so the rail ends at the composer.
 */
export function RailBlock({
  ahead = false,
  stretch = ahead,
  part,
  children,
}: {
  ahead?: boolean;
  stretch?: boolean;
  part?: string;
  children: ReactNode;
}): JSX.Element {
  return (
    <div
      className="rail-blk"
      data-state={ahead ? "queued" : "done"}
      data-stretch={stretch ? "" : undefined}
      data-part={part}
    >
      {stretch && <div className="rail-gap" />}
      {children}
    </div>
  );
}

/** The frame of every stop on the rail: its mark on the line, its name and clock, then its detail. */
export function StopBody({
  label,
  state,
  kind,
  glyph,
  title,
  clock,
  children,
}: {
  label: string;
  state: string;
  kind?: string;
  glyph: ReactNode;
  title: ReactNode;
  clock?: ReactNode;
  children?: ReactNode;
}): JSX.Element {
  return (
    <div className="rail-body" role="group" aria-label={label} data-kind={kind} data-state={state}>
      <span className="rail-node">{glyph}</span>
      <div className="rail-title">
        <span>
          {title}
          <span className="sr-only"> {state}</span>
        </span>
        {clock}
      </div>
      {children}
    </div>
  );
}

/**
 * One step as a stop: a running one shows what it is doing, a finished one what it produced, one
 * ahead what it will do and what it took a round earlier. `whole` shows a reply uncut.
 */
export function StepStop({
  run,
  stop,
  whole,
}: {
  run: PressureRunView;
  stop: RailStop;
  whole: boolean;
}): JSX.Element {
  // A skipped step is its one row: it has no clock, tokens, turns or session.
  const skipped = stop.state === "skipped";
  return (
    <StopBody
      label={`Round ${stop.round} ${stepLabel(stop.kind)}`}
      state={stop.state}
      kind={stop.kind}
      glyph={<StopGlyph stop={stop} />}
      title={skipped ? skippedText(run) : rowText(run, stop.kind)}
      clock={!skipped && <StopClock run={run} stop={stop} />}
    >
      {!skipped && <StopDetail run={run} stop={stop} whole={whole} />}
    </StopBody>
  );
}
