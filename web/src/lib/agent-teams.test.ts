import { expect, it } from "vitest";

import type { AgentFlow } from "@/api/schema";
import { agentTeams } from "@/lib/tokens";

/// A subagent whose fresh tokens are `input + cache_write + output`; the cache
/// reads are large so that counting them would show.
function agent(id: string, parent: string | null, input = 0): AgentFlow {
  const total = { input, cache_write: 10, cache_read: 5000, output: 1 };
  return {
    id,
    kind: "subagent",
    agent_type: "loom-software-engineer",
    parent,
    model: null,
    effort: null,
    unit_id: null,
    active: false,
    total,
    rate: total,
    series: [],
  };
}

it("counts each agent's direct members and sums their fresh tokens", () => {
  const teams = agentTeams([
    agent("lead", null, 999),
    agent("one", "lead", 100),
    agent("two", "lead", 200),
    agent("nested", "one", 300),
  ]);

  expect(teams.get("lead")).toEqual({ members: 2, fresh: 322 });
  expect(teams.get("one")).toEqual({ members: 1, fresh: 311 });
  expect(teams.has("two")).toBe(false);
});

it("counts nobody for an unknown parent or an agent naming itself", () => {
  const teams = agentTeams([agent("orphan", "gone", 100), agent("loner", "loner", 100)]);

  expect(teams.size).toBe(0);
});
