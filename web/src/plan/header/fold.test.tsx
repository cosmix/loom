import { cleanup, fireEvent, render, renderHook, screen, within } from "@testing-library/react";
import { Provider } from "jotai/react";
import { createStore } from "jotai/vanilla";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import checklistFixture from "@/plan/api/fixtures/checklist.json";
import hostedInfoFixture from "@/plan/api/fixtures/server-info-hosted.json";
import serverInfoFixture from "@/plan/api/fixtures/server-info.json";
import { checklistViewSchema, serverInfoSchema } from "@/plan/api/schema";
import { useHeaderFold } from "@/plan/header/fold";
import { PlanHeader } from "@/plan/header/header";
import { checklistAtom, serverInfoAtom } from "@/plan/state/atoms";

vi.mock("@/plan/header-extras", () => ({
  HeaderExtras: () => <button type="button">Chat</button>,
}));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

/** A window `width` px wide: every `min-width` and `max-width` query answers for it. */
function atWidth(width: number) {
  vi.spyOn(window, "matchMedia").mockImplementation((query) => {
    const [, edge, px] = /\((min|max)-width: ([\d.]+)px\)/.exec(query) ?? [];
    const matches = edge === "min" ? width >= Number(px) : edge === "max" && width <= Number(px);
    return {
      matches,
      media: query,
      onchange: null,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
      dispatchEvent: () => false,
    };
  });
}

function show(width: number, hosted = true) {
  atWidth(width);
  const store = createStore();
  store.set(checklistAtom, checklistViewSchema.parse(checklistFixture.checklists[0]));
  store.set(serverInfoAtom, serverInfoSchema.parse(hosted ? hostedInfoFixture : serverInfoFixture));
  return render(
    <Provider store={store}>
      <MemoryRouter initialEntries={["/f/demo"]}>
        <div data-loom-plan>
          <PlanHeader onOpenSettings={vi.fn()} onOpenHelp={vi.fn()} />
        </div>
      </MemoryRouter>
    </Provider>,
  );
}

const control = (name: string | RegExp) => screen.getByRole("button", { name });
const worded = (name: string | RegExp) => control(name).textContent !== "";

/** The words a hosted bar gives up, in the order it gives them up. */
const FOLDS: (string | RegExp)[][] = [
  ["Settings", "Help"],
  ["Roles", /Account menu/],
  [/^Inbox/, "Activity: idle"],
];

it.each([
  [1920, 0],
  [1407, 1],
  [1303, 2],
  [1103, 3],
  [1024, 3],
])("a hosted bar %ipx wide has folded %i steps, in order", (width, folded) => {
  show(width);
  FOLDS.forEach((names, step) => {
    for (const name of names) {
      // Folded or not, the control keeps its accessible name.
      expect(worded(name), `${String(name)} at ${width}px`).toBe(step >= folded);
      expect(control(name).hasAttribute("data-folded")).toBe(step < folded);
    }
  });
  // The scheme toggle is a glyph at every width; the place and Chat never lose their words.
  expect(worded(/^Switch to/)).toBe(false);
  expect(worded(/switch feature/i)).toBe(true);
  expect(worded("Chat")).toBe(true);
});

it("a solo bar folds Settings and Help only, and keeps the activity's word", () => {
  show(1030, false);
  expect(worded("Settings")).toBe(false);
  expect(worded("Help")).toBe(false);
  expect(control("Activity: idle").textContent).toBe("Idle");
});

it("each fold starts sooner by the width of the people stack", () => {
  atWidth(1700);
  expect(renderHook(() => useHeaderFold(true, 0)).result.current).toBe(0);
  expect(renderHook(() => useHeaderFold(true, 320)).result.current).toBe(1);
  expect(renderHook(() => useHeaderFold(true, 416)).result.current).toBe(2);
  expect(renderHook(() => useHeaderFold(true, 608)).result.current).toBe(3);
});

it("draws every word in a window that answers no width query", () => {
  vi.spyOn(window, "matchMedia").mockImplementation(
    (query) =>
      ({ matches: false, media: query, addEventListener() {}, removeEventListener() {} }) as never,
  );
  expect(renderHook(() => useHeaderFold(true, 0)).result.current).toBe(0);
});

it("every icon-only control says its name in a tooltip", async () => {
  show(1100);
  const names = [...FOLDS.flat(), /^Switch to/];
  for (const name of names) {
    const button = control(name);
    expect(button.textContent, String(name)).toBe("");
    fireEvent.focus(button);
    const tip = await screen.findByRole("tooltip");
    expect(tip.textContent).toBe(button.getAttribute("aria-label"));
    fireEvent.blur(button);
    expect(screen.queryByRole("tooltip")).toBeNull();
  }
});

it("a worded control has no tooltip", () => {
  show(1920);
  fireEvent.focus(control("Settings"));
  expect(screen.queryByRole("tooltip")).toBeNull();
});

it("keeps the views beside the place while the bar is wide", () => {
  const { container } = show(1100);
  const place = container.querySelector<HTMLElement>(".plan-place")!;
  expect(within(place).getByRole("button", { name: /switch feature/i })).toBeTruthy();
  expect(within(place).getByRole("link", { name: "Files" })).toBeTruthy();
});

it("under 1024px keeps the place, the activity, More and Chat, and lists the rest in More", async () => {
  const { container } = show(1000);
  const bar = container.querySelector<HTMLElement>(".plan-appbar")!;
  const inBar = within(bar)
    .getAllByRole("button")
    .map((button) => button.getAttribute("aria-label") ?? button.textContent);
  expect(inBar).toEqual(["Switch feature, current: demo", "Activity: idle", "More", "Chat"]);
  expect(within(bar).queryByRole("link", { name: "Files" })).toBeNull();

  const more = control("More");
  fireEvent.focus(more);
  expect((await screen.findByRole("tooltip")).textContent).toBe("More");

  fireEvent.click(more);
  const menu = await screen.findByRole("dialog", { name: "More" });
  const rows = [...menu.querySelectorAll("a, button")].map((row) => row.textContent);
  expect(rows).toEqual([
    "Files",
    "Roles",
    "Inbox",
    "Ada",
    "Switch to dark mode",
    "Settings",
    "Help",
  ]);
});
