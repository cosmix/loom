import { useAtomValue } from "jotai";
import type { JSX } from "react";

import type { SessionView } from "@/plan/api/schema-chat";
import type { PressureRunView } from "@/plan/api/schema-pressure";
import { pendingPermissionsAtom, snapshotAtom } from "../model";
import { PendingDecision } from "../transcript";
import { useFollow } from "../use-follow";
import { StepRail } from "./pressure-timeline";
import { StopRunError } from "./stop-run";
import { pressureRunWaitingAtom } from "./use-pressure";
import "./pressure-feed.css";
import "./rail-output.css";

/** A decision no running step owns (its session is not a step's): it still has to be answered. */
function StrayDecision({ run }: { run: PressureRunView }): JSX.Element | null {
  const pending = useAtomValue(pendingPermissionsAtom);
  const sessionId = useAtomValue(snapshotAtom).session?.id ?? null;
  const owned = run.steps.some((step) => step.state === "running" && step.session_id === sessionId);
  return pending.length > 0 && !owned ? <PendingDecision /> : null;
}

/**
 * The panel's content area during a pressure run, in the transcript's place: the run as one rail
 * that fills the area at any height, scrolls once its output outgrows it and stays on its end
 * while the reader is there. The clocks tick inside it, so it is no live region: the head's state
 * line announces the round and the step.
 */
export function PressureFeed({
  run,
  session,
}: {
  run: PressureRunView;
  session: SessionView;
}): JSX.Element {
  const snapshot = useAtomValue(snapshotAtom);
  const waiting = useAtomValue(pressureRunWaitingAtom);
  const scroll = useFollow(snapshot.turns, run);
  return (
    <div className="pressure-feed-frame">
      <div
        ref={scroll.scroller}
        onScroll={scroll.onScroll}
        role="region"
        aria-label="Pressure test run"
        tabIndex={0}
        className="pressure-feed"
        data-session-id={session.id}
        style={{ overflowAnchor: "none" }}
      >
        <div ref={scroll.content} className="pressure-feed-flow">
          <StepRail run={run} />
          <StrayDecision run={run} />
          {waiting && (
            <p role="status" className="rail-note">
              Reconnected; waiting for the run's next update
            </p>
          )}
          <StopRunError />
        </div>
      </div>
      {scroll.activity && (
        <button type="button" onClick={scroll.follow} className="chat-follow">
          New activity
        </button>
      )}
    </div>
  );
}
