# operator-capsule: a session capsule for a command run by the operator

Read `common.md` beside this file first.

**Defect.** `loom knowledge bootstrap` starts Claude in auto permission mode on repository content with the operator's whole environment and none of the restrictions every daemon session gets. This unit builds the reusable part; `bootstrap-confine` uses it.

**Owns:** `loom/src/orchestrator/terminal/launch/prepare/operator.rs` (new), `loom/src/orchestrator/terminal/launch/prepare.rs`, `loom/src/orchestrator/terminal/launch/mod.rs`, `loom/src/claude.rs`, `loom/src/claude/session.rs`, `loom/src/claude/session/stall_tests.rs`.

**Why this is above the floor.** It decides what a session may write and which secrets it sees. A wrong grant passes every ordinary test.

**Pinned interface**

- `pub(crate) struct OperatorCapsule { pub session_id: String, pub settings_path: String, pub scratch_dir: PathBuf, pub args: Vec<String>, pub env: Vec<(OsString, OsString)> }`
- `pub(crate) fn prepare_operator_capsule(repo_root: &Path) -> Result<OperatorCapsule>`, over a private `prepare_with(host: &LaunchHost, repo_root: &Path)` for tests; exported from `prepare.rs` and `launch/mod.rs`.
- In `claude.rs`: `pub(crate) fn run_foreground_isolated(claude_path: &Path, cwd: &Path, args: &[String], marker: &Path, env: &[(OsString, OsString)]) -> Result<ClaudeOutcome>`: clears the environment, then sets `env` and `AGENT_TEAMS_ENV`. `run_foreground` keeps its behaviour, since `loom pressure` uses it.

**Steps of `prepare_with`**

1. The work directory is `<repo>/.loom/work`. Create `<repo>/.worktrees` and `<repo>/.claude` when absent: a deny on an absent path leaves a placeholder on the host.
2. Require, in this order and with their own errors: `capsule_support.require_isolation()`, `preflight::require_confined_host`, `sandbox::prerequisites::require_sandbox_prerequisites`. Any failure returns before a file is written. `require_sandbox_prerequisites` accepts a leftover plan snapshot that says the sandbox is disabled and then skips its check: that must not happen here, so use `sandbox_prerequisite_problem` directly and treat any problem as an error.
3. Sandbox: `merge_config_for(&SandboxConfig::default(), &StageSandboxConfig::default(), StageType::Knowledge, SessionType::Knowledge, &docs_root)`, then `expand_paths`. Never `stage_sandbox_for`: it reads a leftover plan snapshot, which could widen the grants.
4. A new session id, `host.prepare_scratch`, then `host.write_capsule` with a synthetic knowledge stage named `knowledge-bootstrap`.
5. `session_capsule(support, Some(path), None)` and its isolation check. Not `session_capsule_for`, which also writes a prompt file.
6. `args`: `--settings <path> --setting-sources user,project --strict-mcp-config`.
7. `env`: `crate::process::agent_session_environment_from(std::env::vars_os())` plus `LOOM_BIN`, `LOOM_HOOK_PATH` and `LOOM_DOCS_ROOT` from the host facts. Never set `LOOM_STAGE_ID`, `LOOM_SESSION_ID` or `LOOM_WORK_DIR`: they would make the stage hooks treat this as a stage.

**Tests**, with the injected host of `tests_launch_capsule.rs`: the settings deny writes to `<repo>/.loom` and the git hooks, grant the scratch directory and do not deny the knowledge directory; a Claude without settings support returns an error and leaves no capsule file; `run_foreground_isolated` over `/bin/sh` does not see a planted `GITHUB_TOKEN`.

**Contract file (never write):** `loom/src/orchestrator/terminal/launch/operator_contract_tests.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::launch::` and `... --lib claude::` pass.
