# file-shape / T4b: terminal launch wrapper

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md`, then `doc/plans/briefs/code-quality-remediation/file-shape/shape.md`. Paths are relative to `loom/`. No git, no `.loom/`; run no test that needs a git fixture, tmux, network or a confined child (the wrapper tests that spawn tmux or a shell are compiled, not run).

## Goal

The three `clippy::too_many_arguments` allows of the terminal launch code are gone: `create_wrapper_script` (8 parameters) and `create_session_wrapper_script` (10) take one `WrapperSpec`, and the `write_capsule` method of `prepare/host.rs` (`self` plus 7) takes one `CapsuleLaunch`. Every caller is rewritten to the struct literal with the same values. The rest of the territory holds no ledger row, fragment or allow.

## Files owned

`src/orchestrator/terminal/**`. Files outside your row that you edit, each a call expression plus its `use` line, nothing else:

- `src/orchestrator/monitor/running_command_tests.rs` (inside T4a's territory; T4a leaves it alone).
- `src/commands/clean/sessions.rs` (inside T7's territory; T7 leaves these lines alone): the `create_wrapper_script` call in `write_session_tombstones`, a helper inside its `mod tests`, becomes a `WrapperSpec` literal, and the `use` for `WrapperSpec` is added inside that module.
- `tests/e2e/tmux_backend.rs` (in no unit's row; compile it and do not run it; leave the two ledgered tests of that file as they are, the call sits in the helper `stage_wrapper`).

## Start from

```bash
rg -n 'clippy::too_many_arguments' src/orchestrator/terminal
rg -n 'create_wrapper_script|create_session_wrapper_script|write_capsule\(' src tests -g '*.rs'
rg -n 'orchestrator/terminal' maintainability-baseline.txt
```

Entry symbols: `create_wrapper_script`, `create_session_wrapper_script` and the private render struct `WrapperInput` in `terminal/launch/wrapper.rs`; `LaunchHost::write_capsule` in `terminal/launch/prepare/host.rs`; `session_capsule_for` in `prepare/command.rs`; the call in `prepare.rs` (10 arguments).

## Steps

1. `wrapper.rs`: add `pub struct WrapperSpec<'a>` with public fields `work_dir: &'a Path`, `pid_key: &'a str`, `stage_id: &'a str`, `session_id: &'a str`, `claude_cmd: &'a str`, `working_dir: Option<&'a Path>`, `kind: SessionType`, `context_ceiling_tokens: u32`. Move the `# Arguments` text of `create_wrapper_script` onto the matching fields as `///` comments, word for word; the function's own doc keeps the numbered description and `# Returns`.
2. `pub fn create_wrapper_script(spec: &WrapperSpec<'_>) -> Result<PathBuf>` delegates with `create_session_wrapper_script(spec, false, &WrapperHostEnv::default())`. `pub(crate) fn create_session_wrapper_script(spec: &WrapperSpec<'_>, rustc_wrapper_allowed: bool, host_env: &WrapperHostEnv) -> Result<PathBuf>` builds the existing `WrapperInput` from `spec.*` (the `WrapperInput` fields and the script text stay as they are). Delete both allows. `WrapperHostEnv` stays `pub(crate)`. `wrapper.rs` is 388 lines now and ends smaller; it must end at or under 400.
3. `launch/mod.rs`: change `pub use wrapper::create_wrapper_script;` to `pub use wrapper::{create_wrapper_script, WrapperSpec};` (the external crate `tests/e2e` reaches both through `loom::orchestrator::terminal::launch`).
4. Rewrite every caller to `create_wrapper_script(&WrapperSpec { work_dir: .., pid_key: .., stage_id: .., session_id: .., claude_cmd: .., working_dir: .., kind: .., context_ceiling_tokens: .. })` and `create_session_wrapper_script(&WrapperSpec { .. }, <rustc_wrapper_allowed>, <host_env>)`, each field taking the expression of the old positional argument in the same role. Script it per file, then read each diff. Files, in your territory: `wrapper/tests.rs` (9 calls), `wrapper/tests_exec_env.rs` (2), `pid_tracking_tests.rs` (1, reached as `super::super::wrapper::create_wrapper_script`), `tests_wrapper_env.rs` (3 calls and its `use super::wrapper::{create_session_wrapper_script, WrapperHostEnv}` line), `tmux/tests_spawn.rs` (1, reached as `launch::create_wrapper_script`), `prepare.rs` (the `create_session_wrapper_script` call; its locals `pid_key`, `stage.id`, `session.id`, `claude_cmd`, `Some(cwd)`, `kind`, `context_ceiling_tokens` fill the spec, then `super::build_cache::sccache_usable_in(&sandbox)` and `&host_env` follow). Files outside your territory, listed above: `monitor/running_command_tests.rs` (1 call plus its `use ...::create_wrapper_script;` line), `commands/clean/sessions.rs` (1 call in `write_session_tombstones`, written with the full path `crate::orchestrator::terminal::launch::create_wrapper_script`; write the struct with the same path prefix, or add `use crate::orchestrator::terminal::launch::WrapperSpec;` inside `mod tests`), `tests/e2e/tmux_backend.rs` (1 call; add `WrapperSpec` to its `use loom::orchestrator::terminal::launch::create_wrapper_script;` line). Where a file reaches the function through a path, write the struct through the same prefix; otherwise add `WrapperSpec` to the file's existing import of the function.
5. `prepare/command.rs`: add `pub(super) struct CapsuleLaunch<'a>` with `pub(super)` fields `work_dir: &'a Path`, `kind: SessionType`, `stage: &'a Stage`, `session_id: &'a str`, `sandbox: &'a MergedSandboxConfig`, `cwd: &'a Path`, `scratch_dir: &'a Path`. It lives in `command.rs` because `host.rs` stands at exactly 400 lines. `session_capsule_for` (7 parameters, no allow) builds it from its own arguments and `&scratch_dir`.
6. `prepare/host.rs`: `pub(super) fn write_capsule(&self, launch: &CapsuleLaunch<'_>) -> Result<String>`; the body reads `launch.kind`, `launch.work_dir` and the rest into the same `CapsuleRequest` fields as today. Delete the allow and the `// Kept flat` comment; import `CapsuleLaunch` with `use super::command::CapsuleLaunch;`; drop any import (`SessionType`, `Stage`, `MergedSandboxConfig`) the file no longer uses. The one caller is `session_capsule_for`.
7. `rustfmt --edition 2021` on every file you touched; `cargo check --all-targets`.

## Traps

- `kind: SessionType` is `Copy`; `rustfmt` reflows a long struct literal into one field per line, so the test functions that hold these calls grow by about 8 lines each. Check each rewritten test function against the 50-line cap and each ledgered function (`rg -n 'orchestrator/terminal|tmux_backend|clean/sessions|running_command' maintainability-baseline.txt`) against its row; a ledgered function must not grow.
- `create_wrapper_script` writes a script that `exec`s an arbitrary command; the wrapper text and the PID file contract do not change.
- `tests/e2e/tmux_backend.rs` is an external crate: only `pub` items are visible, and `WrapperHostEnv` is not one.
- Do not rename `WrapperInput`; it is the private render struct and stays.

## Done when

No `clippy::too_many_arguments` under `src/orchestrator/terminal`; `cargo check --all-targets` compiles every caller; no production file you wrote passes 400 lines. Report the three out-of-territory files.

## Proof

```bash
cargo check --all-targets
cargo test --test maintainability
```

The launch tests spawn shells, tmux servers and confined children: compile them, do not run them, and say so in the report.
