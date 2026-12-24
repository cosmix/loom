import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { afterEach, describe, expect, it } from "vitest";

import fixtureJson from "@/api/fixtures/snapshot.json";
import { snapshotSchema } from "@/api/schema";
import { StageTokens } from "@/components/stage-tokens";
import { applySnapshot } from "@/state/apply";

afterEach(cleanup);

function renderTokens(stageId: string, mutate?: (raw: typeof fixtureJson) => void, open = true) {
  const raw = structuredClone(fixtureJson);
  mutate?.(raw);
  const store = createStore();
  applySnapshot(store, snapshotSchema.parse(raw));
  const view = render(
    <Provider store={store}>
      <StageTokens stageId={stageId} />
    </Provider>,
  );
  if (open) fireEvent.click(screen.getByRole("button", { name: "tokens" }));
  return { raw, store, ...view };
}

describe("StageTokens", () => {
  it("folds to the four chips, unchanged from the open view, until opened, then keeps the reader's choice", () => {
    const { store, raw } = renderTokens("server", undefined, false);

    const toggle = screen.getByRole("button", { name: "tokens" });
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    for (const name of [
      "fresh rate, last 30 min",
      "fresh so far, last 30 min",
      "cache hit per 30 s, last 30 min",
      "agents live, last 30 min",
    ]) {
      expect(screen.getAllByRole("img", { name })).toHaveLength(1);
    }
    for (const label of ["fresh, 5 min avg", "fresh so far", "cache hit", "agents live"]) {
      expect(screen.getByText(label)).toBeTruthy();
    }
    expect(screen.queryAllByTestId("token-lane")).toHaveLength(0);
    expect(screen.queryByText("30 s cells")).toBeNull();
    const chips = () => screen.getByText("fresh, 5 min avg").closest(".grid")?.outerHTML;
    const foldedChips = chips();

    fireEvent.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    expect(chips()).toBe(foldedChips);
    expect(screen.getAllByTestId("token-lane")).toHaveLength(3);
    expect(screen.getByText("agents live")).toBeTruthy();
    expect(screen.getByText("30 s cells")).toBeTruthy();

    act(() => applySnapshot(store, snapshotSchema.parse(raw)));
    expect(screen.getAllByTestId("token-lane")).toHaveLength(3);

    fireEvent.click(toggle);
    expect(screen.queryAllByTestId("token-lane")).toHaveLength(0);
  });

  it("renders one lane per agent with a codex marker on the codex job", () => {
    renderTokens("server");

    const lanes = screen.getAllByTestId("token-lane");
    expect(lanes).toHaveLength(3);
    expect(lanes.filter((lane) => lane.textContent?.includes("codex"))).toHaveLength(1);
    expect(lanes[0]?.textContent).toContain("main session");
    expect(lanes[0]?.textContent).toContain("claude-opus-5-6/high · main-01ed9f4c");
    expect(lanes[0]?.textContent).not.toMatch(/\b(live|idle)\b/);
    const dot = within(lanes[0] as HTMLElement).getByRole("img", { name: "live" });
    expect(dot.dataset.state).toBe("live");
    expect(dot.classList).toContain("dot-live");
  });

  it("leads every lane with its vendor's mark and marks the codex lane's provider", () => {
    renderTokens("server");

    const lanes = screen.getAllByTestId("token-lane");
    const marks = lanes.map((lane) => {
      const named = within(lane).queryAllByRole("img", { name: /^(Claude|OpenAI)$/ });
      expect(named).toHaveLength(1);
      return named[0]?.querySelector("title")?.textContent;
    });
    expect(marks).toEqual(["Claude", "Claude", "OpenAI"]);
    expect(lanes.map((lane) => lane.dataset.provider)).toEqual(["claude", "claude", "openai"]);
    for (const lane of lanes) {
      const mark = within(lane).getByRole("img", { name: /^(Claude|OpenAI)$/ });
      expect(mark.hasAttribute("aria-label")).toBe(false);
      // The live-state dot is seated on the mark: both share one wrapper.
      expect(within(lane).getByTestId("agent-dot").parentElement).toBe(mark.parentElement);
    }
  });

  it("draws a live lane's mark in the foreground colour and an idle lane's muted", () => {
    renderTokens("server", (raw) => {
      const agent = raw.status.tokens.stages[0]?.agents[1];
      if (!agent) throw new Error("fixture subagent is missing");
      agent.active = false;
    });

    const [live, idle] = screen
      .getAllByTestId("token-lane")
      .slice(0, 2)
      .map((lane) => ({
        mark: within(lane).getByRole("img", { name: "Claude" }),
        dot: within(lane).getByTestId("agent-dot"),
      }));
    expect(live?.dot.dataset.state).toBe("live");
    expect(live?.mark.classList).toContain("text-foreground");
    expect(idle?.dot.dataset.state).toBe("idle");
    expect(idle?.dot.getAttribute("aria-label")).toBe("idle");
    expect(idle?.mark.classList).toContain("text-muted-foreground");
  });

  it("keeps the model whole before the agent id, which truncates on one line", () => {
    renderTokens("server");

    const lane = within(screen.getAllByTestId("token-lane")[0] as HTMLElement);
    const model = lane.getByText("claude-opus-5-6/high", { exact: true });
    const id = lane.getByText("main-01ed9f4c", { exact: true });
    expect(model.compareDocumentPosition(id) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(model.classList).toContain("shrink-0");
    expect(model.classList).not.toContain("truncate");
    expect(model.parentElement).toBe(id.parentElement);
    for (const className of ["flex", "min-w-0", "items-baseline"]) {
      expect(model.parentElement?.classList).toContain(className);
    }
    for (const className of ["truncate", "min-w-0"]) {
      expect(id.classList).toContain(className);
    }
    expect(id.classList).not.toContain("wrap-anywhere");
    expect(id.getAttribute("title")).toBe("main-01ed9f4c");
  });

  it("gives the agent id its full value as a hover title", () => {
    const fullId = "main-01ed9f4c-very-long-session-identifier";
    renderTokens("server", (raw) => {
      const agent = raw.status.tokens.stages[0]?.agents[0];
      if (!agent) throw new Error("fixture main agent is missing");
      agent.id = fullId;
    });

    const lane = within(screen.getAllByTestId("token-lane")[0] as HTMLElement);
    expect(lane.getByText(fullId, { exact: true }).getAttribute("title")).toBe(fullId);
  });

  it("keeps every strip at one width of 60 to 120 cells, newest on the right", () => {
    const cellCounts = (stageSeries: number[]) => {
      renderTokens("server", (raw) => {
        const stage = raw.status.tokens.stages[0];
        if (!stage) throw new Error("fixture server stage is missing");
        stage.series = stageSeries;
        for (const agent of stage.agents) agent.series = [...stageSeries];
      });
      const strips = screen
        .getAllByTestId("token-lane")
        .map((lane) => within(lane).getByRole("img", { name: /last (30|60) min/ }));
      cleanup();
      return strips;
    };

    expect(cellCounts([0, 0, 7]).every((strip) => strip.children.length === 60)).toBe(true);
    const full = cellCounts(Array<number>(500).fill(3));
    expect(full.every((strip) => strip.children.length === 120)).toBe(true);
    expect(full[0]?.getAttribute("aria-label")).toContain("last 60 min");

    const [young] = cellCounts([0, 0, 7]);
    const levels = Array.from(young?.children ?? [], (cell) => cell.getAttribute("data-level"));
    expect(levels.slice(0, 57).every((level) => level === "0")).toBe(true);
    expect(levels[59]).toBe("4");
  });

  it("shows the four chips from the stage flow", () => {
    renderTokens("server");

    const section = screen.getByRole("region", { name: "stage tokens" });
    expect(within(section).getByText("43.2k/m")).toBeTruthy();
    expect(within(section).getByText("2.23M")).toBeTruthy();
    expect(within(section).getByText("93.1%")).toBeTruthy();
    expect(within(section).getByText("3 of 3")).toBeTruthy();
  });

  it("labels the legend with the shared lane scale and updates it with the snapshot", () => {
    const { store, raw } = renderTokens("server", (snapshot) => {
      const stage = snapshot.status.tokens.stages[0];
      if (!stage) throw new Error("fixture server stage is missing");
      stage.series = [1200];
      for (const agent of stage.agents) agent.series = [800];
    });

    const legend = screen.getByRole("img", {
      name: "intensity, 0 to 1200 fresh tokens per 30 s",
    });
    expect(legend.previousElementSibling?.textContent).toBe("0");
    expect(legend.nextElementSibling?.textContent).toBe("1.2k");
    for (const label of [legend.previousElementSibling, legend.nextElementSibling]) {
      expect(label?.classList).toContain("font-mono");
      expect(label?.classList).toContain("tabular-nums");
    }

    const next = structuredClone(raw);
    // applySnapshot rejects equal or older timestamps as repeated frames.
    next.generated_at = new Date(Date.parse(raw.generated_at) + 1000).toISOString();
    const stage = next.status.tokens.stages[0];
    const agent = stage?.agents[0];
    if (!stage || !agent) throw new Error("fixture server stage or agent is missing");
    stage.series = [2200];
    agent.series = [12500];
    act(() => applySnapshot(store, snapshotSchema.parse(next)));

    expect(screen.getByRole("img", { name: "intensity, 0 to 12500 fresh tokens per 30 s" })).toBe(
      legend,
    );
    expect(legend.previousElementSibling?.textContent).toBe("0");
    expect(legend.nextElementSibling?.textContent).toBe("12.5k");
  });

  it("shows zero on both ends of the legend when every series is zero", () => {
    renderTokens("server", (raw) => {
      const stage = raw.status.tokens.stages[0];
      if (!stage) throw new Error("fixture server stage is missing");
      stage.series = [0];
      for (const agent of stage.agents) agent.series = [0];
    });

    const legend = screen.getByRole("img", {
      name: "intensity, 0 to 0 fresh tokens per 30 s",
    });
    expect(legend.previousElementSibling?.textContent).toBe("0");
    expect(legend.nextElementSibling?.textContent).toBe("0");
  });

  it("draws one trend under each chip, named for its statistic", () => {
    renderTokens("server");

    const section = screen.getByRole("region", { name: "stage tokens" });
    for (const label of [
      "fresh rate, last 30 min",
      "fresh so far, last 30 min",
      "cache hit per 30 s, last 30 min",
      "agents live, last 30 min",
    ]) {
      expect(within(section).getAllByRole("img", { name: label })).toHaveLength(1);
    }
  });

  it("draws the agents live trend from the stage's live series, ending at the chip's count", () => {
    const { raw } = renderTokens("server", (raw) => {
      const flow = raw.status.tokens.stages[0];
      if (!flow) throw new Error("fixture stage flow is missing");
      flow.live_series = [...Array<number>(118).fill(0), 6, 3];
    });

    const active = raw.status.tokens.stages[0]?.agents.filter((agent) => agent.active).length;
    expect(active).toBe(3);
    expect(screen.getByText("3 of 3")).toBeTruthy();
    const trend = screen.getByRole("img", { name: "agents live, last 30 min" });
    // 20 units tall: the peak of 6 touches the top and the newest 3 sits half way.
    const line = trend.querySelector("path")?.getAttribute("d") ?? "";
    expect(line).toMatch(/^M 0 20 /);
    expect(line).toContain(" 0 L 96 10 ");
  });

  it("reads idle and the rate dash from the active flag, not the series", () => {
    renderTokens("server", (raw) => {
      const agent = raw.status.tokens.stages[0]?.agents[2];
      if (!agent) throw new Error("fixture codex agent is missing");
      agent.active = false;
      agent.series = [4];
    });

    const lane = screen.getAllByTestId("token-lane")[2];
    expect(lane?.textContent).not.toMatch(/\b(live|idle)\b/);
    expect(lane?.textContent).toContain("—");
    const dot = within(lane as HTMLElement).getByRole("img", { name: "idle" });
    expect(dot.dataset.state).toBe("idle");
    expect(dot.classList).not.toContain("dot-live");
    expect(screen.getByText("2 of 3")).toBeTruthy();
  });

  it("lights a lane for an agent active only 40 minutes ago", () => {
    renderTokens("server", (raw) => {
      const agent = raw.status.tokens.stages[0]?.agents[0];
      if (!agent) throw new Error("fixture main agent is missing");
      const series = Array<number>(120).fill(0);
      series[120 - 80] = 9; // 80 buckets of 30 s back
      agent.series = series;
    });

    const lane = screen.getAllByTestId("token-lane")[0] as HTMLElement;
    const strip = within(lane).getByRole("img", { name: /last 60 min/ });
    expect(strip.children).toHaveLength(120);
    expect(strip.children[40]?.getAttribute("data-level")).not.toBe("0");
  });

  it("folds all-zero Claude and Codex lanes under one earlier-agents row", () => {
    renderTokens("server", (raw) => {
      const agents = raw.status.tokens.stages[0]?.agents;
      if (!agents) throw new Error("fixture agents are missing");
      agents[0]!.series = [0, 0, 0];
      agents[2]!.series = [0, 0];
    });

    expect(screen.getAllByTestId("token-lane")).toHaveLength(1);
    const fold = screen.getByTestId("earlier-agents");
    expect(fold.textContent).toContain("2 earlier agents");
    expect(screen.queryAllByTestId("earlier-agent")).toHaveLength(0);
    fireEvent.click(within(fold).getByRole("button"));
    const items = screen.getAllByTestId("earlier-agent");
    expect(items).toHaveLength(2);
    expect(items[0]?.textContent).toContain("main session");
    expect(items[1]?.textContent).toContain("hex-test");
    expect(items[1]?.textContent).toContain("succeeded");
    expect(within(fold).queryAllByRole("img", { name: /fresh tokens/ })).toHaveLength(0);
  });

  it("renders a 200k-value series without throwing", () => {
    const long = Array<number>(200_000).fill(0);
    long[199_999] = 5;

    expect(() =>
      renderTokens("server", (raw) => {
        const stage = raw.status.tokens.stages[0];
        if (!stage) throw new Error("fixture server stage is missing");
        stage.series = [...long];
        for (const agent of stage.agents) agent.series = [...long];
      }),
    ).not.toThrow();
    expect(screen.getAllByTestId("token-lane")).toHaveLength(3);
  });

  it("renders nothing for a stage without a flow", () => {
    renderTokens("not-a-stage", undefined, false);

    expect(screen.queryByRole("region", { name: "stage tokens" })).toBeNull();
    expect(screen.queryAllByTestId("token-lane")).toHaveLength(0);
  });
});
