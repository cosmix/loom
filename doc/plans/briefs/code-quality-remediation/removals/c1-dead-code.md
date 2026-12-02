# removals / C1: dead modules and dead config (codex unit)

Tier: codex gpt-6.2-sol, effort high. Wave 2. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

Run no git, never touch `.loom/`, run no test that needs a git fixture, tmux, network or a confined child. Compile with `cargo check --manifest-path loom/Cargo.toml --all-targets`; errors in files you do not own come from a wave-mate and are not yours.

## Goal

Code and files that nothing reaches are deleted: the `fs::worktree_files` module, `fs::safe_write`, an uncompiled daemon file, a status shim with no importer, and one config field with no reader. No behaviour changes.

## Files owned

- delete `loom/src/fs/worktree_files/` (`mod.rs`, `cleanup.rs`, `config.rs`, `sessions.rs`, `signals.rs`, `stages.rs`, `tests.rs`)
- `loom/src/fs/mod.rs`; delete `loom/src/fs/safe_write.rs`
- delete `loom/src/daemon/server/dispute_store.rs`
- delete `loom/src/commands/status/merge_status.rs`; edit `loom/src/commands/status.rs`
- `loom/src/orchestrator/core/orchestrator.rs`, `loom/src/orchestrator/core/mod.rs`, `loom/src/daemon/server/orchestrator.rs` (the `max_skill_recommendations` line and the `.work` comment of step 7), `loom/src/commands/run/foreground.rs`
- `loom/tests/e2e/daemon_config/**`

## Read only

`loom/src/fs/safe_fs.rs` (the real implementation `safe_write` re-exported). `loom/src/stage_service/dispute_store.rs` (the live module whose name the deleted daemon file mentions; do not touch it). `loom/src/status/merge_status.rs` (a different shim, removed by the layering stage).

## Steps

1. Delete the seven files of `fs/worktree_files/` and the line `pub mod worktree_files;` at `fs/mod.rs:36`. `rg -n worktree_files loom` must then print nothing. Do not touch `.worktrees` code, which is unrelated.
2. Delete `fs/safe_write.rs` and `pub mod safe_write;` at `fs/mod.rs:24`. No file imports `fs::safe_write`; the callers use `fs::safe_fs` directly.
3. Delete `daemon/server/dispute_store.rs`. It holds one comment line and no `mod dispute_store;` exists in `daemon/server/mod.rs`, so it is not compiled.
4. Delete `commands/status/merge_status.rs` and `pub mod merge_status;` at `commands/status.rs:5`. Nothing imports `commands::status::merge_status`.
5. `OrchestratorConfig::max_skill_recommendations` has no reader (its doc says 5, its default is 8). Delete the field and its doc line from `orchestrator/core/orchestrator.rs:44-45`, its line in `impl Default` (`:82`), and the line `max_skill_recommendations: ...,` from every struct literal. Scripted pattern: delete each whole line matching `^\s*max_skill_recommendations: \d+,\s*(//.*)?$` in exactly these files: `orchestrator/core/mod.rs:99`, `daemon/server/orchestrator.rs:281`, `commands/run/foreground.rs:128`, and under `loom/tests/e2e/daemon_config/`: `manual_mode.rs:60`, `tests.rs:40`, `defaults.rs:38`, `parallel_sessions.rs:88`. Run `rg -n max_skill_recommendations loom` afterward: it must print nothing.
6. If deleting `worktree_files` leaves a `pub(crate)` or private item in `fs/safe_fs.rs` or elsewhere that now triggers `dead_code` under `-D warnings`, delete that item too and name it in your report. A `pub` item of a `pub mod` raises no warning and stays.

7. `daemon/server/orchestrator.rs:165-170`, the comment in `plan_context`: it explains the `WorkDir::project_root()` call by "nested `.loom/work` vs. legacy `.work`". Reword it to say the repository root is found through `WorkDir::project_root()` rather than a bare `.parent()`, without naming `.work` (the `.work` layout is deleted by another unit in the same wave, which does not touch this file).

## Traps

- `OrchestratorConfig { .. }` literals elsewhere (about 55 in tests) use `..OrchestratorConfig::default()` or do not name the field; only the eight lines above name it. Do not edit the others.
- The two builders `orchestrator_config` (`daemon/server/orchestrator.rs:258`) and `foreground_orchestrator_config` (`commands/run/foreground.rs:105`) carry `#[allow(clippy::too_many_arguments)]`; leave the attribute and the signatures alone, the file-shape stage reshapes them.
- `fs/mod.rs` also declares `safe_fs`, `safe_read`, `safe_replace`; delete only the two lines named.
- `loom/maintainability-baseline.txt` has no row for any file you delete; do not edit it.
- `doc/loom/knowledge/architecture/merge-flow.md:137` says `fs::worktree_files` remains public; do not edit it, list it in report item 6 as stale.

## Done when

- `fd worktree_files loom`, `fd safe_write.rs loom`, `fd dispute_store.rs loom/src/daemon/server` and `fd merge_status.rs loom/src/commands/status` print nothing (the live `loom/src/stage_service/dispute_store.rs` and `loom/src/status/merge_status.rs` are not under those paths).
- `cargo check --all-targets` and `cargo clippy --all-targets -- -D warnings` report nothing for your files.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::tests
cargo test --manifest-path loom/Cargo.toml --lib daemon::server::orchestrator::supervision_tests
cargo test --manifest-path loom/Cargo.toml --lib commands::status
```

The `e2e` directory tests need a git fixture and tmux: compile them with the first command and say in the report that you did not run them.
