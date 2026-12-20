import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { Provider, createStore } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { ChatSnapshot } from "@/plan/api/schema-chat";
import type { PressureRunView } from "@/plan/api/schema-pressure";
import { snapshotAtom } from "../model";
import { fixture, item, turn } from "../transcript-test-kit";
import { finishedRound, railRun, railStep } from "./pressure-test-harness";
import { StepRail } from "./pressure-timeline";

const plan = "doc/plans/PLAN-example.md";
const starting = () =>
  railRun([railStep(1, "claude_pressure", "running"), railStep(1, "codex", "running")]);
const roundTwo = (rounds = 2) =>
  railRun(
    [
      ...finishedRound(1, "Both reviews are folded in."),
      railStep(2, "claude_pressure", "done", { reply: "The round 1 fixes hold.", edits: [plan] }),
      railStep(2, "codex", "running", { started_ms: 200_000 }),
    ],
    { rounds, step: "codex" },
  );

function mount(run: PressureRunView, snapshot: Partial<ChatSnapshot> = {}) {
  const store = createStore();
  store.set(snapshotAtom, {
    ...fixture,
    session: null,
    queue: [],
    turns: [],
    ...snapshot,
  });
  return render(
    <Provider store={store}>
      <MemoryRouter>
        <StepRail run={run} />
      </MemoryRouter>
    </Provider>,
  );
}

/** The rail's blocks in order, each as its stop's name and whether it stretches. */
function blocks(container: HTMLElement): [string, boolean][] {
  return [...container.querySelectorAll<HTMLElement>(".rail-blk")].map((block) => [
    block.querySelector("[role=group]")?.getAttribute("aria-label") ?? block.dataset.part ?? "",
    block.hasAttribute("data-stretch"),
  ]);
}

const stop = (name: string) => screen.getByRole("group", { name });

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(4000);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

it("draws a starting run in time order and stretches only the stops still ahead", () => {
  const { container } = mount(starting());

  expect(blocks(container)).toEqual([
    ["intro", false],
    ["round", false],
    ["Round 1 /pressure", false],
    ["Round 1 /address", true],
    ["Round 2", true],
    ["Run end", true],
  ]);
  // A stretching block leads with the gap that takes its share of the free height, and what has
  // not run is drawn as queued (the dashed line).
  for (const block of container.querySelectorAll<HTMLElement>(".rail-blk[data-stretch]")) {
    expect(block.firstElementChild?.className).toBe("rail-gap");
    expect(block.dataset.state).toBe("queued");
  }
  expect(container.querySelectorAll(".rail-blk:not([data-stretch]) .rail-gap")).toHaveLength(0);
  expect(within(stop("Run end")).getByText("Log the run at the end of the plan")).toBeTruthy();
  expect(within(stop("Round 2")).getByText("Round 2 of 2")).toBeTruthy();
});

it("runs the two reviews side by side on a split line, the address step after the join", () => {
  const { container } = mount(starting());
  const fork = container.querySelector<HTMLElement>(".rail-fork")!;

  expect([...fork.children].map((child) => child.className)).toEqual([
    "rail-split",
    "rail-body",
    "rail-body",
    "rail-join",
  ]);
  expect(within(fork).getByText("Claude reviews the plan")).toBeTruthy();
  expect(within(fork).getByText("Codex reviews the plan")).toBeTruthy();
  expect(fork.contains(stop("Round 1 /address"))).toBe(false);
});

it("turns one arrow per running step and no other live sign", () => {
  const { container } = mount(starting());

  const arrows = container.querySelectorAll('.plan-arrow-spinner[data-busy="true"]');
  expect([...arrows].map((arrow) => arrow.getAttribute("data-kind"))).toEqual([
    "claude_pressure",
    "codex",
  ]);
  expect(container.querySelector(".plan-spinner, .aurora-roundel, .activity-glyph")).toBeNull();
});

it("gives a single-round run no round ahead", () => {
  const { container } = mount({ ...starting(), rounds: 1 });

  expect(blocks(container).map(([name]) => name)).toEqual([
    "intro",
    "round",
    "Round 1 /pressure",
    "Round 1 /address",
    "Run end",
  ]);
  expect(screen.getByText("of 1")).toBeTruthy();
});

it("folds a finished round into one stop with what its address step settled", () => {
  const { container } = mount(roundTwo(3));

  const fold = stop("Round 1");
  expect(fold.closest(".rail-blk")?.getAttribute("data-part")).toBe("fold");
  expect(within(fold).getByText("Both reviews addressed · 1.5k tokens")).toBeTruthy();
  expect(within(fold).getByText("Both reviews are folded in.")).toBeTruthy();
  expect(fold.querySelector(".rail-reply")?.hasAttribute("data-clamp")).toBe(true);
  expect(fold.querySelector(".rail-clock")?.textContent).toBe("1m15s");
  expect(within(fold).getByRole("link", { name: "Diff" }).getAttribute("href")).toBe(
    "/files/plans/PLAN-example.md?diff=head",
  );
  expect(screen.queryByRole("group", { name: "Round 1 /address" })).toBeNull();
  expect(blocks(container).map(([name]) => name)).toEqual([
    "intro",
    "Round 1",
    "round",
    "Round 2 /pressure",
    "Round 2 /address",
    "Round 3",
    "Run end",
  ]);
});

it("opens a folded round into its three steps and folds it again", () => {
  mount(roundTwo());

  fireEvent.click(screen.getByRole("button", { name: "Show the steps of round 1" }));

  expect(stop("Round 1 /pressure")).toBeTruthy();
  expect(stop("Round 1 Codex")).toBeTruthy();
  expect(within(stop("Round 1 /address")).getByText("Both reviews are folded in.")).toBeTruthy();
  expect(screen.queryByRole("group", { name: "Round 1" })).toBeNull();
  const hide = screen.getByRole("button", { name: "Hide the steps of round 1" });
  expect(hide.getAttribute("aria-expanded")).toBe("true");

  fireEvent.click(hide);

  expect(stop("Round 1")).toBeTruthy();
  expect(screen.queryByRole("group", { name: "Round 1 /address" })).toBeNull();
  // The current round has no fold: it is the one being read.
  expect(screen.queryByRole("button", { name: /steps of round 2/ })).toBeNull();
});

it("hands the focus to the toggle that replaces the one the reader used", () => {
  mount(roundTwo());
  const show = screen.getByRole("button", { name: "Show the steps of round 1" });
  expect(show.getAttribute("aria-expanded")).toBe("false");
  // Nothing takes the focus before the reader acts.
  expect(document.activeElement).toBe(document.body);

  show.focus();
  fireEvent.click(show);

  const hide = screen.getByRole("button", { name: "Hide the steps of round 1" });
  expect(document.activeElement).toBe(hide);
  expect(hide.getAttribute("aria-expanded")).toBe("true");

  fireEvent.click(hide);

  const again = screen.getByRole("button", { name: "Show the steps of round 1" });
  expect(document.activeElement).toBe(again);
  expect(again.getAttribute("aria-expanded")).toBe("false");
});

it("shows a running step's model with its control characters made visible", () => {
  mount(
    railRun([
      railStep(1, "claude_pressure", "running", { model: "opus\u202E" }),
      railStep(1, "codex", "running"),
    ]),
  );

  const meta = stop("Round 1 /pressure").querySelector(".rail-meta")!;
  expect(meta.textContent).not.toContain("\u202E");
  expect(meta.textContent).toMatch(/^opus/);
});

it("estimates what is ahead from the round before, and a first round from nothing", () => {
  mount(roundTwo(3));

  expect(stop("Round 2 /address").querySelector(".rail-clock")?.textContent).toBe("~25s");
  // Round 3 would be measured by round 2, which has not finished.
  expect(stop("Round 3").querySelector(".rail-clock")).toBeNull();
  expect(stop("Round 2 Codex").querySelector(".rail-meta p")?.textContent).toBe(
    "gpt-6.1-terra · 50s in round 1",
  );
  cleanup();

  mount(starting());
  expect(stop("Round 1 /address").querySelector(".rail-clock")).toBeNull();
  expect(stop("Round 2").querySelector(".rail-clock")).toBeNull();
  expect(stop("Round 1 Codex").querySelector(".rail-meta p")?.textContent).toBe(
    "gpt-6.1-terra · its review appears here",
  );
});

it("shows a finished step's reply, whole for the latest and cut for the ones before it", () => {
  mount(roundTwo());
  fireEvent.click(screen.getByRole("button", { name: "Show the steps of round 1" }));

  const latest = stop("Round 2 /pressure");
  expect(within(latest).getByText("The round 1 fixes hold.")).toBeTruthy();
  expect(latest.querySelector(".rail-reply")?.hasAttribute("data-clamp")).toBe(false);
  expect(stop("Round 1 /address").querySelector(".rail-reply")?.hasAttribute("data-clamp")).toBe(
    true,
  );
  // A step that ended with no reply draws no empty output.
  expect(stop("Round 1 /pressure").querySelector(".rail-out, .rail-reply")).toBeNull();
});

it("renders a reply's markup as markdown text and never as HTML", () => {
  const reply = 'A **bold** claim <img src=x onerror="alert(1)">';
  const { container } = mount(
    railRun([railStep(1, "claude_pressure", "done", { reply }), railStep(1, "codex", "running")]),
  );

  expect(container.querySelector("img")).toBeNull();
  expect(container.querySelector(".rail-reply strong")?.textContent).toBe("bold");
});

it("shows a running Claude step's live tail: the open turn's latest five tool rows", () => {
  const names = ["one", "two", "three", "four", "five", "six"];
  const tools = names.map((name, index) =>
    item("tool", {
      id: `tool-${name}`,
      name: "Read",
      summary: `Read doc/${name}.md`,
      status: index === names.length - 1 ? "pending" : "done",
    }),
  );
  const run = starting();
  const session = { ...fixture.session!, id: run.steps[0]!.session_id!, kind: "pressure" as const };
  mount(run, {
    session,
    turns: [turn(tools, { tokens: { input: 1200, cache_write: 0, cache_read: 0, output: 300 } })],
  });

  const rows = within(stop("Round 1 /pressure")).getAllByRole("listitem");
  expect(rows.map((row) => row.textContent)).toEqual(
    names.slice(1).map((name) => `Readdoc/${name}.md`),
  );
  expect(rows.map((row) => row.dataset.status)).toEqual([
    "done",
    "done",
    "done",
    "done",
    "pending",
  ]);
  expect(stop("Round 1 /pressure").querySelector(".rail-meta")?.textContent).toBe(
    "opus · 1.5k tokens",
  );
  // The run's total counts a step at its end; the rail's first line adds the running step's.
  expect(document.querySelector(".rail-intro .rail-clock")?.textContent).toBe("3s · 1.5k");
});

it("links a step's file to its own turn diff while the turn is known, else to HEAD", () => {
  const run = railRun([railStep(1, "claude_pressure", "done", { edits: [plan] })]);
  const changed = { ...fixture.turns[0]!.changed_files[0]!, path: plan };
  const session = { ...fixture.session!, id: run.steps[0]!.session_id!, kind: "pressure" as const };
  mount(run, {
    session,
    turns: [turn([], { id: "turn-7", open: false, changed_files: [changed] })],
  });
  expect(screen.getByRole("link", { name: "Diff" }).getAttribute("href")).toBe(
    `/files/plans/PLAN-example.md?diff=turn&turn=${encodeURIComponent(`${session.id}/turn-7`)}`,
  );
  cleanup();

  mount(run);
  expect(screen.getByRole("link", { name: "Diff" }).getAttribute("href")).toBe(
    "/files/plans/PLAN-example.md?diff=head",
  );
  expect(screen.getByRole("link", { name: "PLAN-example.md" }).getAttribute("href")).toBe(
    "/files/plans/PLAN-example.md",
  );
});

it("shows the plan's name with control characters visible and the run's clock ticking", () => {
  mount({ ...starting(), plan: "doc/plans/PLAN-‮evil.md", tokens_total: 2500 });

  const intro = document.querySelector<HTMLElement>(".rail-intro")!;
  expect(intro.querySelector(".rail-plan")?.textContent).not.toContain("‮");
  expect(intro.querySelector(".rail-clock")?.textContent).toBe("3s · 2.5k");
});

const skippedAddress = (round: number) =>
  railStep(round, "claude_address", "skipped", { session_id: null });

it("draws a skipped address step as one quiet row with no clock, tokens or session", () => {
  mount(railRun([railStep(1, "claude_pressure"), railStep(1, "codex"), skippedAddress(1)]));

  const row = stop("Round 1 /address");
  expect(row.getAttribute("data-state")).toBe("skipped");
  expect(row.textContent).toBe("Skipped: Codex wrote no review skipped");
  expect(row.querySelector(".rail-clock, .rail-meta, .rail-out, a")).toBeNull();
});

it("folds a round whose address step was skipped and keeps the review's reply", () => {
  mount(
    railRun([
      railStep(1, "claude_pressure", "done", { reply: "Reviewed." }),
      railStep(1, "codex", "failed"),
      skippedAddress(1),
      railStep(2, "claude_pressure", "running"),
    ]),
  );

  const fold = within(stop("Round 1"));
  expect(fold.getByText("Claude reviewed the plan; Codex wrote no review · 0 tokens")).toBeTruthy();
  expect(fold.getByText("Reviewed.")).toBeTruthy();
});

it("draws a Claude-only run with no Codex or address stop", () => {
  const { container } = mount(
    railRun([railStep(1, "claude_pressure"), railStep(2, "claude_pressure", "running")], {
      codex: false,
      rounds: 3,
    }),
  );

  expect(blocks(container).map(([name]) => name)).toEqual([
    "intro",
    "Round 1",
    "round",
    "Round 2 /pressure",
    "Round 3",
    "Run end",
  ]);
  expect(screen.getByText("Claude reviewed the plan · 0 tokens")).toBeTruthy();
  expect(screen.getByText("The Claude review again.")).toBeTruthy();
});

it("closes a recorded Claude-only run with its record line", () => {
  const line = "2026-12-11: Claude opus; 1 round(s), Claude review only (Codex not installed)";
  mount(
    railRun([railStep(1, "claude_pressure")], {
      codex: false,
      rounds: 1,
      ended: { kind: "recorded", by: null, step: null, reason: null, line },
    }),
  );

  expect(within(stop("Run end")).getByText(line)).toBeTruthy();
});

it("splits the line for Claude, Codex and Agy when all three review, and names them folded", () => {
  const both = railRun(
    [
      railStep(1, "claude_pressure", "running"),
      railStep(1, "codex", "running"),
      railStep(1, "agy", "running"),
    ],
    { agy: true },
  );
  const { container } = mount(both);
  const fork = container.querySelector<HTMLElement>(".rail-fork")!;

  expect([...fork.children].map((child) => child.className)).toEqual([
    "rail-split",
    "rail-body",
    "rail-body",
    "rail-body",
    "rail-join",
  ]);
  expect(within(fork).getByText("Agy reviews the plan")).toBeTruthy();
  expect(
    within(stop("Round 1 /address")).getByText("Claude addresses the three reviews"),
  ).toBeTruthy();
  const arrows = container.querySelectorAll('.plan-arrow-spinner[data-busy="true"]');
  expect([...arrows].map((arrow) => arrow.getAttribute("data-kind"))).toEqual([
    "claude_pressure",
    "codex",
    "agy",
  ]);
});

it("draws an agy-only run without a Codex stop, and says Agy where Codex stood when skipped", () => {
  const steps = [
    railStep(1, "claude_pressure", "done"),
    railStep(1, "agy", "done"),
    railStep(1, "claude_address", "skipped", { session_id: null }),
  ];
  const { container } = mount(railRun(steps, { codex: false, agy: true, rounds: 1 }));

  expect(container.querySelector('[aria-label="Round 1 Codex"]')).toBeNull();
  expect(stop("Round 1 Agy")).toBeTruthy();
  expect(within(stop("Round 1 /address")).getByText("Skipped: Agy wrote no review")).toBeTruthy();
});

it("folds a round of both reviewers as all reviews addressed", () => {
  const steps = (round: number) => [
    ...finishedRound(round, "Folded in.").slice(0, 2),
    railStep(round, "agy", "done"),
    ...finishedRound(round, "Folded in.").slice(2),
  ];
  const run = railRun([...steps(1), railStep(2, "claude_pressure", "running")], { agy: true });
  mount(run);

  expect(within(stop("Round 1")).getByText(/^All reviews addressed/)).toBeTruthy();
});
