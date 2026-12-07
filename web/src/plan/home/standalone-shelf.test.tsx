import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { MemoryRouter, Route, Routes, useLocation } from "react-router";
import { describe, expect, it } from "vitest";

import type { ProjectChecklistView } from "@/plan/api/schema";
import { harness, installStartChatLifecycle } from "@/plan/chat/start-chat-test-kit";
import { standalonePlans } from "@/plan/home/features-contracts-kit";
import { StandaloneShelf } from "@/plan/home/standalone-shelf";
import { authoringAtom, projectAtom } from "@/plan/state/atoms";

installStartChatLifecycle();

const project: ProjectChecklistView = {
  checklists: [],
  standalone: [
    {
      slug: "fix-search",
      path: "doc/plans/PLAN-fix-search.md",
      title: "Fix search",
      state: "written",
      last_change: "2026-11-05T10:00:00Z",
      pressure_date: null,
      has_summary: false,
    },
    {
      slug: "cache",
      path: "doc/plans/IN_PROGRESS-PLAN-cache.md",
      title: "Cache",
      state: "running",
      last_change: "2026-11-06T08:00:00Z",
      pressure_date: null,
      has_summary: false,
    },
    {
      slug: "cleanup",
      path: "doc/plans/DONE-PLAN-cleanup.md",
      title: "Cleanup",
      state: "done",
      last_change: "2026-10-01T12:00:00Z",
      pressure_date: null,
      has_summary: false,
    },
    {
      slug: "old",
      path: "doc/plans/RETIRED-PLAN-old.md",
      title: "Old",
      state: "retired",
      last_change: null,
      pressure_date: null,
      has_summary: false,
    },
  ],
  moves: [],
};

function KickoffProbe() {
  const location = useLocation();
  return <p>Kickoff state: {JSON.stringify(location.state)}</p>;
}

function mount(value = project, readOnly = false, defaultOpen = true) {
  const h = harness();
  h.store.set(projectAtom, value);
  if (readOnly) {
    h.store.set(authoringAtom, {
      holder: { public_id: "other", name: "Alex", away_since: null, frees_at: null },
    });
  }
  h.mount(
    <MemoryRouter>
      <Routes>
        <Route path="/" element={<StandaloneShelf defaultOpen={defaultOpen} />} />
        <Route path="/new" element={<KickoffProbe />} />
      </Routes>
    </MemoryRouter>,
  );
  return h;
}

const region = () => screen.getByRole("region", { name: "Standalone plans" });
/** The disclosure button in the heading, and the region it controls. */
const disclosure = () => within(region()).getByRole("button", { name: "Standalone plans" });
const regionBody = () => document.getElementById(disclosure().getAttribute("aria-controls")!)!;
const head = () => region().querySelector(".shelf__head") as HTMLElement;
/** The title cells' text, top to bottom. */
const titles = () =>
  within(region())
    .queryAllByRole("link")
    .map((link) => link.textContent);

describe("StandaloneShelf", () => {
  it("lists every plan as a table row: title link, slug and state", () => {
    mount({
      ...project,
      standalone: [
        { ...project.standalone[0]!, path: "doc/plans/PLAN-100%-fix.md" },
        ...project.standalone.slice(1),
      ],
    });

    const table = within(region()).getByRole("table");
    expect(
      within(table)
        .getAllByRole("columnheader")
        .map((cell) => cell.textContent),
    ).toEqual(["", "State", "Plan", "Modified"]);
    expect(screen.getByRole("link", { name: "Fix search" }).getAttribute("href")).toBe(
      "/files/plans/PLAN-100%25-fix.md",
    );
    const cache = screen.getByRole("link", { name: "Cache" });
    expect(cache.getAttribute("href")).toBe("/files/plans/IN_PROGRESS-PLAN-cache.md");
    const row = cache.closest("tr")!;
    expect(row.textContent).toContain("cache");
    const cells = within(row).getAllByRole("cell");
    expect(cells).toHaveLength(4);
    expect(cells[1]!.textContent).toBe("running");
    // The file name is one node in the plan cell, after the title, with its full text as the title.
    const slugs = cells[2]!.querySelectorAll(".shelf-table__slugtext");
    expect(slugs).toHaveLength(1);
    expect(slugs[0]!.textContent).toBe("cache");
    expect(slugs[0]!.getAttribute("title")).toBe("cache");
    expect(cells[2]!.querySelector(".shelf-table__link")!.compareDocumentPosition(slugs[0]!)).toBe(
      Node.DOCUMENT_POSITION_FOLLOWING,
    );
    expect(within(row).getByRole("checkbox", { name: "Select Cache" })).toBeTruthy();
  });

  it("opens its table from the first render when the host passes defaultOpen", () => {
    const h = harness();
    h.store.set(projectAtom, project);
    h.mount(
      <MemoryRouter>
        <StandaloneShelf defaultOpen />
      </MemoryRouter>,
    );

    expect(disclosure().getAttribute("aria-expanded")).toBe("true");
    expect(regionBody().hidden).toBe(false);
  });

  it("starts collapsed behind a disclosure button, with its count and one action in the head", () => {
    mount(project, false, false);

    const button = disclosure();
    expect(button.getAttribute("aria-expanded")).toBe("false");
    expect(regionBody().hidden).toBe(true);
    expect(button.closest("h2")).toBe(within(region()).getByRole("heading"));
    expect(region().getAttribute("aria-labelledby")).toBe(
      within(region()).getByRole("heading").getAttribute("id"),
    );
    // The number is drawn after the title inside the button and hidden from its name; the words
    // "4 plans" are what a screen reader gets, beside the heading.
    expect(button.querySelector(".shelf__count[aria-hidden='true']")?.textContent).toBe("4");
    expect(button.querySelector(".shelf__count + svg.shelf__chevron")).not.toBeNull();
    expect(within(head()).getByText("4 plans")).toBeTruthy();
    expect(button.textContent).toBe("Standalone plans4");
    expect(region().textContent).toContain("Bugfixes, performance work and small features.");
    expect(
      within(head())
        .getAllByRole("button")
        .map((control) => control.textContent),
    ).toEqual(["Standalone plans4", "New standalone plan"]);
    expect(within(head()).queryByRole("link")).toBeNull();
    expect(within(region()).queryByRole("link")).toBeNull();
  });

  it("opens and closes the region from the disclosure button", () => {
    mount(project, false, false);

    fireEvent.click(disclosure());
    expect(disclosure().getAttribute("aria-expanded")).toBe("true");
    expect(regionBody().hidden).toBe(false);
    expect(titles()).toHaveLength(4);

    fireEvent.click(disclosure());
    expect(disclosure().getAttribute("aria-expanded")).toBe("false");
    expect(regionBody().hidden).toBe(true);
  });

  it("counts the plans in each state in the instrument, closed too, running first", () => {
    mount(
      {
        ...project,
        standalone: [
          ...project.standalone,
          { ...project.standalone[2]!, slug: "b", path: "doc/plans/DONE-PLAN-b.md" },
        ],
      },
      false,
      false,
    );

    const states = screen.getByRole("group", { name: "Filter by state" });
    expect(
      within(states)
        .getAllByRole("button")
        .map((state) => state.textContent),
    ).toEqual(["1 running", "1 written", "2 done", "1 retired"]);
  });

  it("lists the newest plan first, marks Modified as the sorted column and toggles it", () => {
    mount();

    const modified = () => screen.getByRole("columnheader", { name: "Modified" });
    expect(titles()).toEqual(["Cache", "Fix search", "Cleanup", "Old"]);
    expect(modified().getAttribute("aria-sort")).toBe("descending");
    const cell = screen.getByRole("link", { name: "Cleanup" }).closest("tr")!.lastElementChild!;
    const time = cell.querySelector("time")!;
    expect(time.getAttribute("datetime")).toBe("2026-10-01T12:00:00Z");
    expect(time.getAttribute("title")).toBeTruthy();
    expect(
      screen.getByRole("link", { name: "Old" }).closest("tr")!.lastElementChild!.textContent,
    ).toBe("unknown");

    fireEvent.click(screen.getByRole("button", { name: "Modified" }));
    expect(modified().getAttribute("aria-sort")).toBe("ascending");
    // A plan with no readable time stays last in either direction.
    expect(titles()).toEqual(["Cleanup", "Fix search", "Cache", "Old"]);
  });

  it("leaves the shelf as it is when the head's action is clicked", () => {
    // Read-only, so the click stays on this route and only the shelf's own state is observed.
    mount(project, true, false);

    fireEvent.click(screen.getByRole("button", { name: "New standalone plan" }));

    expect(disclosure().getAttribute("aria-expanded")).toBe("false");
  });

  it("lists every plan with no cap and no more button", () => {
    mount({ checklists: [], standalone: standalonePlans(60), moves: [] });

    expect(titles()).toHaveLength(60);
    expect(within(region()).queryByRole("button", { name: /more$/ })).toBeNull();
  });

  it("sorts by title and by state from the header", () => {
    mount();

    fireEvent.click(screen.getByRole("button", { name: "Plan" }));
    expect(titles()).toEqual(["Cache", "Cleanup", "Fix search", "Old"]);
    expect(screen.getByRole("columnheader", { name: "Plan" }).getAttribute("aria-sort")).toBe(
      "ascending",
    );
    fireEvent.click(screen.getByRole("button", { name: "Plan" }));
    expect(titles()).toEqual(["Old", "Fix search", "Cleanup", "Cache"]);

    fireEvent.click(screen.getByRole("button", { name: "State" }));
    expect(titles()).toEqual(["Cache", "Fix search", "Cleanup", "Old"]);
    expect(screen.getByRole("columnheader", { name: "Plan" }).getAttribute("aria-sort")).toBeNull();
  });

  it("filters by title or slug from ten plans, and not below", () => {
    mount();
    expect(screen.queryByRole("searchbox", { name: "Filter plans" })).toBeNull();
  });

  it("narrows a long list by title or slug", () => {
    mount({
      checklists: [],
      standalone: [
        ...standalonePlans(9),
        {
          slug: "zeta",
          path: "doc/plans/PLAN-zeta.md",
          title: "Speed up search",
          state: "done",
          last_change: null,
          pressure_date: null,
          has_summary: false,
        },
      ],
      moves: [],
    });
    const filter = screen.getByRole("searchbox", { name: "Filter plans" });

    fireEvent.change(filter, { target: { value: "ZETA" } });
    expect(titles()).toEqual(["Speed up search"]);
    fireEvent.change(filter, { target: { value: "plan 3" } });
    expect(titles()).toEqual(["Plan 3"]);
    fireEvent.change(filter, { target: { value: "nothing" } });
    expect(titles()).toEqual([]);
    expect(region().textContent).toContain("No plan matches “nothing”.");
  });

  it("takes the search field only while open, and shows every plan once the list is too short", () => {
    const h = mount({ checklists: [], standalone: standalonePlans(10), moves: [] }, false, false);
    expect(screen.queryByRole("searchbox", { name: "Filter plans" })).toBeNull();
    fireEvent.click(disclosure());
    const search = screen.getByRole("searchbox", { name: "Filter plans" });
    fireEvent.change(search, { target: { value: "plan 3" } });
    expect(titles()).toEqual(["Plan 3"]);

    act(() =>
      h.store.set(projectAtom, { checklists: [], standalone: standalonePlans(9), moves: [] }),
    );

    expect(screen.queryByRole("searchbox", { name: "Filter plans" })).toBeNull();
    expect(titles()).toHaveLength(9);

    fireEvent.click(disclosure());
    expect(screen.queryByRole("searchbox", { name: "Filter plans" })).toBeNull();
  });

  it("selects the shown plans from the header box, which shows a partial selection", () => {
    mount();
    const all = screen.getByRole("checkbox", {
      name: "Select all shown plans",
    }) as HTMLInputElement;

    fireEvent.click(screen.getByRole("checkbox", { name: "Select Cache" }));
    expect(all.checked).toBe(false);
    expect(all.indeterminate).toBe(true);
    expect(screen.getByRole("group", { name: "Selected plans" }).textContent).toContain(
      "1 selected",
    );

    fireEvent.click(all);
    expect(all.checked).toBe(true);
    expect(all.indeterminate).toBe(false);
    expect(screen.getByRole("group", { name: "Selected plans" }).textContent).toContain(
      "4 selected",
    );

    fireEvent.click(all);
    expect(screen.queryByRole("group", { name: "Selected plans" })).toBeNull();
  });

  const selectedBar = () => screen.queryByRole("group", { name: "Selected plans" })?.textContent;
  const checked = (name: string) =>
    (screen.getByRole("checkbox", { name: `Select ${name}` }) as HTMLInputElement).checked;

  it("selects only the plans a pressed state leaves shown from the header box", () => {
    mount();
    fireEvent.click(
      within(screen.getByRole("group", { name: "Filter by state" })).getByRole("button", {
        name: "1 written",
      }),
    );
    fireEvent.click(
      within(screen.getByRole("group", { name: "Filter by state" })).getByRole("button", {
        name: "1 done",
      }),
    );

    fireEvent.click(screen.getByRole("checkbox", { name: "Select all shown plans" }));

    expect(selectedBar()).toContain("2 selected");
    fireEvent.click(screen.getByRole("button", { name: "Show all" }));
    expect([checked("Fix search"), checked("Cleanup"), checked("Cache"), checked("Old")]).toEqual([
      true,
      true,
      false,
      false,
    ]);
  });

  it("selects only the plans the text filter leaves shown, and keeps them selected when it changes", () => {
    mount({ checklists: [], standalone: standalonePlans(10), moves: [] });
    const filter = screen.getByRole("searchbox", { name: "Filter plans" });
    fireEvent.change(filter, { target: { value: "plan 1" } });
    expect(titles()).toEqual(["Plan 1", "Plan 10"]);

    fireEvent.click(screen.getByRole("checkbox", { name: "Select all shown plans" }));
    expect(selectedBar()).toContain("2 selected");

    fireEvent.change(filter, { target: { value: "plan 5" } });
    expect(titles()).toEqual(["Plan 5"]);
    expect(selectedBar()).toContain("2 selected");
    expect(checked("Plan 5")).toBe(false);
    fireEvent.change(filter, { target: { value: "" } });
    expect(titles()).toHaveLength(10);
    expect([checked("Plan 1"), checked("Plan 10"), checked("Plan 2")]).toEqual([true, true, false]);
  });

  it("keeps the selection count's live region mounted before the first pick, then reads it", () => {
    mount();
    const live = region().querySelector("[aria-live='polite']")!;
    expect(live.textContent).toBe("");

    fireEvent.click(screen.getByRole("checkbox", { name: "Select Cache" }));

    expect(region().querySelector("[aria-live='polite']")).toBe(live);
    expect(live.textContent).toBe("1 selected");
  });

  it("drops the hot thread when the hot row is filtered away, and keeps it from coming back", () => {
    mount();
    const strip = region().querySelector(".state-ruler")!;
    const written = () =>
      within(screen.getByRole("group", { name: "Filter by state" })).getByRole("button", {
        name: "1 written",
      });
    fireEvent.pointerEnter(screen.getByRole("link", { name: "Cache" }).closest("tr")!);
    expect(strip.hasAttribute("data-linked")).toBe(true);

    fireEvent.click(written());
    expect(screen.queryByRole("link", { name: "Cache" })).toBeNull();
    expect(strip.hasAttribute("data-linked")).toBe(false);
    expect(strip.querySelector("[data-hot]")).toBeNull();

    fireEvent.click(written());
    expect(screen.getByRole("link", { name: "Cache" })).toBeTruthy();
    expect(strip.hasAttribute("data-linked")).toBe(false);
  });

  it("hints at selection until a plan is picked, then docks the bar after the rows", () => {
    mount();
    const hint = "Select plans to move them into a feature together.";
    expect(within(region()).getByText(hint)).toBeTruthy();
    expect(screen.queryByRole("group", { name: "Selected plans" })).toBeNull();

    fireEvent.click(screen.getByRole("checkbox", { name: "Select Cache" }));

    const bar = screen.getByRole("group", { name: "Selected plans" });
    expect(within(region()).queryByText(hint)).toBeNull();
    const table = within(region()).getByRole("table");
    expect(table.compareDocumentPosition(bar) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(
      within(bar)
        .getAllByRole("button")
        .map((button) => button.textContent),
    ).toEqual(["Move to a feature…", "Clear"]);
  });

  it("draws each state as its glyph and word, with no chip edge", () => {
    mount();

    for (const [title, state] of [
      ["Cache", "running"],
      ["Old", "retired"],
    ] as const) {
      const row = screen.getByRole("link", { name: title }).closest("tr")!;
      const mark = row.querySelector(".shelf-table__state .plan-status");
      expect(mark?.getAttribute("data-state")).toBe(state);
      expect(mark?.textContent).toBe(state);
      expect(mark?.querySelector("svg[aria-hidden='true']")).not.toBeNull();
    }
  });

  it("clears the selection from the action bar", () => {
    mount();
    fireEvent.click(screen.getByRole("checkbox", { name: "Select Old" }));

    fireEvent.click(screen.getByRole("button", { name: "Clear" }));

    expect((screen.getByRole("checkbox", { name: "Select Old" }) as HTMLInputElement).checked).toBe(
      false,
    );
    expect(screen.queryByRole("group", { name: "Selected plans" })).toBeNull();
  });

  it("opens the move dialog with the selected plans listed", () => {
    mount();
    fireEvent.click(screen.getByRole("checkbox", { name: "Select Cache" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "Select Old" }));

    fireEvent.click(screen.getByRole("button", { name: "Move to a feature…" }));

    const dialog = screen.getByRole("dialog", { name: "Move into a feature" });
    expect(dialog.textContent).toContain("Moving 2 plans");
    expect(within(dialog).getByText("Cache")).toBeTruthy();
    expect(within(dialog).getByText("Old")).toBeTruthy();
    expect(within(dialog).queryByText("Fix search")).toBeNull();
  });

  it("returns focus to the move button when the dialog closes", async () => {
    mount();
    fireEvent.click(screen.getByRole("checkbox", { name: "Select Cache" }));
    const opener = screen.getByRole("button", { name: "Move to a feature…" });
    opener.focus();
    fireEvent.click(opener);

    fireEvent.click(screen.getByRole("button", { name: "Close" }));

    await waitFor(() => expect(document.activeElement).toBe(opener));
  });

  it("opens kickoff with the small-work route state", () => {
    mount();

    fireEvent.click(screen.getByRole("button", { name: "New standalone plan" }));

    expect(screen.getByText('Kickoff state: {"small":true}')).toBeTruthy();
  });

  it("draws one thread per plan in the instrument and marks the hovered row's thread hot", () => {
    mount();
    const strip = region().querySelector(".state-ruler")!;
    expect(strip.querySelectorAll(".thread")).toHaveLength(4);
    expect(strip.hasAttribute("data-linked")).toBe(false);

    const row = screen.getByRole("link", { name: "Cache" }).closest("tr")!;
    fireEvent.pointerEnter(row);

    expect(strip.hasAttribute("data-linked")).toBe(true);
    expect(strip.querySelector("[data-hot]")?.getAttribute("data-slug")).toBe("cache");

    fireEvent.focus(screen.getByRole("checkbox", { name: "Select Old" }));
    expect(strip.querySelector("[data-hot]")?.getAttribute("data-slug")).toBe("old");

    fireEvent.pointerLeave(row);
    expect(strip.hasAttribute("data-linked")).toBe(false);
  });

  it("keeps the empty shelf open with its explanation and action", () => {
    mount({ checklists: [], standalone: [], moves: [] });

    expect(within(region()).getByRole("heading", { name: "Standalone plans" })).toBeTruthy();
    // No count, no instrument and no second sentence: the explanation stands alone.
    expect(region().querySelector(".shelf__count, .state-ruler, .shelf__lead")).toBeNull();

    expect(disclosure().getAttribute("aria-expanded")).toBe("true");
    expect(
      screen.getByText("Bugfixes and small changes that need no product spec live here."),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "New standalone plan" })).toBeTruthy();
    expect(screen.queryByRole("table")).toBeNull();
  });

  it("lists misplaced documents and opens their move dialog with the path fixed", () => {
    mount({
      checklists: [],
      standalone: [],
      moves: [
        {
          id: "move-vision",
          kind: "move_into_feature",
          label: "Move vision",
          target: "doc/product/index.md",
        },
      ],
    });

    expect(screen.getByText("doc/product/index.md").closest("li")?.textContent).toContain(
      "Move doc/product/index.md into a feature",
    );
    expect(
      screen.queryByText("Bugfixes and small changes that need no product spec live here."),
    ).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Move plan" }));

    const dialog = screen.getByRole("dialog", { name: "Move into a feature" });
    expect(within(dialog).getByText("doc/product/index.md")).toBeTruthy();
    expect(dialog.textContent).not.toContain("Moving");
  });

  it("retains readable plans and explains blocked authoring actions", () => {
    mount(project, true);
    fireEvent.click(screen.getByRole("checkbox", { name: "Select Cache" }));

    expect(screen.getByRole("link", { name: "Fix search" })).toBeTruthy();
    const newPlan = screen.getByRole("button", { name: "New standalone plan" });
    const move = screen.getByRole("button", { name: "Move to a feature…" });
    // Each blocked control is described by the real reason, and no third line repeats it.
    for (const button of [newPlan, move]) {
      expect(button.getAttribute("aria-disabled")).toBe("true");
      const described = document.getElementById(button.getAttribute("aria-describedby") ?? "");
      expect(described?.textContent).toBe("Alex holds authoring");
    }
    expect(screen.getAllByText("Alex holds authoring")).toHaveLength(2);
    expect(screen.queryByText("Authoring is unavailable")).toBeNull();
    fireEvent.click(newPlan);
    fireEvent.click(move);
    expect(screen.queryByText('Kickoff state: {"small":true}')).toBeNull();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("makes formatting controls in server titles visible", () => {
    mount({ ...project, standalone: [{ ...project.standalone[0]!, title: "Fix‮search" }] });

    expect(screen.getByRole("link", { name: "Fix⟨U+202E⟩search" })).toBeTruthy();
    expect(screen.getByRole("checkbox", { name: "Select Fix⟨U+202E⟩search" })).toBeTruthy();
  });

  it("renders inline title markup while preserving visible controls and text isolation", () => {
    mount({
      ...project,
      standalone: [
        {
          ...project.standalone[0]!,
          title: "Rename `hooks/` to `loom-hooks/` with *care* and **tests**‮",
        },
      ],
    });

    const name = "Rename hooks/ to loom-hooks/ with care and tests⟨U+202E⟩";
    const link = screen.getByRole("link", { name });
    expect(screen.getByRole("checkbox", { name: `Select ${name}` })).toBeTruthy();
    const code = within(link).getByText("hooks/");
    expect(code.tagName).toBe("CODE");
    expect(within(link).getByText("loom-hooks/").tagName).toBe("CODE");
    expect(within(link).getByText("care").tagName).toBe("EM");
    expect(within(link).getByText("tests").tagName).toBe("STRONG");
    expect(link.textContent).not.toContain("`");
  });
});
