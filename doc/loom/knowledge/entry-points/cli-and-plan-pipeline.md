---
---

# Cli And Plan Pipeline

> CLI

## CLI Entry Point

- `loom/src/main.rs` - CLI entry (clap `#[derive(Parser)]`), `Commands` enum dispatch
- `loom/src/lib.rs` - Module exports (14 public modules)

## Command Dispatch (cli/types.rs)

| Command       | Entry File                        | Purpose                                        |
| ------------- | --------------------------------- | ---------------------------------------------- |
| `init`        | `commands/init/execute.rs`        | Initialize `.loom/work/` from plan             |
| `run`         | `commands/run/mod.rs`             | Start orchestrator daemon                      |
| `status`      | `commands/status.rs`              | Dashboard with stage/session info              |
| `stop`        | `commands/stop.rs`                | Shutdown daemon                                |
| `resume`      | `commands/resume.rs`              | Resume work on a stage                         |
| `sessions`    | `commands/sessions.rs`            | List/kill active sessions                      |
| `worktree`    | `commands/worktree_cmd.rs`        | List/clean/remove worktrees                    |
| `graph`       | `commands/graph/mod.rs`           | Show execution graph                           |
| `stage`       | `commands/stage/`                 | Stage lifecycle (15+ subcommands)              |
| `handoff`     | `commands/handoff/create.rs`      | Create handoff files                           |
| `knowledge`   | `commands/knowledge/mod.rs`       | Manage codebase knowledge                      |
| `memory`      | `commands/memory/handlers/mod.rs` | Session memory journal                         |
| `review`      | `commands/review/mod.rs`          | Generate review docs from memories             |
| `self-update` | `commands/self_update/mod.rs`     | Update loom binary                             |
| `clean`       | `commands/clean/mod.rs`           | Clean up resources; resolves the main checkout from any subdirectory (`commands::common::main_repo_root`) and refuses inside a stage worktree; `detached.rs` holds back a worktree whose detached HEAD keeps commits no `loom/*` branch lists |
| `repair`      | `commands/repair.rs`              | Fix workspace issues                           |
| `map`         | `commands/map.rs`                 | Codebase structure analysis                    |
| `pressure`    | `commands/pressure/mod.rs`        | Plan pressure-testing driver (Claude + Codex)  |
| `plan verify` | `commands/plan/verify.rs`         | Validate plan file without side effects (result and `--json` types: `plan_check/report.rs`) |
| `check`       | `commands/verify.rs`              | Goal-backward verification (`verify::execute`) |
| `skill-index` | `commands/skill_index.rs`         | Build skill keyword index for skill-trigger    |
| `completions` | `completions/mod.rs`              | Shell completions (custom scripts + dynamic)   |
| `complete`    | Hidden (dynamic completions)      | Backend for shell tab completions              |

Total: 30 visible commands + 1 hidden (`complete`, for dynamic completions). Dispatch: `cli/dispatch.rs` match-based, two-level for nested commands. `completions` dispatches from `cli/dispatch.rs` into the top-level `completions/` module, not a `commands/completions/` directory.

There is no `loom diagnose` command (it would only write a prompt file into the signals directory without starting a session). A stage that exhausts its retries is `Blocked`, and `loom stage retry <id>` restarts it once the cause is fixed.

**Three names that are not commands** (verify against `cli/dispatch.rs` before citing a command):

- `loom hooks`: hook install lives in `fs/permissions/hooks.rs` and runs as part of `loom init` / `loom repair --fix`.
- `loom sandbox`: sandbox config generation lives in `sandbox/config.rs` + `sandbox/settings.rs`, driven by the plan.
- `loom verify`: loom has no top-level `verify` command. `commands/verify.rs::execute` is reached via `loom check`; `loom plan verify` is the only separate verify subcommand, and there is no `loom stage verify`.

## CLI Subcommand Registration Files

Three files to add a new subcommand:

1. `cli/types_memory.rs` - Define variant in KnowledgeCommands/MemoryCommands enum
2. `cli/dispatch.rs` - Add dispatch match arm
3. `commands/<module>/` - Implement handler

## Schema-to-Runtime Conversion

- `plan/schema/types.rs` - StageDefinition (YAML input); SandboxConfig + StageSandboxConfig with `permission_mode: Option<PermissionMode>`
- `models/stage/types.rs` - Stage (runtime model)
- `models/stage/methods.rs` - canonical `Stage::from_definition()` conversion
- `commands/init/plan_setup.rs` - delegates stage creation to the canonical conversion

## Plan Parsing Pipeline

- `plan/parser/mod.rs` - Markdown plan parser (extracts YAML from `<!-- loom METADATA -->`)
- `plan/schema/types.rs` - LoomMetadata, StageDefinition structs
- `plan/schema/validation.rs` - validation entry points; rules in `plan/schema/validation/` (goal-backward required for Standard only, in `goal_checks.rs`)
- `plan/graph/mod.rs` - Execution DAG with cycle detection

## Verification System

- `verify/criteria/runner.rs` - Acceptance criteria execution: handles AcceptanceCriterion::Simple (5min) and Extended (`timeout_secs`, else 300 s, + output checks) + detect_stderr_warnings()
- `verify/criteria/executor.rs` - Single criterion with timeout, SIGKILL on timeout
- `verify/goal_backward/mod.rs` - Goal-backward verification (artifacts, wiring, wiring_tests, dead_code) — truths removed from goal-backward
- `verify/goal_backward/truths.rs` - verify_truth_checks() retained for before_after.rs only
- `stage_state/state.rs` - Atomic stage status changes
- `verify/before_after.rs` - Before/after stage checks using TruthCheck definitions

## Plan Validation Functions (plan/schema/validation.rs)

Key public functions for `loom plan verify` to call:

| Function                                             | Return                             | Severity                                                           |
| ---------------------------------------------------- | ---------------------------------- | ------------------------------------------------------------------ |
| `validate(&metadata)`                                | `Result<(), Vec<ValidationError>>` | Fatal — called by `parse_plan()` automatically                     |
| `validate_structural_preflight(&stages, repo_root)`  | `Vec<String>`                      | Advisory warnings                                                  |
| `check_knowledge_recommendations(stages, repo_root)` | `Vec<String>`                      | Advisory; only when the knowledge tree is missing or scaffold-only |
| `check_sandbox_recommendations(&metadata)`           | `Vec<String>`                      | Advisory suggestions (defined in `validation/sandbox_rules.rs`)    |

`validate()` runs inside `parse_and_validate()` → called by `parse_plan_content()` → called by `parse_plan()`. Any new command that calls `parse_plan()` automatically gets fatal validation for free.

`plan_check/checks.rs` additionally runs a verify-only per-stage check, `plan/schema/host_paths.rs::stage_host_path_errors`, rejecting `allow_write` grants under `/tmp` or missing on the host, `TMPDIR=` overrides, hardcoded `/tmp/` paths, and `mkdir`/`touch`/output redirects aimed outside the worktree in stage commands — `loom init` and `loom run` do not run this check.

## Plan Parser Module (plan/parser/mod.rs)

**Note:** `plan/parser` is a **subdirectory**, not a single file. Entry point is `plan/parser/mod.rs`.

- `parse_plan(path: &Path) -> Result<ParsedPlan>` — reads file + validates
- `parse_plan_content(content: &str, source_path: &Path) -> Result<ParsedPlan>` — for tests without I/O
- `load_stage_definition_from_plan(work_dir, stage_id) -> Result<StageDefinition>` — reads config.toml for plan path, resolves path, parses plan, finds stage by ID. One shared implementation; callers do not inline it.

`ParsedPlan` fields: `id` (from filename stem), `name` (first H1), `source_path`, `stages: Vec<StageDefinition>`, `metadata: LoomMetadata`.

Internal modules: `extraction.rs` (YAML block extraction, plan name), `validation.rs` (YAML parse + `validate()`).

## Execution Graph Build (plan/graph/mod.rs)

- `ExecutionGraph::build(stages: Vec<StageDefinition>) -> Result<Self>` — two-pass: first creates nodes, second builds reverse-dependency edges, then calls `cycle::detect_cycles()` via DFS
- `ExecutionGraph::update_ready_status()` → returns stage IDs that became `Queued`
- Cycle detection: `plan/graph/cycle.rs` uses recursive DFS with `visiting` / `visited` sets; returns `Err` with cycle path on detection
- `plan/graph/loader.rs` has `build_execution_graph()` that loads stage files from `.loom/work/stages/` and calls `ExecutionGraph::build()`

## Plan Graph Loader — Stage File Preference (Critical)

`plan/graph/loader.rs::build_graph_impl` — `build_graph_impl()`:

- Prefers `.loom/work/stages/` over plan file. If stages_dir exists with .md files → load from `fs::load_stages_from_work_dir()` + recover sandbox from `.loom/work/config.toml [plan_sandbox]`. Falls back to parsing plan file only if stages_dir is empty/missing.
- This means plan-file edits are NOT automatically reflected until stages_dir is absent (i.e., fresh init).
- **`plan/amendment.rs` honors this** — a runtime amendment rewrites the plan file **and** the target stage's `.loom/work/stages/<n>-<id>.md` under the same lock. Any _other_ code path that edits a plan file at runtime must do the same, or the daemon keeps serving the old criteria.

## Plan Schema — StageDefinition Amendable Fields

`plan/schema/types.rs::StageDefinition` is the struct; `plan/amendment.rs::AmendmentField` names the fields a plan amendment may mutate:

- Amendable: `acceptance`, `wiring`, `wiring_tests`, `contracts`, `harness`, `artifacts`, `reachable`
- NOT amendable: `before_stage`, `after_stage`, `id`, `name`, `dependencies`, `working_dir`, `model`, `sandbox`, `execution`

## `loom pressure` — Plan Pressure-Testing Files

- `loom/src/pressure/` — the shared pipeline, one module per concern: `mod.rs` (`run_pipeline`, `PressureDriver`, `PipelineInput`, `PipelineOutcome`), `steps.rs` (`plan_steps`, `Step`), `models.rs` (`PressureModels::resolve`, `resolve_for`, `resolve_rounds`), `paths.rs` (`resolve_plan_path`: raw to `doc/plans/` fallback, `is_file()` check, repo-relative invocation; `codex_report_path`: `codex-<basename>` sibling), `codex_run.rs` (`spawn_codex_with_fallback`, `unavailable_line`, `codex_args`), `instruction.rs` (`completion_instruction`), `record.rs` (the `## Pressure tests` record). Design and rules: [pressure](../architecture/planning-document-model.md).
- `loom/src/commands/pressure/` — the terminal half only: `mod.rs` (`execute`, dry run), `terminal.rs` (`TerminalDriver`), `spawn.rs` (foreground Claude with marker watch, `terminate_idle_session`), `paths.rs`. Unit tests in `tests.rs`.
- `loom/src/plan_server/pressure/` — the app driver and its routes (`driver.rs`, `codex.rs`, `config_guard.rs`, `recover.rs`, `options.rs`, `routes.rs`); `loom/src/plan_server/run/` — the execution handoff lane ([run-handoff](../architecture/run-handoff.md)).
- `loom/src/claude.rs` / `loom/src/codex.rs` — `CLAUDE_MODELS`/`CODEX_MODELS` (accepted vocabularies) and `DEFAULT_PRESSURE_CLAUDE_MODEL`/`DEFAULT_PRESSURE_CODEX_MODEL`. One source of truth for the clap parser, the user-config registry and the completions.
- `loom/src/codex.rs` — `find_codex_path()` codex binary resolver (exported via lib.rs).
- `loom/src/cli/types_pressure.rs` — `PressureArgs { plan, rounds (default 1 or`pressure.rounds`, at least 1), dry_run, claude_model, codex_model, address_model }`, each model flag validated by a clap `PossibleValuesParser` over the vocabularies above. `cli/types.rs` holds only the tuple variant `Commands::Pressure(PressureArgs)` (it sits at its 400-line ceiling); dispatched in `loom/src/cli/dispatch.rs`.
- `loom/src/user_config/keys.rs` — the `pressure.{claude,codex,address}_model` keys in `KEYS`, as `ValueKind::Enum` over the same vocabularies, so `loom config` and its TUI edit them with no per-key wiring.
- `commands/{pressure,address,distill,changelog}.md` — vendored Claude slash commands (source for `~/.claude/commands/`).
- `codex/skills/pressure/SKILL.md` — vendored Codex pressure skill (source for `~/.codex/skills/pressure/`).
- `loom install-assets` (`assets/install.rs::install_all`, `assets/install/claude.rs::install_files`, `assets/install/codex.rs::install_skills`) installs both from the binary's embedded copies; `install.sh::main` runs it on the cloned-repo and `curl | bash` paths alike. `install_files` also runs `prune_stale_agents` (`assets/install/claude.rs`), removing each `$CLAUDE_DIR/agents/loom-*.md` with no embedded source: a regular file is first copied to `<name>.bak.<UTC stamp>`, a symlink is unlinked unfollowed, a directory is skipped. A prune error aborts `install_all` before commands, skills and hooks; rerun the install.

## Key Config Files

- `.loom/work/config.toml` - Active plan reference and settings
- `.loom/work/stages/{depth}-{stage-id}.md` - Stage state (YAML frontmatter)
- `.loom/work/sessions/{session-id}.md` - Session tracking
- `.loom/work/signals/{session-id}.md` - Agent instruction signals
- `doc/plans/PLAN-*.md` - Plan definition files

## Verification v2 Entry Points

| Path                                                                                                                                                                     | Role                                                                                                                                                                                                                          |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `loom/src/verify/completion/complete_verification_v2.rs`                                                                                                                    | `run_v2`: contract check, integrity, impact tests, reachable re-check, review gate                                                                                                                                            |
| `loom/src/commands/stage/contracts/`                                                                                                                                     | `loom stage contracts freeze\|show\|restore`                                                                                                                                                                                  |
| `loom/src/orchestrator/core/event_handler/contract_phase.rs`, `core/contract_budget.rs`, `core/stage_spawn.rs`                                                           | contract-to-implementer handover, respawn budget, shared spawn tail                                                                                                                                                           |
| `loom/src/verify/contracts/`, `verify/integrity/`, `verify/review/`, `verify/impact_tests.rs`                                                                            | the v2 gates and their stores under `.loom/work/{contracts,reviews}/<stage>/`                                                                                                                                                 |
| `loom/src/verify/contracts/collection/` (`rust/{targets,chain,items,scaffold}.rs`), `verify/contracts/refusal.rs`                                                        | contract scaffold, chain check and the refused-freeze records ([contract-collection](../architecture/contract-collection.md), [Refused Freezes Are Disputed](../architecture/contract-phase.md#refused-freezes-are-disputed)) |
| `loom/src/orchestrator/core/event_handler/freeze_refusal.rs`, `orchestrator/adjudication/verdict_freeze_refusal.rs`, `orchestrator/adjudication/apply_freeze_refusal.rs` | the one filer of `freeze-refusal` disputes, and their verdict check and apply                                                                                                                                                 |
| `loom/src/verify/goal_backward/{wiring_v2,definition_sites,reachable}.rs`, `context/worktree_graph.rs`                                                                   | glob and literal wiring, definition-site exclusion, reachability                                                                                                                                                              |
| `loom/src/testrun/`                                                                                                                                                      | 23 test-runner adapters, language profiles, shell quoting, zero-test recognition                                                                                                                                              |
| `loom/src/commands/project.rs`, `skills/project/{markers,runners,probe}.rs`                                                                                              | `loom project detect`, kind and runner detection                                                                                                                                                                              |
| `loom/src/commands/hook/review_harvest.rs`                                                                                                                               | `loom hook review-harvest`, called by `subagent-stop.sh`                                                                                                                                                                      |
| `loom/src/orchestrator/adjudication/{verdict_kinds,apply_kinds,prompt/*}.rs`, `daemon/server/{contracts,dispute_kinds}.rs`                                               | dispute kinds: verdicts, apply, judge prompts, daemon handlers                                                                                                                                                                |
| `loom/src/plan/schema/{types_v2.rs,validation/v2_lints/}`                                                                                                                | v2 fields and `plan verify` lints                                                                                                                                                                                             |
| `loom/src/verify/contracts/{choices,choices_validate,run_dir}.rs`, `stage_service/contracts_choices.rs`, `host_verify/{freeze,freeze_artefacts,freeze_format}.rs` | writer-chosen test, runner and cwd, their validation, and the freeze's static gate ([contract-phase](../architecture/contract-phase.md#writer-chosen-contract-details)) |
| `loom/src/verify/integrity/{statements,moves,moves_collect,ratchet_diff}.rs` | statement-level edit comparison, cross-file move cancellation, ratchet direction |
| `loom/src/commands/hook/reviewer_brief.rs`, `reviewer_brief_plan.rs` | `loom hook reviewer-brief`, called by `spawn-guard.sh` |
| `loom/src/commands/plan/verify/dry_run*.rs` | `loom plan verify --dry-run` |
| `loom/src/orchestrator/core/verdict_completion.rs`, `host_verify/verdict_complete.rs`, `verdict_reuse.rs`, `gates.rs`, `models/stage/verdict_completion.rs` | the daemon's completion of a held stage after a verdict: gates preflight, reuse of a passing `Complete` run, the queued `VerdictComplete` job |
| `doc/loom/knowledge/architecture/verification-v2-gates.md`                                                                                                               | current gate order, owners and runtime inputs                                                                                                                                                                                 |

## New CLI Surface

**Documented from the clap definitions, not from `--help`.** The installed PATH binary can
lag `main` mid-plan: at the end of this plan `loom knowledge context` worked while
`loom map --outline`, `loom context` and `loom hook` all reported "unrecognized subcommand"
from the same binary. Verify a flag against `loom/src/cli/` before documenting it.

| Command                              | Defined in                          | Options                                                                                                                                                                                                 |
| ------------------------------------ | ----------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `loom knowledge context`             | `commands/knowledge/context.rs`     | `--query <QUERY>` (**required**), `--stage <STAGE>`, `--budget-tokens <N>` (default 2000), `--scope <knowledge\|source\|all>` (default `all`), `--require-id <ID>` (repeatable), `--explain`, `--json`. |
| `loom knowledge sync`                | `commands/knowledge/sync.rs`        | `--structural-only`, `--json`. Rebuilds derived context artifacts after the knowledge tree changes.                                                                                                     |
| `loom map --outline <PATH>`          | `commands/map.rs::MapArgs`          | prints the indexed symbols of one file, in source order                                                                                                                                                 |
| `loom map --find-all <SYMBOL>`       | `commands/map.rs::MapArgs`          | prints every indexed node whose name matches                                                                                                                                                            |
| `loom map --impact <SYMBOL_OR_PATH>` | `commands/map.rs::MapArgs`          | prints what reaches a symbol or file, with path confidence                                                                                                                                              |
| `loom context record-edit`           | `cli/types_ops.rs::ContextCommands` | `--stage <STAGE>`, `--path <PATH>` (**required**, repeatable). Keeps a stage's context overlay current.                                                                                                 |
| `loom hook user-prompt`              | `cli/types_ops.rs::HookCommands`    | no options. `UserPromptSubmit` entry point; emits a retrieval brief or nothing.                                                                                                                         |

The three `loom map` view flags short-circuit the original knowledge-file analysis
(`commands/map.rs::MapArgs`): if any is set, `map` is a read-only source-graph view and does not write
knowledge. `--deep`, `--focus` and `--overwrite` remain the analysis-mode flags.

Plan YAML gained `command_confinement: confined | inherit` at plan level
(`plan/schema/types.rs::SandboxConfig`) and as a per-stage override (`models/stage/types.rs::Stage`, field `sandbox`).
