import { cleanup, render, screen, within } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { afterEach, describe, expect, it } from "vitest";

import fixture from "@/api/fixtures/snapshot.json";
import { snapshotSchema } from "@/api/schema";
import { TokenLine } from "@/components/header-lines";
import { TokenFlowPanel } from "@/components/token-flow-panel";
import { distance } from "@/lib/model-color";
import { applySnapshot } from "@/state/apply";

function renderWith(raw: unknown, ui: React.ReactNode) {
  const store = createStore();
  applySnapshot(store, snapshotSchema.parse(raw));
  return render(<Provider store={store}>{ui}</Provider>);
}

function withoutTokens(): unknown {
  const raw = structuredClone(fixture) as unknown as { status: Record<string, unknown> };
  delete raw.status.tokens;
  return raw;
}

afterEach(cleanup);

describe("TokenFlowPanel", () => {
  it("shows the plan rate, the mix and the per-model rates from the fixture", () => {
    renderWith(fixture, <TokenFlowPanel />);

    const panel = screen.getByRole("region", { name: "Token flow" });
    expect(panel.textContent).toContain("43.2k");
    expect(panel.textContent).toContain("5 min avg");
    for (const label of ["uncached input", "cache write", "output", "cache read"]) {
      expect(within(panel).getByText(label)).toBeTruthy();
    }
    const legend = within(screen.getByRole("list", { name: "models" }));
    expect(legend.getByText("claude-opus-5-6")).toBeTruthy();
    expect(within(panel).getByText("server")).toBeTruthy();
    for (const label of ["−30m", "−15m", "now"]) {
      expect(panel.textContent).toContain(label);
    }
  });

  it("keeps the raw input row apart from the fresh headline", () => {
    renderWith(fixture, <TokenFlowPanel />);

    const panel = screen.getByRole("region", { name: "Token flow" });
    expect(within(panel).queryByText("fresh input")).toBeNull();
    expect(within(panel).getByText("fresh / min")).toBeTruthy();
  });

  it("explains the uncached input row in a tooltip", () => {
    renderWith(fixture, <TokenFlowPanel />);

    const label = screen.getByText("uncached input");
    expect(label.closest("dt")?.getAttribute("title")).toContain("prompt cache");
  });

  it("pairs each raw rate with its share of weighted cost", () => {
    renderWith(fixture, <TokenFlowPanel />);
    const mix = screen.getByLabelText("token mix per minute, weighted by cost");
    const expected = [
      ["uncached input", "2.0k/m", "1%"],
      ["cache write", "36.0k/m", "34%"],
      ["output", "5.2k/m", "20%"],
      ["cache read", "600k/m", "45%"],
    ] as const;
    for (const [label, rate, share] of expected) {
      const item = within(mix).getByText(label).closest("dt")!.parentElement!;
      const [amount, cost] = within(item).getAllByRole("definition");
      expect(amount.textContent).toBe(rate);
      expect(cost.textContent).toBe(`${share} of weighted cost`);
    }
    expect(screen.getByText("1 tile = 1% of cost").title).toContain("cache read ×0.1");
  });

  it("splits 100 tiles by exact weighted share even for cache-heavy usage", () => {
    const { container } = renderWith(fixture, <TokenFlowPanel />);
    const cells = container.querySelectorAll<HTMLElement>("[data-token-type]");
    const tiles = new Set([...cells].map((cell) => cell.parentElement));
    expect(tiles.size).toBe(100);
    const widths = new Map<string, number>();
    for (const cell of cells) {
      const key = cell.dataset.tokenType!;
      widths.set(key, (widths.get(key) ?? 0) + parseFloat(cell.style.width));
    }
    // Per-minute weighted thousands: 2 input, 45 writes, 26 output, 60 reads.
    expect(widths.get("input")! / 100).toBeCloseTo(200 / 133);
    expect(widths.get("cache_write")! / 100).toBeCloseTo(4500 / 133);
    expect(widths.get("output")! / 100).toBeCloseTo(2600 / 133);
    expect(widths.get("cache_read")! / 100).toBeCloseTo(6000 / 133);
  });

  it("distinguishes tiny rates from zero even when cache reads dominate", () => {
    const raw = structuredClone(fixture);
    raw.status.tokens.plan.rate = { input: 1, output: 0, cache_write: 0, cache_read: 1_000_000 };
    renderWith(raw, <TokenFlowPanel />);
    const mix = screen.getByLabelText("token mix per minute, weighted by cost");
    expect(within(mix).getByText("<1%")).toBeTruthy();
    expect(within(mix).getByText(">99%")).toBeTruthy();
    expect(within(mix).getAllByText("0%")).toHaveLength(2);
    expect(document.querySelectorAll('[data-token-type="input"]')).toHaveLength(1);
  });

  it("keeps all four shares at zero while idle", () => {
    const raw = structuredClone(fixture);
    raw.status.tokens.plan.rate = { input: 0, output: 0, cache_write: 0, cache_read: 0 };
    renderWith(raw, <TokenFlowPanel />);
    const mix = screen.getByLabelText("token mix per minute, weighted by cost");
    expect(within(mix).getAllByText("0%")).toHaveLength(4);
    expect(document.querySelector("[data-token-type]")).toBeNull();
  });

  it("captions the chart axis as per 30 s buckets", () => {
    renderWith(fixture, <TokenFlowPanel />);

    const panel = screen.getByRole("region", { name: "Token flow" });
    expect(within(panel).getByText("per 30 s")).toBeTruthy();
  });

  it("draws the chart at a fixed pixel height with HTML axis labels", () => {
    renderWith(fixture, <TokenFlowPanel />);

    const panel = screen.getByRole("region", { name: "Token flow" });
    const chart = within(panel).getByRole("img", { name: "fresh tokens per stage, last 30 min" });
    expect(chart.tagName.toLowerCase()).toBe("svg");
    expect(chart.getAttribute("height")).toBe("96");
    expect(chart.getAttribute("preserveAspectRatio")).toBe("none");
    expect(chart.querySelectorAll("text")).toHaveLength(0);
    expect(chart.querySelectorAll("rect").length).toBeGreaterThan(0);

    for (const label of ["per 30 s", "−30m", "−15m", "now", "21.6k"]) {
      const matches = within(panel).getAllByText(label);
      expect(matches.length).toBeGreaterThan(0);
      for (const match of matches) expect(match.closest("svg")).toBeNull();
    }
  });

  it("stacks stages in each bucket and leaves gaps between buckets", () => {
    const raw = structuredClone(fixture);
    const stages = raw.status.tokens.stages;
    const server = stages[0]!;
    server.series = [0, 5, 10];
    stages.push({ ...server, stage_id: "client", series: [30], agents: [] });
    renderWith(raw, <TokenFlowPanel />);
    const chart = screen.getByRole("img", { name: "fresh tokens per stage, last 30 min" });
    const bars = chart.querySelectorAll("rect");
    expect(bars).toHaveLength(3);
    const [previous, bottom, top] = Array.from(bars);
    const x = Number(bottom!.getAttribute("x"));
    const width = Number(bottom!.getAttribute("width"));
    expect(Number(previous!.getAttribute("x")) + width).toBeLessThan(x);
    expect(x + width / 2).toBeCloseTo((59.5 * 100) / 60);
    expect(Number(top!.getAttribute("x"))).toBe(x);
    expect(bottom!.getAttribute("y")).toBe("75");
    expect(bottom!.getAttribute("height")).toBe("25");
    expect(top!.getAttribute("y")).toBe("0");
    expect(top!.getAttribute("height")).toBe("75");
  });

  it("separates server and docs six positions apart in the plan and matches the legend", () => {
    const raw = structuredClone(fixture);
    const stages = raw.status.tokens.stages;
    const ids = ["server", "client", "docs"];
    stages.push(...ids.slice(1).map((stage_id) => ({ ...stages[0]!, stage_id, agents: [] })));
    renderWith(raw, <TokenFlowPanel />);
    const panel = screen.getByRole("region", { name: "Token flow" });
    const swatches = ids.map((id) => {
      const bar = panel.querySelector(`rect[data-stage="${id}"]`)!;
      const fill = bar.getAttribute("fill")!;
      const legend = within(panel).getByText(id).previousElementSibling as HTMLElement;
      expect(legend.style.background).toBe(fill);
      const match = /^oklch\(([\d.]+) 0.16 (\d+)\)$/.exec(fill)!;
      return { lightness: Number(match[1]), hue: Number(match[2]) };
    });
    for (const [i, swatch] of swatches.entries()) {
      for (const other of swatches.slice(i + 1)) {
        expect(distance(swatch, other)).toBeGreaterThanOrEqual(0.18);
      }
    }
  });

  it("keeps a stage's colour as other stages join the flow, never in a state tone", () => {
    const stageFill = (id: string) => {
      const chart = screen.getByRole("img", { name: "fresh tokens per stage, last 30 min" });
      return chart.querySelector(`rect[data-stage="${id}"]`)!.getAttribute("fill");
    };
    renderWith(fixture, <TokenFlowPanel />);
    const serverAlone = stageFill("server");
    cleanup();
    // The tracker publishes stages in id order, so "client" comes before "server".
    const raw = structuredClone(fixture) as unknown as {
      status: { tokens: { stages: Array<{ stage_id: string; agents: unknown[] }> } };
    };
    const [server] = raw.status.tokens.stages;
    raw.status.tokens.stages.unshift({
      ...structuredClone(server!),
      stage_id: "client",
      agents: [],
    });
    renderWith(raw, <TokenFlowPanel />);
    const client = stageFill("client");
    const serverJoined = stageFill("server");

    expect(serverJoined).toBe(serverAlone);
    expect(client).not.toBe(serverJoined);
    for (const fill of [client, serverJoined]) expect(fill).not.toMatch(/--tone-/);
  });

  it("leaves the cache hit to the header rail", () => {
    renderWith(fixture, <TokenFlowPanel />);
    const panel = screen.getByRole("region", { name: "Token flow" });
    expect(panel.textContent).not.toContain("cache hit");
  });

  it("renders nothing without token data", () => {
    renderWith(withoutTokens(), <TokenFlowPanel />);
    expect(screen.queryByRole("region", { name: "Token flow" })).toBeNull();
  });
});

describe("TokenLine", () => {
  it("shows the plan total and cache hit without the fresh rate", () => {
    renderWith(fixture, <TokenLine />);

    const rail = screen.getByRole("region", { name: "tokens" });
    expect(rail.textContent).not.toContain("43.2k");
    expect(rail.textContent).toContain("2.23M");
    expect(rail.textContent).toContain("93%");
  });

  it("is absent without token data", () => {
    renderWith(withoutTokens(), <TokenLine />);
    expect(screen.queryByRole("region", { name: "tokens" })).toBeNull();
  });
});
