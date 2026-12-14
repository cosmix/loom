import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { afterEach, expect, it } from "vitest";

import fixtureJson from "@/api/fixtures/snapshot.json";
import { snapshotSchema } from "@/api/schema";
import { StageTokens } from "@/components/stage-tokens";
import { applySnapshot } from "@/state/apply";

afterEach(cleanup);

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

it("a codex job whose thread has no token lane awaits its rollout", () => {
  renderTokens("server", (raw) => {
    const stage = raw.status.stages.find((candidate) => candidate.id === "server");
    const job = stage?.codex_jobs.find((candidate) => candidate.unit_id === "hex-lint");
    if (!job) throw new Error("fixture lost the hex-lint job of stage server");
    job.thread_id = "0f0e0d0c-0b0a-7908-8070-605040302010";
  });

  const row = screen.getByTestId("codex-job-row");
  expect(row.textContent).toContain("awaiting rollout");
  expect(row.textContent).not.toContain("no thread");
});
