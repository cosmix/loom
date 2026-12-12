# Brief: gates-and-sweep

Stage `subagent-handback-consumers` of PLAN-loom-priority-fixes. Worker: codex sol (gpt-6.2-sol, effort high). Starts after `liveness-and-holdoff` returned, so `started_workers` and `worker_handed_back` exist. Siblings: `budget-copy`, `start-hook`, `liveness-tests` (parallel) and `gate-tests` (after you). Why Codex: signatures and call sites are pinned; the compiler checks it.

## Rules you must follow (Codex opens no CLAUDE.md)

- Edit only the files under "Files you own". Run no git command, never touch `.loom/`. Do not write tests (`gate-tests` does).
- Plain declarative prose in comments and docs: no emoji, no "not X but Y" contrasts, no stock words (robust, seamless, crucial, leverage).
- A production file stays under 400 lines, a function under 50 lines. `loom/src/commands/hook/review_harvest.rs` is 379 lines and `loom/src/commands/verify_timing.rs` about 335: count with `wc -l` after every edit.
- A doc comment contains no bare `<` or `>` outside backticks (rustdoc runs with `-D warnings`).
- No placeholder code, no TODO, no unused code. Finish inside 1500 seconds.

## Files you own (write)

- `loom/src/commands/verify_timing.rs`
- `loom/src/commands/hook/review_harvest.rs`
- `loom/src/commands/hook/review_harvest_sweep.rs` (new)
- `loom/src/commands/subagents/wait/evidence.rs`
- `loom/src/commands/subagents/wait/mod.rs`
- `loom/src/commands/stage/complete_relay.rs`

## Read-only

Everything else, including `loom/src/commands/hook/review_harvest_tests.rs` (must pass unchanged), `loom/src/commands/hook/review_harvest_sweep_contract_tests.rs` (frozen; its plain `mod` line is in `commands/hook/mod.rs`), and `loom/src/subagent_lifecycle/claude_running.rs`.

## Interfaces pinned

From `claude_running.rs` (`crate::subagent_lifecycle::claude_running`): `StartedWorker { agent_type, agent_id, parent_session_id, started, transcript }`, `started_workers(work_dir, stage_id, loom_session_id) -> Vec<StartedWorker>`, `worker_handed_back(&StartedWorker) -> bool`. If `claude_running` is not re-exported, import by its module path; read `loom/src/subagent_lifecycle/mod.rs`.

New, in `review_harvest_sweep.rs`:

```rust
pub(crate) fn sweep_handed_back_reviewers(work_dir: &Path, stage_id: &str, loom_session_id: &str);
```

Declared in `review_harvest.rs` beside the existing `#[path]` modules as `#[path = "review_harvest_sweep.rs"] mod sweep;` plus `pub(crate) use sweep::sweep_handed_back_reviewers;`. `harvest(work_dir, &HarvestInput) -> Result<Harvest>` and `HarvestInput { stage_id, session_id, agent_id, transcript_path }` exist in `review_harvest.rs`; `REVIEWER_AGENT_TYPE` is `pub(crate)` in `crate::verify::review::gate`.

## Steps

1. `review_harvest_sweep.rs`: module doc: the fallback for a reviewer whose `SubagentStop` never arrived; client processes only (the daemon computes the change fingerprint `harvest` asks for, so a sweep inside the daemon would call itself); idempotent because `harvest` answers `Harvest::Duplicate` for a recorded report. Body: for each `StartedWorker` of `started_workers` with `agent_type == REVIEWER_AGENT_TYPE` and `worker_handed_back`, build `HarvestInput { stage_id: stage_id.to_owned(), session_id: worker.parent_session_id.clone(), agent_id: worker.agent_id.clone(), transcript_path }` with the worker's own `transcript` path and call `harvest`; on `Err` log `tracing::debug!` with the error and go on; ignore the `Ok` value. Never panic, never return an error.
2. `review_harvest.rs`: add the two declaration lines. Nothing else.
3. `verify_timing.rs`: (a) `unreturned_workers` builds on `started_workers`: keep the signature `-> Vec<(String, String)>` and the doc, drop entries whose agent id is in `returned_agents(..)` (unchanged) and entries for which `worker_handed_back` holds, keep the dedupe by agent id (a `HashSet`) and the start order. Order of checks: the cheap `returned` test first, then `worker_handed_back`. (b) `reviewer_refusal` calls `sweep_handed_back_reviewers(work_dir, stage_id, session_id)` as its first statement. (c) Rewrite the last paragraph of the module doc ("The worker evidence is ... `--force` is the way out") to say: a worker whose own transcript records its `SubagentHandback` call counts as returned even when its stop event was dropped; `--force` stays for a worker whose evidence is unreadable. Leave every refusal text unchanged.
4. `wait/evidence.rs`: add on `impl LifecycleEvidence`:

```rust
/// Record the review round of every bound reviewer that handed back, once, when the wait ends.
pub(super) fn sweep_reviews(&self, identity: &WaitIdentity)
```

   It returns without work unless some bound worker has `lifecycle_identity: Some(WorkerIdentity::ClaudeSubagent { agent_type, .. })` with `agent_type == REVIEWER_AGENT_TYPE`; then it calls `sweep_handed_back_reviewers(&self.work_dir, &identity.stage_id, &identity.loom_session_id)`. Import `WaitIdentity` from `super::model`. Also declare the test module the next row writes: `#[cfg(test)] #[path = "evidence_sweep_tests.rs"] mod sweep_tests;` at the bottom (the file is created by `gate-tests`).
5. `wait/mod.rs::own_wait`: one line, `evidence.sweep_reviews(&lease.identity);`, directly after the `wait_for_workers(..)` statement and before `let event_outcome`. `own_wait` is 46 lines; it must stay under 50.
6. `complete_relay.rs`: add a private helper below `relay`: `fn sweep_reviewers(call: &SessionCall<'_>, context: &RelayContext)` that calls `crate::commands::hook::review_harvest::sweep_handed_back_reviewers(call.work_dir, call.stage_id, &context.session_id)`. Call it in `relay` after the `committed_content` check (its `if let Err` block) and before `let started = Instant::now();`. Read the current file first: another stage edited it; anchor on those two statements, not on line numbers. `relay` must stay under 50 lines.

## Patterns

`complete_relay.rs` helpers such as `refuse` for small private functions; `wait/evidence.rs::native_poll` for a method with a narrow guard.

## Traps

- The sweep must never run in the daemon: do not call it from `verify/review/gate.rs`, `host_verify/`, `daemon/` or `orchestrator/`.
- `harvest` returns `Harvest::Skipped` for a non-v2 stage; that is fine, ignore it.
- `relay` is reached only from `end_session_call` in `commands/stage/complete.rs`; do not add a call to the operator-shell path.
- Do not edit `review_harvest_tests.rs`.
- `unreturned_workers` is also used by `commands/stage/verdict_wait.rs::worker_out`; keep its output type.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

Run no test.

## Report

Under 150 words: files changed, the line counts of `review_harvest.rs` and `verify_timing.rs`, and anything you could not do.
