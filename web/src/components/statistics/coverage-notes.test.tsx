import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { CoverageNotes } from "./coverage-notes";

afterEach(cleanup);

describe("CoverageNotes", () => {
  it("says hourly and daily token figures are estimates, with no sample-data line", () => {
    render(<CoverageNotes />);

    const region = screen.getByRole("region", { name: "What these numbers cover" });
    expect(region.textContent).toContain("hourly and daily token figures are estimates");
    expect(region.textContent).not.toMatch(/sample data/i);
  });
});
