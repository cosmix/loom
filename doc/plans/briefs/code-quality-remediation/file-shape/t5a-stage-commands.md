# file-shape / T5a: stage commands

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md`, then `doc/plans/briefs/code-quality-remediation/file-shape/shape.md`. Paths are relative to `loom/`. No git, no `.loom/`; run no test that needs a git fixture, tmux, network or a confined child (the `complete_router` and `merge_conflict_recovery` tests build git repositories: compile them, do not run them).

## Goal

This territory holds no ledger row. Its work is four single-caller fragments merged away (the three `complete_*` files that remain into `complete.rs`, `skip_retry_report.rs` into its caller) and two `clippy::too_many_arguments` allows removed: `route_complete_for_conflicts` takes a `RouteFlags` and `dispute_criteria_with_mode` takes a `Dispute`.

## Files owned

`src/commands/stage/**`. Delete `src/commands/stage/complete_impact.rs`, `complete_resolved.rs`, `complete_verification.rs` and `skip_retry_report.rs`. Files outside your row that you edit, each a call expression plus its `use` line, nothing else: `tests/integration/merge_conflict_recovery.rs` (in no unit's row; it calls `route_complete_for_conflicts` 7 times and imports it; earlier stages changed other `use` lines of that file, so read its imports first and touch only the `route_complete_for_conflicts` call expressions and the `use loom::commands::stage::complete::{..}` line). T5b owns `src/commands/hook/**`, `usage/**`, `subagents/**` and `handoff/**`; do not edit them.

## Start from

```bash
fd -e rs 'complete_(cache|impact|resolved|verification)|skip_retry_report' src/commands/stage
rg -n 'clippy::too_many_arguments' src/commands/stage
rg -n 'route_complete_for_conflicts|dispute_criteria_with_mode' src tests -g '*.rs'
```

Earlier stages changed this directory: `complete_cache.rs` no longer exists (the `--no-cache` policy is a value the pipeline passes), and `complete_verification_v2.rs` no longer exists (`complete_verification.rs` declares the test module `complete_verification_v2_tests` itself). The first command also lists `complete_verification_v2_tests.rs`, a test file that stays. Merge the three `complete_*` production files it shows; a file it does not show is done.

## Steps

1. `complete.rs` (about 240 lines) absorbs `complete_impact.rs`, `complete_resolved.rs` and `complete_verification.rs` per shape.md job (b). Keep these names and paths: `complete::verify_resolved_completion` (`pub(crate)`, called as `super::complete::verify_resolved_completion` from `stage/merge.rs`) and `after_failed_completion`. `print_event` stays; rename the function `run` of `complete_verification.rs` to `run_verification_checks`, and update its one caller `complete_pipeline.rs` (`complete_verification::run(&complete_verification::VerificationChecks { .. emit: complete_verification::print_event .. })` becomes `run_verification_checks(&VerificationChecks { .. emit: print_event .. })`; the file does `use super::*;`, so the names resolve through `complete.rs`). The merged items are private, or `pub(super)` where `complete_pipeline.rs` needs them; `VerificationChecks` becomes a plain `use crate::verify::completion::{OutputStream, VerificationChecks};` because nothing outside `stage/` names it. `complete_verification.rs` ends with `#[cfg(test)] #[path = "complete_verification_v2_tests.rs"] mod complete_verification_v2_tests;`: move that declaration verbatim into `complete.rs`, after its other `mod` lines. `complete_verification_v2_tests.rs` stays where it is; its `use super::VerificationChecks;` resolves through the plain `use` of `complete.rs` above, and its `run_v2` import is the absolute `crate::verify::completion::complete_verification_v2::run_v2`. The doc comment of `complete_impact.rs` cites design decisions: keep its content as the doc of `after_failed_completion`. The merged file is about 320 lines.
2. `skip_retry_report.rs`: its only caller is `skip_retry_recovery.rs` (`report::recovery_started`), a sibling child of `skip_retry.rs`. Merge `recovery_started` (7 parameters, no allow) into `skip_retry_recovery.rs` (143 lines), drop `report` from its `use super::{persist_retry_delta, report}` line, call it as `recovery_started(..)`, and delete the `#[path = "skip_retry_report.rs"] mod report;` lines of `skip_retry.rs`. `skip_retry.rs` stays near 369 lines.
3. `complete_route.rs`: add `#[derive(Debug, Clone, Copy, Default)] pub struct RouteFlags { pub daemon_running: bool, pub force_unsafe: bool, pub assume_merged: bool }` and change `route_complete_for_conflicts(stage, sessions, all_stages, repo_root, work_dir, flags: RouteFlags)`; read the three flags from `flags` inside and delete the allow. Add `RouteFlags` to the existing `pub use complete_route::{route_complete_for_conflicts, CompleteConflictRoute};` line of `complete.rs`, which is the path `loom::commands::stage::complete::RouteFlags` that `tests/integration/merge_conflict_recovery.rs` imports. Rewrite every call: the three trailing booleans become `RouteFlags { daemon_running: .., force_unsafe: .., assume_merged: .. }`, or `RouteFlags::default()` when all three are `false`. Callers: `complete.rs` (one call, `daemon_running` is `DaemonServer::is_running(work_dir)`), `stage/tests/complete_router.rs` (12 calls and its `use super::super::complete::{..}` line), `stage/tests/complete_router_worktree.rs` (2 calls), and `tests/integration/merge_conflict_recovery.rs` (7 calls, import `RouteFlags` in its `use loom::commands::stage::complete::{..}` line). `complete_force.rs` mentions the function only in a doc comment. Script the rewrite per file, then read each diff and change nothing else.
4. `dispute_criteria.rs`: change `dispute_criteria_with_mode` to `(dispute: Dispute, relay_mode: RelayMode, cwd: &Path, sink: &mut dyn RelaySink)` with the body `send(dispute, relay_mode, cwd, sink)`; `dispute_criteria` and the four calls in `dispute_criteria_tests.rs` build `Dispute::criterion(stage_id, target, reason, evidence_commit, failure_output)` first, with the same five values. Delete the allow. `Dispute::criterion` already takes the five fields: do not add a second constructor.
5. `rustfmt --edition 2021` on every file you touched; `cargo check --all-targets`.

## Traps

- A file loaded through `#[path]` looks up its nested `mod x;` next to itself, not under a directory named after it; step 1 relies on this.
- `route_complete_for_conflicts` is `pub` and re-exported at `commands::stage::complete`; its path stays.
- `skip_retry_tests.rs` and `skip_retry_host_job_tests.rs` import from `skip_retry`; they must compile unchanged.
- `complete_verification_v2_tests.rs` stays where it is; only the `mod` line that declares it moves. A file loaded through `#[path]` from `complete.rs` is found next to `complete.rs`.
- `host_verify/child_complete.rs` mentions `complete_verification` in a doc comment; it is not yours and needs no edit.

## Done when

`complete_impact.rs`, `complete_resolved.rs`, `complete_verification.rs` and `skip_retry_report.rs` do not exist (nor does `complete_cache.rs`); no `clippy::too_many_arguments` remains under `src/commands/stage`; no file passes 400 lines. Report the one out-of-territory call-site file.

## Proof

```bash
cargo check --all-targets
cargo test --lib commands::stage::skip_retry
cargo test --lib commands::stage::dispute
cargo test --test maintainability
```
