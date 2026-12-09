import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { PlanModelStats } from "@/api/schema";
import type { StatsParams } from "@/lib/statistics/params";
import type { RateCard } from "@/lib/statistics/rates";
import { at, hour, plan, stage, stats, usage, viewOf } from "@/lib/statistics/test-data";

import { ModelEffort } from "./model-effort";

function use(
  model: string,
  effort: string | null,
  input: number,
  agents: number,
  lane: "claude" | "codex" = "claude",
): PlanModelStats {
  return { model, effort, lane, agents, tokens: usage(input, 0, input) };
}

/// One plan whose usage is 60% sonnet at high, 30% sol at xhigh and 10% opus with no effort
/// recorded.
const MODELS = [
  use("claude-sonnet-5-5", "high", 600, 4),
  use("gpt-6.2-sol", "xhigh", 300, 2, "codex"),
  use("claude-opus-5-5", null, 100, 1),
];

const RATE = { input: 1, cache_write: 1, cache_read: 1, output: 1 };

function show(models = MODELS, chosen: Partial<StatsParams> = {}, rates: RateCard = {}) {
  const data = stats(
    models.length > 0 ? [plan("a", [stage([hour(at(18, 9), 3600)])], models)] : [],
  );
  render(<ModelEffort view={viewOf(data, chosen, rates)} />);
  return within(screen.getByRole("region", { name: "Model and effort" }));
}

/// The cells of each body row of the table, as text.
function rows(): (string | null)[][] {
  return screen
    .getAllByRole("row")
    .slice(1)
    .map((row) =>
      within(row)
        .getAllByRole("cell")
        .map((cell) => cell.textContent),
    );
}

const totals = () =>
  within(screen.getByRole("list", { name: "By effort, all models" }))
    .getAllByRole("listitem")
    .map((item) => item.textContent);

afterEach(cleanup);

describe("model and effort", () => {
  it("lists one row per model, effort and lane, largest first", () => {
    show();

    expect(screen.getAllByRole("columnheader").map((head) => head.textContent)).toEqual([
      "Model",
      "Effort",
      "Lane",
      "Agents",
      "Fresh tokens",
      "Share",
      "Cache hit",
    ]);
    expect(rows()).toEqual([
      ["claude-sonnet-5-5", "high", "Claude", "4", "600", "60%", "50%"],
      ["gpt-6.2-sol", "xhigh", "Codex", "2", "300", "30%", "50%"],
      ["claude-opus-5-5", "not recorded", "Claude", "1", "100", "10%", "50%"],
    ]);
  });

  it("marks an effort by a tick as well as its name, and none for an unrecorded one", () => {
    show();

    const ticks = [...document.querySelectorAll("tbody .st-effort-tick")];
    expect(ticks.map((tick) => tick.getAttribute("data-effort"))).toEqual(["high", "xhigh", null]);
  });

  it("scales each share bar to the top row and colours it by lane", () => {
    show();

    const bars = [...document.querySelectorAll<HTMLElement>("tbody .st-hbar > span")];
    expect(bars.map((bar) => Math.round(parseFloat(bar.style.width)))).toEqual([100, 50, 17]);
    expect(bars.map((bar) => bar.className)).toEqual([
      "st-kind-main",
      "st-kind-codex",
      "st-kind-main",
    ]);
  });

  it("labels every cell for the folded table", () => {
    show();

    const cells = within(screen.getAllByRole("row")[1]).getAllByRole("cell");
    expect(cells.map((cell) => cell.getAttribute("data-label"))).toEqual([
      "Model",
      "Effort",
      "Lane",
      "Agents",
      "Fresh tokens",
      "Share",
      "Cache hit",
    ]);
    expect(screen.getByRole("table").closest(".ledger")).not.toBeNull();
  });

  it("sums the same usage by effort alone, an unrecorded effort among them", () => {
    show();

    expect(totals()).toEqual([
      "xhigh300 fresh tokens, 2 agents30%",
      "high600 fresh tokens, 4 agents60%",
      "not recorded100 fresh tokens, 1 agent10%",
    ]);
  });

  it("says why agent time by effort is absent, and keeps the token kinds", () => {
    const section = show();

    section.getByText(
      "Effort is recorded per plan and model. Stages do not record it, so agent time by effort cannot be shown.",
    );
    section.getByRole("img", { name: "Token kinds across all models" });
    const kinds = within(section.getByRole("list", { name: "Token kinds" })).getAllByRole(
      "listitem",
    );
    expect(kinds.map((kind) => kind.textContent)).toEqual([
      "Input 1.0k",
      "Cache write 0",
      "Output 0",
      "Cache read 1.0k",
    ]);
  });

  it("follows the measure in its heading and its sentence", () => {
    const section = show(MODELS, { unit: "weighted" });

    section.getByText(/^Weighted .* and agents per model at each effort level, largest first\.$/);
    expect(totals()[0]).toContain("weighted units");
  });

  it("says so when the selection holds no tokens", () => {
    const section = show([]);

    section.getByText("No tokens in this selection.");
    expect(section.queryByRole("table")).toBeNull();
    expect(section.queryByRole("list")).toBeNull();
  });
});

describe("model and effort under cost", () => {
  const MIXED = [
    use("claude-sonnet-5-5", "high", 600_000, 4),
    use("claude-haiku-5-5", "high", 900_000, 3),
    use("gpt-6.2-sol", "xhigh", 300_000, 2, "codex"),
  ];
  const rates = { "claude-sonnet-5-5": RATE };

  it("never shows a model without a rate as free", () => {
    const section = show(MIXED, { unit: "cost" }, rates);

    expect(rows()).toEqual([
      ["claude-sonnet-5-5", "high", "Claude", "4", "$1.20", "100%", "50%"],
      ["claude-haiku-5-5", "high", "Claude", "3", "unpriced", "—", "50%"],
      ["gpt-6.2-sol", "xhigh", "Codex", "2", "unpriced", "—", "50%"],
    ]);
    expect(section.queryByText(/\$0(\.00)?\b/)).toBeNull();
  });

  it("names the models an effort's sum leaves out, and gives no sum without a priced one", () => {
    show(MIXED, { unit: "cost" }, rates);

    expect(totals()).toEqual([
      "xhighunpriced, 2 agents—",
      "high$1.20, 7 agents100%Not in the sum, no rate: claude-haiku-5-5",
    ]);
  });
});
