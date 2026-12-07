import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { StatsView } from "@/lib/statistics/view";

import { Findings } from "./findings";

const finding = (tag: string) => ({ tag, lead: `${tag} lead`, rest: "and the rest." });

function view(tags: string[]): StatsView {
  return { findings: tags.map(finding) } as unknown as StatsView;
}

afterEach(cleanup);

describe("statistics findings", () => {
  it("renders at most three cards", () => {
    render(<Findings view={view(["Friction", "Spend", "Rhythm", "Extra"])} />);

    expect(screen.getAllByRole("listitem")).toHaveLength(3);
    expect(screen.getByText("Spend lead")).toBeTruthy();
    expect(screen.queryByText("Extra lead")).toBeNull();
  });

  it("renders nothing without a finding", () => {
    const { container } = render(<Findings view={view([])} />);
    expect(container.childElementCount).toBe(0);
  });
});
