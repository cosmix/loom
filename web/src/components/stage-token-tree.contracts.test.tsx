import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { afterEach, expect, it } from "vitest";

import fixtureJson from "@/api/fixtures/snapshot.json";
import { snapshotSchema } from "@/api/schema";
import { agentFlowSchema } from "@/api/token-schema";
import { StageTokens } from "@/components/stage-tokens";
import { applySnapshot } from "@/state/apply";

afterEach(cleanup);

type Fixture = typeof fixtureJson;
type FixtureAgent = Fixture["status"]["tokens"]["stages"][number]["agents"][number];
/// A fixture agent row with the parent key, typed the same before and after the
/// fixture rows gain "parent": null.
type Row = Omit<FixtureAgent, "parent"> & { parent: string | null };

const LEAD = "a0000000000000001";
const MEMBER_ONE = "a0000000000000002";
const MEMBER_TWO = "a0000000000000003";
const ORIGINAL = "a04baa183f888b773";

function subagentRow(raw: Fixture): Row {
  const base = raw.status.tokens.stages[0]?.agents.find((agent) => agent.kind === "subagent");
  if (!base) throw new Error("the fixture's first stage has no subagent row");
  return structuredClone(base) as Row;
}

/// An agent row cloned from the fixture's subagent, idle (all-zero series) or working.
function agentRow(raw: Fixture, id: string, parent: string | null, working: boolean): Row {
  const row = subagentRow(raw);
  const series = working ? row.series : row.series.map(() => 0);
  return Object.assign(row, { id, parent, series, active: working });
}

function renderStage(rows: (raw: Fixture) => Row[]) {
  const raw = structuredClone(fixtureJson);
  const stage = raw.status.tokens.stages[0];
  if (!stage) throw new Error("the fixture has no stage");
  (stage.agents as Row[]).push(...rows(raw));
  const store = createStore();
  applySnapshot(store, snapshotSchema.parse(raw));
  render(
    <Provider store={store}>
      <StageTokens stageId={stage.stage_id} />
    </Provider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "tokens" }));
}

function laneIds(): (string | null)[] {
  return screen.getAllByTestId("token-lane").map((lane) => lane.getAttribute("data-agent-id"));
}

function lane(id: string): HTMLElement {
  const found = screen
    .getAllByTestId("token-lane")
    .find((item) => item.getAttribute("data-agent-id") === id);
  if (!found) throw new Error(`no token-lane with data-agent-id ${id}`);
  return found;
}

/// The data-agent-id values of the folded agents, after opening the fold when it exists.
function earlierIds(): (string | null)[] {
  const fold = screen.queryByTestId("earlier-agents");
  if (!fold) return [];
  fireEvent.click(within(fold).getByRole("button"));
  return screen.queryAllByTestId("earlier-agent").map((item) => item.getAttribute("data-agent-id"));
}

it("a member lane names its lead and the lead shows its team", () => {
  renderStage((raw) => [
    Object.assign(agentRow(raw, LEAD, null, true), { agent_type: "loom-lead-engineer" }),
    agentRow(raw, MEMBER_ONE, LEAD, true),
    agentRow(raw, MEMBER_TWO, LEAD, true),
  ]);

  for (const id of [MEMBER_ONE, MEMBER_TWO]) {
    const member = lane(id);
    expect(member.getAttribute("data-parent")).toBe(LEAD);
    expect(member.getAttribute("data-agent-id")).toBe(id);
    expect(member.classList).toContain("border-l");
    expect(member.classList).toContain("pl-3");
  }
  const lead = lane(LEAD);
  expect(within(lead).getByTestId("lane-team").textContent?.trim()).toBe("team of 2");
  for (const id of [LEAD, ORIGINAL]) {
    expect(lane(id).hasAttribute("data-parent")).toBe(false);
    expect(lane(id).classList).not.toContain("border-l");
    expect(lane(id).classList).not.toContain("pl-3");
  }
  expect(within(lane(ORIGINAL)).queryByTestId("lane-team")).toBeNull();
});

it("an idle lead stays visible while a member is working", () => {
  const lead = (raw: Fixture) =>
    Object.assign(agentRow(raw, LEAD, null, false), { agent_type: "loom-lead-engineer" });
  renderStage((raw) => [
    lead(raw),
    agentRow(raw, MEMBER_ONE, LEAD, true),
    agentRow(raw, MEMBER_TWO, LEAD, false),
  ]);

  expect(laneIds()).toContain(LEAD);
  expect(earlierIds()).not.toContain(LEAD);

  cleanup();
  renderStage((raw) => [
    lead(raw),
    agentRow(raw, MEMBER_ONE, LEAD, false),
    agentRow(raw, MEMBER_TWO, LEAD, false),
  ]);

  expect(laneIds()).not.toContain(LEAD);
  expect(earlierIds()).toContain(LEAD);
});

it("a working grandchild keeps its parent and grandparent visible", () => {
  const [a, b, c] = [LEAD, MEMBER_ONE, MEMBER_TWO];
  renderStage((raw) => [
    agentRow(raw, a, null, false),
    agentRow(raw, b, a, false),
    agentRow(raw, c, b, true),
  ]);

  expect(laneIds().filter((id) => id === a || id === b || id === c)).toEqual([a, b, c]);
  expect(lane(b).getAttribute("data-parent")).toBe(a);
  expect(lane(c).getAttribute("data-parent")).toBe(b);
  const folded = earlierIds();
  for (const id of [a, b, c]) expect(folded).not.toContain(id);
});

it("agentFlowSchema parses a parent and rejects a row without the key", () => {
  const raw = structuredClone(fixtureJson);
  const named = agentRow(raw, ORIGINAL, "a0000000000000001", true);
  const orphan = agentRow(raw, ORIGINAL, null, true);
  const keyless: Partial<Row> = agentRow(raw, ORIGINAL, null, true);
  delete keyless.parent;

  expect(agentFlowSchema.safeParse(named).success).toBe(true);
  expect(agentFlowSchema.safeParse(orphan).success).toBe(true);
  expect(agentFlowSchema.safeParse(keyless).success).toBe(false);
});
