import { cleanup, screen, within } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import * as featureCard from "@/plan/home/feature-card";
import {
  checklist,
  elementsWithText,
  project,
  renderFeatureRoute,
  renderWithProject,
  standalonePlans,
} from "@/plan/home/features-contracts-kit";
import * as shelf from "@/plan/home/standalone-shelf";

afterEach(cleanup);

it("features repair feature card shows the slug", () => {
  const card = checklist("planner-ui", { sections: 12, plans: 11 });
  const { container } = renderWithProject(
    <featureCard.FeatureCards />,
    project({ checklists: [card] }),
  );

  const list = screen.getByRole("list", { name: "Features" });
  expect(within(list).getByRole("heading", { name: "planner-ui" })).toBeTruthy();
  expect(elementsWithText(container, "12 sections").length).toBeGreaterThan(0);
});

it("features repair standalone shelf starts collapsed with its count", () => {
  renderWithProject(<shelf.StandaloneShelf />, project({ standalone: standalonePlans(30) }));

  const region = screen.getByRole("region", { name: "Standalone plans" });
  const toggle = within(region).getByRole("button", { name: "Standalone plans" });
  expect(toggle.getAttribute("aria-expanded")).toBe("false");
  const body = document.getElementById(toggle.getAttribute("aria-controls")!);
  expect(body?.hidden).toBe(true);
  expect(within(region).getByRole("heading", { name: "Standalone plans" })).toBeTruthy();
  expect(within(region).getByText("30 plans")).toBeTruthy();
  // Every plan row is inside the closed region, none in the head.
  const rows = [...region.querySelectorAll("a[href^='/files/plans/']")];
  expect(rows).toHaveLength(30);
  for (const link of rows) {
    expect(body?.contains(link)).toBe(true);
    expect(toggle.contains(link)).toBe(false);
  }
});

it("features repair feature screen marks the row of the route as current", () => {
  const demo = checklist("demo", { sections: 3, plans: 2, current: 4 });
  renderFeatureRoute("/f/demo/metaplan", project({ checklists: [demo] }));

  const nav = screen.getByRole("navigation", { name: "Feature documents" });
  const rowOf = (name: RegExp) =>
    Array.from(nav.querySelectorAll("li.plan-spine__group")).find((group) =>
      name.test(group.querySelector(".plan-spine__head")?.textContent ?? ""),
    );
  const plans = rowOf(/\bMetaplan\b/);
  const productSpec = rowOf(/\bProduct spec\b/);
  expect(plans).toBeDefined();
  expect(productSpec).toBeDefined();
  expect(within(plans as HTMLElement).getByRole("link", { current: "page" })).toBeTruthy();
  expect(
    within(productSpec as HTMLElement).queryAllByRole("link", { current: "page" }),
  ).toHaveLength(0);
});
