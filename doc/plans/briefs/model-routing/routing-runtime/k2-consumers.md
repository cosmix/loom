# K2: launch, adjudication, reviewer and resolver-attempt consumers

Lane: codex, `gpt-6.2-astra`, effort high. Runs after K1. First read `common.md` in this directory.
K1 has already added, in files you cannot look up through the navigation kit (it answers from
the base commit): `AdjudicationSlot` and `DisputeKind::adjudication_slot` in
`loom/src/models/dispute.rs`, the six resolvers in
`loom/src/fs/work_dir/config_sections/routing.rs` re-exported from
`loom/src/fs/work_dir/config_sections.rs`, and `DEFAULT_ADJUDICATION_MODEL` in
`loom/src/claude.rs`. Open those files directly.

## Files owned

- `loom/src/models/session/types.rs`
- `loom/src/models/session/methods.rs`
- `loom/src/orchestrator/adjudication/session.rs`
- `loom/src/orchestrator/adjudication/session_tests.rs`
- `loom/src/orchestrator/adjudication/record.rs`
- `loom/src/orchestrator/adjudication/mod.rs`
- `loom/src/orchestrator/terminal/launch/prepare.rs`
- `loom/src/orchestrator/terminal/launch/prepare/command.rs`
- `loom/src/orchestrator/terminal/launch/tests_launch.rs`
- `loom/src/commands/hook/reviewer_model.rs`
- `loom/src/orchestrator/adjudication/record_tests.rs`
- `loom/src/commands/stage/merge_resolver.rs`
- `loom/src/orchestrator/core/mod.rs` (the one re-export line)
- `loom/src/orchestrator/core/merge_handler/resolver_attempts.rs`
- `loom/src/orchestrator/core/merge_handler/resolver_admission_tests.rs`

No `crate::models::session::Session` struct literal lists every field: `idle_stop_tests.rs:185`
ends with `..Session::new()`, `hooks_poll_guard.rs` and `hooks_read_guard.rs` define their own
local `struct Session`, and `plan_server/collab/comments/routes.rs:87` builds an unrelated
type. Adding `adjudication_slot` and `launch_model` breaks none of them; touch no file outside the list above.

Read-only and frozen: `loom/src/orchestrator/terminal/launch/prepare/launch_slots_contract_tests.rs`
(the contracts `launch-arms-use-their-slots` and `direct-launch-counts-its-attempt`; the `#[cfg(test)] mod launch_slots_contract_tests;`
line in `prepare.rs` is yours to keep).

## 0. Reachability

The plan's `reachable` checks walk only resolved source-graph edges, and the graph resolves
only a callee imported with `use` and called by bare name. In `prepare.rs`, `record.rs` and
`reviewer_model.rs` import every resolver you call with
`use crate::fs::work_dir::config_sections::{...};` and call it by bare name; never write
`crate::fs::work_dir::config_sections::resolve_*(..)` inline. The checks:
`resolve_merge_model_effort` and `resolve_adjudication_model_effort` reachable from
`model_and_effort`, `resolve_adjudication_model_effort` from `record_verdict_text`,
`resolve_first_round_reviewer_model_effort` from `resolve_for`, `adjudication_slot` from
`spawn_for`, `load_session_exact` from `record_verdict_text` and
`reserve_merge_resolver_attempt` from `spawn_merge_resolver` (import the last two with `use`
and call them by bare name).

## 1. The session carries its slot and launch model

`Session` (`loom/src/models/session/types.rs`) gains `pub adjudication_slot:
Option<AdjudicationSlot>` and `pub launch_model: Option<String>`, serialized like the other
optional per-type fields (`merge_source_branch` is the pattern: default on read, skipped when
`None`). `loom/src/models/session/methods.rs` gains
`pub fn with_adjudication_slot(mut self, slot: AdjudicationSlot) -> Self`.
`Session::new_adjudication(stage_id)` keeps its signature: about twenty tests call it.

`spawn_for` in `loom/src/orchestrator/adjudication/session.rs` already holds the typed request
(`job.request`). It builds the session as
`Session::new_adjudication(&job.stage.id).with_adjudication_slot(job.request.kind.adjudication_slot())`.
Keep the `adjudication_slot` call inside `spawn_for`: the plan's `reachable` check matches a
method by its last path segment and starts from `spawn_for`.
No request file is read at launch, so a failed read can no longer move a dispute to another
slot. `spawn_for` already saves the session `spawn_main_repo_session` returns
(`session.rs:198`); that session carries `launch_model` (section 2).

## 2. `model_and_effort`

`loom/src/orchestrator/terminal/launch/prepare.rs`: the signature becomes
`fn model_and_effort(kind: SessionType, stage: &Stage, session: &Session, work_dir: &Path) -> (String, String)`.
`prepare_session_launch_with` holds the `Session` and passes it to `claude_command`
(`prepare/command.rs:18-26`), which passes it on. `claude_command` already has seven
parameters, clippy's `too_many_arguments` limit, and the acceptance runs clippy with
`-D warnings`: replace its `kind: SessionType` parameter with `session: &Session` and read
`session.session_type` inside (`assigned_session` sets it, `prepare.rs:320`). Never add an
eighth parameter or an `allow` attribute.

- `SessionType::Merge` returns
  `resolve_merge_model_effort(work_dir, merge_resolver_attempts(work_dir, &stage.id))`.
  Import `merge_resolver_attempts` as `crate::orchestrator::core::merge_resolver_attempts`
  (re-exported `pub(crate)` at `loom/src/orchestrator/core/mod.rs:63-65`; the
  `merge_handler` module itself is private).
- `SessionType::Adjudication` returns `resolve_adjudication_model_effort(work_dir, slot)` with
  `slot = session.adjudication_slot.unwrap_or(AdjudicationSlot::General)`.
- `claude_command` returns the launched model beside the command and the effort;
  `prepare_session_launch_with` sets `session.launch_model = Some(model)` when the kind is
  `SessionType::Adjudication` (the binding becomes `mut`), before it returns the session.
- `Contract`, `Stage` and `Knowledge` arms are unchanged.
- Rewrite the doc comment above the function (lines 99-116) to the new truth: merge starts on
  the configured slot and a later attempt runs on at least opus at high; adjudication has two
  slots chosen by the dispute's kind; the contract writer default is sonnet/medium.

The file is 341 lines. Keep it under 380.

## 3. Adjudication

- Delete `resolve_model` and `DEFAULT_ADJUDICATION_MODEL` from
  `loom/src/orchestrator/adjudication/session.rs` and their re-exports from `mod.rs`.
- `loom/src/orchestrator/adjudication/record.rs`: `record_outcome` receives the judge's
  `session_id`. Load that session with `crate::fs::session_files::load_session_exact`
  (imported with `use`, called by bare name inside `record_verdict_text` or a helper it calls
  directly) and persist its `launch_model`. Only when there is no session id, no such session
  or no `launch_model` (a verdict recorded by hand with `loom stage adjudicate`), persist
  `resolve_adjudication_model_effort(work_dir, kind.adjudication_slot()).0`, where `kind` is
  the `DisputeKind` `record_verdict_text` already holds (from `ensure_recordable`). Say exactly
  that in the doc comment.
- `loom/src/orchestrator/adjudication/record_tests.rs`: add a test that saves a judge session
  whose `adjudication_slot` is `AssertionEdit` and whose `launch_model` is `sonnet` (what a
  launch with nothing set records), then writes `[models] adjudication_edit_model = "haiku"`
  into the work dir's `config.toml`, records a verdict with that session id, and checks the
  verdict record stores `sonnet`; and one with no session id that stores the slot's configured
  model.
- `loom/src/orchestrator/adjudication/session_tests.rs` lines 60-73 test the deleted function.
  Replace them with tests of the same strength against the new path: nothing set gives
  `opus` for the general slot; `[models] adjudication_model = "haiku"` in the project config
  gives `haiku`; and a leftover `[adjudication] model = "haiku"` alone changes neither the
  launch model nor the recorded model.

## 4. Reviewer hook

`loom/src/commands/hook/reviewer_model.rs`, `resolve_for(work_dir, stage)`: when no round counts
for the gate (the first-round branch), load the stage type with
`crate::fs::stage_store::load_stage(stage, work_dir)` (re-exported at
`loom/src/fs/stage_store/mod.rs:10`; `persistence` is a private module) and call
`resolve_first_round_reviewer_model_effort(work_dir, stage_type)`. A missing work dir, a missing
stage id or a stage file that does not load gives `None`; it never fails the hook. The
follow-up branch is unchanged. Add an inline test beside `renders_one_model_effort_line`: a
work dir holding a standard stage and `[models] standard_code_reviewer_model = "haiku"` prints
`haiku`; the same config with an integration-verify stage prints the general reviewer model.
Build the stage file the way the existing inline test builds its rounds, or with the stage
store's save function.

## 5. `tests_launch.rs`

Every `model_and_effort` call gains the session argument. Update the pinned values:

- `contract_sessions_use_the_contract_writer_slot_only`: `sonnet` / `medium`.
- `adjudication_runs_on_opus_unless_the_config_says_otherwise`: opus/high with nothing set;
  the override now comes from `[models] adjudication_model`; add a case where the session
  carries `with_adjudication_slot(AdjudicationSlot::AssertionEdit)` and expect
  `sonnet` / `medium`.
- `stage_sessions_still_run_on_the_stage_model`: merge is `sonnet` / `medium` with no attempt
  recorded, and `opus` / `high` once the attempt counter of the stage reads 2.
- `a_project_model_alone_leaves_effort_at_the_built_in`: built-in standard effort is `medium`.
- `integration_verify_and_knowledge_stages_launch_on_their_built_ins`: `sonnet` / `high` and
  `sonnet` / `medium`.

Change a pinned literal only to the value `common.md` gives. Never delete an assertion without
replacing it by one at least as strong.

## 6. Daemonless resolver launch

The daemon reserves an attempt before it spawns a resolver and gives it back when the spawn
fails (`resolver_spawn.rs:68-79` with `ReservedAttempt`, `resolver_attempts.rs:73-110`).
`spawn_merge_resolver` (`loom/src/commands/stage/merge_resolver.rs`, reached from stage
completion at `complete_route.rs:293` and `progressive_complete/outcome.rs:174`) launches
without one. Because the counter now picks the merge model, two direct launches would both
start on the first-attempt model.

- `resolver_attempts.rs`: make `ReservedAttempt` and `ReservedAttempt::keep` `pub(crate)`; add
  `pub(crate) fn reserve_merge_resolver_attempt(work_dir: &Path, stage_id: &str) ->
  anyhow::Result<ReservedAttempt>`: read `merge_resolver_attempts`, return an error at or
  above `MAX_MERGE_RESOLVER_ATTEMPTS`, else `ReservedAttempt::record(work_dir, stage_id,
  count)` with the io error as context. Rewrite the doc comment of
  `MAX_MERGE_RESOLVER_ATTEMPTS` (lines 33-37): "each spawn on `opus`/`xhigh`" becomes "each
  spawn on the merge slot, opus at high from the second attempt".
- `loom/src/orchestrator/core/mod.rs:63-65`: add `reserve_merge_resolver_attempt` to the
  existing `pub(crate) use merge_handler::resolver_attempts::{...}` line.
- `merge_resolver.rs`: in the launching branch, call `reserve_merge_resolver_attempt`
  immediately before `launch_resolver`, keep the reservation after `launch_resolver` and
  `publish_merge_session` succeed, and let it drop on every error after it, so a failed
  launch gives the attempt back. At the cap the error names the manual resolution steps
  (the stage worktree, `git merge`, `loom stage complete`). Keep the file under 400 lines.
- Tests in `resolver_admission_tests.rs`, through the admission entry points that file already
  drives (`cli_and_daemon_launch_only_one_resolver` is the pattern): a first direct launch
  leaves the counter at 1 (so `model_and_effort` gives sonnet/medium); a second direct launch
  leaves it at 2 (opus/high); a direct launch whose spawn fails leaves the counter where it
  was; a direct launch followed by a daemon takeover leaves it at 2 before the daemon's
  reservation, so the daemon's resolver launches on opus/high.

## Done

`cargo check --manifest-path loom/Cargo.toml --all-targets` passes and
`cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings` shows nothing in
your files. `rg -n 'config_sections::resolve_' loom/src/orchestrator/terminal/launch/prepare.rs loom/src/orchestrator/adjudication/record.rs loom/src/commands/hook/reviewer_model.rs`
lists only `use` lines. Report every file you touched outside the list above, with the reason.
