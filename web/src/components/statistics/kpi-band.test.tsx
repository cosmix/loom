import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { StatsView } from "@/lib/statistics/view";

import { KpiBand } from "./kpi-band";

function view(overrides: Record<string, unknown> = {}): StatsView {
  return {
    unit: "tokens",
    unitLabel: "Fresh tokens",
    unpriced: [],
    models: [],
    window: { days: 7 },
    kinds: { cache_read: 4200 },
    kpis: {
      plans: { current: 3, previous: 2 },
      agentSecs: { current: 5400, previous: 5400 },
      activeHours: 1,
      parallel: 1.5,
      value: { current: 12_000, previous: 24_000 },
      perHour: { current: 12_000, previous: null },
      cacheHit: { current: 0.8, previous: 0.9 },
      friction: { current: 0.125, previous: 0.1 },
    },
    ...overrides,
  } as unknown as StatsView;
}

/// The text of the tile whose label is `label`.
function tile(label: string): HTMLElement {
  return screen.getByText(label).parentElement!;
}

afterEach(cleanup);

describe("statistics totals", () => {
  it("shows six figures with the direction of each change as a word", () => {
    render(<KpiBand view={view()} />);

    expect(screen.getByRole("group", { name: "Totals" }).children).toHaveLength(6);
    expect(tile("Plans active").textContent).toContain("up 50%");
    expect(tile("Plans active").textContent).toContain("vs the 7 days before");
    expect(tile("Agent time").textContent).toContain("1h 30m");
    expect(tile("Agent time").textContent).toContain("in 1 active hour · 1.5× parallel");
    expect(tile("Fresh tokens").textContent).toContain("12.0k");
    expect(tile("Cache hit").textContent).toContain("down 10.0 pts");
    expect(tile("Friction").textContent).toContain("12.5%");
    expect(tile("Fresh per active hour").textContent).not.toContain("before");
  });

  it("names the period against every tile that shows a change, the counting ones too", () => {
    render(<KpiBand view={view()} />);

    for (const label of ["Agent time", "Cache hit", "Friction"]) {
      expect(tile(label).textContent).toContain("vs the 7 days before");
    }
    expect(tile("Cache hit").textContent).toContain("4.2k read from cache");
  });

  it("calls a fall in spend and a rise in friction by what they are worth", () => {
    render(<KpiBand view={view()} />);
    const verdict = (label: string) =>
      tile(label).querySelector("[data-verdict]")!.getAttribute("data-verdict");

    expect(verdict("Fresh tokens")).toBe("good");
    expect(verdict("Friction")).toBe("bad");
    expect(verdict("Plans active")).toBe("good");
    expect(verdict("Agent time")).toBe("flat");
  });

  it("names no comparison where a change from nothing leaves no figure to show", () => {
    const base = view();
    render(<KpiBand view={view({ kpis: { ...base.kpis, plans: { current: 3, previous: 0 } } })} />);

    expect(tile("Plans active").textContent).not.toContain("vs");
    expect(tile("Plans active").querySelector("[data-verdict]")).toBeNull();
    expect(tile("Fresh tokens").textContent).toContain("vs the 7 days before");
  });

  it("names no comparison on a cost whose earlier period may hold an unrated model", () => {
    const base = view();
    render(
      <KpiBand
        view={view({
          unit: "cost",
          unitLabel: "Cost at your rates",
          unpriced: ["unrated"],
          models: [{ model: "rated" }, { model: "unrated" }],
          kpis: {
            ...base.kpis,
            value: { current: 5, previous: 0 },
            perHour: { current: 5, previous: 0 },
          },
        })}
      />,
    );

    expect(tile("Cost at your rates").textContent).not.toContain("vs");
    expect(tile("Cost per active hour").textContent).not.toContain("vs");
    expect(tile("Plans active").textContent).toContain("vs the 7 days before");
  });

  it("shows no spend at all while no model has a rate", () => {
    const base = view();
    render(
      <KpiBand
        view={view({
          unit: "cost",
          unitLabel: "Cost at your rates",
          unpriced: ["claude-sonnet-5-5"],
          models: [{ model: "claude-sonnet-5-5" }],
          kpis: { ...base.kpis, value: { current: 0, previous: 0 } },
        })}
      />,
    );

    expect(tile("Cost at your rates").textContent).toContain("—");
    expect(tile("Cost per active hour").textContent).toContain("—");
    expect(tile("Cost at your rates").textContent).not.toContain("$");
  });
});
