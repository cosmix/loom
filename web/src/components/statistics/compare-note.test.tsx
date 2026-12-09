import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { spanText } from "@/lib/statistics/labels";
import { at, hour, plan, stage, stats, viewOf } from "@/lib/statistics/test-data";
import type { StatsView } from "@/lib/statistics/view";

import { CompareNote } from "./compare-note";

afterEach(cleanup);

const data = stats([
  plan("now", [stage([hour(at(17, 10), 3600)])]),
  plan("before", [stage([hour(at(9, 10), 1800)])]),
]);

function note(view: StatsView) {
  render(<CompareNote view={view} />);
}

describe("CompareNote", () => {
  it("names the period the changes are measured against, once", () => {
    const view = viewOf(data, { range: 7 });
    note(view);

    expect(screen.getByText(/^Changes compare with the 7 days before, /).textContent).toBe(
      `Changes compare with the 7 days before, ${spanText(view.comparison.before!)}.`,
    );
  });

  it("says there is nothing to compare when the period before holds no activity", () => {
    note(viewOf(data, { range: 30 }));

    expect(screen.getByRole("status").textContent).toBe(
      "No activity in the 30 days before, so there is nothing to compare.",
    );
  });

  it("says nothing on the all preset: the disabled compare toggle gives the reason", () => {
    const { container } = render(<CompareNote view={viewOf(data, { range: "all" })} />);

    expect(container.textContent).toBe("");
  });

  it("says nothing while the comparison is off", () => {
    const { container } = render(<CompareNote view={viewOf(data, { range: 7, compare: false })} />);

    expect(container.textContent).toBe("");
  });
});
