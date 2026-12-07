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

it("tells open from closed by height and run from not run by fill, with the state's tone", () => {
  const shape = (state: PlanState) => {
    const { container } = draw([plan(state, state)], state);
    const thread = container.querySelector(".thread")!;
    return { thread, shape: [thread.hasAttribute("data-open"), thread.hasAttribute("data-ran")] };
  };

  expect(shape("running").shape).toEqual([true, true]);
  expect(shape("written").shape).toEqual([true, false]);
  expect(shape("done").shape).toEqual([false, true]);
  expect(shape("retired").shape).toEqual([false, false]);
  expect(shape("running").thread.classList.contains("tone-executing")).toBe(true);
  expect(shape("done").thread.classList.contains("tone-completed")).toBe(true);
  expect(shape("retired").thread.classList.contains("tone-dimmed")).toBe(true);
  expect([...shape("written").thread.classList].some((name) => name.startsWith("tone-"))).toBe(
    false,
  );
});

it("stops a group at the cap", () => {
  const many = Array.from({ length: THREAD_CAP + 7 }, (_, index) =>
    plan(`w${index}`, "written", index),
  );
  const [group] = threadGroups(many);

  const { container } = draw(group!.plans, "written");

  expect(threads(container)).toHaveLength(THREAD_CAP);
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
