import { cleanup, render, screen, within } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { afterEach, describe, expect, it } from "vitest";

import fixture from "@/api/fixtures/snapshot.json";
import { snapshotSchema } from "@/api/schema";
import { AgentsPanel } from "@/components/agents-panel";
import { applySnapshot } from "@/state/apply";

type Raw = {
  status: { tokens?: { bucket_secs: number; plan: { working: unknown; concurrency?: unknown } } };
};

const series = (at: Record<number, number>) =>
  Array.from({ length: 60 }, (_, index) => at[index] ?? 0);

/// The fixture with the plan's working series replaced, so the test does not
/// depend on what the fixture carries.
function renderWorking(working: unknown, bucketSecs?: number, legacy = false) {
  const raw = structuredClone(fixture) as unknown as Raw;
  raw.status.tokens!.plan.working = working;
  if (legacy) delete raw.status.tokens!.plan.concurrency;
  if (bucketSecs !== undefined) raw.status.tokens!.bucket_secs = bucketSecs;
  const store = createStore();
  applySnapshot(store, snapshotSchema.parse(raw));
  return render(
    <Provider store={store}>
      <AgentsPanel />
    </Provider>,
  );
}

afterEach(cleanup);

describe("AgentsPanel", () => {
  const working = {
    main: series({ 20: 1, 58: 1, 59: 1 }),
    subagent: series({ 20: 3, 59: 3 }),
    codex: series({ 59: 1 }),
    agy: series({}),
  };

  it("shows the agents working now with the split by kind", () => {
    renderWorking(working);

    const panel = screen.getByRole("region", { name: "Agents working" });
    expect(panel.textContent).toContain("working now");
    expect(within(panel).getByText("5", { selector: "span.text-3xl" })).toBeTruthy();
    const split = within(within(panel).getByRole("list", { name: "agents by kind" }));
    expect(split.getByText("Stage sessions").parentElement?.textContent).toBe("Stage sessions1");
    expect(split.getByText("Claude").parentElement?.textContent).toBe("Claude3");
    expect(split.getByText("Codex").parentElement?.textContent).toBe("Codex1");
    expect(split.getByText("Agy").parentElement?.textContent).toBe("Agy0");
  });

  it("keeps the run peak and average distinct from the recent peak", () => {
    renderWorking(working);
    const header = screen.getByRole("group", { name: "Agent concurrency" });
    expect([...header.querySelectorAll("dd")].map((node) => node.textContent)).toEqual([
      "5",
      "5.3",
      "12",
    ]);
    const dial = header.querySelector(".agent-arc");
    expect(dial?.querySelectorAll('line[stroke-opacity="1"]')).toHaveLength(20);
    expect(dial?.querySelector("g[transform]")?.getAttribute("transform")).toBe(
      "rotate(-14.5 80 80)",
    );
    expect(screen.getByText(/^Peak/, { selector: "p" }).textContent).toBe("Peak 5 · now");
  });

  it("keeps run figures visible when the recent window is idle", () => {
    renderWorking({ main: series({}), subagent: series({}), codex: series({}), agy: series({}) });
    const header = screen.getByRole("group", { name: "Agent concurrency" });
    expect([...header.querySelectorAll("dd")].map((node) => node.textContent)).toEqual([
      "0",
      "5.3",
      "12",
    ]);
  });

  it("never substitutes a rolling peak for missing run history", () => {
    renderWorking(working, 30, true);
    expect(document.querySelector(".agent-arc")).toBeNull();
    const header = screen.getByRole("group", { name: "Agent concurrency" });
    expect([...header.querySelectorAll("dd")].map((node) => node.textContent)).toEqual([
      "5",
      "—",
      "—",
    ]);
  });

  it("mutes a kind at zero", () => {
    renderWorking({
      main: series({ 59: 2 }),
      subagent: series({}),
      codex: series({}),
      agy: series({}),
    });

    const split = screen.getByRole("list", { name: "agents by kind" });
    const items = within(split).getAllByRole("listitem");
    expect(items[0]?.className).not.toContain("text-muted-foreground");
    expect(items[1]?.className).toContain("text-muted-foreground");
    expect(items[2]?.className).toContain("text-muted-foreground");
    expect(items[3]?.className).toContain("text-muted-foreground");
  });

  it("exposes the counts, the peak and when it was as a text summary", () => {
    renderWorking(working);

    const chart = screen.getByRole("img", { name: /agents working now/ });
    expect(chart.getAttribute("aria-label")).toBe(
      "5 agents working now: 1 stage session, 3 Claude workers, 1 Codex worker, 0 Agy workers. " +
        "Peak in the last 30 minutes: 5, now.",
    );
    expect(chart.querySelectorAll("rect")).toHaveLength(2 + 1 + 3);
    expect(screen.getByText(/^Peak/, { selector: "p" }).textContent).toBe("Peak 5 · now");
  });

  it("reports an older peak by how long ago it was", () => {
    renderWorking({
      main: series({ 40: 4, 59: 1 }),
      subagent: series({}),
      codex: series({}),
      agy: series({}),
    });

    expect(screen.getByText(/^Peak/, { selector: "p" }).textContent).toBe("Peak 4 · 10 min ago");
  });

  it("shows 0 and a flat chart when no agent worked", () => {
    renderWorking({ main: series({}), subagent: series({}), codex: series({}), agy: series({}) });

    const panel = screen.getByRole("region", { name: "Agents working" });
    expect(within(panel).getByText("0", { selector: "span.text-3xl" })).toBeTruthy();
    expect(panel.querySelectorAll("rect")).toHaveLength(0);
    expect(panel.textContent).toContain("No agent worked in this window");
    expect(screen.getByRole("img").getAttribute("aria-label")).toContain("0 agents working now");
  });

  it("keeps a lone worker beside many Claude workers visible without moving the bar's top", () => {
    renderWorking({
      main: series({}),
      subagent: series({ 59: 40 }),
      codex: series({ 59: 1 }),
      agy: series({}),
    });

    const rects = [...screen.getByRole("img").querySelectorAll("rect")];
    const heights = rects.map((rect) => Number(rect.getAttribute("height")));
    const codex = rects.find((rect) => rect.getAttribute("data-kind") === "codex");
    expect(Number(codex?.getAttribute("height"))).toBeGreaterThanOrEqual(2);
    expect(Math.min(...heights)).toBeGreaterThanOrEqual(2);
    const top = Math.min(...rects.map((rect) => Number(rect.getAttribute("y"))));
    expect(top).toBeCloseTo(0, 6);
  });

  it("counts agy workers beside the other kinds", () => {
    renderWorking({
      main: series({ 20: 1, 58: 1, 59: 1 }),
      subagent: series({ 20: 3, 59: 3 }),
      codex: series({ 59: 1 }),
      agy: series({ 40: 4, 59: 2 }),
    });

    const panel = screen.getByRole("region", { name: "Agents working" });
    expect(within(panel).getByText("7", { selector: "span.text-3xl" })).toBeTruthy();
    const split = within(within(panel).getByRole("list", { name: "agents by kind" }));
    const agyItem = split.getByText("Agy").parentElement;
    expect(agyItem?.textContent).toBe("Agy2");
    expect(agyItem?.className).not.toContain("text-muted-foreground");
    const chart = screen.getByRole("img", { name: /agents working now/ });
    expect(chart.getAttribute("aria-label")).toBe(
      "7 agents working now: 1 stage session, 3 Claude workers, 1 Codex worker, 2 Agy workers. " +
        "Peak in the last 30 minutes: 7, now.",
    );
    expect(screen.getByText(/^Peak/, { selector: "p" }).textContent).toBe("Peak 7 · now");
    expect(chart.querySelectorAll("rect")).toHaveLength(8);
    const agy = [...chart.querySelectorAll('rect[data-kind="agy"]')];
    expect(agy.map((rect) => rect.getAttribute("data-count"))).toEqual(["4", "2"]);
    for (const rect of agy) expect(rect.getAttribute("fill")).toBe("var(--series-2)");
    expect(agy[1]?.parentElement?.textContent ?? "").toContain("2 Agy workers");
  });

  it("a lone agy worker stays visible beside many Claude workers", () => {
    renderWorking({
      main: series({}),
      subagent: series({ 59: 40 }),
      codex: series({}),
      agy: series({ 59: 1 }),
    });

    const rects = [...screen.getByRole("img").querySelectorAll("rect")];
    const agy = rects.find((rect) => rect.getAttribute("data-kind") === "agy");
    expect(Number(agy?.getAttribute("height"))).toBeGreaterThanOrEqual(2);
  });

  it("words the window and its axis from the bucket length", () => {
    renderWorking(working, 60);

    const panel = screen.getByRole("region", { name: "Agents working" });
    expect(panel.textContent).toContain("last 1 h");
    for (const label of ["−1h", "−30m", "now"]) expect(within(panel).getByText(label)).toBeTruthy();
    expect(screen.getByRole("img").getAttribute("aria-label")).toContain(
      "Peak in the last 1 hour:",
    );
  });

  it("renders nothing without a token block", () => {
    const raw = structuredClone(fixture) as unknown as Raw;
    delete raw.status.tokens;
    const store = createStore();
    applySnapshot(store, snapshotSchema.parse(raw));

    const { container } = render(
      <Provider store={store}>
        <AgentsPanel />
      </Provider>,
    );

    expect(container.firstChild).toBeNull();
  });
});
