import { act, fireEvent, screen, within } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { expect, it } from "vitest";

import type { StandalonePlanView } from "@/plan/api/schema";
import { harness, installStartChatLifecycle } from "@/plan/chat/start-chat-test-kit";
import { project, standalonePlans } from "@/plan/home/features-contracts-kit";
import { StandaloneShelf } from "@/plan/home/standalone-shelf";
import { projectAtom } from "@/plan/state/atoms";

installStartChatLifecycle();

function plan(slug: string, state: StandalonePlanView["state"]): StandalonePlanView {
  const title = slug[0]!.toUpperCase() + slug.slice(1);
  return {
    slug,
    title,
    state,
    path: `doc/plans/PLAN-${slug}.md`,
    last_change: null,
    pressure_date: null,
    has_summary: false,
  };
}

const mixed = [plan("cache", "running"), plan("search", "written"), plan("lint", "written")];
const mixedDone = [...mixed, plan("cleanup", "done")];

function mount(plans: StandalonePlanView[], defaultOpen = true) {
  const h = harness();
  h.store.set(projectAtom, project({ standalone: plans }));
  h.mount(
    <MemoryRouter>
      <StandaloneShelf defaultOpen={defaultOpen} />
    </MemoryRouter>,
  );
  return h;
}

const group = () => screen.getByRole("group", { name: "Filter by state" });
const toggle = (name: string) => within(group()).getByRole("button", { name });
const disclosure = () => screen.getByRole("button", { name: "Standalone plans" });
const titles = () =>
  within(screen.getByRole("table"))
    .queryAllByRole("link")
    .map((link) => link.textContent);

it("offers one counted toggle per state the list holds, none pressed and no All", () => {
  mount(mixedDone);

  const buttons = within(group()).getAllByRole("button");
  // The name is the visible text: the count and the state word.
  expect(buttons.map((button) => button.textContent)).toEqual(["1 running", "2 written", "1 done"]);
  expect(buttons.some((button) => button.hasAttribute("aria-label"))).toBe(false);
  expect(buttons.map((button) => button.getAttribute("aria-pressed"))).toEqual([
    "false",
    "false",
    "false",
  ]);
  expect(within(group()).queryByRole("button", { name: "Show all" })).toBeNull();
});

it("shows only the pressed states, several at once, and every plan when none is", () => {
  mount(mixedDone);

  fireEvent.click(toggle("2 written"));
  expect(titles().sort()).toEqual(["Lint", "Search"]);
  expect(toggle("2 written").getAttribute("aria-pressed")).toBe("true");

  fireEvent.click(toggle("1 done"));
  expect(titles().sort()).toEqual(["Cleanup", "Lint", "Search"]);

  fireEvent.click(toggle("2 written"));
  fireEvent.click(toggle("1 done"));
  expect(titles()).toHaveLength(4);
});

it("Show all follows the groups while one is pressed and clears every pressed state", () => {
  mount(mixedDone);
  fireEvent.click(toggle("1 running"));
  fireEvent.click(toggle("1 done"));

  fireEvent.click(within(group()).getByRole("button", { name: "Show all" }));

  expect(titles()).toHaveLength(4);
  expect(toggle("1 running").getAttribute("aria-pressed")).toBe("false");
  expect(toggle("1 done").getAttribute("aria-pressed")).toBe("false");
  expect(within(group()).queryByRole("button", { name: "Show all" })).toBeNull();
});

it("marks the unpressed groups dimmed while one is pressed, and none otherwise", () => {
  mount(mixedDone);
  const dimmed = () =>
    [...group().querySelectorAll<HTMLElement>("[data-state]")]
      .filter((node) => node.hasAttribute("data-dimmed"))
      .map((node) => node.getAttribute("data-state"));
  expect(dimmed()).toEqual([]);

  fireEvent.click(toggle("2 written"));
  expect(dimmed()).toEqual(["running", "done"]);

  fireEvent.click(toggle("1 running"));
  expect(dimmed()).toEqual(["done"]);

  fireEvent.click(toggle("2 written"));
  fireEvent.click(toggle("1 running"));
  expect(dimmed()).toEqual([]);
});

it("opens a closed section filtered to the state of the pressed group", () => {
  mount(mixedDone, false);
  expect(disclosure().getAttribute("aria-expanded")).toBe("false");

  fireEvent.click(toggle("2 written"));

  expect(disclosure().getAttribute("aria-expanded")).toBe("true");
  expect(toggle("2 written").getAttribute("aria-pressed")).toBe("true");
  expect(titles().sort()).toEqual(["Lint", "Search"]);
});

it("keeps the instrument and its Show all in view while the section is closed", () => {
  mount(mixedDone, false);
  fireEvent.click(toggle("1 done"));
  fireEvent.click(disclosure());

  expect(disclosure().getAttribute("aria-expanded")).toBe("false");
  expect(toggle("1 done").getAttribute("aria-pressed")).toBe("true");
  expect(within(group()).getByRole("button", { name: "Show all" })).toBeTruthy();
});

it("composes with the text filter and offers the way back when nothing matches", () => {
  mount([...standalonePlans(10), plan("zeta", "running")]);

  const search = screen.getByRole("searchbox", { name: "Filter plans" });
  // The field ends the instrument's own row; there is no toolbar of its own.
  expect(search.parentElement?.className).toBe("state-ruler");
  expect(search.previousElementSibling).toBe(group());
  fireEvent.change(search, { target: { value: "plan 3" } });
  expect(titles()).toEqual(["Plan 3"]);
  fireEvent.click(toggle("1 running"));

  // One message for one cause: the query matched no plan of the pressed state.
  const cell = screen.getByText(/No plan matches/).closest("td")!;
  expect(cell.textContent).toContain("No plan matches “plan 3”.");
  expect(screen.queryByText("No plans in this state.")).toBeNull();
  expect(within(cell).getByRole("button", { name: "Show all states" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Show all states" }));
  expect(titles()).toEqual(["Plan 3"]);
});

it("offers no way back from a query that matches nothing while no state is pressed", () => {
  mount([...standalonePlans(10), plan("zeta", "running")]);

  fireEvent.change(screen.getByRole("searchbox", { name: "Filter plans" }), {
    target: { value: "nothing" },
  });

  expect(screen.getByText(/No plan matches/).textContent).toContain("“nothing”");
  expect(screen.queryByRole("button", { name: "Show all states" })).toBeNull();
});

it("moves focus to the first state toggle when Show all unmounts under it", () => {
  mount(mixedDone);
  fireEvent.click(toggle("1 done"));
  const all = within(group()).getByRole("button", { name: "Show all" });
  all.focus();

  fireEvent.click(all);

  expect(within(group()).queryByRole("button", { name: "Show all" })).toBeNull();
  expect(document.activeElement).toBe(toggle("1 running"));
});

it("moves focus to the search field when Show all states unmounts under it", () => {
  mount([...standalonePlans(10), plan("zeta", "running")]);
  const search = screen.getByRole("searchbox", { name: "Filter plans" });
  fireEvent.change(search, { target: { value: "plan 3" } });
  fireEvent.click(toggle("1 running"));
  const all = screen.getByRole("button", { name: "Show all states" });
  all.focus();

  fireEvent.click(all);

  expect(screen.queryByRole("button", { name: "Show all states" })).toBeNull();
  expect(document.activeElement).toBe(search);
});

it.each([
  ["a list of one state", [plan("search", "written"), plan("lint", "written")]],
  ["a list without that state", [plan("cache", "running"), plan("search", "written")]],
])("a pressed state that leaves %s does not come back pressed", (_name, without) => {
  const written = [plan("search", "written"), plan("lint", "written")];
  const h = mount([...written, plan("cleanup", "done")]);
  fireEvent.click(toggle("1 done"));
  expect(titles()).toEqual(["Cleanup"]);

  act(() => h.store.set(projectAtom, project({ standalone: without })));
  expect(titles().sort()).toEqual(without.map((p) => p.title).sort());
  fireEvent.click(screen.getByRole("checkbox", { name: "Select Search" }));

  act(() => h.store.set(projectAtom, project({ standalone: [...without, plan("late", "done")] })));

  expect(titles()).toHaveLength(without.length + 1);
  expect(within(group()).queryByRole("button", { name: "Show all" })).toBeNull();
  expect(toggle("1 done").getAttribute("aria-pressed")).toBe("false");
  expect(screen.getByRole("group", { name: "Selected plans" }).textContent).toContain("1 selected");
  expect(
    (screen.getByRole("checkbox", { name: "Select Search" }) as HTMLInputElement).checked,
  ).toBe(true);
});

it("unselects a selected plan the state filter hides", () => {
  mount(mixed);
  fireEvent.click(screen.getByRole("checkbox", { name: "Select Cache" }));
  fireEvent.click(screen.getByRole("checkbox", { name: "Select Search" }));
  expect(screen.getByRole("group", { name: "Selected plans" }).textContent).toContain("2 selected");

  fireEvent.click(toggle("2 written"));

  expect(screen.getByRole("group", { name: "Selected plans" }).textContent).toContain("1 selected");
  fireEvent.click(toggle("2 written"));
  expect((screen.getByRole("checkbox", { name: "Select Cache" }) as HTMLInputElement).checked).toBe(
    false,
  );
});

it("keeps its counts live and draws plain groups with fewer than two states", () => {
  const h = mount(mixed);
  fireEvent.click(toggle("1 running"));

  act(() => h.store.set(projectAtom, project({ standalone: [...mixed, plan("new", "running")] })));
  expect(toggle("2 running").getAttribute("aria-pressed")).toBe("true");
  expect(titles().sort()).toEqual(["Cache", "New"]);

  act(() => h.store.set(projectAtom, project({ standalone: [plan("search", "written")] })));
  expect(screen.queryByRole("group", { name: "Filter by state" })).toBeNull();
  expect(screen.queryAllByRole("button", { pressed: false })).toHaveLength(0);
  expect(screen.queryAllByRole("button", { pressed: true })).toHaveLength(0);
  const plain = document.querySelector(".state-ruler .state-group")!;
  expect(plain.tagName).toBe("DIV");
  expect(plain.textContent).toBe("1 written");
  expect(titles()).toEqual(["Search"]);
});

it("marks the running state word with the turning two-arrow glyph, never the live dot", () => {
  mount(mixed);

  const row = screen.getByRole("link", { name: "Cache" }).closest("tr")!;
  const marks = [row.querySelector(".shelf-table__state"), toggle("1 running")];
  for (const mark of marks) {
    expect(mark?.querySelector("svg.lucide-refresh-cw.plan-arrow-spinner")).not.toBeNull();
    expect(mark?.querySelector(".activity-glyph")).toBeNull();
  }
});
