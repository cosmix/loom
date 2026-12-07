import { fireEvent, render, screen, within } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { expect, it } from "vitest";

import { standalonePlans } from "@/plan/home/features-contracts-kit";
import { StandaloneTable } from "@/plan/home/standalone-table";

/** The props every table needs; a test spreads them and overrides what it observes. */
const BASE = {
  selected: new Set<string>(),
  query: "",
  states: new Set<never>(),
  onShowAll: () => {},
  onToggle: () => {},
  onSelect: () => {},
  actions: null,
};

it("lists the rows the shelf's query and states choose, and names a query nothing matches", () => {
  const plans = standalonePlans(10);
  const { rerender } = render(
    <MemoryRouter>
      <StandaloneTable {...BASE} plans={plans} query="plan 3" />
    </MemoryRouter>,
  );
  expect(screen.getAllByRole("link")).toHaveLength(1);

  rerender(
    <MemoryRouter>
      <StandaloneTable {...BASE} plans={plans} query="nothing" />
    </MemoryRouter>,
  );
  expect(screen.queryAllByRole("link")).toHaveLength(0);
  expect(screen.getByText(/No plan matches/).textContent).toContain("nothing");
});

it("draws no toolbar, no filter field and no state toggles of its own", () => {
  const { container } = render(
    <MemoryRouter>
      <StandaloneTable {...BASE} plans={standalonePlans(12)} />
    </MemoryRouter>,
  );

  expect(container.querySelector("input[type='search'], .shelf-toolbar, .state-group")).toBeNull();
});

it("marks a pressure-tested plan with a flask and its date, and draws nothing for an untested one", () => {
  const [tested, untested] = standalonePlans(2);
  const plans = [
    { ...tested, pressure_date: "2026-11-05" },
    { ...untested, pressure_date: null },
  ];
  const { container } = render(
    <MemoryRouter>
      <StandaloneTable {...BASE} plans={plans} />
    </MemoryRouter>,
  );

  const rowOf = (slug: string) =>
    [...container.querySelectorAll("tbody tr")].find((row) => row.textContent?.includes(slug));
  expect(rowOf("plan-1")?.querySelector(".lucide-flask-conical")).not.toBeNull();
  expect(rowOf("plan-1")?.querySelector(".sr-only")?.textContent).toBe(
    "Pressure-tested 2026-11-05",
  );
  expect(rowOf("plan-2")?.querySelector(".lucide-flask-conical")).toBeNull();
  expect(rowOf("plan-2")?.querySelector(".shelf-table__pressure")).toBeNull();
});

it("keeps the foot slot once a plan is selected, so the rows do not move", () => {
  const props = {
    ...BASE,
    plans: standalonePlans(3),
    hint: <p>Select plans to move them together.</p>,
    actions: <p>The bar</p>,
  };
  const draw = (selected: Set<string>) => (
    <MemoryRouter>
      <StandaloneTable {...props} selected={selected} />
    </MemoryRouter>
  );
  const { container, rerender } = render(draw(new Set()));
  const foot = container.querySelector(".shelf-foot");
  expect(foot).not.toBeNull();
  expect(foot?.hasAttribute("data-picking")).toBe(false);
  expect(screen.getByText("Select plans to move them together.")).toBeTruthy();
  expect(container.querySelector("table")!.compareDocumentPosition(foot!)).toBe(
    Node.DOCUMENT_POSITION_FOLLOWING,
  );

  rerender(draw(new Set([props.plans[0]!.path])));

  expect(container.querySelector(".shelf-foot")).toBe(foot);
  expect(foot?.hasAttribute("data-picking")).toBe(true);
  expect(screen.queryByText("Select plans to move them together.")).toBeNull();
  expect(screen.getByText("The bar")).toBeTruthy();
});

it("reports the hovered or focused row's plan, and none when it is left", () => {
  const plans = standalonePlans(2);
  const hot: Array<string | null> = [];
  const { container } = render(
    <MemoryRouter>
      <StandaloneTable {...BASE} plans={plans} onHot={(path) => hot.push(path)} />
    </MemoryRouter>,
  );
  const [first, second] = within(container).getAllByRole("link");

  fireEvent.pointerEnter(first!.closest("tr")!);
  fireEvent.pointerLeave(first!.closest("tr")!);
  fireEvent.focus(second!);
  // Focus moving to the row's own box keeps it hot; leaving the row does not.
  fireEvent.blur(second!, { relatedTarget: second!.closest("tr")!.querySelector("input") });
  fireEvent.blur(second!, { relatedTarget: null });

  expect(hot).toEqual([plans[0]!.path, null, plans[1]!.path, null]);
});

it("selects through the select cell's label, not only the 14px box", () => {
  const toggled: string[] = [];
  const plans = standalonePlans(2);
  const { container } = render(
    <MemoryRouter>
      <StandaloneTable {...BASE} plans={plans} onToggle={(path) => toggled.push(path)} />
    </MemoryRouter>,
  );
  const pick = container.querySelector("tbody .shelf-table__pick");
  expect(pick?.querySelector('input[type="checkbox"]')).not.toBeNull();

  fireEvent.click(pick!);

  expect(toggled).toHaveLength(1);
  expect(plans.map((plan) => plan.path)).toContain(toggled[0]);
});

it("shows formatting controls in the slug's and the flask's tooltips", () => {
  const [plan] = standalonePlans(1);
  const { container } = render(
    <MemoryRouter>
      <StandaloneTable
        {...BASE}
        plans={[{ ...plan!, slug: "a\u202Eb", pressure_date: "2026-11-\u202E05" }]}
      />
    </MemoryRouter>,
  );

  expect(container.querySelector(".shelf-table__slugtext")?.getAttribute("title")).toBe(
    "a⟨U+202E⟩b",
  );
  expect(container.querySelector(".shelf-table__pressure")?.getAttribute("title")).toBe(
    "Pressure-tested 2026-11-⟨U+202E⟩05",
  );
});
