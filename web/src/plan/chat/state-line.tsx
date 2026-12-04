import { useAtomValue } from "jotai/react";

import type { Item, SessionView } from "@/plan/api/schema-chat";
import type { PressureRunView } from "@/plan/api/schema-pressure";
import { waitsOnBackground } from "./background-fold";
import { endedByAgent, userWrote } from "./closing";
import { pendingPermissionsAtom, turnsAtom } from "./model";
import { ROW_TEXT } from "./pressure/rail-model";
import { usePressureRun } from "./pressure/use-pressure";
import { panelSessionAtom } from "./session-home";
import { Untrusted } from "./visible-controls";

type Permission = Extract<Item, { type: "permission" }>;

/**
 * The words the head's sub-line shows. Idle and no session draw nothing here; an idle chat that
 * waits on background tasks says so through `BackgroundLine`, beside this line.
 */
const VISIBLE_WORDS: Partial<Record<SessionView["state"], string>> = {
  starting: "Starting",
  working: "Working",
  permission: "Needs your answer",
  ending: "Wrapping up",
  ended: "Ended",
  failed: "Stopped",
};

const RUN_END_WORDS: Record<NonNullable<PressureRunView["ended"]>["kind"], string> = {
  recorded: "Finished",
  stopped: "Stopped",
  failed: "Failed",
  interrupted: "Interrupted",
};

/** A pressure run in the head's words: the round it is on, or how it ended. */
function runWords(run: PressureRunView): string {
  return run.ended ? RUN_END_WORDS[run.ended.kind] : `Round ${run.round} of ${run.rounds}`;
}

/**
 * The run whose words stand for the session's: a pressure session's, except while a decision
 * waits, which outranks the round.
 */
function useSessionRun(session: SessionView | null): PressureRunView | null {
  const run = usePressureRun();
  return session?.kind === "pressure" && session.state !== "permission" ? run : null;
}

/**
 * Whether the sub-line draws any words before the place: the state's own, a pressure run's round
 * (`run`), or the background line of an idle chat that waits on `unended` tasks. No session and
 * an idle chat with no task draw none.
 */
export function hasStateWords(
  session: SessionView | null,
  unended: number,
  run: PressureRunView | null = null,
): boolean {
  if (session === null) return false;
  if (session.kind === "pressure" && run !== null) return true;
  return VISIBLE_WORDS[session.state] !== undefined || waitsOnBackground(session, unended);
}

/**
 * What the polite live region announces: the state and its stable facts only. Clocks and tool
 * summaries stay out, or the region would re-announce every few seconds for the whole turn. An idle
 * chat announces nothing: the composer is the cue.
 */
function stateWords(session: SessionView | null, pending: Permission[], writes: boolean): string {
  if (!session) return "No chat";
  switch (session.state) {
    case "starting":
      return `Starting session · ${session.name} · ${session.model}`;
    case "idle":
      return "";
    case "working":
      return "Working";
    case "permission":
      return pending.length > 1
        ? `Needs ${pending.length} decisions: ${pending.map((item) => item.tool).join(", ")}`
        : `Needs a decision${pending[0] ? `: ${pending[0].tool}` : ""}`;
    case "ending":
      // A chat the user never wrote to is torn down with no closing write to wait for.
      return writes
        ? "Writing final notes into the documents · This can take up to 10 minutes."
        : "Ending the chat";
    case "ended":
    case "failed":
      // The visible words and the failure notice carry these; ChatAnnouncer says them aloud.
      return "";
  }
}

/**
 * States whose announcement belongs to ChatAnnouncer, which stays mounted when the panel does
 * not (a closed sheet below 1280px). The polite region here leaves them out, so each is
 * announced once, and the permission words on the line are not hidden behind a duplicate.
 */
function announcedElsewhere(session: SessionView | null): boolean {
  const state = session?.state;
  return state === "permission" || state === "ended" || state === "failed";
}

/**
 * The head's sub-line: the state in a few words. It draws no busy sign: the transcript shows the
 * work (a working turn's typing bubble, the starting or wrap-up card's Spinner). `hideWords` hides
 * the words from browse mode where the sr-only region announces them.
 */
function StateWords({
  state,
  hideWords,
  finished,
  run,
}: {
  state: SessionView["state"];
  hideWords: boolean;
  finished: boolean;
  run: PressureRunView | null;
}) {
  const own = state === "ended" && finished ? "Finished by the planner" : VISIBLE_WORDS[state];
  const words = run ? runWords(run) : own;
  if (!words) return null;
  return (
    <span className="chat-state-row" aria-hidden={hideWords || undefined}>
      {state === "permission" && (
        <span aria-hidden="true" className="chat-state-glyph text-(--tone-warning)">
          ⚠
        </span>
      )}
      <span className="chat-state-words">{words}</span>
    </span>
  );
}

export function StateLine() {
  const session = useAtomValue(panelSessionAtom);
  const pending = useAtomValue(pendingPermissionsAtom);
  const turns = useAtomValue(turnsAtom);
  // No closing write runs for a chat the planner ended itself.
  const run = useSessionRun(session);
  // A live run announces its round and the step it is on, once per step.
  const words =
    run?.ended === null
      ? `${runWords(run)} · ${ROW_TEXT[run.step]}`
      : stateWords(session, pending, userWrote(turns) && !endedByAgent(turns));
  const elsewhere = announcedElsewhere(session);
  return (
    <div
      className="chat-state-line"
      data-kind={session?.kind}
      data-state={session?.state ?? "none"}
    >
      <div role="status" aria-live="polite" aria-atomic="true" className="sr-only">
        <Untrusted text={elsewhere ? "" : words} />
      </div>
      {session && (
        <StateWords
          state={session.state}
          hideWords={!elsewhere}
          finished={endedByAgent(turns)}
          run={run}
        />
      )}
    </div>
  );
}
