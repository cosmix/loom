# file-shape / T4a: orchestrator core, monitor, retry, merge attribution, spawner

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md`, then `doc/plans/briefs/code-quality-remediation/file-shape/shape.md`. Paths are relative to `loom/`. No git, no `.loom/`; run no test that needs a git fixture, tmux, network or a confined child (the `merge_attribution` tests build git repositories: compile them, do not run them).

## Goal

Seven function rows leave the ledger (six production, one inline test) and one fragment is merged away: `handle_one_event` (116 lines), `detect_stage_changes` (56), `classify_failure` (64), `attribute_main_repo_merge` (99), `reconcile_main_repo_active_merge` (64), `generate_crash_report` (98) and the inline test `test_classify_failure` (85); `core/loop_recovery/child_disposition.rs` is merged into `park.rs`. This territory holds no `too_many_arguments` allow.

## Files owned

`src/orchestrator/core/**`, `src/orchestrator/monitor/**`, `src/orchestrator/retry.rs`, `src/orchestrator/merge_attribution.rs`, `src/orchestrator/merge_attribution/**`, `src/orchestrator/spawner.rs`. Create `src/orchestrator/retry_tests.rs` and `src/orchestrator/core/event_handler/session_dispatch.rs`. Delete `src/orchestrator/core/loop_recovery/child_disposition.rs`. You edit no file outside these paths. Two files inside your territory belong to other units' edits; leave their lines alone:

- `src/orchestrator/core/stage_spawn_signal.rs`: T3 rewrites its one `generate_signal_with_skills` call.
- `src/orchestrator/monitor/running_command_tests.rs`: T4b rewrites its `create_wrapper_script` call and the `use` line of that function.

## Start from

```bash
rg -n '^(file|function) src/orchestrator/(core|monitor|retry|merge_attribution|spawner)' maintainability-baseline.txt
fd 'child_disposition.rs' src/orchestrator/core
rg -n 'fn handle_one_event|fn announce_context_band|fn detect_stage_changes|fn classify_failure|fn attribute_main_repo_merge|fn generate_crash_report' src/orchestrator -g '*.rs'
```

Entry symbols: `handle_one_event` (`core/event_handler.rs`; the orchestrator-core stage turned the `EventHandler` trait into inherent methods, so the `on_*` handlers it calls may now be plain methods), `detect_stage_changes` (`monitor/detection.rs`), `classify_failure` (`retry.rs`), `attribute_main_repo_merge` and `reconcile_main_repo_active_merge` (`merge_attribution.rs`), `generate_crash_report` (`spawner.rs`), `session_child_disposition` (`core/loop_recovery/child_disposition.rs`). Re-run the commands; drop any item the tree no longer shows.

## Steps

1. `handle_one_event`: removing only the six session-health arms leaves about 66 lines, so move two groups of arms into a new file `core/event_handler/session_dispatch.rs` (declare `mod session_dispatch;` in `event_handler.rs`; `//!` comment: the monitor events that act on one session, by group). It holds two `impl Orchestrator` methods, both `pub(super)`:
   - `handle_session_health_event(&mut self, event: MonitorEvent) -> Result<()>` with the arms `SessionContextWarning`, `SessionContextCritical` (both call `announce_context_band`, imported with `use super::announce_context_band;`), `SessionHung` (the `HungReport` build and `on_session_hung`), `HeartbeatReceived` (`apply_heartbeat(HeartbeatApply::new(..))`), `BudgetExceeded` and `AdjudicatorStalled`.
   - `handle_session_end_event(&mut self, event: MonitorEvent) -> Result<()>` with the arms `SessionCrashed`, `SessionNeedsHandoff`, `MergeSessionCompleted`, `ContractPhaseFinished` and `ContractSessionEnded`.
   Arm bodies are copied unchanged. Each method ends with `_ => unreachable!("<what> event sent to the <name> dispatcher")`, the pattern `loop_recovery/mod.rs` uses for `handle_loop_recovery_event`. In `handle_one_event` route each group with one or-pattern arm, `event @ (MonitorEvent::A { .. } | MonitorEvent::B { .. } | ..) => self.handle_session_health_event(event)?`, and merge the two arms that already forward to `handle_loop_recovery_event` (`StageWaitingForInput`; `CompletionPending` and `CompletionBlocked`) into one or-pattern arm. `StageCompleted`, `StageBlocked`, `StageResumedExecution` and `StageNeedsHumanReview` stay in place. The match stays exhaustive over `MonitorEvent`, so a new variant fails to compile in the outer match. Move the imports only the moved arms use (`HungReport`, `HeartbeatApply`) into the new file; `handle_one_event` ends near 42 lines and `event_handler.rs` shrinks.
2. `detect_stage_changes` (`monitor/detection.rs`): extract `fn status_change_event(stage: &Stage) -> Option<MonitorEvent>` holding the `match current_status` (completed, blocked with its `"Unknown reason"` fallback, waiting-for-input, needs-human-review; no event for needs-handoff and the default arm). The loop keeps the previous-status compare, the resumed-execution event, the `last_stage_states` insert and `needs_handoff_event`, in that order.
3. `classify_failure` (`retry.rs`): replace the `if` chain with `const FAILURE_RULES: &[(FailureType, &[&str])]` in the existing priority order (crash, process, orphan; conflict, merge; context, token, handoff; timeout; build, compilation, rustc, tsc; test, assertion, failed; lint, type error, syntax; blocked by user, manually blocked) and a loop returning `failure_type.clone()` for the first rule whose keyword the lowercased reason contains (`FailureType` is `Clone`, not `Copy`), else `FailureType::Unknown`. Keep the doc comment and the one-line reason comments beside each rule.
4. `test_classify_failure` (`retry.rs`, 85 lines, ledgered): the function has no fixture set-up to extract, since its body is 18 `assert_eq!` statements in nine comment groups (SessionCrash, ContextExhausted, TestFailure, BuildFailure, CodeError, Timeout, UserBlocked, MergeConflict, Unknown). Split it along those groups into three `#[test]` functions in `retry_tests.rs`, copying every assertion statement and its group comment unchanged and in order: `test_classify_failure` keeps SessionCrash, ContextExhausted, TestFailure and BuildFailure (about 41 lines); `test_classify_failure_code_timeout_and_user_blocked` takes CodeError, Timeout and UserBlocked; `test_classify_failure_merge_conflict_and_unknown` takes MergeConflict and Unknown. Then move `mod tests { .. }` of `retry.rs` to `src/orchestrator/retry_tests.rs` with `#[cfg(test)] #[path = "retry_tests.rs"] mod tests;`. No other test of the module changes.
5. `merge_attribution.rs`: the removals stage deleted the `BaseConflict` carve-out (the `current_branch` call, the `loom/_base/` prefix test and the base-conflict session test); the function now holds about 77 lines, still over the limit. Extract three passes returning `Option<(String, AttributionSource)>`: `attribute_by_merge_session(repo_root, merge: &InProgressMerge, stages, sessions)`, `attribute_by_branch_head(repo_root, merge, stages)` and `attribute_by_completed_commit(merge, stages)`. `attribute_main_repo_merge` keeps its doc comment and its order: detect the merge (none returns `MergeAttribution::None`), merge session, branch head, completed commit, unattributed; the three passes chain with `.or_else(..)` and the function builds `MergeAttribution::Attributed { stage_id, merge, source }` once, or `GlobalUnattributed(merge)`. Keep the `let _ = work_dir;` line. In `reconcile_main_repo_active_merge` extract `fn outcome_for_attributed(stage_id: String, work_dir: &Path) -> Result<ReconciliationOutcome>` holding the body of the `Attributed` arm (the record update with its context message, the non-merge-status warning, the mutation error log).
6. `spawner.rs`: split `generate_crash_report` into `crash_report_filename(report) -> String`, `crash_report_front_matter(report) -> String`, `crash_report_summary(report) -> String`, `crash_report_log_section(report) -> String` (the log tail or the no-output notice, then the full-log-file pointer when the file exists) and `crash_report_recovery_steps() -> &'static str`. The function creates the directory, joins the pieces in that order, writes the file and returns the path. Every literal is copied unchanged; the crash report text is read back by tools.
7. `core/loop_recovery/park.rs`: merge `child_disposition.rs` per shape.md job (b): `Orchestrator::session_child_disposition_in` (`pub(crate)`, called by `commands/hook/idle_stop.rs`) joins the existing `impl Orchestrator` block beside `session_child_disposition`, and the free function `session_child_disposition` becomes a private function after that block. Merge its imports (`Path`, `stage_disposition`, `NativeDisposition`, `replay`) into the import block; `ChildDisposition` is already imported. The merged file is about 388 lines; confirm it stays at or under 400 after `rustfmt`.
8. `rustfmt --edition 2021` on every file you touched; `cargo check --all-targets`.

## Traps

- `FailureType` ordering matters: `crash` is tested before `merge` and `context` so a path containing those words never reclassifies a crash.
- `attribute_main_repo_merge` moves `merge` into its result; each pass borrows it and returns data only.
- The two `tmux_backend` tests in `tests/e2e` are ledgered test rows in another territory; leave them.
- `session_child_disposition_in` stays `pub(crate)`.
- Private methods of `event_handler.rs` are visible to its child module `session_dispatch`; the handlers in `event_handler/*.rs` are `pub(super)` and stay visible to it too. A handler narrower than that is a tree difference: report it.

## Done when

`child_disposition.rs` does not exist; the six production function rows and the `test_classify_failure` row are stale (`retry.rs` has no row left); `cargo test --test maintainability` shows no `new violation` in your files; no function you wrote passes 46 lines.

## Proof

```bash
cargo check --all-targets
cargo test --lib orchestrator::retry
cargo test --lib orchestrator::monitor::tests::
cargo test --test maintainability
```
