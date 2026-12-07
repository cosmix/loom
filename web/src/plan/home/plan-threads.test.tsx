import { render } from "@testing-library/react";
import { expect, it } from "vitest";

import type { StandalonePlanView } from "@/plan/api/schema";
import { GroupThreads, hasThread, THREAD_CAP } from "@/plan/home/plan-threads";
import { threadGroups, type PlanState } from "@/plan/home/standalone-order";

function plan(slug: string, state: PlanState, index = 0): StandalonePlanView {
  return {
    slug,
    path: `doc/plans/PLAN-${slug}.md`,
    title: slug,
    state,
    last_change: new Date(Date.UTC(2026, 10, 1, 0, index)).toISOString(),
    pressure_date: null,
    has_summary: false,
  };
}

function draw(plans: StandalonePlanView[], state: PlanState, hot: string | null = null) {
  return render(<GroupThreads state={state} plans={plans} hot={hot} />);
}

const threads = (root: Element) => [...root.querySelectorAll(".thread")];

it("draws one thread per plan, hidden from assistive technology, with no stop", () => {
  const { container } = draw([plan("a", "done"), plan("c", "done", 1)], "done");

  const strip = container.querySelector(".threads")!;
  expect(strip.getAttribute("aria-hidden")).toBe("true");
  expect(threads(strip).map((thread) => thread.getAttribute("data-slug"))).toEqual(["a", "c"]);
  expect(strip.querySelector("button, a, [tabindex], [title]")).toBeNull();
});

it("draws every state's thread as the same mark, told apart by the state's tone alone", () => {
  const mark = (state: PlanState) => {
    const { container } = draw([plan(state, state)], state);
    const thread = container.querySelector(".thread")!;
    return { names: [...thread.classList], attributes: thread.getAttributeNames().sort() };
  };

  expect(mark("running").names).toEqual(["thread", "tone-executing"]);
  expect(mark("written").names).toEqual(["thread"]);
  expect(mark("done").names).toEqual(["thread", "tone-completed"]);
  expect(mark("retired").names).toEqual(["thread", "tone-dimmed"]);
  for (const state of ["running", "done", "retired"] as const) {
    expect(mark(state).attributes).toEqual(["class", "data-slug"]);
  }
  // The fixture's written plan has no pressure-test record.
  expect(mark("written").attributes).toEqual(["class", "data-slug", "data-untested"]);
});

it("draws a written group's pressure-tested plans first and solid, the untested hollow", () => {
  const plans = [
    plan("new", "written", 2),
    { ...plan("tested", "written", 1), pressure_date: "2026-11-05" },
    plan("old", "written"),
  ];

  const { container } = draw(plans, "written");

  expect(
    threads(container).map((thread) => [
      thread.getAttribute("data-slug"),
      thread.hasAttribute("data-untested"),
    ]),
  ).toEqual([
    ["tested", false],
    ["new", true],
    ["old", true],
  ]);
});

it("marks no other state's threads untested", () => {
  const { container } = draw([plan("a", "done")], "done");

  expect(container.querySelector("[data-untested]")).toBeNull();
});

it("draws no figure after a group inside the cap", () => {
  const { container } = draw([plan("a", "done")], "done");

  expect(container.querySelector(".threads__more")).toBeNull();
});

it("stops a group at the cap and counts the rest", () => {
  const many = Array.from({ length: THREAD_CAP + 7 }, (_, index) =>
    plan(`w${index}`, "written", index),
  );
  const [group] = threadGroups(many);

  const { container } = draw(group!.plans, "written");

  expect(threads(container)).toHaveLength(THREAD_CAP);
  expect(container.querySelector(".threads__more")?.textContent).toBe("+7");
  // The newest are the ones drawn.
  expect(threads(container)[0]!.getAttribute("data-slug")).toBe(`w${THREAD_CAP + 6}`);
});

it("marks only the hot plan's thread", () => {
  const plans = [plan("a", "written"), plan("b", "written", 1)];

  const { container } = draw(plans, "written", plans[1]!.path);

  expect(container.querySelectorAll("[data-hot]")).toHaveLength(1);
  expect(container.querySelector("[data-hot]")?.getAttribute("data-slug")).toBe("b");
});

it("finds a thread only for a plan inside the cap", () => {
  const many = Array.from({ length: THREAD_CAP + 1 }, (_, index) =>
    plan(`w${index}`, "written", index),
  );
  const groups = threadGroups([...many, plan("d", "done")]);

  expect(hasThread(groups, many[THREAD_CAP]!.path)).toBe(true);
  // The oldest of THREAD_CAP + 1 sorts last in its group, past the cap.
  expect(hasThread(groups, many[0]!.path)).toBe(false);
  expect(hasThread(groups, "doc/plans/PLAN-d.md")).toBe(true);
  expect(hasThread(groups, "doc/plans/PLAN-gone.md")).toBe(false);
});
