import { cleanup, render, screen, within } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, describe, expect, it } from "vitest";

import type { Attention, StageSummary } from "@/api/schema";
import { AttentionPanel } from "@/components/attention-panel";
import { StageHeading } from "@/components/stage-heading";
import { fixture, fixtureStage, renderModal } from "@/components/stage-report-kit";
import { activityText } from "@/lib/format-activity";
import { applySnapshot } from "@/state/apply";
import { completionBlocker } from "@/test/completion-blocker";

const ID = "integration-verify";
const APPROVE = `loom stage human-review ${ID} --approve`;
const REASON = "review round 5 refused";
/// Every wording that makes the operator's decision what the stage waits for.
const ASKS_NOW = /awaiting (you|your|human)|asked for a decision/i;

/// A stage the review round cap parked while its agent session sits idle, so
/// nothing confirms that its writer has gone.
const parked: StageSummary = fixtureStage(ID, {
  status: "needs-human-review",
  held: false,
  session_type: "stage",
  session_alive: true,
  review_agent_running: true,
  activity_status: "Idle",
  completion_blocker: {
    ...completionBlocker("ownership_unknown"),
    summary: REASON,
    next_action: "confirm session s-1 has exited before reassigning",
  },
});

/// The entry `attention_model.rs` makes of that stage.
const entry: Attention = {
  ...fixture.attention.find((candidate) => candidate.id === ID)!,
  label: "WRITER UNCONFIRMED",
  status: "blocked",
  reason: REASON,
  review_reason: null,
  note: "the stage's agent is still running; approve is refused until it exits",
  command: APPROVE,
  command_when: "the session has exited, to queue a fresh one with fresh fix attempts",
  alternatives: [],
  has_human_review_choices: false,
};

/// Everything the page says, tooltips and accessible names included.
function everythingShown(): string {
  const attributes = Array.from(document.body.querySelectorAll("[title], [aria-label]")).flatMap(
    (element) => [element.getAttribute("title"), element.getAttribute("aria-label")],
  );
  return [document.body.textContent, ...attributes].join("\n");
}

function expectApproveAfterTheExit() {
  const step = screen.getByText(APPROVE).closest("li");
  expect(step).not.toBeNull();
  expect(within(step!).getByText(/^Once the session has exited/)).toBeTruthy();
  expect(screen.queryByRole("list", { name: "review decisions" })).toBeNull();
}

afterEach(cleanup);

describe("a stage parked by a completion blocker while its agent still runs", () => {
  it("says the agent is running in its activity", () => {
    expect(activityText(parked)).toEqual({ text: "agent running", tone: "warning" });

    render(<StageHeading stage={parked} />);
    expect(screen.getByText("agent running")).toBeTruthy();
    expect(everythingShown()).not.toMatch(ASKS_NOW);
  });

  it("keeps the blocker's reason on the attention card and approve behind the exit", () => {
    const store = createStore();
    applySnapshot(store, {
      ...structuredClone(fixture),
      attention: [entry],
      status: { ...fixture.status, stages: [parked] },
    });
    const router = createMemoryRouter([{ path: "/", element: <AttentionPanel /> }]);
    render(
      <Provider store={store}>
        <RouterProvider router={router} />
      </Provider>,
    );

    expect(screen.getByText(REASON)).toBeTruthy();
    expect(everythingShown()).not.toMatch(ASKS_NOW);
    expectApproveAfterTheExit();
  });

  it("does not ask for a decision in the stage dialog", () => {
    renderModal(parked, [entry]);

    expect(screen.getByText("agent running")).toBeTruthy();
    const now = within(screen.getByRole("region", { name: "now" }));
    expect(now.getByText(REASON)).toBeTruthy();
    expect(everythingShown()).not.toMatch(ASKS_NOW);
    expectApproveAfterTheExit();
  });
});
