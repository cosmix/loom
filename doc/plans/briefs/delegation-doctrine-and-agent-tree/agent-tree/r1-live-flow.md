# R1: shared sidecar reader and the live flow

Stage `agent-tree`, worker R1 (`loom-software-engineer`). First read
`doc/plans/briefs/delegation-doctrine-and-agent-tree/agent-tree/common.md` in full, then this brief.

Goal: the Claude sidecar reader moves to `loom/src/provider_data/claude_sidecar.rs` and gains a validated
`parent_agent_id`. The live token flow reads it per subagent, carries it through `Source`, `AgentState`
and the checkpoint, and publishes `AgentFlow.parent` only when it names another subagent of the same
stage. Lanes come out in tree pre-order. Make `child-lane-names-its-parent` and
`forged-parent-is-dropped` in `loom/tests/agent_tree_contracts.rs` pass. Never edit that file or
`loom/tests/agent_tree_contracts/`.

## Files you own

- `loom/src/provider_data/claude_sidecar.rs` (new)
- `loom/src/provider_data/claude_sidecar_tests.rs` (new)
- `loom/src/provider_data/mod.rs`
- everything under `loom/src/tokens/`; new files `loom/src/tokens/flow_tree.rs` and
  `loom/src/tokens/flow_tree_tests.rs`
- `loom/src/status/data/sanitize_token_flow.rs` and `sanitize_token_flow_tests.rs`
- `loom/src/commands/status/web/model_tests_tokens.rs`
- every test file below that builds an `AgentFlow { .. }` literal; each gains `parent: None` and
  nothing else:
  - `loom/src/plan_server/chat/background/tests.rs` (line 41)
  - `loom/src/plan_server/chat/background/contract_tests.rs` (line 57)
  - `loom/src/commands/status/ui/tui/ledger/tokens_pane_tests.rs` (17)
  - `loom/src/commands/status/ui/tui/ledger/tests_tokens.rs` (41)
  - `loom/src/commands/status/ui/tui/ledger/tokens_jobs_tests.rs` (36)
  - `loom/src/commands/status/ui/tui/ledger/tokens_pane_models_tests.rs` (51)
  - `loom/src/commands/status/ui/tui/ledger/tests_models_contracts.rs` (61)
  - `loom/src/commands/status/ui/tui/ledger/tests_tokens_contracts.rs` (29)
  - already yours: `tokens/model_tests.rs` (30), `sanitize_token_flow_tests.rs` (34),
    `model_tests_tokens.rs` (24)

Some of these are `*contract*` files from earlier plans: the one-field addition is the only edit allowed.
Re-run `rg -n 'AgentFlow \{' loom` at the end; no literal may lack `parent`.

## Sidecar shape

Captured from live Claude Code sidecars (`agent-<id>.meta.json`, one JSON object, 3052 files sampled).
Values below are placeholders.

| Key | JSON type | Placeholder | Seen on |
| --- | --- | --- | --- |
| `agentType` | string | `"agent-type-here"` | every sidecar |
| `description` | string | `"short-description-here"` | every sidecar |
| `spawnDepth` | integer | `1` (depth 1), `2` (depth 2), `0` (teammate) | every sidecar |
| `requestShape` | string | `"background"` | every sidecar |
| `requestNonInteractive` | boolean | `true` | every sidecar |
| `toolUseId` | string | `"toolu_0000000000000001"` | all but teammates |
| `isBuiltIn` | boolean | `false` | nearly all |
| `model` | string | `"model-alias-here"` | most |
| `pickedEffortModel` | string | `"model-alias-here"` | nearly all |
| `finished` | boolean | `true` | most |
| `parentAgentId` | string | `"a0000000000000001"` | depth 2, and some depth 1 whose parent is a teammate |
| `spawnedAgentType` | string | `"agent-type-here"` | teammates |
| `taskKind`, `teamName`, `color`, `permissionMode` | string | `"text-here"` | teammates |
| `name` | string | `"text-here"` | some |
| `workflowPhase` | string | `"text-here"` | some; not read |
| `effort` | string | `"effort-here"` | some |
| `planModeRequired` | boolean | `false` | teammates |
| `isFork`, `modelNotNamed`, `launchedOnNamedModel`, `launchedWithDefaults`, `spawnedWithWorktree`, `stoppedByUser` | boolean | `false` | rare |
| `customAgentType`, `spawnMode`, `worktreeBranch`, `worktreePath` | string | `"text-here"` | rare |
| `revivedAt` | integer | `1700000000` | rare |

Facts that matter: `parentAgentId` never carries the `agent-` prefix and always matched a sibling
`agent-<id>.jsonl`; every sampled value passed `is_safe_id`. Depth-2 parents are depth 1; some depth-1
agents have a depth-0 teammate as parent, so a parent need not be a `loom-lead-engineer`.

## Steps

1. **Reader.** Create `loom/src/provider_data/claude_sidecar.rs` from
   `loom/src/commands/usage/agent_sidecar/mod.rs` (57 lines; R2 deletes that directory once your file
   exists, so copy now). Keep: `MAX_SIDECAR_BYTES = 64 * 1024`;
   `read_bounded(dir, Path::new("<stem>.meta.json"), MAX_SIDECAR_BYTES)` from `crate::fs::safe_read`
   (opens no-follow, so a symlinked sidecar errors); parse into `serde_json::Value`; a `text(key)`
   closure that keeps only non-empty strings; `agent_type = spawnedAgentType` else `agentType`;
   `tool_use_id = toolUseId`; `model = model`. Make `Sidecar` and `read_sidecar(transcript_path: &Path)
   -> Option<Sidecar>` `pub(crate)` with `pub(crate)` fields, add `parent_agent_id: Option<String>`
   from `parentAgentId`, and drop the cfg(test) `agent_type_from_sidecar` helper (R2's tests do not use
   it). Rewrite the module doc: it no longer talks about `fill_fallbacks`; say that usage fallbacks and
   the live flow both read it.
2. **Parent validation.** The check is `crate::agent_state::is_safe_id` (`loom/src/agent_state/safe_id.rs:7`:
   1 to 128 ASCII alphanumerics, `.`, `_`, `-`, first byte alphanumeric). It is the check
   `tokens/discover.rs` applies to every agent id (`subagent_source`, line 149, and the session stem,
   line 114). `agent_id_from_path` in `provider_data/resolve.rs:83` does no checking itself; do not
   look for one there. In the reader: `parent_agent_id = text("parentAgentId").filter(|id| is_safe_id(id))`.
   An unsafe, non-string, empty or oversize value reads as `None`; the rest of the sidecar is still
   returned. A missing, corrupt, oversize or symlinked sidecar returns `None` for the whole read, as
   today. Do not apply `is_safe_id` to the other three fields (unchanged behaviour).
3. **Register.** `loom/src/provider_data/mod.rs`: add `pub(crate) mod claude_sidecar;` and
   `#[cfg(test)] mod claude_sidecar_tests;` (same shape as the existing `claude_contract_tests` line).
4. **Reader tests** in `claude_sidecar_tests.rs`, tempdir only. Rewrite these three from
   `agent_sidecar/tests.rs` by description (R2 moves the other three to `commands/usage/sidecar_attribution_tests.rs`): a symlinked
   `agent-a1.meta.json` pointing outside reads `None`; the fixture
   `loom/src/plan_server/pressure/fixtures/teammate.meta.json` (`include_str!("../plan_server/pressure/fixtures/teammate.meta.json")`)
   reads `agent_type == "general-purpose"`; a truncated `{"agentType":` reads `None`. Add: a valid
   `parentAgentId` is kept; `../x`, `a\u0007b`, an empty string, a 129-character id and a number each
   read `parent_agent_id == None` while `agent_type` survives.
5. **`Source`** (`tokens/discover.rs:28-38`, `pub(super) struct Source`). Add
   `pub(super) parent: Option<String>` with a doc line. Update the three literals in this file:
   `main_source` (line 131) and `codex_source` (line 270) get `parent: None`;
   `subagent_source` (line 143, `fn subagent_source(stage_id, agent_id, path, agent_type) -> Option<Source>`)
   gains a last parameter `parent: Option<String>` stored as is.
6. **Slot into `session_sources`** (`discover.rs:104-125`). In the `for file in list_agent_files(..)` loop
   read `let parent = read_sidecar(&file).and_then(|sidecar| sidecar.parent_agent_id);` and pass it to
   `subagent_source`. Import `crate::provider_data::claude_sidecar::read_sidecar`. This reads one small
   bounded file (64 KiB cap) per subagent transcript per 5 s pass (`TRACKER_INTERVAL_SECS`), none for
   main or codex rows. No cache: the cost is accepted (common.md A12), to be revisited when a scan pass
   over a plan's recorded sessions takes visibly longer.
7. **Planner** (`tokens/planner.rs:98-100`, closure calling `subagent_source(&group.id, id, path,
   agent_type.clone())`): add `None`. `PlannerGroup` is unchanged.
8. **`AgentState`** (`tokens/accumulate.rs:33-52`, `AgentState::new` at 73, `restart` at 94). Add
   `pub(super) parent: Option<String>` after `agent_type`, `parent: None` in `new`, and make `restart`
   keep it: `let parent = self.parent.take();` and `parent,` in the struct update, next to `agent_type`
   and `unit`. Update the doc line of `restart`.
9. **`source_read.rs`** (lines 62-67 in `read_source`): after the `unit` block add
   `if source.parent.is_some() { agent.parent.clone_from(&source.parent); }`. Same only-when-`Some` rule as
   `agent_type`: a pass that races the sidecar write must not erase a parent read earlier.
10. **Checkpoint** (`tokens/checkpoint.rs:16`): `CHECKPOINT_VERSION` 6 to 7. No test pins the number
    (`checkpoint_tests.rs` uses `CHECKPOINT_VERSION + 1`). Leave `parent` without `serde(default)`: the
    version probe already refuses an older file before parsing it whole. The bump makes the first
    pass after an upgrade reread every transcript; that is expected, and you say so in your
    report.
11. **`AgentFlow`** (`tokens/model.rs:101-117`): add `pub parent: Option<String>` after `agent_type`,
    doc: the id of the agent that spawned this one, `null` unless that agent is a published subagent of
    the same stage. No `skip_serializing_if`: the key is always on the wire, `null` when absent.
12. **Ordering and publishing** (`tokens/flow_build.rs`). `ordered` (lines 120-144, 25 lines) is the only
    place that knows the stage's published agents; `stage_flow` (74-93) calls it and then `agent_flow`
    (95-118, the only non-test `AgentFlow {` literal). Create `loom/src/tokens/flow_tree.rs`
    (declare `mod flow_tree;` in `tokens/mod.rs`) with two functions, each under 50 lines:
    - `effective_parents(agents: &StageAgents) -> HashMap<&str, &str>` (child key to parent key). An entry
      exists only when the child is `AgentKind::Subagent`, its stored `parent` is the key of another
      `Subagent` agent in the same stage, and following the stored-parent chain from the child never
      returns to the child. That drops absent parents, self-parents, a parent naming a `main-` or
      `codex-` key, and every member of a cycle (A to B to A: both lose their parent and become
      roots). Resolve it iteratively in O(n): walk each unresolved chain with an explicit path
      stack, mark every node's state once (visiting, ok or dropped), and never recurse, because the
      ids come from an untrusted file. A subagent's published id equals its key (`short_id` returns
      the key for `Subagent`), so the parent value is published as the parent's key unchanged.
    - `preorder` takes the base-sorted list `ordered` already builds (sorted by `(kind_rank, first_seen,
      key)`) and the map, and returns the list with roots in their present order and each child directly
      after its parent and that parent's earlier children, children by `(first_seen, key)` with a missing
      `first_seen` last (`i64::MAX`, as now). Build the children map once and walk it with an explicit
      stack, in O(n), never by recursion.
    In `ordered`, sort as now, call the two helpers, then do the existing short-id mapping, and return
    `Vec<(String, &AgentState, Option<String>)>` (id, state, effective parent). `stage_flow` iterates
    the triple; `agent_flow(id, parent, agent, now)` sets `parent`. `fit_flow` needs no change.
    `short_id` and `kind_rank` stay where they are.
13. **Sanitizer** (`status/data/sanitize_token_flow.rs:59-69`, the `for agent in &mut stage.agents`
    loop): add `agent.parent.iter_mut().for_each(flatten);` beside `unit_id`. Extend
    `every_string_is_flattened` (`sanitize_token_flow_tests.rs:158`) and its `strings` array with a
    hostile `parent`.
14. **Status fixtures** (`commands/status/web/model_tests_tokens.rs:24`, `fixture_agent`): add
    `parent: None`. Agreement with W: W adds `"parent": null` to every agent row (three rows each) of
    `web/src/api/fixtures/snapshot.json` and `web/src/api/fixtures/plan-stats-snapshot.json`. Both are
    compared with serde output by `commands::status::web::model::tests::fixture_matches_serde_output`
    and `plan_stats_fixture_matches_serde_output`, so those two fail until W has edited the JSON; that
    is expected, report it, do not touch the JSON.
15. **The rest of the literals:** add `parent: None` to the sites listed under "Files you own". Add
    `parent: None` to the four test `Source {` literals: `tokens/checkpoint_tests.rs:14`,
    `tokens/pass_memo_tests.rs:139`, `tokens/tracker_tests.rs:102` and `:370`.
16. **Tests.** `loom/src/tokens/flow_build_tests.rs` is at 345 lines: put the new tree tests in a sibling
    `loom/src/tokens/flow_tree_tests.rs`, declared from `flow_tree.rs` the way `flow_build.rs` declares its
    tests (`#[cfg(test)] #[path = "flow_tree_tests.rs"] mod tests;`). It holds, with helpers in the style of
    `flow_build_tests.rs` (`agent(kind, first_seen, spent)`, `one_stage`; set `state.parent = Some(..)` on
    the state): pre-order with a sibling that started between parent and child; forged parent (absent id,
    self, cycle, `main-` key) publishes `null` and keeps its tokens in `StageFlow.total`; children order
    by `first_seen` then key; a three-deep chain; and a late-sidecar test driving three scan passes the
    way `tracker_tests.rs` does (`late_subagent_file_is_picked_up_and_unchanged_files_add_nothing`, with
    `tests_fixture::Fixture`): pass 1 without a sidecar publishes `parent: null` and the child at its
    base position; pass 2 with the sidecar publishes the parent, moves the lane directly after the
    parent and leaves every total unchanged; pass 3 with the sidecar corrupted keeps the parent.
    `accumulate_tests.rs` (`restart_forgets_the_file_but_keeps_the_agent_type`, line 248): `restart` keeps
    `parent`. `discover_tests.rs` (helpers `Fixture`, `add_subagent`, `sources`): a sidecar beside
    `agent-<AGENT>.jsonl` with `parentAgentId` gives `Source.parent`; no sidecar gives `None`.
    `model_tests.rs` (near line 84): `parent` serializes as present `null`. `planner_tests.rs`: rows carry
    `parent == None`.

## Traps

- `ordered` must never drop or duplicate a row: the stage total is the sum over all rows and the
  contract requires a forged row's tokens to count. Start from the full base list; every row is emitted
  exactly once, also when its parent is forged, absent or in a cycle.
- Match the parent against agent keys of `Subagent` kind, not published ids of all kinds: `main-` and
  `codex-` rows publish a shortened id, so an id comparison across kinds is wrong.
- `is_safe_id` is in `crate::agent_state`, not in `resolve.rs`. Parent ids reach file paths nowhere in
  this stage, but they reach the web payload and the terminal: the reader check plus the sanitizer
  `flatten` are both required.
- `Source` derives `Eq` and is compared in tests; `parent` must stay a plain `Option<String>`.
- `read_source` is the only writer of `agent.parent`; `AgentState::new` is also used by the checkpoint
  (`Checkpoint::agent`), which is why the value is set after creation, not in `new`.
- Test functions stay under 50 lines too. Build shared setup in helpers.
- The status-web fixture tests fail until W edits the JSON fixtures; run them last and say so.

## Checks you may run

Run from the repository root. Never the whole suite.

```bash
cargo test --manifest-path loom/Cargo.toml --lib provider_data::
cargo test --manifest-path loom/Cargo.toml --lib tokens::
cargo test --manifest-path loom/Cargo.toml --lib status::data::sanitize::
cargo test --manifest-path loom/Cargo.toml --lib plan_server::chat::background::
cargo test --manifest-path loom/Cargo.toml --lib commands::status::ui::tui::ledger::
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::model::tests::
cargo test --manifest-path loom/Cargo.toml --test agent_tree_contracts child_lane
cargo test --manifest-path loom/Cargo.toml --test agent_tree_contracts forged_parent
cargo test --manifest-path loom/Cargo.toml --test token_flow_contracts
cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path loom/Cargo.toml --check
cargo test --manifest-path loom/Cargo.toml --test maintainability
```

R1 and R2 edit one crate at once. Until R2 has reported, a build error in `commands::usage` or
`commands::subagents` is expected: do not fix it. Check your own files with
`cargo check --manifest-path loom/Cargo.toml --lib` and read only the errors in files you own; if
clippy or a build stops in R2's paths, say so in the report instead of editing them. Both workers
share the cargo target-directory lock, so builds queue. The stage's one full compile is the main
agent's. The two
`agent_tree_contracts` tests named above are the only ones of that file you must turn green.

## Report

List files changed (including each `AgentFlow {`/`Source {` literal touched), the checks run with their
results, whether the two status fixture tests failed on the missing JSON edit, that the checkpoint
version bump makes the first pass after an upgrade reread every transcript, and anything unresolved.
