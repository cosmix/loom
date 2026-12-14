import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { afterEach, expect, it } from "vitest";

import fixtureJson from "@/api/fixtures/snapshot.json";
import { snapshotSchema } from "@/api/schema";
import { StageTokens } from "@/components/stage-tokens";
import { applySnapshot } from "@/state/apply";

afterEach(cleanup);

type Agent = (typeof fixtureJson)["status"]["tokens"]["stages"][number]["agents"][number];

/// A copy of the fixture's subagent under `id`, spawned by `parent`, with 1000 + 200
/// fresh tokens. An idle copy has an all-zero series.
function row(base: Agent, id: string, parent: string | null, working = true): Agent {
  const copy = structuredClone(base);
  const series = working ? copy.series : copy.series.map(() => 0);
  const total = { input: 1000, cache_write: 0, cache_read: 9000, output: 200 };
  return Object.assign(copy, { id, parent, series, total, active: working });
}

/// Renders the "server" stage opened, with `rows` appended to its agents.
function renderWith(rows: (base: Agent) => Agent[]) {
  const raw = structuredClone(fixtureJson);
  const stage = raw.status.tokens.stages.find(({ stage_id }) => stage_id === "server");
  const base = stage?.agents.find((agent) => agent.kind === "subagent");
  if (!stage || !base) throw new Error("the fixture has no server subagent");
  stage.agents.push(...rows(base));
  const store = createStore();
  applySnapshot(store, snapshotSchema.parse(raw));
  render(
    <Provider store={store}>
      <StageTokens stageId="server" />
    </Provider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "tokens" }));
}

function lanes(): HTMLElement[] {
  return screen.getAllByTestId("token-lane");
}

function ids(items: HTMLElement[]): (string | null)[] {
  return items.map((item) => item.getAttribute("data-agent-id"));
}

function openFold(): HTMLElement[] {
  fireEvent.click(within(screen.getByTestId("earlier-agents")).getByRole("button"));
  return screen.getAllByTestId("earlier-agent");
}

it("states the team's fresh tokens on the lead and notes no team elsewhere", () => {
  renderWith((base) => [
    row(base, "lead", null),
    row(base, "one", "lead"),
    row(base, "two", "lead"),
  ]);

  const note = screen.getByTestId("lane-team");
  expect(note.textContent).toBe("team of 2");
  expect(note.getAttribute("title")).toBe("2.4k fresh tokens in the team");
  expect(note.closest("li")?.getAttribute("data-agent-id")).toBe("lead");
});

it("folds an idle member of a working lead as a flat row without a team note", () => {
  renderWith((base) => [row(base, "lead", null), row(base, "idle", "lead", false)]);

  expect(ids(lanes())).not.toContain("idle");
  const folded = openFold();
  expect(ids(folded)).toEqual(["idle"]);
  expect(folded[0]?.hasAttribute("data-parent")).toBe(false);
  const earlier = folded[0] as HTMLElement;
  expect(earlier.dataset.provider).toBe("claude");
  expect(within(earlier).getByRole("img", { name: "Claude" })).toBeTruthy();
  expect(within(earlier).getByTestId("agent-dot").dataset.state).toBe("idle");
  expect(screen.getByTestId("lane-team").textContent).toBe("team of 1");
});

it("draws a lane with an unknown parent or its own id as parent as a plain lane", () => {
  renderWith((base) => [row(base, "orphan", "gone"), row(base, "loner", "loner")]);

  const added = lanes().slice(-2);
  expect(ids(added)).toEqual(["orphan", "loner"]);
  for (const item of added) {
    expect(item.hasAttribute("data-parent")).toBe(false);
    expect(item.classList).not.toContain("border-l");
    expect(item.classList).not.toContain("ml-2");
  }
  expect(screen.queryByTestId("lane-team")).toBeNull();
});

it("names each member's parent in its lane so depth reaches a screen reader", () => {
  renderWith((base) => {
    const [a, b, c] = [row(base, "a", null), row(base, "b", "a"), row(base, "c", "b")];
    return [
      Object.assign(a, { agent_type: "lead-a" }),
      Object.assign(b, { agent_type: "mid-b" }),
      Object.assign(c, { agent_type: "leaf-c" }),
    ];
  });

  const spawnedBy = (label: string) => screen.getByText(`spawned by ${label}`).closest("li");
  expect(spawnedBy("mid-b")?.getAttribute("data-agent-id")).toBe("c");
  expect(spawnedBy("lead-a")?.getAttribute("data-agent-id")).toBe("b");
  expect(screen.getAllByText(/^spawned by /)).toHaveLength(2);
  for (const lane of lanes()) {
    expect(within(lane).getAllByRole("img", { name: /^(Claude|OpenAI)$/ })).toHaveLength(1);
    expect(within(lane).getByTestId("agent-dot").dataset.state).toMatch(/^(live|idle)$/);
  }
});

it("keeps the incoming order when a member precedes its lead", () => {
  renderWith((base) => [row(base, "member", "lead"), row(base, "lead", null)]);

  expect(ids(lanes()).slice(-2)).toEqual(["member", "lead"]);
});

it("ends the ancestor walk on a parent loop and keeps the loop's rows visible", () => {
  renderWith((base) => [
    row(base, "first", "second", false),
    row(base, "second", "first", false),
    row(base, "worker", "first"),
  ]);

  expect(ids(lanes()).slice(-3)).toEqual(["first", "second", "worker"]);
  expect(screen.queryByTestId("earlier-agents")).toBeNull();
});
