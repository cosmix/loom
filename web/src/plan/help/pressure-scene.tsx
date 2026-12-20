import { Provider } from "jotai/react";
import { useState } from "react";

import { sessionViewSchema } from "@/plan/api/schema-chat";
import { pressureRunSchema } from "@/plan/api/schema-pressure";
import type { CodexStatus, PressureStepKind, PressureStepView } from "@/plan/api/schema-pressure";
import { PressureFeed } from "@/plan/chat/pressure/pressure-feed";
import { StopRunButton } from "@/plan/chat/pressure/stop-run";
import { pressureRunAtom, usePressureRun } from "@/plan/chat/pressure/use-pressure";
import type { PlannerHelpScene } from "@/plan/help/pinned-scene";
import { createSampleStore, PANEL_LOOK, samplePath, SAMPLE_HOLDER } from "@/plan/help/sample";
import { SceneRouter } from "@/plan/help/scene-router";

const SESSION = sessionViewSchema.parse({
  id: "pressure-help",
  kind: "pressure",
  state: "working",
  name: "Pressure test",
  model: "claude-sonnet",
  socket: "pressure-help.sock",
  holder: SAMPLE_HOLDER.holder.name,
  away_until: null,
  queued: 0,
  started_at: "2026-10-17T08:00:00Z",
  state_since: "2026-10-17T08:00:00Z",
  working_since: "2026-10-17T08:00:00Z",
  fetch_grant: false,
  last_activity: null,
  failure: null,
  offer: null,
  feature: null,
  plan: null,
});
const CODEX: CodexStatus = {
  model: "gpt-6.1-terra",
  state: "running",
  report_path: null,
  log_tail: null,
};
function step(
  kind: PressureStepKind,
  fields: Partial<PressureStepView>,
  startedMs: number,
): PressureStepView {
  return {
    round: 1,
    kind,
    session_id: null,
    model: kind === "codex" ? CODEX.model : "claude-sonnet",
    effort: "high",
    state: "done",
    started_ms: startedMs,
    ended_ms: null,
    tokens: { input: 2400, cache_write: 200, cache_read: 1000, output: 600 },
    codex: null,
    agy: null,
    edits: [],
    reply: null,
    ...fields,
  };
}

function seededStore(run: unknown) {
  const store = createSampleStore();
  store.set(pressureRunAtom, pressureRunSchema.parse(run));
  return store;
}

/** Round 1 of 2 in flight: Codex and /pressure review side by side, as the server runs them. */
function runningStore() {
  const now = Date.now();
  return seededStore({
    plan: samplePath("plans/PLAN-atlas.md"),
    codex: true,
    agy: false,
    rounds: 2,
    round: 1,
    step: "claude_pressure",
    started_ms: now - 95000,
    tokens_total: 4200,
    steps: [
      step("codex", { state: "running", tokens: null, codex: CODEX }, now - 90000),
      step("claude_pressure", { state: "running" }, now - 90000),
    ],
    ended: null,
  });
}

/** The feed as the panel mounts it, from the scene's own store. */
function RunFeed() {
  const run = usePressureRun();
  if (!run) return null;
  return (
    <>
      <header className="chat-head">
        <div className="chat-head-text">
          <h2 className="chat-head-title">Pressure test</h2>
          <div className="chat-head-sub">
            <span className="text-foreground">
              Round {run.round} of {run.rounds}
            </span>
            {" · Atlas"}
          </div>
        </div>
        <div className="chat-head-side">
          <StopRunButton run={run} />
        </div>
      </header>
      <PressureFeed run={run} session={SESSION} />
    </>
  );
}

export function PressureRunScene() {
  const [store] = useState(runningStore);
  return (
    <Provider store={store}>
      <SceneRouter>
        <div data-loom-plan inert className={`flex h-[30rem] flex-col ${PANEL_LOOK}`}>
          <RunFeed />
        </div>
      </SceneRouter>
    </Provider>
  );
}

// The activity popover's run row is not shown: its RunRow mounts DashboardButton, which POSTs /api/run/dashboard on mount; revisit when the fetch can be injected.
export const PRESSURE_SCENES: readonly PlannerHelpScene[] = [
  {
    title: "A run in the chat",
    Scene: PressureRunScene,
    panel: true,
    notes: [
      {
        target: ".chat-head",
        text: "The round the run is on, and the plan. Stop ends the whole run.",
      },
      {
        target: '[aria-label="Round 1 Codex"]',
        text: "Codex reviews in the background; its report links here when written.",
      },
      {
        target: '[aria-label="Round 1 /pressure"]',
        text: "Claude reviews at the same time, then a second session addresses both reviews.",
      },
    ],
  },
];

export const PRESSURE_TIPS: readonly string[] = [
  "A pressure round is a Claude review of the plan and its briefs; with Codex or Agy installed, a second review runs beside it, one from each when both are, and an address step then folds them in.",
  "A finished run summarizes the edited files and links to the diff of the changes.",
  "A test starts from the Pressure test button on a written plan's page, and it ends an open authoring chat with its closing write.",
];
