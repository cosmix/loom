# orchestrator-core / C3: one OrchestratorConfig builder shape for the daemon and the foreground path

Tier: codex gpt-6.2-sol, effort high. Wave 1, beside C1, C2 and P1 (disjoint files). Read `doc/plans/briefs/code-quality-remediation/common.md` first. Paths are relative to the `loom/` crate directory; run cargo there. No git, no `.loom/`, no test needing a git fixture, tmux, network or a confined child.

## Goal

The daemon and the foreground builders of `OrchestratorConfig` set only the fields that differ from `OrchestratorConfig::default()`, so a new config field gets its default in one place. The e2e config tests stop repeating default values. Nothing about the execution graph changes: `ExecutionGraph::mark_completed` keeps its full scan.

## Files owned

`src/daemon/server/orchestrator.rs`, `src/commands/run/foreground.rs`, `tests/e2e/**`. Edit nothing else; `src/plan/graph/**` belongs to no unit of this stage.

## Read only

`src/orchestrator/core/orchestrator.rs` (`OrchestratorConfig`, its `Default` impl, `DEFAULT_KILL_CONFIRM_TIMEOUT`; the C4 unit owns it and edits it later; it is unchanged while you run).

## Start from

`orchestrator_config` in `src/daemon/server/orchestrator.rs` and `foreground_orchestrator_config` in `src/commands/run/foreground.rs`. The removals stage already deleted `OrchestratorConfig::max_skill_recommendations` from the struct, both builders and the e2e fixtures; anchor by symbol.

## Steps

1. `orchestrator_config`: write `let defaults = OrchestratorConfig::default();`, take `max_parallel_sessions` as `daemon_config.max_parallel.unwrap_or(defaults.max_parallel_sessions)` before the literal, and build `OrchestratorConfig { max_parallel_sessions, manual_mode, watch_mode, work_dir, repo_root, auto_merge, base_branch, sandbox_config: plan_sandbox, shutdown_flag: Some(shutdown_flag), lock_identity, plan_id, ..defaults }`. Drop `poll_interval`, `status_update_interval`, `skills_dir`, `enable_skill_routing` and `kill_confirm_timeout` from the literal (each equals the default today: 5 s, 30 s, `None`, `true`, `DEFAULT_KILL_CONFIRM_TIMEOUT`). Remove the `DEFAULT_KILL_CONFIRM_TIMEOUT` import if nothing else in the file uses it.
2. `foreground_orchestrator_config`: the same treatment, with `max_parallel_sessions` from `max_parallel.unwrap_or(defaults.max_parallel_sessions)` and `repo_root: std::env::current_dir()?`. Keep the comment explaining why `lock_identity` is `None` for a foreground run, and keep `lock_identity: None` written out beside it so the comment stays attached to a visible field. `shutdown_flag` stays `None` through the default. Keep the `#[allow(clippy::too_many_arguments)]`.
3. `tests/e2e/daemon_config/*.rs` (`tests.rs`, `defaults.rs`, `manual_mode.rs`, `parallel_sessions.rs`, `stale_project_execution.rs`) build `OrchestratorConfig { .., ..Default::default() }` literals. In a literal that already ends in `..Default::default()`, delete field lines whose value equals the default (`skills_dir: None`, `shutdown_flag: None`, `lock_identity: None`, `plan_id: None`, `base_branch: None`, `sandbox_config: SandboxConfig::default()`, and `status_update_interval`, `poll_interval`, `enable_skill_routing` only where the literal repeats the default value). Keep every field a test asserts on or sets to a non-default value. Do not add `..Default::default()` to a literal that lacks it. Search the rest of `tests/e2e/**` (helpers included) for further `OrchestratorConfig {` literals and treat them the same.

## Traps

- `tests/e2e/daemon_config/defaults.rs` and `tests.rs` assert on custom values; read each assertion before deleting a line.
- The size ledger has no row for a file this unit moves. Rows on files you edit in place: `tests/e2e/daemon_config/manual_mode.rs` (`test_orchestrator_with_manual_mode`, 84), `tests/e2e/daemon_config/parallel_sessions.rs` (`test_orchestrator_respects_max_parallel_sessions`, 71) and `tests/e2e/parallel.rs`, `sequential.rs` (not literal sites): deleting lines only shrinks a function; the commit hook lowers the row.
- `OrchestratorConfig` literals in `tests/integration/**`, `tests/host_verification_e2e.rs` and `src/**` tests are not yours.
- `tests/e2e/tmux_backend.rs` is in your tree but the tmux unit leaves it alone too: do not edit it for any reason other than an `OrchestratorConfig` literal.

## Done when

Neither builder lists a field that equals its default, except `lock_identity` in the foreground builder; every `tests/e2e` literal that ends in `..Default::default()` lists only fields a test needs.

## Proof

The frozen contract `src/orchestrator/core/tick_state_contract_tests.rs` is compiled into the library's test target and names `TickStates`, which a later unit creates. Until that unit returns, `cargo check --all-targets`, `cargo build --all-targets` and every `cargo test --lib` fail on that file. You cannot fix that and must not try: never create, stub or alias `TickStates` or any item outside your files, and never edit a contract file. The e2e target links the library without its test modules, so it still builds:

```bash
cargo check --lib
cargo test --test e2e --no-run
cargo clippy --lib --test e2e -- -D warnings
```

`cargo test --lib daemon::server::orchestrator` runs after the last wave; the main agent runs it. In your report say that it was not run and why.
