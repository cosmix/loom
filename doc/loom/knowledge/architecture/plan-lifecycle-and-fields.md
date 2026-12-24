---
verified: 5546d3c47ddc1f8890b40157134f057393b8b90e
---

# Plan Lifecycle And Fields

>

## Adding New Plan Fields Checklist

1. Add to StageDefinition (plan/schema/types.rs) with serde defaults
2. Add rules in `plan/schema/validation/` (`stage_rules.rs`, `stage_content_rules.rs`, `plan_rules.rs`, `goal_checks.rs`, `preflight_stage.rs`)
3. Add to Stage model (models/stage/types.rs) with serde defaults
4. A field both types carry under one name is added to `copy_shared_stage_fields!` (`models/stage/shared_fields.rs`); anything else is copied in `Stage::from_definition()` (`models/stage/methods.rs`)
5. If goal-check: add it once in `declares_goal_checks` (`models/stage/shared_fields.rs`), which both `has_any_goal_checks()` methods call
6. If verification: add verify function in verify/goal_backward/ and call from run_goal_backward_verification()
7. Check ALL test files constructing Stage directly (src/ AND tests/ directories)
8. If the field reaches the agent: copy it onto `EmbeddedContext` (orchestrator/signals/types.rs) and
   emit it from `format/sections/{semi_stable,dynamic,recitation}.rs` AND `recovery_format.rs` — the recovery signal embeds only the
   stable prefix, so a gated section missing there vanishes on any retry
9. Add the two backwards-compat tests (plan YAML without the key; legacy `.loom/work/stages/*.md` without
   the key) — see [Additive Schema Fields](../conventions.md); `#[serde(default)]` is the only migration
10. If it is user-facing, add a row to the README Stage Fields table

## Goal-Backward Verification (verify/goal_backward/)

Four verification layers for standard stages. **`truths` is NOT one of them** — it is part of the acceptance field, not goal-backward. A claim listing `truths` as a goal-backward layer is stale.

- **artifacts** -- Files must exist with real implementation. Stub detection rejects a `TODO` or `FIXME` comment marker and a per-language placeholder body such as `todo!()` or `raise NotImplementedError` in code position; a marker word inside a string or identifier does not count, and a file type with no scanner gets no stub check (`verify/goal_backward/artifacts/stubs.rs`, lexed by `verify/lexical`)
- **wiring** -- Regex patterns verifying code connections in source files
- **wiring_tests** -- Runtime command-based integration verification
- **dead_code_check** -- Command + pattern detection for unused code

Acceptance criteria (verify/criteria/runner.rs) now handle both:

- **Simple** -- Plain shell command, 5min timeout, exit 0 = pass
- **Extended** -- TruthCheck struct with stdout_contains, stderr_empty, exit_code, 30s timeout

Returns: GoalBackwardResult::Passed | GapsFound | HumanNeeded. Storage: `.loom/work/verifications/<stage-id>.json`.

Note: truths.rs module and verify_truth_checks() are retained for before_stage/after_stage verification (pre/post conditions), NOT for goal-backward.

## before_stage / after_stage / code_review Schema Fields — Execution Status

**Status (verified against `orchestrator/core/stage_preflight.rs::before_stage_gate_passed`,
`models/stage/methods.rs::from_definition`, and `verify/completion/mod.rs`):
`plan_setup.rs` does not set these fields, and the after-stage logic lives in
`verify/completion/mod.rs::run_after_checks`.**

| Field          | Schema Type                | Stored on Stage                                  | Executed | Where                                                                                            |
| -------------- | -------------------------- | ------------------------------------------------ | -------- | ------------------------------------------------------------------------------------------------ |
| `before_stage` | `Vec<TruthCheck>`          | Yes (`models/stage/methods.rs::from_definition`) | Yes      | `orchestrator/core/stage_preflight.rs::before_stage_gate_passed` (called pre-spawn)              |
| `after_stage`  | `Vec<TruthCheck>`          | Yes (`models/stage/methods.rs::from_definition`) | Yes      | `verify/completion/mod.rs::run_after_checks` (calls `verify::before_after::run_after_stage_checks`) |
| `code_review`  | `Option<CodeReviewConfig>` | Yes (`models/stage/methods.rs::from_definition`) | Signal   | `orchestrator/signals/generate.rs` renders it for IV signals                                     |

**`before_stage` execution (`orchestrator/core/stage_preflight.rs::before_stage_gate_passed`):**

- Runs after worktree creation, BEFORE session spawn
- **Gated on a pristine workspace.** `verify::before_after::find_prior_stage_work(stage_branch, base_branch, repo_root, worktree_path)` runs first; if it finds commits on `loom/<stage-id>` beyond the resolved base, or non-scaffold changes in the worktree, the checks are SKIPPED (logged at `info`) and the spawn proceeds. `before_stage` is a delta-proof ("the feature does not exist yet"), which is only meaningful on the first attempt -- re-running it on a re-spawn (orphan recovery, `loom stage retry`, crash retry) fails on the previous attempt's own work and blocks the stage before any session exists to finish it (unrecoverable loop; see mistakes.md 2026-07-27)
- Loom's own worktree scaffolding (`.loom/work`, `.claude/`, root `CLAUDE.md`) is discounted via `git::worktree::is_worktree_scaffold_path` -- it is present from the first spawn, and in repos that don't gitignore it, counting it would disable the gate entirely
- Calls `crate::verify::before_after::run_before_stage_checks(&stage.before_stage, &check_dir)`
- On failure gaps: stage becomes `Blocked` (FailureType::TestFailure), session NOT spawned. `TestFailure` is not auto-retryable (`should_auto_retry`), so the stage rests Blocked until an operator runs `loom stage retry`
- On errors (infrastructure): prints warning, continues anyway (advisory)
- Synchronous on the scheduler thread, each check in its own `busy::while_busy` wrap (op `before-stage-check`), so `loom status` reports the loop busy with the check; other scheduling waits until it ends ([Status Data Model](status-data-model.md#daemon-liveness-and-loop-health))
- TruthCheck timeout: the check's `timeout_secs` (1-3600), else `DEFAULT_CHECK_TIMEOUT`, 30 seconds (`verify/criteria/config.rs`, applied in `verify/goal_backward/truths.rs:25`)

**`after_stage` execution (`verify/completion/mod.rs::run_after_checks`, called from `loom stage complete`):**

- Runs during `loom stage complete`, AFTER acceptance criteria pass
- Skipped entirely when the stage definition's `after_stage` list is empty
- On failure: stage stays Executing, no merge, agent must fix and re-run

**`code_review` -- PERSISTED AND WIRED FOR SIGNAL GENERATION:**

- Parsed by serde at schema level and copied by `Stage::from_definition()` onto the runtime `Stage`
- `orchestrator/signals/generate.rs` reads the persisted runtime field; it does not reparse the plan
- `render_review_dimensions()` emits a `## Review Dimensions` checkbox section in IV signals, honoring `require_all`
- It remains agent guidance rather than an acceptance or goal-backward verification primitive

## load_stage_definition_from_plan — Centralized Plan Lookup

Centralized in `plan/parser/mod.rs` (re-exported via `plan/mod.rs`).

**Signature:** `load_stage_definition_from_plan(stage_id, work_dir) -> Result<Option<StageDefinition>>`

Reads `.loom/work/config.toml` for plan path, calls `resolve_source_path()`, calls `parse_plan()`, finds stage by ID. Used by:

- `commands/stage/complete.rs` — after-stage execution

**Why plan/ layer:** completion needs the authoritative plan definition for checks that are intentionally evaluated from the active plan. Runtime policy copied onto `Stage` should not reparse the plan at its consumers.

## Plan Versioning / Runtime Amendment (Shipped — `plan/amendment.rs`)

Runtime plan amendment exists and is reachable from an `Accept` adjudication verdict. `.loom/work/plan_versions/` is its audit trail:

- `.loom/work/plan_versions/.lock` — `flock` (serializes amendments)
- `.loom/work/plan_versions/<n>.md` — snapshot of full plan content after amendment n
- `.loom/work/plan_versions/audit.md` — O_APPEND atomic rows (amendment log)

**The write set is TWO files, not one — this is the trap.** Under the lock, an amendment writes the snapshot, appends the audit row, replaces the live plan file via `safe_replace_outside_workdir`, **and rewrites the target stage's `.loom/work/stages/<n>-<id>.md`**. The last step is not optional: `plan/graph/loader.rs` prefers `.loom/work/stages/` over the plan file, so amending only the plan would leave `sync_graph_with_stage_files` serving the old criteria forever.

The proposed value is deserialized into the **real** `AcceptanceCriterion` / `WiringCheck` types before anything is written, so a malformed patch fails fast rather than corrupting the plan. A per-stage cap (default 3, `loom.adjudication.max_amendments_per_stage`) bounds runaway adjudication.

**Recovery** — `verify_plan_versions_consistency()`, called from orchestrator startup, handles three divergences:

| On disk                                 | Action                                                             |
| --------------------------------------- | ------------------------------------------------------------------ |
| Snapshot written, audit row missing     | Orphaned snapshot — removed so the next amendment can claim the id |
| Audit row appended, plan file still old | Re-apply the snapshot to plan + stage file (catch-up commit)       |
| Plan + audit in sync, stage file stale  | Re-apply just the stage-file update                                |

## Plan Immutability Invariant (Narrowed, Not Removed)

Plans are loaded ONCE at daemon startup via `build_execution_graph()` -> `ExecutionGraph::build()`; there is no general reload mechanism, and the in-memory `graph: ExecutionGraph` on `Orchestrator` holds all state. Amendment is the one sanctioned mutation path and it is deliberately narrow: **only the `acceptance` and `wiring` arrays on a single stage**. Stage IDs, dependencies, `working_dir`, DAG topology, and plan structure are never amendable — so the graph the daemon loaded at startup stays topologically valid for the life of the run.

## Plan Version 2: Fields, Validation, and `plan verify` Lints

`loom.version` accepts `1` and `2`; anything else fails with `Unsupported version: <n>. Supported versions: 1, 2.`
A v1 plan using a v2-only field gets one error per use, `` `<field>` requires `version: 2` `` (stage-scoped for a stage
field). Tests that need an "unsupported" version use `3`. The runtime `Stage` carries `plan_version: u32` (serde
default 1) and every v2 behaviour reads it; nothing reads the plan file at run time to learn the version.
`Stage::from_definition(definition, &PlanIdentity)` takes the plan's id, version and `ratchet_files`;
`PlanIdentity` is built through `From<&ParsedPlan>` (`models/stage/checks.rs`).

**v2 fields** (types in `plan/schema/types_v2.rs`, re-exported through `plan/schema/mod.rs`'s explicit list):

| Field                                                       | On                                             | Meaning                                                                                                                                   |
| ----------------------------------------------------------- | ---------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| `contracts: [{id, file, test, runner?, scenario, rejects}]` | stage                                          | tests written and frozen before implementation (`architecture/contract-phase.md`); `id` is `^[a-z0-9][a-z0-9-]*$` and unique in the stage |
| `harness: [glob]`                                           | stage                                          | extra files the contract writer may edit; frozen with the contracts                                                                       |
| `reachable: [{symbol, from, min_confidence?, description}]` | stage                                          | the new unit must be reached from an entry point (`architecture/verification-v2-gates.md`)                                                |
| `wiring[].literal: bool`                                    | wiring check                                   | escape the pattern before matching; `source` may be a glob                                                                                |
| `ratchet_files: [path]`                                     | plan (`LoomConfig`), copied onto every `Stage` | exact checkout-relative baseline or ledger files; a loosening raises `TI-ratchet` (`architecture/verification-v2-gates.md`)                |
| `consumer_deferred: "<reason>"`                             | stage                                          | the stage's new units have no consumer in the plan; satisfies the wiring-coverage warning (see "Wiring Patterns Shaped Like a Definition") |
| `units`, `waive` | stage | typed work units and waived consumers ([Units](#units-the-schema-and-its-rules)) |
| `loom.regenerated` | plan | command-written outputs ([merge-flow](merge-flow.md#regenerated-path-conflicts)) |

v2 validation, each an error: every `standard` stage has at least one contract and `knowledge`, `knowledge-distill`
and `integration-verify` stages have none; contract `file`, `test`, `scenario`, `rejects` non-empty; `file`,
`harness` and `ratchet_files` entries relative with no `..`; `reachable` fields non-empty and `min_confidence`
within 0..=1. Unit rules are listed under [Units](#units-the-schema-and-its-rules). `validate()` skips the wiring regex-compile check for `literal: true` (a literal such as `run(`
is not a valid regex). Adding any field to `Stage` grows the ledgered `Stage::default` literal; pay it with
a flattened sub-struct or a moved unit, not a ledger raise (the dispute counters went to `stage.tally`).
`TruthCheck`, `WiringCheck` and `AcceptanceCriterion` moved to `models/stage/checks.rs`.

**Lints** (`plan/schema/validation/v2_lints/`, one entry `run(&LintContext, &mut notes)`, called from
`plan_check/checks.rs` and mapped through `v2_fields::split_lint_findings`). A finding is an error when the plan
is v2 and the lint is `error_in_v2`, else a structural warning (so `--strict` fails on it). `plan verify` has no
side effects: no cache or index writes, no builds. Commands are lexed with `parser/shell_lex.rs`.

| Lint                                              | Rule                                                                                                                                                                                                                                                                           | Error in v2                                                                                                |
| ------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------- |
| unknown `loom` subcommand (`loom_subcommands.rs`) | argv[0] `loom` names a path absent from the compiled clap tree                                                                                                                                                                                                                 | yes, downgraded to a warning only when the calling stage or a transitive dependency touches `loom/src/cli` |
| regex (`regex_patterns.rs`)                       | wiring pattern the 1 MiB-limit builder rejects; `[[`; a pattern read as a flag; `rg` (minus `-F`/`-P`/`--pcre2`/`--engine`) and `grep -E` patterns that do not compile in Rust syntax. grep BRE and PCRE are skipped: Rust syntax rejects valid BRE (`foo(`)                   | mixed                                                                                                      |
| sandbox capability (`sandbox_capability.rs`)      | network binary without `allowed_domains`; a criterion needing `tmux`, `docker`, `loom map`, `loom knowledge context`                                                                                                                                                           | yes                                                                                                        |
| knowledge check (`knowledge_check.rs`)            | `loom knowledge check --strict` without `--baseline` while the tree has structural issues; uses `catalog::structural_issues(root)` (`build_curated(root, false)`, evidence collector off, read-only)                                                                           | yes                                                                                                        |
| rust filters (`rust_filters.rs`, G5)              | a `cargo test` module filter whose every `::` segment is not present in the base graph (node name or path component) and that no `files:` entry could create; no base layer gives one note                                                                                     | no                                                                                                         |
| contracts (`contracts.rs`)                        | unknown `runner`; undetectable runner (warning: completion falls back to exit code); v2 integration-verify without an acceptance command an adapter recognises as a full run                                                                                                   | mixed                                                                                                      |
| wiring definition (`wiring_definition.rs`)        | a `wiring` pattern that starts with a definition keyword (`fn`, `mod`, `struct`, `class`, ...) after optional visibility | yes (warning in v1)                                                                                        |
| bookends (`bookends.rs`)                          | the plan does not have exactly one knowledge-distill stage; that stage has dependents or some stage is not its transitive ancestor (so its memory is never distilled); a standard stage is not an ancestor of any integration-verify stage (its merged code is never verified). A sole standard stage with no integration-verify passes with a whole-suite acceptance command and `code_review.dimensions` ([one-stage plan](#a-plan-with-one-standard-stage)) | yes                                                                                                        |

**Stage `model` is an allowlist.** `StageDefinition.model` (`plan/schema/types.rs`) is parsed by `deserialize_stage_model` (`plan/schema/types_v2.rs`), which accepts only the `crate::claude::CLAUDE_MODELS` aliases (`haiku`, `sonnet`, `opus`, `fable`), so a typo fails when the plan is parsed rather than at spawn.

**The unknown-subcommand lint and a plan that adds the subcommand.** The CLI tree is the verifying binary's, so
a stage that adds `loom stage contracts` and a later stage that runs it fail `plan verify` before the first
stage runs. The downgrade above resolves it; testing an independent stage's typo still errors. The installed
`loom` on `PATH` can predate a merge: `loom project detect` printed "unrecognized subcommand" from a checkout
that contains it.

**There is no D4 "Rustc wrapper" lint.** Warning on every cargo plan whenever sccache is installed and
`LOOM_SCCACHE` unset would be wrong, because loom withholds `RUSTC_WRAPPER` from sandboxed sessions that cannot run it
(`build_cache::sccache_usable_in`), so the lint would fire for a failure that cannot occur and make
`plan verify --strict loom/tests/fixtures/plans/v2-valid.md` fail on any host with `/usr/bin/sccache`.

**Authoring rules learned from the merged tree** (also in `skills/loom-plan-writer/references/v2-contracts.md`):
a contract with no adapter runs its `test` string as the command and only the exit code judges it; harness globs
cover test-only files (a glob over `mod.rs` freezes the file the implementer must edit); prefer contract
locations that need no new `mod` declaration; a stage whose only goal-backward check is `reachable` is now
verified (the field is counted in `has_any_goal_checks`), but pair it with `artifacts` anyway; the integration-verify
stage lists the full test command. The verification report document that two briefs cited as required reading was never tracked and is
absent from every stage worktree: a plan whose briefs cite a doc commits it with the plan.

## Plan Provision: Snapshot, Spawn Gate, Hardening

`provision` is a `version: 2` plan field (`loom.provision`, entries `{ working_dir, command }`, `plan/schema/types_v2.rs::ProvisionEntry`) for host commands that prepare a worktree, such as a dependency install. It differs from `setup:`, which only prefixes acceptance commands inside the sandbox.

- **Snapshot, never the live plan.** `loom init` copies the entries into the work directory's config file under `[plan_provision]`, beside `[plan_sandbox]` (`orchestrator/provision.rs::persist_plan_snapshots`, called from `commands/init/plan_setup.rs::initialize_with_plan`). The spawn gate reads only that copy: a stage's sandbox may write `doc/**`, plan files are not merge-gate control paths, and provision runs on the host, so reading the live plan would let a merged stage edit run host commands. To change entries mid-run the operator edits `[plan_provision]` and runs `loom stage retry <id>`.
- **Where it runs.** `orchestrator/core/stage_executor.rs::start_stage` calls `pre_spawn_gates_passed`: the `before_stage` checks run on the pristine worktree FIRST, then `core/provision_gate.rs` provisions (`find_prior_stage_work` skips the before-stage delta proof when it sees an uncommitted, non-ignored file, which a provision could write). `start_stage` is the one path by which a worktree stage leaves the queue, so a first spawn, a retry, a handoff successor and a requeue after a verdict all pass it, for standard stages (before the contract session), integration-verify and knowledge-distill. Knowledge-bootstrap, adjudication and merge sessions, adopted live sessions and the contract phase's own spawns on the same worktree (`event_handler/contract_phase.rs::spawn_on_stage_worktree`) do not.
- **Synchronous.** The gate runs in the daemon's scheduling pass like `before_stage`: each entry may take up to `PROVISION_TIMEOUT` (600 s) and other stages' events, crashes and completions wait. Each entry runs in its own `busy::while_busy` wrap (op `provisioning`, 10-minute ceiling; `run_provision`, `loom/src/orchestrator/core/provision_gate.rs`), so `loom status` reports the loop busy with the entry's elapsed time instead of stalled ([Status Data Model](status-data-model.md#daemon-liveness-and-loop-health)). The executor waits for output up to about 10 s per stream after the deadline, so a timed-out entry lives about 620 s.
- **Ignored files only.** The gate lists `git status --porcelain=v1 -z --untracked-files=all` before and after provisioning, parsed strictly by `git::status_entries::parse_porcelain_v1_z`. An entry `(code, path, origin)` that appears only afterwards blocks the stage, naming the paths and "a provision command may write only files git ignores"; such a file would otherwise count as the contract session's own non-contract edit (`commands/stage/contracts/freeze.rs`) or as prior stage work. A provision rewriting a file already listed before it ran passes. When the before-listing parsed but the after-listing does not, the stage blocks with "provision left a file whose name is not UTF-8" (`orchestrator/core/provision_gate.rs` `provision_worktree`). A failing git run, or a before-listing that does not parse, skips the comparison; the failing-run case logs a warning.
- **Failure.** A failing command or an unignored write sets `failure_info` (`InfrastructureError`, the last 10 non-blank stderr lines cut to 300 characters) as well as `close_reason`, so attention never labels it an agent block. `loom stop` mid-install leaves the command to finish; the stage is still Queued and the next spawn provisions again.
- **Handoff successors provision too.** If the previous session edited `package.json` without updating the lockfile, `--frozen-lockfile` fails and the stage blocks with `InfrastructureError` instead of continuing.

**Install hardening is a plan validation error** (`plan/schema/validation/v2_fields/provision_installs.rs`), run by `loom plan verify` and `loom init`, so no unhardened entry reaches the snapshot: an agent-written `postinstall` or a repository `.npmrc` would otherwise run on the host on the next retry or handoff.

| Install                  | Required form                                                            |
| ------------------------ | ------------------------------------------------------------------------ |
| `bun install`            | `--ignore-scripts --backend=copyfile --config=/dev/null` (`BUN_INSTALL`) |
| `npm ci` / `npm install` | `--ignore-scripts`                                                       |
| `pnpm install`           | `--ignore-scripts --ignore-pnpmfile`                                     |
| `yarn install`           | `--ignore-scripts` (classic syntax)                                      |
| `uv sync`                | `--frozen --no-install-project`                                          |

Every JS install also needs the leading `.npmrc` refusal: `test ! -e .npmrc && test ! -L .npmrc && ...` as the first two commands with every top-level operator `&&` (a newline after `&&` or at the end is allowed), because `test ! -e .npmrc; npm ci` or `... || true && ...` accepts a refusal that gates nothing. `changes_directory` walks `visit_argvs` (nested scripts, wrapper-stripped argv) and rejects `cd`, `pushd` and `popd` after the refusal, since the refusal tests only the entry's working directory. The JS-provision lint suggests exactly these forms from the same constants and skips dependency-free packages (`skills::project::probe::declares_dependencies`, which reads `package.json` root-anchored through `safe_read`; a symlinked or over 256 KiB manifest counts as declaring dependencies).

- **Command boundary.** Approved provision entries run through `run_provision_with_timeout`, with the verification runner's filesystem and environment confinement plus dependency-download networking. Linux shares host networking and macOS allows outbound connections. The stage session's domain allowlist is separate. Bun's cache is private to the provision command and removed on retirement.

## Plan Environment Lints

`loom plan verify` judges the environment a stage needs, not only its fields (`plan/schema/validation/v2_lints/`):

- **Registry domains** (`registry_domains.rs`): a sandboxed command that runs a registry tool (`bunx`, `npm install`, `cargo install`, `uv sync`) needs the registry's domain in the stage's allowed domains. `*.x` matches any host ending in `.x`, `*` matches every host, anything else matches exactly. It scans acceptance, setup, wiring tests, after-stage checks and the dead-code check, and skips `before_stage`. Before-stage checks use the default confined runner (`verify/before_after.rs::run_before_stage_checks`), including its restricted toolchain read roots; host installation alone does not prove a tool is visible there.
- **JS provision** (`js_provision.rs`): a JS package with dependencies and no `provision` entry is an error. It runs on version 2 plans only because `provision` is v2-only; the registry and hook lints warn on v1 plans.
- **Repository hooks** (`repo_hooks.rs`): a pre-commit hook that needs the network (a `bunx` call) requires the registry in every stage that commits. `read_to_string_bounded` refuses symlinked and non-regular hooks.
- **Repository-level judgement.** The JS-provision and hook lints judge the checkout the plan sits in, so every v2 plan in this repository needs `provision: [{ working_dir: web, command: <hardened bun install> }]` and `registry.npmjs.org` in every sandboxed stage, and `loom/tests/fixtures/plans/v2-valid.md` passes `loom plan verify --strict` only from a scratch git repository holding that file.

## Freeze-Time Formatter Gate

`loom stage contracts freeze` refuses a contract file, harness file or freeze-added file that a pure static criterion of the stage rejects (`verify/contracts/format_gate.rs`, called from `commands/stage/contracts/freeze.rs` and the host Freeze job), because a frozen file the stage's own `cargo fmt --check` or `cargo clippy` rejects can never be fixed by the stage. The gate covers formatters, lints and simple `rg`/`grep` checks from `acceptance` and `after_stage`; which commands run, the refusal returned to the live writer and the limit before it becomes a dispute are in [contract-phase](contract-phase.md#the-freeze-runs-the-stages-static-gates).

Each criterion runs with the stage's `setup` prefix, from its working directory, under its command confinement and the criteria runner's timeouts (an extended criterion 300 s unless it sets `timeout_secs`, an `after_stage` check 30 s). A criterion is a pure check only when every simple command it expands to is one (`FLAG_CHECKS`, `BIOME_SUBCOMMANDS`, `SCRIPT_CHECKS`, the lint list): a compound `cargo fmt --check && cargo test` is not run because contracts are red and uncompilable at freeze time, and `gofmt -l` is no check (it exits 0). A check that already fails at the stage's base and names no writer file is left to completion; plans keep formatter commands green at base.

## What `loom plan verify` Rejects Before a Stage Runs

These checks turn plan-authoring mistakes into an error or warning at `loom plan verify` time, before a
stage session spends tokens on them. All run inside `validation.rs` (`validate` for errors,
`validate_structural_preflight_with` for warnings).

| Check                | Severity                    | Source                                    | Catches                                                                                                                                                               |
| -------------------- | --------------------------- | ----------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Declared skills      | error / warning             | `structural_checks/declared_skills.rs`    | a stage `skills:` list with an empty name, a duplicate, or a name absent from the skill index; a warning when no index can be loaded                                  |
| Host paths           | error                       | `host_paths.rs`, `host_paths/commands.rs` | an `allow_write` grant that is ephemeral (`/tmp`) once its variables are expanded, names an unset variable, or is missing on the host and not created at spawn (`sandbox::spawn_creates_grant`), a `setup` `mkdir`/`touch`/redirect aimed outside the worktree, a `TMPDIR=` override |
| Criterion hazards    | error / warning             | `validation/criterion_hazards.rs`         | see below                                                                                                                                                             |
| Base-tree evaluation | warning (`baseline` bucket) | `validation/base_tree.rs`                 | a criterion that already passes at HEAD                                                                                                                               |
| Unit rules | error / warning | `validation/v2_units*.rs` | see [Units](#units-the-schema-and-its-rules) |
| Path and symbol claims | error / warning | `plan_check/claims.rs`, `plan/claims/` | see [Claim Checks](#claim-checks-paths-symbols-and-consumers) |

**Declared skills.** `StageDefinition::skills` (`plan/schema/types.rs::StageDefinition`) names the skills a stage's
agents need. The signal renders them before detected ones (`signals/format/skills.rs`) and the worker-brief
hook names them (`commands/hook/worker_brief.rs`), so a declared skill reaches a worker even with an empty
context pack. `check_declared_skills(stages)` takes ONLY the stages and resolves `~/.claude/skills` plus its
catalog, the way the orchestrator does at run time. An earlier draft also took a `repo_root` and preferred
`<repo>/.claude/skills` exclusively; on this repository, which has project skills there, that reported
catalogued names such as `loom-rust` as unknown.

**Criterion hazards.** Error-level (`Hazard::is_error`): `MaskedExit`, `HomeFromExpansion` (HOME assigned
from a variable or substitution, including `export HOME=$x`), `BareMktempDir`. Warning-level: `Network`,
`PlanPath` (reads `doc/plans/`, which the lifecycle renames), `VitestNameFilter`, `PipeStatus`,
`RgReplace` (`rg -r` is `--replace`), `TestRunnerInWiring`, `HardcodedTmp`, `NegatedSearch` (a negated search over another command's output, `! cargo test | rg -q FAILED`, passes whenever the command dies another way; [stage-exit-recording](stage-exit-recording.md#guards-added-with-the-exits)). Commands are lexed
(`shell_lex.rs`), so text inside a quoted `rg` pattern is data and never read as a hazard.

**The masked-exit rule inspects the final top-level statement only** (`criterion_hazards/masked_exit.rs`):
split on `;`, `;;` and `&` at paren depth 0, then flag a final `|| true`, `|| :` or `|| exit 0`, or a final
bare `true`/`:`/`exit 0` when a real statement precedes it. So `rm -rf t || true; cargo build` is clean,
`cargo test; true` is flagged, and a lone `true` is NOT flagged: 39 test fixtures use it as a placeholder
criterion. Known limits, left in place because both shapes are rare: `strip_parens` strips a leading `(`
and a trailing `)` independently, so `cargo build && (cargo test || true)` is flagged although a failing
build still fails it, and redirects after the final `true` (`cmd || true 2>/dev/null`) are not flagged.

**Base-tree evaluation** reproduces, without running it, the exit status of a single `rg` or `grep` over
literal paths against HEAD and warns when it already meets the criterion's expectation, since such a
criterion cannot tell a stage that did its work from one that did nothing. A file is read from the checkout
when the changed-path probe does not list it, else through `git show HEAD:<path>`. The probe is the plumbing
command `git diff-index --name-only -z HEAD --`, NOT porcelain `git diff`: porcelain opportunistically
rewrites `.git/index`, and `plan verify` must have no side effects. Its tests build repositories through
`crate::git::run_git` rather than hand-rolled `Command::new("git")` chains.

## Wiring Patterns Shaped Like a Definition, `consumer_deferred`, and the Leaf Rule

A `wiring` pattern that starts with a definition keyword can only match where a name is declared, never where it is used, so it passes while the name has no caller. `v2_lints/wiring_definition.rs` rejects it at plan time (an error in `version: 2`, a warning in `version: 1`). After optional leading whitespace and visibility (`pub`, `pub(crate)`, `pub(super)`, `export`, `export default`, `async`), the pattern may not start with `fn`, `mod`, `struct`, `enum`, `trait`, `impl`, `type`, `def`, `class`, `function` or `interface`. Completion's definition-site rule (`verify/goal_backward/definition_sites.rs`) is unchanged and still rejects the same shape at the end. The lint skips a leading `^` anchor but not `\b`, `(?m)` or an optional group such as `(pub\s+)?`, so `\bfn\s+run` slips past plan time and is caught at completion (open item in [verification-v2-followups](../concerns/verification-v2-followups.md)).

Prove entry-point reach with `reachable`; write `wiring` only for seams the source graph cannot see (registration by string, configuration, templates, macros, trait objects). When a stage's new units have no consumer anywhere in the plan, the stage declares `consumer_deferred: "<reason>"` (one line, at most 300 bytes, no control characters, trimmed; `plan/schema/types_v2.rs::deserialize_consumer_deferred`) instead of inventing a wiring check. It satisfies two plan-time rules:

- the cross-stage wiring-coverage warning (`validation/wiring_warnings.rs::check_cross_stage_wiring_coverage`), which under `--strict` pushed a `version: 2` plan to invent a wiring check, and
- the leaf rule ("Standard leaf stage has artifacts but no wiring"), which fires only in `version: 1` plans because every `version: 2` standard stage is an ancestor of integration-verify.

A non-empty `reachable` list also satisfies the coverage warning. The reason is copied onto the `Stage`, shown in the stage's signal (`goal_backward_section.rs`, "Consumer deferred"; `Stage::has_any_goal_checks` ignores it, so the subsection renders only beside another goal check) and listed in integration-verify's reviewer brief. It waives nothing else: `reachable`, the unwired-file detection and the definition-site rule still apply.

## `loom plan verify --dry-run` and the 300 s Extended Default

`--dry-run` (opt-in; `--strict` alone is unchanged) runs the plan's commands where `--strict` only reads them, so environment failures and timeouts surface before any stage runs. It runs locally, never through the daemon (`commands/plan/verify/dry_run.rs`, `dry_run_exec.rs`, `dry_run_classify.rs`, `dry_run_breadth.rs`, `dry_run_cleanup.rs`).

- **What runs.** Every stage's `acceptance`, `after_stage` and `wiring_tests` commands, in one shared checkout of the committed `HEAD` the plan's first stages branch from (`verify/impact_tests/base.rs::BaseCheckout`), under `<repo>/.loom/dry-run/` (git-ignored, on the repository's own disk: a cold build of every target is tens of gigabytes, too much for a RAM-backed `/tmp`). The run first applies the plan's `loom.provision` entries in that checkout, each under the stage's `working_dir`, with the confinement the daemon resolves (the stage's override, else `sandbox.command_confinement`) and the stage's timeout. The checkout is removed when the run ends, and a SIGINT, SIGTERM or SIGHUP removes it too. Each run holds a shared advisory lock on `.loom/dry-run/.lock` for its life and sweeps the checkouts earlier runs left only while it can take that lock exclusively, so a live run's checkout is never removed and a SIGKILLed run's is swept by the next idle run. The sweep SIGKILLs every process whose cwd is inside a stale `loom-dry-run-*` directory (`dry_run_cleanup.rs::kill_processes_in`), an operator shell included; open item in [verification-v2-followups](../concerns/verification-v2-followups.md).
- **Judgement.** An `after_stage` or `wiring_tests` result is judged by completion's own assertion evaluation (`exit_code`, `stdout_contains`, `stdout_not_contains`, `stderr_empty`), so a check that expects a non-zero exit passes and a wrong `stdout` fails, as at completion.
- **Classification** (`dry_run_classify.rs`): environment failure (a confinement or namespace error, a socket or network denial, no space left on device, and exit 126 or 127 for a stage with no dependencies unless the command names a path the stage's own `files:` or `artifacts:` cover; for a stage with dependencies 126 or 127 is a note because an earlier stage may create the program), timeout, zero tests selected (`verify/criteria/zero_tests.rs`), already passing, or failing. A command that times out runs once more in the same checkout, whose build cache the first run warmed; only a second timeout is classified as one (`settle_timeout`), so a cold build alone never reads as a timeout.
- **Severity** (`severity`). Environment failures and timeouts are errors. A zero-test selection is a note (a filter naming tests the plan adds selects nothing at base by design). Already passing is a note, and a warning when every acceptance criterion of a standard stage with no dependencies passes at base (the stage could not tell done from not done; `stage_cannot_tell` pushes that warning directly, `DrySeverity::Warning` is never returned by `severity`). A failure is a note (expected red before implementation), so `--strict --dry-run` passes on a plan with sound criteria. Regression gates such as a format check, and a knowledge stage's `loom knowledge check --baseline`, pass at base by design. Every note names the stage id it concerns.
- **Breadth warning** (`dry_run_breadth.rs::broad_runs`). A standard stage's acceptance command that executed at least `BROAD_SHARE_PERCENT` (50%) of the tests of an integration-verify whole-suite run, same adapter and same directory, warns when that suite has at least `MIN_SUITE_TESTS` (200). It compares executed-test counts, which works across runners where token rules cannot tell a narrow run from a broad one. The largest whole-suite run is the suite. A run without a trustworthy count (timed out, incomplete output, a red integration-verify run) is not compared, and neither is a command with two invocations of one runner or one naming a runner configuration file. `dry_run.rs::observed` collects the counts by wrapping the `DryExecutor`.
- **Where it cannot run.** Where loom cannot confine a command (namespace creation denied, as in a stage sandbox) the flag reports `loom plan verify --dry-run needs a shell where loom can confine commands` as its single error, runs nothing and leaves no `.loom/dry-run` behind; `process/sandbox_probe.rs::confined_commands_runnable` also prints a `SKIP reason:` line on stderr first (that probe is test-oriented).

An extended acceptance criterion that sets no `timeout_secs` runs for `DEFAULT_EXTENDED_CRITERION_TIMEOUT` (300 s, `verify/criteria/config.rs::extended_criterion_timeout`), in the criteria runner, the host-job budget (`verify/budget.rs`) and the judge deadline (`orchestrator/monitor/judge_watchdog.rs`). Truth checks (`after_stage`, `before_stage`) and `wiring_tests` keep `DEFAULT_CHECK_TIMEOUT` (30 s).

## Finished-Plan Statistics and the Plan Overview

When the scheduler finishes every stage, `daemon/server/orchestrator.rs::publish_plan_stats` runs `tokens::final_scan` over the work root, then `plan_stats::finish_plan`. A final scan that fails (`Err`) or reports `FinalScan::Incomplete` (it could not read every transcript) publishes nothing: partial totals are never archived as the permanent record, and a later complete capture can still publish one. Any failure is logged and leaves the outcome alone: the stages are done whatever the statistics say.

**Record** (`plan_stats/record.rs`, wire contract `web/src/api/schema.ts::planStatsSchema`): `PlanStatsRecord` holds `schema_version` (`SCHEMA_VERSION`, 2; the web `planStatsSchema` pins the same literal), `plan_id`, `plan_name`, an optional `project` (the sanitized repository directory name, skipped when absent), `started_at`, `ended_at`, `wall_secs`, `execution_secs` (the sum of the stages' counters, above wall time when stages ran in parallel), `totals`, one `StageStats` per stage (id, name, `stage_type` and `status` as serde names, times, model, effort, `phases`, tokens, optional `gates` and `review_rounds`), optional `languages`, an optional `waits` (`WaitStats`: worker waits, stage waits and shifts; absent when the project config or the waits file could not be read) and one `ModelStats` per (model, effort, lane), plus an optional `working` (`WorkingStats`: agents working per time bucket, absent when the run left no token evidence). `deny_unknown_fields`; nullable values serialize as explicit `null`; `MAX_RECORD_BYTES` is 1 MiB, so a record always fits the 2 MiB status frame on its own. Records of version 1 and 2 are read; only version 2 is written.

**Gate figures** (`StageStats.gates`, `plan_stats/gates.rs::gate_stats`, web `api/schema-gates.ts`): built from the stage's [gate run history](verification-v2-gates.md#gate-run-history): run, failure and wall-time totals, `criteria_run`/`criteria_cached`, the run-class, held and by-name counters ([record of results](kept-pass-reuse.md#gate-counters)), `reruns_unproven` (`None` when not recorded), and `slowest` (at most 3 criteria by total time run, those under a second left out). Absent for a stage with no counted run, and optional on both sides. Criteria appear by label (`acceptance-<n>`) only, because command text can hold paths and the record leaves the project; `plan_stats/sanitize.rs::sanitize_gates` drops any other label read back from disk before truncating.

**Identity** (`plan_stats/identity.rs`): `loom init` stamps `stats_initialized_at`, `stats_source_slug` and `stats_run_id` into the `[plan]` table (`plan_stats::stamp_new_run`, called from `commands/init/plan_setup.rs`), so `plan_id` is `<init UTC time>-<source slug>-<run uuid>` and fixes the archive name for the whole run. A run initialized without the keys gets them once under the config lock. `plan_setup.rs` also calls `remove_current` so a new run starts without the previous report.

**Archive and current copy.** `publish` writes `<loom home>/stats/plans/<plan_id>.json` (`loom_home()` is the parent of the user config file, so `LOOM_HOME` moves it; file mode 0600, directory 0700) by hard-linking a synced temporary file, so the first record of a run stays and no reader sees a partial one; the file stem is cut to `[A-Za-z0-9_-]`, 128 characters (`file_name_for`; the web's `plan-math.ts::archiveFileName` does not repeat that cut). The archive survives `loom clean`. `finish_plan` is idempotent: an existing archive is used verbatim and the current copy (`<work dir>/plan-stats.json`, `plan_stats/current.rs`) is rewritten from it, so the two always agree. `finish_plan` does not itself require every stage terminal; the caller's success guard does.

**Phases** (`models/stage/phases.rs`): `fs::stage_store::persistence` calls `phases::record` on every persisted status or session change, so each span edge is a real transition time. `Phase` is `Contract`, `Executing`, `Adjudication`, `Retry` or `Waiting`; a stage keeps at most `MAX_PHASE_SPANS` (512) spans, the last slot being an overflow `Waiting` span.

**Reading the archive.** `scan_archive` and `read_archived` (`plan_stats/publish.rs`) serve the dashboard statistics view across every run ([global-statistics](global-statistics.md)), [`loom stats export`](stats-export.md) and the check ceiling's [waiting figure](check-slots.md#waiting-figure).

**Feed.** `status/data/collector_snapshot.rs` reads the current copy into `StatusData.plan_stats`. `daemon/wire.rs` drops `plan_stats` from a response over `MAX_RESPONSE_BYTES`; the web feed keeps it out of every `state` message (`commands/status/web/feed_split.rs::FULL_ONLY_STATUS_KEYS`). Every `StageSummary` broadcast also carries up to 512 spans per stage though no live view reads them.

**Surfaces.** TUI: `commands/status/ui/tui/plan_overview.rs` is the "PLAN COMPLETE" screen in place of the ledger (scrolling body, footer pinned to the last rows from `MIN_PINNED_HEIGHT` 8; timeline in `plan_overview_timeline.rs`, model rows in `plan_overview_models.rs`); `loom status --live` with no daemon opens it from the on-disk report through `ui::run_finished_report`, at its top. The `TuiApp::headless`, `advance` and `draw_view` seams exist for the contract tests. Web: `web/src/components/plan-overview/` (`PlanOverviewDialog`, mounted by `routes/shell.tsx` while `planStatsAtom` is non-null) is a non-modal Radix dialog plus `inert` on the shell wrapper: a modal dialog cannot hide the page because `aria-hidden` `hideOthers` keeps every `aria-live` element and its ancestors, and `BusyRoundel` in the header has `aria-live=polite`. The timeline has a text equivalent. Both surfaces key a stage as skipped on its status only and draw an empty bar otherwise, and end a bar at the latest `ended_at`. The plan's gate total is a `gate` segment in the TUI (`plan_overview.rs::gate_total`) and a tile in the web totals (`plan-totals.tsx::PlanKpis`); the per-stage figure appears only in the web timeline tooltip and its text equivalent (`plan-math.ts::stageGateText`). The statistics view opens an archived plan in `components/statistics/plan-dialog.tsx` (`PlanDialog`), a closable modal that shares `PlanOverviewSections` and the `OVERVIEW_FRAME` width (`plan-overview/plan-overview-sections.tsx`) with the end-of-plan overview. The cross-plan statistics digest carries no gate figures.

**Open items.** `plan-math.ts` tie-breaks model rows by record order while the TUI sorts by name (`plan_overview_models.rs`); `hit_text` in `ledger/header.rs` recomputes the cache-hit ratio next to `TokenUsage::cache_hit_percent` (one decimal against a whole percent); `collector_snapshot.rs::read_current` re-lists and re-parses every stage file each second; `plan_stats/sanitize.rs::MAX_SAFE_INTEGER` repeats `status/data/sanitize_token_flow.rs`; `user_config::config_path` falls back to `LOOM_HOME` or `~/.loom` in a lib test that reaches `finish_plan` on a spawned thread, which would archive into the operator's home (the `planning/runtime.rs` temp-home fallback is the model); the orchestrator thread overrunning its 5 s join timeout in `daemon/server/lifecycle.rs` can let `final_scan` overlap a stopping tracker pass writing the checkpoint (exit-time only); the manual scrim in `plan-overview-dialog.tsx` copies `DialogOverlay`'s class string.

## Plan Shape, Tier Reasons and `dependency_why`

`loom plan verify` prints a shape block in human output (`structural_checks/shape.rs`, `commands/plan/verify/shape_print.rs`): implementation stages, depth, level widths, the `loom run -p` value, each edge's shared `files:` (regenerated outputs excluded), and the units on and above floor lanes. It adds no warning itself.

A stage may carry `dependency_why`, a map from a dependency id to one sentence on what it needs from that stage's finished work. A dependency of a standard stage on one that itself sits above level 0 and has no reason, or a blank one, is a warning, as is a key that is no dependency (`structural_checks/dependency_why.rs`). The key is plan metadata; the stage record does not carry it. Units above the floor lanes need a reason ([plan-yaml-and-hooks](../conventions/plan-yaml-and-hooks.md#a-unit-above-the-floor-lanes-states-why)).

## Units: the Schema and Its Rules

A version 2 standard stage is staffed from `units` (`models/stage/units.rs`: `UnitSpec`, `UnitFacts`,
`Lane`, `WaivedPath`; copied onto the `Stage` record): `id`, `owns` (required, may be empty), `creates`,
`changes`, `brief`, `after`, `lane`, `facts {settled, mechanical, risk}`, `check`, `why`. Stage key `waive:
[{path, reason}]`; plan key `loom.regenerated` ([merge-flow](merge-flow.md#regenerated-path-conflicts)).
`lane` is one of ten strings (`haiku`, `sonnet`, `opus`, `codex luna|terra|sol|astra`,
`agy helium|neon|carbon`); floor lanes are `haiku`, `codex luna`, `codex terra`, `agy helium`. A unit
carries no model, effort or agent type. Every unit is a worker, in a one-unit stage too; the contract
writer is no unit. A `check` entry is an acceptance criterion (string or map) and must be scoped to the unit:
`loom test` refuses a whole-suite command in a standard stage.

`plan/schema/validation/v2_units.rs` rejects: a standard stage with no unit; a bad, long (over 64 bytes) or
repeated unit id (unique across the plan); an unknown or cyclic `after`; a `brief` outside the repository;
an `owns` entry outside the stage's `files:`; overlapping `owns` between units of one stage neither of which
waits through `after`, or of stages with no dependency path (stages on one path may own the same file: the
later starts after the earlier merged); a lane whose provider `implementers` lacks; a blank `waive` path or
reason; a `regenerated` entry with no path, blank command, bad glob, absolute or `..` `working_dir`, or a
path a unit owns. Overlap is decided on entry text: literal prefixes at component boundaries, or a glob
matching the other literal entry; brackets are literal unless the entry has `*` or `?` (so `app/[id]` is a
directory). `owns` and `files:` are relative to `working_dir`; `brief`, `waive.path` and regenerated globs
are repository-relative, mapped with `plan::regenerated::from_root`. Lane-fact mismatches are warnings
([plan-yaml-and-hooks](../conventions/plan-yaml-and-hooks.md#a-unit-above-the-floor-lanes-states-why)).

A standard stage without units is refused with one sentence pointing at
`skills/loom-plan-writer/references/converting-worker-tables.md` (`CONVERSION_HINT`). The binary reads no
worker table; conversion is that skill text.

## Claim Checks: Paths, Symbols and Consumers

`plan/claims/` checks what a plan and its briefs name against the tree at the base, lexically (never the
source graph). `loom plan verify` runs it after the schema checks (`plan_check/claims.rs`); unresolved
claims are errors, unowned consumers a warnings bucket printed last.

- **Path claim:** a backticked token with `/`, no whitespace or glob characters, not absolute or a URL,
  whose parent exists or a unit owns a path under it. It must exist, be owned by a unit, or fall under a
  contract file, a harness glob or a regenerated glob. YAML values are never claims. A name in a tracked
  directory without a known extension (`pkg/count`, `store/LoadOrders`) reads as a symbol reference and
  passes, so a missing extensionless file there goes unreported. Write placeholder roots in angle brackets.
- **Symbol claim:** only `creates` and `changes`. A `changes` symbol needs a whole-word hit (or another
  unit's `creates`); a `creates` symbol with a hit outside the unit's `owns` is an error. Hits in the plan
  file, its inputs, or a path no unit writes never count. A short unqualified name (under eight characters,
  no underscore or inner capital) is not scanned; verify asks for the qualified form.
- **Consumers:** every tracked file holding a `changes` symbol is owned by some unit or waived.

The git tree view passes `--no-recurse-submodules` so its two listings agree.

## Stage-Start Claim Check and Held Units

Before the first agent of a stage attempt, after provisioning, the daemon reruns the claim checks over the
stage worktree for the stage's units (`orchestrator/core/unit_claims_check.rs`, 60 s timeout; ownership and
`waive` come from every stage record with amendments applied, `unit_claims::effective_units`). It never
blocks the stage: an error or timeout records the units `Unchecked`. The record is
`<work dir>/unit-claims/<stage>/state.json` (`ClaimState {Resolved, Held, Unchecked}`), cleared by reset,
retry and a new worktree. `loom stage units show` prints it; `loom stage units amend <stage> <unit>` with
`--owns|--creates|--changes` replaces a unit's claims (an empty value clears a list), rechecks every unit and
never rewrites the plan file. The amend recheck runs on the daemon tick thread under a deadline
(`inbox_drain/unit_amend/recheck.rs`); a timed-out or panicked one records `Unchecked`, releasing the unit.

The scheduler's tick copies the held flag into the unit's queue entry (`units/decide/ready.rs::apply_held`). A held entry, and one waiting on it,
is never placed and gets no claim token, and the spawn guard denies every spawn the queue does not name
(`loom-hooks/_unit_queue.sh::loom_unit_queue_check`). The stage can still finish; the finishing run names the
held units. The stage signal renders units from the record
([signal-generation](signal-generation.md#units-section)). Claim paths are compared as `plan_check/claims.rs`
spells them, so normalize `./` forms.

## A Plan With One Standard Stage

A plan with exactly one standard stage and no integration-verify stage passes the bookend lint when that
stage lists a whole-suite acceptance command and carries `code_review.dimensions`
(`v2_lints/bookends.rs::sole_stage_findings`); knowledge-distill stays required. Its suite draws no
outside-integration-verify warning, must be `exclusive: true` (else a warning), runs as a confirming run at
completion, and its signal gets the review dimensions. Its units' checks stay scoped.
