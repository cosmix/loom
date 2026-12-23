# Compiled Plans Follow-Ups

> Units, freeze, guard limits

## Contract Writer Lifecycle

- A failed escalation after a spent respawn budget, and a writer question, can launch one writer beyond the budget (`orchestrator/core/companion.rs`); `session_lifecycle.rs::track_spawned_session` blocks the stage when a Contract insert is refused, though a writer is meant never to block.
- `commands/stage/state.rs`: a writer the stage no longer names is treated as the stage session, so its question parks the stage.
- `event_handler/writer_takedown.rs`: the daemon-backstop takedown writes no handoff, unlike `retire_exceeded_session`.
- Outside the relay, `loom handoff --trigger ceiling` marks the stage `NeedsHandoff` without checking the caller is `stage.session`, so a writer's ceiling handoff there takes down the stage session (`commands/handoff/create.rs`).
- Orphan recovery charges a dead writer that filed an `agent_ceiling` handoff while no daemon ran; only the monitor reads the handoff.
- A writer launch that finds no stage worktree blocks the stage while the stage session is alive.
- A deferred stall park lives in `Orchestrator.pending_parks` (memory only), so a daemon restart requeues the stage without the review reason.

## Freeze and Commit Guard

- `host_verify/freeze.rs`: a contract file edited before the job starts is filed as a dispute, while the same edit during the run returns to the writer; a removed or new harness path that appears as a link or directory is filed as infrastructure.
- `freeze_base_lay.rs::moved` checks only the laid writer files: a contract that rewrites a loom scaffold edit or an unlaid base file changes what later contracts compile.
- `stage_service/contracts_choices.rs::frozen_contracts` resolves the run directory in the worktree though the freeze ran in the base checkout; an implementer's runner config can record a `cwd` the contract never ran from.
- The format gate runs in the stage worktree and counts a failure whose output names a bound file, so an implementer's diff line mentioning it can refuse a freeze.
- Harness listing errors past 16 MiB of git output; a contents-only ignore rule (`dir/*`) is not read as base-ignored (`hidden_harness.rs`). Harness files inside an untracked nested repository are left out silently (`changes.rs`). `check-ignore` is read without `-z --stdin` and probes without `./`, so a colon or tab in a name can cause a false refusal (`hidden_harness/base_rules.rs`).
- The harness matcher reads `[id]` both as a class and as a name part; `session_denies_contracts.rs` overstates that the guard holds bracketed harness globs.
- `commit_guard.rs`: the put-back ignores a running trial overlay; `stage_path` matches the textual `working_dir`, so a committed directory symlink as `working_dir` disables the guard; the module doc does not say attributes are never read. `put_back_one` duplicates `commands/stage/contracts/restore.rs::restore_at`.
- A frozen file never committed and then deleted by another writer may be unrecoverable.
- Plan validation accepts a contract file with a glob character that the spawn-time deny refuses.

## Units and Claims

- `glob_scope.rs`: a bracket class with no `*` or `?` is literal for overlap and a class for containment; a regenerated directory without a glob is not recognised in `owns`/`files:`; the overlap warning prints `files:` patterns with control characters. `v2_fields.rs` harness errors do too.
- `unit_amend/ownership.rs`: amend does not check `regenerated`, misses a literal directory against a wider glob and a wildcard inside a component against another glob, and classes literal `[..]` paths as globs.
- `unit_amend/recheck.rs`: a timed-out or panicked recheck releases a held unit; it runs on the daemon tick thread, and each symbol costs a `git grep`.
- `units_section.rs` drops held-unit bullets past the byte cap without counting them.
- `claims/paths.rs::owned_by` also reads literal entries as globs (a literal entry holding `[id]` also covers the one-character names the class matches); the after-cycle error can name two units that share no cycle; a renamed plan file (`IN_PROGRESS-` prefix) has no path-claim case.
- Missing tests: `provision_gate::pre_spawn_gates_passed` with units; `loom init` passing `regenerated` to the preflight.

## Regenerated Merges

- No test drives the deferral inside `spawn_resolver_if_due`, or an `INDEX.md`-only conflict accompanied by a message-only conflict (`git/merge/index_conflict.rs`).

## Plan Verify and Tests

- `web/src/plan/history/timeline.test.tsx` worst-case waits exceed vitest's 5 s default; `loom/tests/fixtures/contract_freeze/mod.rs` comment omits `XDG_CONFIG_HOME`.

## Tree-Wide Guard Tests Keep Failing Only at Integration-Verify (Proposal)

Recurrence of [docs-root-delivery](../mistakes/docs-root-delivery.md#a-new-binary-driving-integration-target-failed-binary_spawn_guard): stages that add a test file run filtered acceptance, so `binary_spawn_guard`, `stand_in_signal_guard` and git-config isolation fail late. Proposal: a `loom plan verify` warning when a stage's `files:` covers `loom/tests/**` and no acceptance command runs the guard tests (in general terms: a project declares its tree-wide guard commands and verify asks each stage that adds tests to list them).

## Orchestration and Gate Limits Seen in the Delivery

- `runs_full_suite` rejects `--no-run` but accepts a list-only run such as `pytest --collect-only` as a whole suite, for integration-verify and the sole stage alike; package scripts are classified in `.` by `validation_suite::classify` callers that pass no stage cwd.
- In integration-verify a review round whose `scope` lists plan-changed files the stage itself did not change is recorded as malformed and its findings are lost: give such reviewers no scope, or only the stage's own files.
- After a second reviewer returned, `loom subagents watch` exited 5 (worker set does not resolve to one parent) and `loom stage verdict` refused with "transcript changed after stop".
- In a fresh stage worktree a first `loom test -- cargo test --lib <filter>` can hit its 300 s timeout while compiling; rerun the same command, the build resumes.
- Tests gated by `confined_commands_runnable()` skip in a session's own shell and run under `loom test`; pass `-- --nocapture` and look for `SKIP` lines.
