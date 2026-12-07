import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { StatsView } from "@/lib/statistics/view";

import { ModelMix } from "./model-mix";

const row = (model: string, effort: string | null, value: number, share: number) => ({
  model,
  effort,
  lane: "claude",
  value,
  share,
  cacheHit: null,
  color: "var(--series-1)",
});

function view(overrides: Record<string, unknown> = {}): StatsView {
  return {
    unit: "tokens",
    unitLabel: "Fresh tokens",
    unpriced: [],
    models: [row("haiku", null, 1000, 0.25), row("opus", "high", 3000, 0.75)],
    kinds: { input: 1000, cache_write: 2000, output: 1000, cache_read: 50_000 },
    ...overrides,
  } as unknown as StatsView;
}

function bodyRows(): string[][] {
  return within(screen.getByRole("table"))
    .getAllByRole("row")
    .slice(1)
    .map((line) =>
      within(line)
        .getAllByRole("cell")
        .map((cell) => cell.textContent!.trim()),
    );
}

afterEach(cleanup);

describe("statistics model mix", () => {
  it("ranks the models and writes model with effort", () => {
    render(<ModelMix view={view()} />);

    expect(bodyRows()).toEqual([
      ["opus/high", "claude", "3.0k", "75%", "—"],
      ["haiku", "claude", "1.0k", "25%", "—"],
    ]);
    const kinds = within(screen.getByRole("list", { name: "Token kinds" }));
    expect(kinds.getByText("50.0k")).toBeTruthy();
  });

  it("names a model without a rate as unpriced instead of costing it nothing", () => {
    render(
      <ModelMix
        view={view({
          unit: "cost",
          unitLabel: "Cost at your rates",
          unpriced: ["haiku"],
          models: [row("haiku", null, 0, 0), row("opus", "high", 3, 1)],
        })}
      />,
    );

    expect(bodyRows().map((cells) => cells[2])).toEqual(["$3.00", "unpriced"]);
  });
});
