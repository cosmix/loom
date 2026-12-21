import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { afterEach, describe, expect, it } from "vitest";

import fixtureJson from "@/api/fixtures/snapshot.json";
import { snapshotSchema } from "@/api/schema";
import { StageTokens } from "@/components/stage-tokens";
import { applySnapshot } from "@/state/apply";

afterEach(cleanup);

function renderTokens(stageId: string, mutate?: (raw: typeof fixtureJson) => void) {
  const raw = structuredClone(fixtureJson);
  mutate?.(raw);
  const store = createStore();
  applySnapshot(store, snapshotSchema.parse(raw));
  render(
    <Provider store={store}>
      <StageTokens stageId={stageId} />
    </Provider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "tokens" }));
}

describe("StageTokens codex jobs and effort", () => {
  it("titles the codex lane by its unit id and shows each lane's effort after its model", () => {
    renderTokens("server");

    const lanes = screen.getAllByTestId("token-lane");
    const codex = lanes[2] as HTMLElement;
    expect(within(codex).getByText("hex-test", { exact: true })).toBeTruthy();
    expect(within(codex).getByText("codex", { exact: true })).toBeTruthy();
    expect(codex.textContent).not.toContain("codex job");
    expect(codex.textContent).toContain("gpt-6.2-sol/xhigh · codex-01a1396b");
    expect(lanes[1]?.textContent).toContain("claude-sonnet-5-6/medium · a04baa183f888b773");
  });

  it("joins a codex lane to its job: outcome chip with its reason, run time and deadline", () => {
    renderTokens("server");

    const meta = within(screen.getAllByTestId("token-lane")[2] as HTMLElement).getByTestId(
      "codex-job-meta",
    );
    const chip = within(meta).getByText("succeeded");
    expect(chip.getAttribute("title")).toBe("turn completed");
    expect(chip.classList).toContain("tone-completed");
    expect(meta.textContent).toContain("23s / 25m");
  });

  it("shows a job that never got a thread as its own row with no token usage", () => {
    renderTokens("server");

    const row = screen.getByTestId("codex-job-row");
    expect(row.textContent).toContain("hex-lint");
    expect(row.textContent).toContain("gpt-6.2-sol/xhigh · no thread");
    const chip = within(row).getByText("failed");
    expect(chip.getAttribute("title")).toBe("codex exited before starting a thread");
    expect(chip.classList).toContain("tone-blocked");
    expect(row.textContent).toContain("2s / 25m");
    expect(row.textContent).toContain("—");
    expect(within(row).queryByRole("img", { name: /fresh tokens/ })).toBeNull();
    expect(row.dataset.provider).toBe("openai");
    expect(within(row).getByRole("img", { name: "OpenAI" })).toBeTruthy();
    expect(within(row).getByTestId("agent-dot").dataset.state).toBe("idle");
    expect(screen.getAllByTestId("token-lane")).toHaveLength(3);
  });

  it("says a job with a thread that no lane matches is awaiting its rollout", () => {
    renderTokens("server", (raw) => {
      const stage = raw.status.stages.find((candidate) => candidate.id === "server");
      const job = stage?.codex_jobs.find((candidate) => candidate.unit_id === "hex-lint");
      if (!job) throw new Error("fixture hex-lint job is missing");
      job.thread_id = "0f0e0d0c-0b0a-7908-8070-605040302010";
    });

    const row = screen.getByTestId("codex-job-row");
    expect(row.textContent).toContain("gpt-6.2-sol/xhigh · awaiting rollout");
    expect(row.textContent).not.toContain("no thread");
  });

  it("reads an agy job whose session has no lane yet as awaiting usage, with its own chip", () => {
    renderTokens("server", (raw) => {
      const stage = raw.status.stages.find((candidate) => candidate.id === "server");
      const job = stage?.codex_jobs.find((candidate) => candidate.unit_id === "hex-lint");
      if (!stage || !job) throw new Error("fixture hex-lint job is missing");
      Object.assign(job, {
        provider: "agy",
        unit_id: "docs-pass",
        thread_id: "0f0e0d0c-0b0a-7908-8070-605040302010",
      });
    });

    const row = screen.getByTestId("codex-job-row");
    expect(row.dataset.provider).toBe("agy");
    expect(row.textContent).toContain("docs-pass");
    expect(within(row).getByText("agy", { exact: true })).toBeTruthy();
    expect(within(row).queryByText("codex", { exact: true })).toBeNull();
    expect(row.textContent).toContain("· awaiting usage");
    expect(row.textContent).not.toContain("awaiting rollout");
    expect(within(row).getByRole("img", { name: "Agy" })).toBeTruthy();
  });

  it("keeps an agy row beside a codex row as its own provider, so no well joins them", () => {
    renderTokens("server", (raw) => {
      const stage = raw.status.stages.find((candidate) => candidate.id === "server");
      const job = stage?.codex_jobs.find((candidate) => candidate.unit_id === "hex-lint");
      if (!stage || !job) throw new Error("fixture hex-lint job is missing");
      (stage.codex_jobs as unknown[]).push({ ...job, provider: "agy", unit_id: "docs-index" });
    });

    const rows = screen.getAllByTestId("codex-job-row");
    expect(rows.map((row) => row.dataset.provider)).toEqual(["openai", "agy"]);
  });

  it("renders Codex and Claude lanes and the thread-less job as sibling rows", () => {
    renderTokens("server", (raw) => {
      const agents = raw.status.tokens.stages[0]?.agents;
      const lane = agents?.find((agent) => agent.unit_id !== null);
      if (!agents || !lane) throw new Error("fixture codex lane is missing");
      agents.push({ ...structuredClone(lane), id: "codex-02b2407c", unit_id: "hex-extra" });
    });

    const list = screen.getByRole("list");
    const rows = screen.getAllByRole("listitem");
    expect(rows).toHaveLength(5);
    expect(rows.map((row) => row.textContent)).toEqual([
      expect.stringContaining("main session"),
      expect.stringContaining("a04baa183f888b773"),
      expect.stringContaining("hex-test"),
      expect.stringContaining("hex-extra"),
      expect.stringContaining("hex-lint"),
    ]);
    expect(rows.every((row) => row.parentElement === list)).toBe(true);
    expect(rows.map((row) => row.dataset.provider)).toEqual([
      "claude",
      "claude",
      "openai",
      "openai",
      "openai",
    ]);
  });

  it("never shows a finished job's lane as live, however active its agent reads", () => {
    renderTokens("server", (raw) => {
      const job = raw.status.tokens.stages[0]?.agents[2];
      if (!job) throw new Error("fixture codex job is missing");
      job.active = true;
    });

    const dot = within(screen.getAllByTestId("token-lane")[2] as HTMLElement).getByTestId(
      "agent-dot",
    );
    expect(dot.dataset.state).toBe("idle");
    expect(dot.classList).not.toContain("dot-live");
  });

  it("shows no thread-less row for a stage without unthreaded jobs", () => {
    renderTokens("server", (raw) => {
      const job = raw.status.stages.find((stage) => stage.id === "server")?.codex_jobs;
      if (!job) throw new Error("fixture server stage is missing");
      job.splice(1, 1);
    });

    expect(screen.queryByTestId("codex-job-row")).toBeNull();
    expect(screen.getAllByTestId("token-lane")).toHaveLength(3);
  });
});
