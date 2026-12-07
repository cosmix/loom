import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { stats, viewOf } from "@/lib/statistics/test-data";

import { Upkeep } from "./upkeep";

afterEach(cleanup);

describe("Upkeep", () => {
  it("lists each project's rebuild tokens by trigger and each trigger's share", () => {
    const upkeep = [
      {
        project: "alpha",
        byTrigger: { background: 3000, button: 1000, refinement: 0 },
        total: 4000,
      },
      { project: "beta", byTrigger: { background: 0, button: 0, refinement: 1000 }, total: 1000 },
    ];
    render(<Upkeep view={{ ...viewOf(stats([])), upkeep }} />);

    expect(
      screen.getByRole("img", {
        name: "alpha summary rebuild tokens by trigger: background 3.0k, button 1.0k, refinement 0",
      }),
    ).toBeTruthy();
    const legend = screen.getByRole("list", { name: "Rebuild triggers" });
    expect(
      within(legend)
        .getAllByRole("listitem")
        .map((item) => item.textContent),
    ).toEqual(["Background 60%", "Button 20%", "Refinement 20%"]);
  });

  it("says when the selection holds no rebuild", () => {
    render(<Upkeep view={viewOf(stats([]))} />);

    expect(screen.getByText("No summary rebuilds in the selection.")).toBeTruthy();
  });
});
