import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { rateCardAtom } from "@/lib/statistics/rates";
import {
  at,
  hour,
  model as planModel,
  plan,
  stage,
  stats,
  usage,
  viewOf,
} from "@/lib/statistics/test-data";
import type { StatsView } from "@/lib/statistics/view";

import { RateCardPanel } from "./rate-card";

afterEach(() => {
  cleanup();
  localStorage.clear();
});

const model = (name: string, effort: string, value: number) => ({
  model: name,
  effort,
  lane: "claude" as const,
  agents: 1,
  value,
  cost: value,
  share: 0.5,
  cacheHit: null,
  color: "var(--tone-executing)",
});

function mount(view: Partial<StatsView> = {}) {
  const store = createStore();
  const onClose = vi.fn();
  render(
    <Provider store={store}>
      <RateCardPanel
        view={{ ...viewOf(stats([])), unpriced: ["model-a"], ...view }}
        onClose={onClose}
      />
    </Provider>,
  );
  return { store, onClose };
}

const input = (name: string) => screen.getByRole<HTMLInputElement>("textbox", { name });
const type = (name: string, value: string) => fireEvent.change(input(name), { target: { value } });

describe("RateCardPanel", () => {
  it("starts with no price in any input", () => {
    mount();

    expect(screen.getAllByRole<HTMLInputElement>("textbox").map((box) => box.value)).toEqual([
      "",
      "",
      "",
      "",
    ]);
    expect(screen.getByText("Kept in this browser only. Loom ships no price table.")).toBeTruthy();
  });

  it("stores a rate once all four fields are filled, and drops it when one is cleared", () => {
    const { store } = mount();

    type("model-a input rate", "1");
    type("model-a cache write rate", "2");
    type("model-a cache read rate", "0.5");
    expect(store.get(rateCardAtom)).toEqual({});
    type("model-a output rate", "4.");
    expect(store.get(rateCardAtom)).toEqual({
      "model-a": { input: 1, cache_write: 2, cache_read: 0.5, output: 4 },
    });
    expect(input("model-a output rate").value).toBe("4.");

    type("model-a cache read rate", "");

    expect(store.get(rateCardAtom)).toEqual({});
    expect(input("model-a input rate").value).toBe("1");
  });

  it("clears every rate", () => {
    const { store } = mount();
    for (const field of ["input", "cache write", "cache read", "output"]) {
      type(`model-a ${field} rate`, "3");
    }

    fireEvent.click(screen.getByRole("button", { name: "Clear all rates" }));

    expect(store.get(rateCardAtom)).toEqual({});
    expect(input("model-a input rate").value).toBe("");
  });

  it("adds a model's efforts into one selection cost while cost is the measure", () => {
    mount({
      unit: "cost",
      unpriced: [],
      models: [model("model-b", "high", 1.5), model("model-b", "medium", 2)],
    });

    expect(screen.getByRole("cell", { name: "$3.50" })).toBeTruthy();
    expect(screen.getAllByRole("row")).toHaveLength(2);
  });

  it.each(["tokens", "weighted", "cost"] as const)(
    "shows each model's selection cost, and a dash without a rate, in the %s measure",
    (unit) => {
      const million = usage(1_000_000);
      const data = stats([
        plan(
          "a",
          [stage([hour(at(19, 10), 600)], million)],
          [planModel("priced", million), planModel("mystery", million)],
        ),
      ]);
      const rates = { priced: { input: 2, cache_write: 0, cache_read: 0, output: 0 } };

      mount(viewOf(data, { unit }, rates));

      const costOf = (name: string) => {
        const row = input(`${name} input rate`).closest("tr")!;
        return row.querySelector('[data-label="Selection cost"]')!.textContent;
      };
      expect([costOf("priced"), costOf("mystery")]).toEqual(["$2.00", "—"]);
    },
  );

  it("closes from its button", () => {
    const { onClose } = mount();

    fireEvent.click(screen.getByRole("button", { name: "Close" }));

    expect(onClose).toHaveBeenCalledOnce();
  });
});
