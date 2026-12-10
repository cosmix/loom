import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { Provider, createStore } from "jotai";
import { MemoryRouter, useLocation } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import optionsFixture from "@/plan/api/fixtures/pressure-options.json";
import {
  pressureOptionsSchema,
  type PressureEnd,
  type PressureRunView,
} from "@/plan/api/schema-pressure";
import { pressureDialogAtom } from "@/plan/offers/actions-pressure";
import { RunElapsed, RunEnding } from "./pressure-done";
import { finishedRound, railRun, railStep } from "./pressure-test-harness";
import { pressureOptionsAtom } from "./use-pressure";

const plan = "doc/plans/PLAN-example.md";
const nextPlan = "doc/plans/PLAN-next.md";
const brief = "doc/plans/briefs/example/ui notes.md";
const options = pressureOptionsSchema.parse(optionsFixture);
const end = (kind: PressureEnd["kind"], more: Partial<PressureEnd> = {}): PressureEnd => ({
  kind,
  by: null,
  step: null,
  reason: null,
  line: null,
  ...more,
});

function recordedRun(rounds = 2): PressureRunView {
  const [review, codex, address] = finishedRound(1, "Done.");
  return railRun(
    [
      { ...review!, started_ms: 1000, ended_ms: 31_000, edits: [plan, brief, plan] },
      codex!,
      { ...address!, started_ms: 31_000, ended_ms: 66_999, edits: [brief, plan] },
    ],
    {
      rounds,
      tokens_total: 12_345,
      ended: end("recorded", { line: "2026-12-04 · 2 rounds · opus, gpt-6.1-terra" }),
    },
  );
}

function LocationProbe() {
  const location = useLocation();
  return <output aria-label="Current address">{location.pathname + location.search}</output>;
}

function mount(run: PressureRunView, plans = [plan, nextPlan, "doc/plans/PLAN-later.md"]) {
  const store = createStore();
  store.set(pressureOptionsAtom, { ok: true, value: { ...options, plans } });
  const view = render(
    <Provider store={store}>
      <MemoryRouter>
        <RunEnding run={run} />
        <LocationProbe />
      </MemoryRouter>
    </Provider>,
  );
  return { ...view, store };
}

const lastStop = () => screen.getByRole("group", { name: "Run end" });

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

it("holds the record line as a stop still ahead while the run is live", () => {
  mount(railRun([railStep(1, "codex", "running")]));

  const block = lastStop().closest<HTMLElement>(".rail-blk")!;
  expect(block.dataset.state).toBe("queued");
  expect(block.hasAttribute("data-stretch")).toBe(true);
  expect(within(lastStop()).getByText("Log the run at the end of the plan")).toBeTruthy();
  expect(screen.queryByRole("region", { name: "Pressure test summary" })).toBeNull();
});

it("closes a recorded run with the record line, the count, the files and the two actions", () => {
  mount(recordedRun());

  expect(within(lastStop()).getByText("Logged in the plan")).toBeTruthy();
  const record = within(lastStop()).getByText("2026-12-04 · 2 rounds · opus, gpt-6.1-terra");
  expect(record.closest(".rail-reason")?.hasAttribute("data-record")).toBe(true);
  expect(lastStop().querySelector(".text-\\(--tone-completed\\)")).not.toBeNull();
  // The recorded stop lists no files: the summary under it does.
  expect(within(lastStop()).queryByRole("list")).toBeNull();

  const summary = screen.getByRole("region", { name: "Pressure test summary" });
  expect(within(summary).getByRole("heading", { name: "Both rounds addressed" })).toBeTruthy();
  expect(summary.querySelector(".rail-meta")?.textContent).toBe(
    "1m5s · 12.3k tokens · 2 files edited",
  );
  const files = within(summary).getByRole("list", { name: "Edited files" });
  expect(within(files).getAllByRole("listitem")).toHaveLength(2);
  expect(
    within(files)
      .getAllByRole("link", { name: "Diff" })
      .map((link) => link.getAttribute("href")),
  ).toEqual([
    "/files/plans/PLAN-example.md?diff=head",
    "/files/plans/briefs/example/ui%20notes.md?diff=head",
  ]);
});

it.each([
  [1, "1 round addressed"],
  [3, "3 rounds addressed"],
])("counts %i rounds as %s", (rounds, heading) => {
  mount(recordedRun(rounds));
  expect(screen.getByRole("heading", { name: heading })).toBeTruthy();
});

it("freezes the summary's clock at the last ended step, and at zero for an end before the start", () => {
  vi.useFakeTimers();
  vi.setSystemTime(999_000);
  const run = recordedRun();
  mount({ ...run, started_ms: 90_000, steps: run.steps.slice(0, 1) });

  const summary = screen.getByRole("region", { name: "Pressure test summary" });
  expect(summary.querySelector(".rail-meta")?.textContent).toMatch(/^0s · /);
});

it("freezes the clock where a run with no ended step ended, not where the feed mounted", () => {
  vi.useFakeTimers();
  vi.setSystemTime(11_000);
  const live = railRun([railStep(1, "claude_pressure", "running")]);
  const draw = (run: PressureRunView) => (
    <span data-testid="clock">
      <RunElapsed run={run} />
    </span>
  );
  const view = render(draw(live));
  expect(screen.getByTestId("clock").textContent).toBe("10s");

  vi.setSystemTime(41_000);
  view.rerender(draw({ ...live, steps: [], ended: end("failed", { reason: "gone" }) }));
  vi.setSystemTime(100_000);
  view.rerender(draw({ ...live, steps: [], ended: end("failed", { reason: "gone" }) }));

  expect(screen.getByTestId("clock").textContent).toBe("40s");
});

it("opens the plan's HEAD diff from Review the changes", () => {
  mount(recordedRun());

  fireEvent.click(screen.getByRole("link", { name: "Review the changes" }));

  expect(screen.getByLabelText("Current address").textContent).toBe(
    "/files/plans/PLAN-example.md?diff=head",
  );
});

it("opens the pressure dialog with the first other available plan", () => {
  const { store } = mount(recordedRun());

  fireEvent.click(screen.getByRole("button", { name: "Test the next plan" }));

  expect(store.get(pressureDialogAtom)).toEqual({ open: true, plan: nextPlan });
});

it.each([{ plans: [plan] }, { plans: [] }])(
  "blocks Test the next plan with its reason when no other plan is available: $plans",
  ({ plans }) => {
    const { store } = mount(recordedRun(), plans);
    const button = screen.getByRole("button", { name: /Test the next plan/ });

    fireEvent.click(button);

    expect(button.getAttribute("aria-disabled")).toBe("true");
    expect(screen.getByText("There is no other plan to pressure-test.")).toBeTruthy();
    expect(store.get(pressureDialogAtom).open).toBe(false);
  },
);

it.each<[PressureEnd, string, string]>([
  [end("stopped", { by: "Dana" }), "Stopped by Dana", "The plan keeps the edits made so far"],
  [
    end("failed", { step: "codex", reason: "Codex exited with 1" }),
    "Codex failed",
    "Codex exited with 1",
  ],
  [end("interrupted", { reason: "The server restarted" }), "Interrupted", "The server restarted"],
])("ends a run that did not record as the rail's last stop: %j", (ended, title, detail) => {
  mount(railRun([railStep(1, "claude_pressure", "stopped", { edits: [plan] })], { ended }));

  const block = lastStop().closest<HTMLElement>(".rail-blk")!;
  // The last stop takes the free height, so the rail still ends at the composer.
  expect(block.hasAttribute("data-stretch")).toBe(true);
  expect(block.dataset.state).toBe("done");
  expect(within(lastStop()).getByText(title)).toBeTruthy();
  expect(within(lastStop()).getByText(new RegExp(detail))).toBeTruthy();
  expect(within(lastStop()).getByRole("link", { name: "Diff" }).getAttribute("href")).toBe(
    "/files/plans/PLAN-example.md?diff=head",
  );
  expect(screen.queryByRole("region", { name: "Pressure test summary" })).toBeNull();
  expect(screen.queryByRole("button", { name: /Test the next plan/ })).toBeNull();
  expect(lastStop().querySelector(".text-\\(--tone-blocked\\)") !== null).toBe(
    ended.kind === "failed",
  );
});

it("shows a configuration reason as written, line by line, and its markup as text", () => {
  const reason = "Configuration changed:\n- model: opus -> sonnet\n<img src=x onerror=alert(1)>";
  const { container } = mount(railRun([], { ended: end("failed", { reason }) }));

  expect(container.querySelector(".rail-reason")?.textContent).toBe(reason);
  expect(container.querySelector("img")).toBeNull();
  expect(within(lastStop()).getByText("The run failed")).toBeTruthy();
});

it("shows control characters in who stopped the run as markers", () => {
  mount(railRun([], { ended: end("stopped", { by: "Da‮na" }) }));

  expect(within(lastStop()).getByText("Stopped by Da⟨U+202E⟩na")).toBeTruthy();
});

it("the summary says reviewed when an address step did not run", () => {
  const recorded = { ended: end("recorded", { line: "logged" }), rounds: 2 };
  const reviews = [railStep(1, "claude_pressure"), railStep(2, "claude_pressure")];
  mount(railRun(reviews, { ...recorded, codex: false }));
  expect(screen.getByRole("heading", { name: "Both rounds reviewed" })).toBeTruthy();
  cleanup();

  const steps = [...finishedRound(1, "One."), railStep(2, "claude_address", "skipped")];
  mount(railRun(steps, recorded));
  expect(screen.getByRole("heading", { name: "Both rounds reviewed" })).toBeTruthy();
});
