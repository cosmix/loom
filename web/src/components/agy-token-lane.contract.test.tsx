import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { afterEach, expect, it } from "vitest";

import fixtureJson from "@/api/fixtures/snapshot.json";
import { snapshotSchema } from "@/api/schema";
import { StageTokens } from "@/components/stage-tokens";
import { applySnapshot } from "@/state/apply";

// Contract: an agy worker draws its own lane and its own job row, never an
// OpenAI or Claude one, and an admitted agy job without a session reads as running.

afterEach(cleanup);

const AGENT_ID = "agy-37c1f8fb";

function renderTokens(stageId: string, mutate: (raw: typeof fixtureJson) => void) {
  const raw = structuredClone(fixtureJson);
  mutate(raw);
  const store = createStore();
  applySnapshot(store, snapshotSchema.parse(raw));
  render(
    <Provider store={store}>
      <StageTokens stageId={stageId} />
    </Provider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "tokens" }));
}

/// The parts of the snapshot fixture the mutation touches, typed loosely: the JSON's
/// inferred types hold no agy agent and no job provider.
interface LooseSnapshot {
  status: {
    stages: { id: string; codex_jobs: Record<string, unknown>[] }[];
    tokens: { stages: { stage_id: string; agents: Record<string, unknown>[] }[] };
  };
}

function addAgyWorkers(fixture: typeof fixtureJson) {
  const raw = fixture as unknown as LooseSnapshot;
  const stage = raw.status.stages.find((candidate) => candidate.id === "server");
  const flow = raw.status.tokens.stages.find((candidate) => candidate.stage_id === "server");
  const codex = flow?.agents.find((agent) => agent.kind === "codex");
  const template = stage?.codex_jobs[0];
  if (!stage || !flow || !codex || !template) {
    throw new Error("fixture lost stage server's codex worker");
  }
  flow.agents.push({
    ...codex,
    id: AGENT_ID,
    kind: "agy",
    unit_id: "docs-pass",
    model: "gemini-helium",
    effort: "high",
    active: true,
  });
  const agyJob = {
    ...template,
    provider: "agy",
    model: "gemini-helium",
    effort: "high",
    outcome: null,
    outcome_reason: null,
    ended_at: null,
  };
  stage.codex_jobs.push(
    {
      ...agyJob,
      unit_id: "docs-pass",
      invocation_id: "inv-0a1b2c3d4e5f60718293a4b5c6d7e8f9",
      phase: "running",
      thread_id: "37c1f8fb-5be4-4d0e-9a51-0c2f6e1d8b47",
    },
    {
      ...agyJob,
      unit_id: "docs-index",
      invocation_id: "inv-9f8e7d6c5b4a39281706f5e4d3c2b1a0",
      phase: "admitted",
      started_at: new Date().toISOString(),
      thread_id: null,
    },
  );
}

it("an agy worker has its own lane and a job without a session its own row", () => {
  renderTokens("server", addAgyWorkers);

  const lane = screen
    .getAllByTestId("token-lane")
    .find((candidate) => candidate.dataset.agentId === AGENT_ID);
  if (!lane) throw new Error(`no token lane for ${AGENT_ID}`);
  expect(lane.dataset.provider).toBe("agy");
  expect(within(lane).getByRole("img", { name: "Agy" })).toBeTruthy();

  const row = screen
    .getAllByTestId("codex-job-row")
    .find((candidate) => candidate.textContent?.includes("docs-index"));
  if (!row) throw new Error("no job row for docs-index");
  expect(row.dataset.provider).toBe("agy");
  expect(row.textContent).toContain("running");
  expect(row.textContent).toContain("no session");
});
