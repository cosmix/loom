# Agent tree: shared context for every worker

Stage `agent-tree` of `PLAN-delegation-doctrine-and-agent-tree`. Read this file first, then your own
brief. Line numbers are indicative; locate by symbol.

## What the stage fixes

A stage's main session (depth 0) spawns subagents (depth 1). A `loom-lead-engineer` subagent spawns
its own team (depth 2). Loom already finds every one of those transcripts and counts their tokens
under the right stage, agent type and model. It records nowhere which agent spawned which, so:

- the web dashboard shows a lead's members as ordinary lanes, mixed with the main session's workers;
- `loom usage` merges a lead's members with every other agent of the same type, and its
  `parent_model` figure compares every subagent with the main session's model, also when a lead
  spawned it;
- `loom subagents list` prints one flat list.

After this stage each surface names the spawning agent, and `loom usage` reports each lead's team:
how many members it spawned and what they cost. A lead that spawned nobody shows as a team of 0.

## Facts found in the tree

- Claude Code writes `agent-<id>.meta.json` beside every `subagents/agent-<id>.jsonl`. A depth-1
  sidecar carries `agentType`, `spawnDepth: 1`, `model`, `toolUseId` and further keys. A depth-2
  sidecar also carries `parentAgentId` (the spawning agent's id, without the `agent-` prefix) and
  `spawnDepth: 2`. Nested transcripts sit in the same flat `subagents/` directory as their parent.
- `loom/src/commands/usage/agent_sidecar/mod.rs` reads the sidecar into `serde_json::Value`, bounded
  to 64 KiB through `crate::fs::safe_read::read_bounded`, and keeps `agent_type`, `tool_use_id` and
  `model`. It ignores `parentAgentId`. It is private to `commands/usage`; its one caller is
  `commands/usage/parent_spawns.rs`.
- The live flow never reads the sidecar. `tokens/discover.rs` `session_sources` is the one function
  holding each transcript path; `subagent_source` builds the `Source`; `tokens/source_read.rs`
  copies `agent_type` onto `AgentState` (`tokens/accumulate.rs`), which is persisted in the
  checkpoint (`tokens/checkpoint.rs`, `CHECKPOINT_VERSION`); `AgentState::restart` keeps only
  `agent_type` and `unit`. `tokens/flow_build.rs` `agent_flow` is the only non-test construction of
  `AgentFlow`; `ordered` sorts lanes by `(kind_rank, first_seen, key)`.
- `tokens/planner.rs` also calls `subagent_source`, for planning sessions.
- `AgentFlow` (`tokens/model.rs`) has no `deny_unknown_fields`. The web schema
  `web/src/api/token-schema.ts` `agentFlowSchema` is `.strict()`, and
  `commands/status/web/model_tests.rs` `fixture_matches_serde_output` compares serde output with
  `web/src/api/fixtures/snapshot.json`, so Rust, the fixture and the schema change together.
- `status/data/sanitize_token_flow.rs` flattens every string field of an agent row in place.
- `commands/usage/sections/agents.rs` groups rows by `(agent_type, requested_model, model)`;
  `parent_matches` compares each subagent request with the main transcript's model of the session.
- The SubagentStart hook payload carries no spawner id, and `starts.jsonl` rows carry none.

## Decisions (authoritative; the plan's YAML wins only on file lists and commands)

- **A1. The sidecar is the one source of the parent.** No hook, `starts.jsonl` or `spawns.jsonl`
  change. `spawn_join.rs` is unchanged.
- **A2. One shared reader.** The reader moves to `loom/src/provider_data/claude_sidecar.rs` with
  `pub(crate)` items; `commands/usage/agent_sidecar/` is deleted and its tests move with the reader
  or stay under `commands/usage` where they use usage internals. `Sidecar` gains
  `parent_agent_id: Option<String>`. `spawnDepth` is not read: depth is the length of the parent
  chain. The planner bridge has its own reader of the same file: `read_agent_meta`, defined in
  `plan_session/bridge/agents.rs` and re-exported from `plan_session/bridge/registry.rs`;
  `plan_server/chat/background/groups.rs` holds another bounded meta reader. Both stay as they
  are in this stage.
- **A3. The parent id is untrusted.** The reader keeps `parentAgentId` only when it is a string that
  passes `crate::agent_state::is_safe_id` (`agent_state/safe_id.rs`), the check
  `tokens/discover.rs` applies to an agent id taken from a transcript file name. Anything
  else reads as no parent. A missing, corrupt, oversize or symlinked sidecar reads as no parent, as
  today.
- **A4. Live flow.** `Source`, `AgentState` and `AgentFlow` each gain `parent: Option<String>`,
  serialized as `parent`. `AgentState::restart` keeps it. `CHECKPOINT_VERSION` rises by one.
  `agent_flow` publishes `parent` only when a subagent with that id is among the same stage's
  published agents; otherwise `null`. A self-parent or a parent chain that loops publishes `null`
  and loses no row. Main and codex rows always carry `null`. A parent learned on a later scan
  pass (the sidecar can appear after the first lines were read) sets the parent, moves the lane
  and changes no total; a sidecar that later becomes unreadable keeps the learned parent.
- **A5. Lane order is tree pre-order.** `ordered` keeps the present order for rows without a
  published parent and places each child directly after its parent and that parent's earlier
  children, children ordered by `(first_seen, key)`. The tree order and the effective parents are
  computed iteratively in O(n), never by recursion: the ids come from an untrusted file. Build a
  children map once, walk it with an explicit stack, and mark each node's state once: visiting,
  ok or dropped. Web series stay index-aligned with the agent list, so no web reordering is
  needed.
- **A6. Planning sessions.** `tokens/planner.rs` passes `None` as the parent. The planner's
  background frame is unchanged.
- **A7. Web.** `agentFlowSchema` gains `parent: z.string().nullable()`. Every agent row of
  `snapshot.json` (and of any other fixture that holds `AgentFlow` rows) gains `"parent": null`.
  A lane whose agent has a parent renders as a member of that agent: see `w-lanes.md` for the
  pinned DOM surface.
- **A8. `loom usage`.** `Transcript` gains `parent_agent_id: Option<String>`, filled from the
  sidecar where `parent_spawns.rs` already reads it. `AgentReport` gains
  `teams: Vec<TeamRow>`, one row per subagent transcript that either has at least one member or
  whose agent type is `loom-lead-engineer`:

  ```rust
  pub struct TeamRow {
      pub lead_agent_id: String,
      pub lead_agent_type: String,
      pub stage_id: Option<String>,
      pub members: usize,
      pub member_types: Vec<String>, // distinct, sorted
      pub(crate) lead: UsageSummary, // the lead's own requests
      pub(crate) team: UsageSummary, // every direct and indirect member, the lead excluded
  }
  ```

  `lead` and `team` are `pub(crate)` because `UsageSummary` is; the JSON keys are `lead` and `team`.

  Rows sort by `team` S2 descending, then `lead_agent_id`. A member is a subagent transcript of the
  same Claude session whose parent chain reaches the lead. The text report prints one line per row
  under a `Teams` heading, and prints `0 members` for a lead that spawned nobody. An agent on a
  parent cycle has no effective parent and so is a member of no team, as A4 publishes it with no
  parent; an agent whose parent lies on a cycle keeps that parent on both surfaces. Summing `team` across rows counts a nested member once per lead above it; the Teams
  text does not sum rows.
- **A9. `parent_model`.** A subagent with a known parent transcript in the same session is compared
  with that parent's first non-synthetic model, and counts as `unknown` when that parent has none;
  every other subagent is compared with the main session's model, as today. A lead the main session
  spawned is such a subagent.
- **A10. `loom subagents list`.** `SubagentSummary` gains
  `parent: Option<String>` (`skip_serializing_if` none), read from the sidecar; the table prints it
  in a `PARENT` column, `-` when absent. The list reads the sidecar in the list path only:
  `gather_transcripts` in `loom/src/commands/subagents/render.rs`, after the classifier call, and
  sets `summary.parent` there. `analyze_with_evidence_at_ceiling` (`classify.rs`) stays free of
  it because `loom/src/commands/subagents/wait/stall.rs` calls it on every watch poll.
  `loom subagents list --json` rows carry `parent` only when set. A frozen contract,
  `subagents-list-names-the-parent`, drives the built binary for this.
- **A11. Not in this stage.** The terminal ledger's token pane keeps its flat list (its tests gain
  the new field in their `AgentFlow` literals and nothing else). The statistics view gains no
  dimension. Planning-session tokens stay out of the statistics totals.
- **A12. Accepted cost.** The sidecar read costs one bounded read (64 KiB cap) per subagent
  transcript per scan pass, none for main or codex rows. Revisit when a scan pass over a plan's
  recorded sessions takes visibly longer.

## Workers

| Worker | Tier | Owns |
| --- | --- | --- |
| R1 | sonnet | the shared reader, the live flow, the sanitizer, the status fixtures' Rust side |
| R2 | sonnet | `loom usage` teams and `parent_model`, `loom subagents list` |
| W | sonnet | the web schema, fixtures and lanes |

R1 and R2 edit one crate at once. R1 writes `loom/src/provider_data/claude_sidecar.rs` and its
`mod.rs` line first. Until the other worker has reported, a build error in the other worker's paths
is expected: do not fix it; check your own files with `cargo check --manifest-path loom/Cargo.toml
--lib` and read only errors in files you own. Both share the cargo target-directory lock, so
builds queue. The stage's one full compile is the main agent's.

R1 moves the reader first; R2 starts beside it against the interface pinned in A2 and A3:

```rust
pub(crate) struct Sidecar {
    pub(crate) agent_type: Option<String>,
    pub(crate) tool_use_id: Option<String>,
    pub(crate) model: Option<String>,
    pub(crate) parent_agent_id: Option<String>,
}
pub(crate) fn read_sidecar(transcript_path: &Path) -> Option<Sidecar>;
```

## Rules for every worker

- Files at most 400 lines and functions at most 50 lines, tests included. A file near the cap gets
  a sibling file.
- No placeholders and no stubs.
- No git and no `.loom/` paths. Edit only the files you own; report a needed edit elsewhere.
- Never edit `loom/tests/agent_tree_contracts.rs`, anything under
  `loom/tests/agent_tree_contracts/`, or `web/src/components/stage-token-tree.contracts.test.tsx`:
  they are written and frozen before you start. The frozen contract set also includes the
  text-report assertions (a `Teams` heading, `<lead id>: 0 members`, `<lead id>: 2 members`) and
  the earlier-agent rows' `data-agent-id`: the frozen web contract requires every `li` with
  `data-testid="earlier-agent"` to carry `data-agent-id` too.
- Fixtures and tests carry no user names, home directories or real agent ids.
- Record mistakes, decisions and surprises with `loom memory` at once. Never `loom knowledge`.
