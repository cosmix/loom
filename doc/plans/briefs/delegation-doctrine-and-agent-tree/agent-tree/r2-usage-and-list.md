# R2: `loom usage` teams, `parent_model`, `loom subagents list`

Stage `agent-tree`, worker R2 (`loom-software-engineer`). First read
`doc/plans/briefs/delegation-doctrine-and-agent-tree/agent-tree/common.md` in full, then this brief.

Goal: `loom usage` reads each subagent's `parentAgentId` through the shared reader, reports each lead's
team (`agents.teams`) in JSON and text, and compares each subagent's model with its spawning agent's
model instead of always with the main session's. `loom subagents list` shows the spawning agent in a
`PARENT` column. Make `usage-reports-each-leads-team` and `parent-model-compares-with-the-spawning-agent`
in `loom/tests/agent_tree_contracts.rs` pass; never edit that file or `loom/tests/agent_tree_contracts/`.

R1 writes the reader you call, in parallel. Interface (pinned, final):
`crate::provider_data::claude_sidecar::{Sidecar, read_sidecar}` with
`Sidecar { agent_type, tool_use_id, model, parent_agent_id }` (all `Option<String>`, `pub(crate)`) and
`read_sidecar(transcript_path: &Path) -> Option<Sidecar>`. R1 validates `parent_agent_id` already
(safe-id shape; anything else reads `None`), so you do not re-validate it. Code against the signature.
If `loom/src/provider_data/claude_sidecar.rs` does not exist when you want to compile, work on the
rest and re-check later; never create or edit it. If you finish first, say so in the report.

R1 and R2 edit one crate at once. Until R1 has reported, a build error in R1's paths (`tokens/`,
`provider_data/`, `status/`) is expected: do not fix it. Check your own files with
`cargo check --manifest-path loom/Cargo.toml --lib` and read only the errors in files you own. Both
workers share the cargo target-directory lock, so builds queue. The stage's one full compile is the
main agent's.

## Files you own

- everything under `loom/src/commands/usage/` (including deleting `agent_sidecar/`)
- `loom/src/commands/usage/sections/agent_tree.rs` (new) and `sections/agent_tree_tests.rs` (new)
- `loom/src/commands/usage/sidecar_attribution_tests.rs` (new; the moved tests)
- everything under `loom/src/commands/subagents/`

## Steps

1. **Move the reader out.** Delete `commands/usage/agent_sidecar/` only after
   `loom/src/provider_data/claude_sidecar.rs` exists (`fd claude_sidecar loom/src/provider_data`). Remove
   `mod agent_sidecar;` (`commands/usage/mod.rs:16`) and add `#[cfg(test)] mod sidecar_attribution_tests;`
   next to the other test modules. Create `sidecar_attribution_tests.rs` from
   `agent_sidecar/tests.rs` (163 lines) keeping the three tests that use usage internals:
   `sidecar_fills_missing_agent_type`, `ledger_outranks_sidecar`, `main_scope_transcript_ignores_a_sidecar`,
   with their helpers `write_transcript`, `parse_one`, `write_sidecar`. Drop the three reader-only tests
   (`symlinked_sidecar_is_ignored`, `spawned_agent_type_outranks_a_teammate_name`,
   `malformed_sidecar_yields_no_type`) and the `use super::agent_type_from_sidecar;` line: R1 re-creates
   those three beside the reader. Keep `use crate::commands::usage::...` imports that remain used.
   Delete the old directory with `rm -r`.
2. **Repoint** `commands/usage/parent_spawns.rs:13`:
   `use crate::provider_data::claude_sidecar::{read_sidecar, Sidecar};`.
3. **`Transcript.parent_agent_id`.** Definition: `commands/usage/transcript_types.rs:96-132`
   (`pub struct Transcript`). Add `pub parent_agent_id: Option<String>` after `agent_type_from_sidecar`
   (line 114) with a doc line: the spawning agent's id from the sidecar, `None` for a main transcript
   or when the sidecar names none. Every `Transcript {` literal gains `parent_agent_id: None`:
   `commands/usage/transcript.rs:171` (`build_transcript`) and these test literals:
   `sections/polling_tests.rs:32`, `sections/totals_tests.rs:11` and `:46`, `sections/windows_tests.rs:7`,
   `sections/by_model_tests.rs:21`, `sections/rewrites_tests.rs:12`, `sections/agents_tests.rs:29`,
   `sections/peaks_tests.rs:24`, `sections/lifecycle_tests.rs:29`, `sections/attribution/tests.rs:95`,
   `sections/attribution/more_tests.rs:102`. Re-run `rg -n 'Transcript \{' loom/src` at the end.
4. **Fill it** in `ParentSpawns::fill_fallbacks` (`parent_spawns.rs:57-86`). Today it returns before
   reading the sidecar when the ledger already set `agent_type` and `requested_model` (lines 71-75).
   Change it so every `Scope::Subagent` transcript reads the sidecar once: return for other scopes;
   `let Some(sidecar) = read_sidecar(&file.path) else { return };`; set
   `transcript.parent_agent_id.clone_from(&sidecar.parent_agent_id);` first (the later
   `self.requested_model(file, sidecar)` consumes the sidecar); keep the two "only when `None`" fallbacks
   as they are. Update the doc comment at lines 57-59 (it says a sidecar nobody needs is not read).
   Add a test in `parent_spawns_tests.rs` (helper `subagent_file(project, sidecar_json)`, loop around
   line 295): a ledger-complete transcript still gets `parent_agent_id` from the sidecar, and a sidecar
   without the key leaves `None`.
5. **Teams and the spawning-agent index** in the new `sections/agent_tree.rs` (declare
   `pub mod agent_tree;` in `sections/mod.rs`, before `agents`; mount its tests with
   `#[cfg(test)] #[path = "agent_tree_tests.rs"] mod tests;` as `agents.rs:316-318` does).
   `agents.rs` is 318 lines against the 400 cap: all team code goes here.
   - `pub struct TeamRow` exactly as pinned in `common.md` A8, `#[derive(Debug, serde::Serialize)]`.
     Make `lead` and `team` `pub(crate)`: `UsageSummary` is `pub(crate)`, and a `pub` field of that type
     trips the `private_interfaces` lint; `AgentModelRow.summary` (`agents.rs:43`) does the same. They
     serialize as the nine-key `UsageSummary` object (`fresh_input` ... `s3`); do not flatten.
   - `SubagentIndex<'a>`: a map `(session_id, agent_id) -> &Transcript` over every `Scope::Subagent`
     transcript with `agent_id: Some`, built from the full `transcripts` slice, not from the
     request-filtered `subagents` list in `build` (a lead with no request in the window still parents
     members). Method `parent_of(&self, t: &Transcript) -> Option<&Transcript>`: `t.parent_agent_id`
     looked up with `t.session_id`; `None` when absent or not found.
   - Effective parents first, by the live flow's rule (A4), so both surfaces agree: an agent lies on
     a parent cycle when following `parent_of` from it returns to its own id (a self-parent is a cycle
     of one), and such an agent has no effective parent. An agent whose parent lies on a cycle keeps
     that parent. Compute this once per session without recursion, marking each transcript once
     (unvisited, on the current path, done), so the pass is O(n). `parent_matches` (step 7) reads the
     effective parent too.
   - Members: build `members_of: HashMap<(session, lead id), Vec<&Transcript>>` in one pass: for every
     indexed transcript M, walk the effective parents upward and push M under each ancestor it meets.
     Effective parents hold no cycle, so every walk ends. M never joins its own team, A to B to A
     gives neither a member, and T whose parent is A stays a member of A alone.
   - `pub fn build_teams(transcripts: &[Transcript]) -> Vec<TeamRow>`: one row for each indexed
     transcript with at least one member, or whose type is `loom-lead-engineer` (use the existing
     `agent_type(transcript)` from `agents.rs:276`, changed to `pub(super)`; it falls back from ledger and
     sidecar to prompt inference, as `by_agent_model` does). `members` counts transcripts, also those
     with no request in the window. `member_types`: distinct `agent_type` of the members, sorted.
     `lead` and `team` add every non-synthetic request (`request.model != SYNTHETIC_MODEL`, skipped as in
     `by_agent_model`) of the lead, and of all members, with `UsageSummary::add`. `stage_id` is the lead
     transcript's. Sort by `team.accounting.s2` descending (`total_cmp`), then `lead_agent_id`.
   - `pub fn render_teams(teams: &[TeamRow])`: nothing when empty; else `heading("Teams")` (from
     `sections::fmt`, as `render` uses for `Subagents`) and one `println!` per row via a `team_line`.
6. **Wire it** in `agents.rs`. `AgentReport` (line 16): add `pub teams: Vec<TeamRow>`; `build` (54-79) sets
   `teams: agent_tree::build_teams(transcripts)`; `render` (81-119): after the `parent-model requests`
   line call `agent_tree::render_teams(&report.teams)`. `render` returns early at line 83 when there are
   no subagent transcripts with requests; leave that, JSON still carries `teams`.
   Text format. The existing neighbour (`agent_model_line`, `agents.rs:134`):

   ```rust
   "    {} / requested {} / {}: {} transcripts, {} requests, input {}, output {}, S2 {}"
   ```

   Use the same 4-space indent, `inline_safe` on every transcript-derived string, `format_u64`,
   `format_f64`, and write the team line as:

   ```text
   {lead_type} / {lead_agent_id}: {members} members [{type, type}], lead S2 {x}, team input {n}, output {n}, S2 {x}
   ```

   with `, stage {id}` appended when `stage_id` is `Some`. A row with `members == 0` prints:

   ```text
   {lead_type} / {lead_agent_id}: 0 members, lead S2 {x}
   ```

   with no bracket and no team figures; both lines start with the 4-space indent. Always `members`,
   never a singular form, as the neighbour prints `1 transcripts`. The frozen contract asserts a
   `Teams` heading, `<lead id>: 0 members` and `<lead id>: 2 members`. The text does not sum rows:
   summing `team` across rows counts a nested member once per lead above it.
7. **`parent_model`** (`agents.rs:235-259`, `fn parent_matches(subagents: &[&Transcript], parents:
   &BTreeMap<String, String>) -> ParentModelMatch`). Keep `parent_models` (main session model per session,
   lines 148-161) as it is. Add the index as a third argument. For each subagent request: when
   `transcript.parent_agent_id` names a transcript the index finds in the same session, the expected model
   is that parent's first non-synthetic model, and a parent with no such request counts as `unknown`
   (the main session is not its spawner, so do not fall back); every other subagent keeps today's
   lookup of `parents.get(&transcript.session_id)`. Compute the expected model once per transcript,
   outside the request loop. Update the existing test `parent_models_skips_a_synthetic_first_request`
   (`agents_tests.rs:196-214`) to build and pass the index. The level-1 lead L itself has the main
   session as parent, so its own requests are compared with the main model; the contract's `different`
   counts every level-1 agent's requests that differ from main. If the frozen test counts differently,
   stop and report.
8. **`loom subagents list`.** `SubagentSummary` (`subagents/classify.rs:46-74`): add after `agent_type`
   `#[serde(skip_serializing_if = "Option::is_none")] pub parent: Option<String>` (doc: the spawning
   agent's id from the sidecar), so `loom subagents list --json` rows carry `parent` only when set.
   `rg -n 'SubagentSummary \{' loom/src/commands/subagents` shows the struct definition
   (`classify.rs:46`) and two literals in `subagents/summary.rs` (`with_last` line 29, `empty` line 56);
   the classifier and `render_native.rs::summary_for` build through those two functions. Both literals
   get `parent: None`; `with_last` already has seven parameters, so do not add an eighth. Read the
   sidecar in the list path only: in `render.rs` `gather_transcripts` (line 76), after the
   `classify::analyze_with_evidence_at_ceiling` call returns `Ok(summary)`, set
   `summary.parent = read_sidecar(&path).and_then(|sidecar| sidecar.parent_agent_id);` (make `summary`
   mutable) and import `read_sidecar`. `analyze_with_evidence_at_ceiling` (`classify.rs`) stays free of
   the sidecar read, because `subagents/wait/stall.rs` calls it on every watch poll. Native codex rows
   keep `None`; leave `render_native.rs` alone. A frozen contract,
   `subagents-list-names-the-parent`, drives the built binary for this.
9. **`PARENT` column** (`subagents/table.rs`). Append it after `PEAK TOK`, last and unpadded, so no
   existing column moves and no width pass is needed: add `"PARENT"` to the header format
   (line 71-72) and `summary.parent.as_deref().unwrap_or("-")` to the row format (line 91-100). The two
   format strings change together. Ids come out of the sidecar already shape-checked, so print them raw
   like `agent_id`. No existing test pins the list's table text: add a header test in `table.rs`'s
   `mod tests` that `table_header(..)` ends with `PARENT`.
10. **Tests.** `sections/agent_tree_tests.rs`: two members and a nested member under one lead; a lead
    with none shows `members == 0`; a self-parent terminates; an A/B cycle terminates and gives
    neither A nor B as a member of any row, while T whose parent is A stays A's one member; a parent in another session is ignored; sort order; a non-lead type with
    members gets a row. `render_tests.rs` (`gather(..)`, as the tests at lines 55-90 call it; 203
    lines, so keep additions short): a sidecar with `parentAgentId` beside the transcript gives
    `summary.parent`; none gives `None`. Keep every test function under 50 lines.

## Traps

- `fill_fallbacks` skips the sidecar today for a ledger-complete transcript. Keeping that early return
  would leave `parent_agent_id` empty for every ledger-covered agent, which is the common case.
- `Transcript.agent_id` is the file stem without the `agent-` prefix (`resolve::agent_id_from_path`), the
  same form as `parentAgentId`. Never add or strip a prefix.
- Nested agents share the flat `subagents/` directory and the parent session's `session_id`, so session
  equality alone does not make a member: use the parent chain.
- Real data has non-lead parents (a senior engineer with members, teammates with children), so teams
  are not limited to `loom-lead-engineer`.
- `agent_type` can be `"unknown"` for a transcript with neither ledger nor sidecar; it still sorts and
  prints.
- Never print or serialize an unflattened transcript string: reuse `inline_safe` as the neighbours do.

## Checks you may run

Run from the repository root. Never the whole suite.

```bash
cargo test --manifest-path loom/Cargo.toml --lib commands::usage::
cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::
cargo test --manifest-path loom/Cargo.toml --test agent_tree_contracts usage_reports
cargo test --manifest-path loom/Cargo.toml --test agent_tree_contracts parent_model
cargo test --manifest-path loom/Cargo.toml --test usage_accounting_contracts
cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path loom/Cargo.toml --check
cargo test --manifest-path loom/Cargo.toml --test maintainability
```

If the crate does not compile because of R1's unfinished files (`tokens/`, `provider_data/`), report that
instead of editing them.

## Report

List files changed (every `Transcript {` literal touched), the checks run with results, whether R1's
reader existed when you finished, and anything unresolved.
