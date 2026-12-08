# Plan: Gate pass reuse, gate statistics and a measured breadth check

Implements: none

## Overview

Every standard stage runs its acceptance criteria at least twice (one `loom check`, then
`loom stage complete`), and about four gate runs in ten fail, so the stage edits code and runs
them again. The pass cache is keyed on the whole worktree: any edit invalidates every cached
pass, and the next `loom stage complete` reruns every criterion. Measured over finished plans the
gate takes 4% to 24% of a stage's active time, depending on the project.

This plan makes a repeated `loom stage complete` run first the criteria that failed and skip the
earlier passes while any of them still fails (a completion that passes has still run every
criterion on the tree it certifies), records how
much time each stage spends in the gate so the cost is visible per plan, and makes
`loom plan verify --dry-run` warn when a standard stage's test command runs half of the whole
suite. All three work from recorded facts (digests, durations, test counts) and hold for every
language loom drives.

## Goals

- After a failed `loom stage complete`, the next one in the same stage session first runs only the acceptance criteria that did not pass. While any of them still fails, the earlier passes are kept, not run, and marked as kept; once all of them pass, the kept criteria run on that job's tree before it can pass (D11).
- A finished plan's statistics show, per stage, gate runs, failed runs, gate wall time, and the slowest criteria; the web overview (dialog and statistics plan detail) and the TUI show the plan total; the web timeline tooltip shows the stage's figure.
- `loom plan verify --dry-run` warns when a standard stage's test command executed at least half of the tests of the integration-verify suite of the same runner.

## Non-goals

- The pass cache key, `TestRunnerAdapter::is_full_run`, the review gate, the check timing refusals and the operator's local completion do not change. The messages that say completion runs every criterion on the final tree (`loom/src/commands/verify_timing.rs`) stay true under D11 and are not reworded.
- `loom stage complete`'s output on a passed completion does not change (`loom/src/commands/stage/complete_relay.rs` prints how the daemon applied the job); kept lines appear only in a failed completion's report, the only result that can hold them (D5).
- A `loom check` job neither writes nor reads kept passes. A completion keeps the passes of its own run, including ones the pass cache served for that run's exact tree, so a pass proved only by a check on another tree is never kept. A `loom check` that joins a running completion of the same tree reports that completion's result, kept lines included (`loom/src/host_verify/submit_coverage.rs`). The gate statistics this plan adds will show whether keeping passes across checks is worth its risk.
- Build cost per invocation (cold workspace builds in a new worktree). Session and host jobs of a stage already share one build directory and dependency cache; the options left are recorded in `doc/loom/knowledge/concerns/worktree-build-cold-start.md` with the operator's constraints.
- Doctrine for stage sessions (`CLAUDE.md.template`, the orchestration skill, signal blocks) is not reworded: a stage session does nothing differently, and the report line says which passes were kept. The plan-writer's verification reference gains the breadth rule.
- No per-stage gate figure in the TUI timeline (its duration column is six cells): the per-stage gate figure appears in the web timeline tooltip only. No change to the cross-plan statistics digest.
- Jobs whose end the daemon never observes are not in the history: jobs interrupted at a daemon restart, jobs cancelled while queued, `retry_runner` and `fail_queued` failures, shutdown cancels, the operator's local completion, and jobs that ended while no daemon ran. The statistics understate gate time for those.

## Preconditions

- No other plan is initialized: `loom init` refuses while one is (`loom/src/commands/init/execute.rs`, "already initialized"). `doc/plans/IN_PROGRESS-PLAN-findings-rethink.md` must have finished.
- This file and `doc/plans/briefs/gate-pass-reuse/` are committed on the base branch and the base branch is checked out: `loom run` refuses to start otherwise (`require_committed_plan`, `loom/src/commands/run/plan_inputs.rs`), and worktrees receive committed files only. `loom plan verify` lists uncommitted inputs as a note.

## Sibling plans

- Plans run one at a time; whichever of two overlapping plans runs second re-grounds against the merged tree. Line numbers in the briefs are as of authoring; workers locate code by the symbol named beside them.
- `PLAN-vm-test-devices.md` (stage `command-boundary`) replaces `CommandConfinement` with `CommandBoundary` in `loom/src/verify/criteria/runner.rs`, edits `loom/src/host_verify/child.rs` and `loom/src/commands/plan/verify/dry_run.rs`, and bumps the cache fingerprint. If it merged first, W2 builds each criterion with the value the merged run loop passes (`run_acceptance_with_config`) and W3 threads through the merged `run_stage`.
- `PLAN-live-test-lane.md` adds `JobKind::Live` and `PLAN-autonomous-recovery.md` adds `JobKind::Land`; both add `CriterionOutcome` literals and edit `loom/src/host_verify/{mod,child,store,apply}.rs`, `loom/src/orchestrator/core/host_jobs.rs` and `verification-rules.md`. So `eligible` tests for `Complete` by equality, `record_ended` writes for a positive list of kinds, and W1 edits every literal `rg` finds, inside its table or not.
- `PLAN-remove-legacy-codex-lane.md` regenerates `web/src/api/fixtures/plan-stats-snapshot.json` and edits `loom/src/commands/status/**` and `web/**`; the second of the two to run regenerates the fixture from the Rust fixture.
- `PLAN-ignored-plan-inputs.md` changes how plan inputs reach a worktree; "committed briefs" then means the delivered copies.

## Decisions

| # | Decision | Reason |
| --- | --- | --- |
| D1 | Kept passes live in `verification/<stage>/kept.json`, written by an eligible Complete job after its acceptance phase, also when that phase returned an error (from the outcomes recorded so far). A Complete or VerdictComplete job of a version 2 standard stage that is not eligible (verdict completion, `--no-cache`, bypass), and an eligible job that cannot build its binding (`stage_base` error), removes `kept.json` before its acceptance phase and saves nothing. | No cache-key change; one small file per stage that always describes the stage's latest completion run. Without the removal, a pass kept in run 1 survives a `--no-cache` run 2 in which that criterion failed, and run 3 keeps it. |
| D2 | A stored pass is kept only for the same session id, policy hash, merge base and contract digest at the same index. | A new session, an amended criterion, a changed check definition or a moved base each void it without any cleanup hook; reset and retry start a new session. |
| D3 | Eligible: Complete jobs of version 2 standard stages with cache policy `Use`. | Those stages have the review gate (any fix edit needs a new review round) and impact-selected tests over the changed files; integration-verify stays the full backstop and never keeps a pass. |
| D4 | A criterion `cache::is_cacheable` refuses (`$`, `git`, `mktemp`, a URL, an ignored path) is never kept; its digest is `None`. The pass cache's other refusals (commands under `CommandConfinement::Inherit`, an unresolved executable or environment identity, granted memory journals) do not make a criterion unkept. | A refused criterion's result depends on something outside the tree. The other refusals guard a cache key shared across sessions and trees; a kept pass never leaves its session. |
| D5 | The criteria that ran in the first phase are recorded first, then the kept indexes in ascending order, each as a kept outcome (origin `kept`, list line `✓ acceptance-<n> (kept)` in the failed completion's report) or as the run of the confirmation phase (D11). A pass the pass cache served to the completion (origin `Cached`) is stored. | The result lists every acceptance criterion exactly once; nothing parses that line; a cached pass was proved on that run's exact tree. A passed completion holds no kept outcome, so its relay output needs no change. |
| D6 | One line per ended Check, Complete or VerdictComplete job that ran acceptance goes to `verification/<stage>/history.jsonl`, written where the daemon observes the end; reading keeps one run per job id. Freeze jobs, contracts-only and base checks and non-terminal records write nothing. | Job directories are pruned to three per stage and are gone by plan end. |
| D7 | `StageStats.gates` is optional on both sides; `schema_version` stays 1. | Records already on disk keep parsing; the project rule forbids migrations. |
| D8 | Criteria appear in statistics by label only. | Command text can hold paths and the record leaves the project. |
| D9 | The breadth check compares executed-test counts in the dry run and is a warning at 50% of a suite of 200 tests or more. A run without a known count (timed out, incomplete output, or a failed integration-verify run) is not compared; among whole-suite integration-verify runs of one adapter and directory the largest is the suite. Runner, whole-suite flag and directory come from one argv and the directory it runs in (`located_invocations`, new in `loom/src/testrun/recognize.rs`); a command with two argvs of the runner, or an argv naming a runner configuration file, is not observed. | Token rules cannot tell `cargo test --lib` or a list of directories from a narrow run across 23 runners; a count can. A red or aborted whole-suite run undercounts the suite and would inflate every share. A count cannot be split between two invocations, and `cd a && bun run test` and `cd b && bun run test` from one root are different suites. |
| D10 | The kept-pass host-job tests run with the fixture stage's command confinement resolved to `Inherit` and never call `confinement_unavailable`. | Every existing `run_job` test returns early where loom's confinement cannot start, which is the case inside a stage session and inside a criterion, so a confined test would pass by skipping at every gate of this plan. The confined end-to-end test proves the flow only on a host run with `LOOM_TEST_REQUIRE_SANDBOX_FREE=1`. |
| D11 | A kept pass never certifies a tree. When every acceptance criterion of the first phase passed (also when it ran none), the Complete job runs the kept indexes on its own tree in a confirmation phase before the completion checks; kept outcomes are recorded only in a job whose first phase failed or errored, and that job fails. `kept::confirm_kept` decides it. | No binding field proves a criterion's inputs unchanged: two criteria can read one fixture, and the fix that makes the second pass can break the first with session, policy, merge base and both digests equal, while no tool knows across languages which files a criterion reads. The saving is every kept criterion not run in a failing retry; a passing completion costs what it costs today. |

## Execution Diagram

```mermaid
graph LR
    gate-reuse --> gate-stats
    gate-stats --> integration-verify
    integration-verify --> knowledge-distill
```

Knowledge bootstrap is skipped: `doc/loom/knowledge/` already describes this codebase.

## Model allocation

Implementation goes to sonnet (`loom-software-engineer`) and haiku (`loom-software-developer`)
workers with the committed briefs under `doc/plans/briefs/gate-pass-reuse/`. Review, the logic
probe and debugging run on opus (`loom-code-reviewer` first round, `loom-logic-prober`,
`loom-senior-software-engineer` for a bug of unknown cause). A worker that misses clear acceptance
moves up one tier with every attempt and its evidence in the new brief: haiku, sonnet, opus at
effort medium, opus at effort high, then `loom-advisor` for a diagnosis only. Stages omit `model`,
so the stage sessions run on the configured defaults (sonnet for standard, opus for
integration-verify).

## Stages

### 1. gate-reuse

Purpose: outcome run facts, kept passes across completion runs, and the dry-run breadth check.

Q1 (why a separate stage): `gate-stats` compiles against the outcome fields and `RunOrigin` this
stage adds and reads the `kept` origin. Q2 (files): disjoint per worker, table in the YAML.
Q3 (length): W1 about 20 minutes alone, then W2 about 55 beside W3 about 45 (the lib test target
compiles only once both `kept.rs` and `dry_run_breadth.rs` exist); probe, one review round and
fixes about 25: about 100 minutes on the critical path. Q4 (verification): frozen contracts on the
pure decision functions, worker tests through the host-job harness (unconfined, D10),
module-filtered acceptance.

Risk checklist walk:

- Lifecycle and concurrency: applies (a second run, a retried stage). Contracts `kept-needs-same-session-policy-base`, `kept-carries-forward`, `kept-confirmed-before-pass` (D11: a fix that breaks a kept criterion is caught before the job passes; W2's host-job tests drive the shared-fixture regression and the unchanged-input case).
- Check-then-use and rule scope: applies (a pass checked in one run is used in another; one rule over stage types and job kinds). Contracts `kept-needs-matching-digest`, `kept-only-for-eligible-jobs`, `failed-and-uncacheable-never-kept`.
- Reachability from the entry point: applies. `reachable` checks from `run_job` and `run_dry_run_with`; contract `breadth-reaches-report` proves the breadth warning reaches the report that `--strict` counts.
- External data correctness: applies to the breadth check (counts come from runner output through existing adapters) and to the outcome facts the statistics read. Contracts `breadth-ignores-unknown-counts`, `outcome-carries-duration-and-origin`.
- The behaviour the stage adds: `breadth-warns-at-half-suite`, `breadth-compares-same-runner-and-dir`; W3's tests over two real package directories pin the directory each invocation runs in and the ambiguous and configured commands that are not observed.
- Untrusted input, filesystem paths, process volume, configuration propagation: no new parser, path from input, process or setting (`kept.json` is written through the store's symlink-refusing helpers under a validated stage directory).

### 2. gate-stats

Purpose: the run history file, `StageStats.gates`, and the plan total in the web overview and the TUI.

Q1: needs `duration_ms` and `origin` on merged outcomes. Q2: S1 owns all Rust and the JSON
fixture, S2 owns the web sources. Q3: S1 about 50 minutes beside S2 about 45; review and fixes
about 25: about 80 minutes. Q4: frozen contracts on `gate_stats`, `record_ended` and the web
tile; fixture pinned on both sides by existing tests.

Risk checklist walk:

- Filesystem paths and symlinks: applies (a new file under a stage directory). Contract `history-refuses-symlink-and-bad-stage`.
- Lifecycle and concurrency: applies (one line per ended job). Contract `history-one-line-per-gate-job`.
- External data correctness: applies (records already on disk). Contract `record-without-gates-still-parses`.
- Reachability: `reachable` checks from `tick_host_jobs`, `finish_plan` and `PlanKpis`; contract `gate-stats-built-from-history-file` proves the build reads the file the daemon writes. The TUI total is proven by S1's tests in `plan_overview_tests.rs`, run by the `--lib plan_overview` criterion.
- The behaviour the stage adds: `gate-stats-sums-runs-and-origins`, `gate-tile-shows-plan-total`, `gates-schema-is-strict-and-optional`, `timeline-row-carries-gate-text`.
- Untrusted input: labels are loom-made (`acceptance-<n>`) and still flattened by `sanitize`.

### Integration Verification

Full Rust and web suites, lint as errors, rustdoc, bundle check, markdownlint; a logic probe over
the kept-pass code; parallel opus reviewers; functional proof with the built binary: a failed retry keeps the
earlier passes and the passing completion runs them, a finished plan's record carries `gates`, the overview shows the
tile at the design skill's widths, and a dry run of a scratch plan with a broad criterion warns.
`bun run test:browser` (Chrome cannot start in a stage sandbox), `cargo audit`, `cargo deny`,
`scripts/flake-check.sh` and `scripts/smoke-web-dashboard.sh` stay with CI
(`.github/workflows/ci.yml`) and the operator's pre-install host run; this plan adds no
dependency, and the stage sandbox denies local binding, which the browser test and the dashboard
smoke need. The dry-run functional check may be unrunnable inside the stage session (nested
confinement); the frozen `breadth-reaches-report` contract covers it then.

### Knowledge Distillation

Curate memories; rewrite the verification and statistics knowledge to the merged behaviour.

After this plan merges, the changed skill reference and the binary reach other projects only once
the operator installs the build; no stage runs an install. Before installing, the operator runs
`LOOM_TEST_REQUIRE_SANDBOX_FREE=1 cargo test --manifest-path loom/Cargo.toml --lib host_verify:: --test host_verification_e2e`
and `cd web && bun run test:browser` on a host where loom's confinement and Chrome start; no stage
can.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  provision:
    - working_dir: "web"
      command: "test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile --ignore-scripts --backend=copyfile --config=/dev/null"
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read: ["~/.ssh/**", "~/.aws/**", "~/.config/gcloud/**", "~/.gnupg/**"]
    network:
      allowed_domains: ["crates.io", "index.crates.io", "static.crates.io", "registry.npmjs.org"]
      allow_local_binding: false
      allow_unix_sockets: []
  stages:
    - id: gate-reuse
      name: "Kept passes across completion runs and the dry-run breadth check"
      summary: "A repeated loom stage complete runs the criteria that failed first and skips the earlier passes while one still fails, each outcome records its duration and origin, and the plan dry run warns when a standard stage's test command runs half of the whole suite."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["claude"]
      subagent_timeout_secs: 2400
      description: |
        Implement outcome run facts, kept passes and the dry-run breadth check (doc/plans/IN_PROGRESS-PLAN-gate-pass-reuse.md once loom run has started, doc/plans/PLAN-gate-pass-reuse.md before; read its Overview, Non-goals, Preconditions, Sibling plans and Decisions D1-D5 and D9-D11).
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml.
        LANES: Claude only. Spawn W1 (loom-software-developer, haiku) alone first; when W1 has reported, spawn W2 and W3 (loom-software-engineer, sonnet) in ONE message. After the contract freeze loom/src/host_verify/mod.rs declares #[cfg(test)] mod kept_contract_tests; and loom/src/commands/plan/verify.rs declares the breadth contract module, each naming a module that does not exist yet (crate::host_verify::kept, dry_run_breadth), so the crate's lib test target (cargo test --lib, cargo check --all-targets) does not compile until both loom/src/host_verify/kept.rs (W2) and loom/src/commands/plan/verify/dry_run_breadth.rs (W3) exist. So W1 cannot compile test code: its acceptance is cargo check --lib plus cargo check of the integration targets daemon_completion_contracts, freeze_static_gate_contracts and plan_lints_contracts; it writes tests_outcome_facts.rs, W2 runs it, and W1 creates neither module. W2 writes kept.rs and W3 writes dry_run_breadth.rs as their first step; a worker whose cargo test fails only on the other's unresolved module carries on with its next step and reruns later, and never creates the other module; W2 adds duration_ms: None, origin: None to any in-crate CriterionOutcome literal W1 missed and names the file in its report, W3 reports such an error and does not fix it. Each prompt is the worker's brief path plus the frozen contract files as read-only. ESCALATION: a worker that misses clear acceptance is respawned one tier up with every attempt and its evidence (haiku, sonnet, loom-senior-software-engineer at effort medium, then effort high, then loom-advisor for a diagnosis only); a vague brief is fixed and respawned at the same tier. Debugging a failure of unknown cause goes to loom-senior-software-engineer (opus).

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | duration and origin on CriterionOutcome, every literal site (the files listed and any other file `rg -n 'CriterionOutcome \{' loom/src loom/tests` lists) | haiku | loom/src/host_verify/mod.rs; loom/src/host_verify/child_progress.rs; loom/src/host_verify/tests_outcome_facts.rs; loom/src/host_verify/freeze_format.rs; loom/src/host_verify/child_contracts.rs; loom/src/host_verify/child_base.rs; loom/src/host_verify/tests_wait_freeze.rs; loom/src/host_verify/tests_store.rs; loom/src/host_verify/tests_freeze_static.rs; loom/src/host_verify/tests_wait_live_log.rs; loom/src/host_verify/tests_complete_support.rs; loom/src/host_verify/verdict_complete_tests.rs; loom/src/host_verify/tests_goal_gaps.rs; loom/src/status/data/contract_testing_tests.rs; loom/src/status/data/verdict_completion_tests.rs; loom/src/commands/verify_timing_tests.rs; loom/tests/criteria_authoring_contracts/support.rs; loom/tests/daemon_completion_contracts.rs | plan Decisions D5 | doc/plans/briefs/gate-pass-reuse/gate-reuse/w1-outcome-fields.md |
        | W2 | kept passes: digests, store file, the Complete job, the report line | sonnet | loom/src/host_verify/kept.rs; loom/src/host_verify/tests_kept.rs; loom/src/host_verify/store/kept.rs; loom/src/host_verify/store.rs; loom/src/host_verify/child_complete.rs; loom/src/host_verify/child.rs; loom/src/host_verify/wait_report.rs; loom/src/host_verify/tests_wait.rs; loom/src/host_verify/tests_child.rs; loom/src/verify/criteria/runner.rs; loom/src/verify/criteria/runner_digests.rs; loom/src/verify/criteria/mod.rs; loom/src/verify/criteria/tests_contract_digests.rs | plan Decisions D1-D5, D10 and D11 | doc/plans/briefs/gate-pass-reuse/gate-reuse/w2-kept-passes.md |
        | W3 | dry-run breadth check and its skill reference text | sonnet | loom/src/commands/plan/verify/dry_run_breadth.rs; loom/src/commands/plan/verify/dry_run_breadth_tests.rs; loom/src/commands/plan/verify/dry_run.rs; loom/src/commands/plan/verify.rs; loom/src/commands/plan/verify/dry_run_describe.rs; loom/src/testrun/recognize.rs; skills/loom-plan-writer/references/verification-rules.md | plan Decision D9 | doc/plans/briefs/gate-pass-reuse/gate-reuse/w3-dry-run-breadth.md |

        W1 finishes before W2 starts. W1 also adds its two lines to the CriterionOutcome literals in W2's files (loom/src/host_verify/child_complete.rs, child.rs, store.rs, tests_wait.rs) before W2 opens them; W2 then adds the mod lines for kept and tests_kept to loom/src/host_verify/mod.rs and one reader method to loom/src/host_verify/child_progress.rs. W2 takes loom/src/host_verify/tests_complete_support.rs after W1 for fixture parameters only and fixes any in-crate literal W1 missed. W3 changes only mod lines in loom/src/commands/plan/verify.rs, adds located_invocations to loom/src/testrun/recognize.rs with invocations rewritten over it (its callers in loom/src/verify/contracts/format_gate.rs and loom/src/plan/schema/validation/v2_lints/contracts.rs unchanged), and never edits loom/src/plan/schema/.
        AFTER THE WAVE (main agent): cargo build --manifest-path loom/Cargo.toml; cargo fmt --manifest-path loom/Cargo.toml --all; run loom map --impact kept_indices --depth 6 and loom map --impact broad_runs --depth 6 and confirm run_job and run_dry_run_with appear (the default depth 3 stops short of run_job; the graph binds a call only through a crate:: use import or a fully qualified crate:: call, never super::x::f); run cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_kept -- --nocapture and confirm no test printed a skip line (D10); then the logic probe (loom-logic-prober over loom/src/host_verify/kept.rs, loom/src/host_verify/store/kept.rs, loom/src/host_verify/child_complete.rs and loom/src/verify/criteria/runner*.rs), then one loom check beside the final loom-code-reviewer round (opus). Send all findings and failed criteria of a round to ONE fix worker of the tier that wrote the piece.
        REVIEW FOCUS (paste into the reviewer prompt): a failed criterion is never kept; a kept pass never certifies a tree: when every first-phase criterion passed the kept ones run on the job's tree before the completion checks, so a passed job's result holds no kept outcome (D11); a kept pass needs the same session, policy hash, merge base and contract digest; a Check job, integration-verify, knowledge stages, version 1 plans and merge sessions never read or write kept.json; a Complete or VerdictComplete job of a version 2 standard stage that is not eligible removes it before acceptance; an eligible job saves after acceptance even when the run returned an error; contracts, impact-selected tests and goal-backward checks run on every completion, kept passes or not; the job result lists every criterion once; a stage_base, load, save or remove error runs everything and never fails the job; contract_digests builds each contract exactly as the run loop does; the breadth warning never compares across adapters or directories and stays silent without a count; runner, full flag and directory come from one located invocation, and a command with two runner invocations or a runner configuration file is not observed; a timed-out or incomplete run and a failed integration-verify run have no count; no stage-session doctrine text changed (the plan-writer verification reference is W3's).
        INVARIANTS: a criterion that failed in the previous completion run is run again; a passed completion ran every acceptance criterion on its own tree or had the pass cache answer for that tree, and its result holds no kept outcome; a pass is kept only when session id, policy hash, merge base and contract digest all equal the stored values; kept.json is read and written only by eligible Complete jobs (version 2 standard stages, cache policy Use), and other Complete or VerdictComplete jobs of the stage only remove the file; after a Complete or VerdictComplete job that is not eligible, the next eligible job keeps nothing; the job result names every acceptance criterion exactly once, first-phase outcomes before the kept indexes; the pass cache key is unchanged.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents report theirs; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests; each test fn at most 50 lines, rustfmt-clean):
        - loom/src/host_verify/kept_contract_tests.rs, a child module of host_verify (declared #[cfg(test)] mod kept_contract_tests; in loom/src/host_verify/mod.rs), calls the pure functions of the new module crate::host_verify::kept: pub struct KeptBinding { pub session_id: String, pub policy: String, pub base: String }; pub struct KeptPasses { pub binding: KeptBinding, pub passes: BTreeMap<usize, String> }; pub fn eligible(stage: &Stage, kind: JobKind, cache: CachePolicy) -> bool; pub fn kept_indices(stored: Option<&KeptPasses>, binding: &KeptBinding, digests: &[Option<String>]) -> BTreeSet<usize>; pub fn passes_of(binding: KeptBinding, digests: &[Option<String>], outcomes: &[CriterionOutcome]) -> KeptPasses; pub fn confirm_kept(outcomes: &[CriterionOutcome]) -> bool (true when every acceptance-<n> outcome passed, also when there is none; other labels ignored). Stage is crate::models::stage::Stage (build one the way loom/src/host_verify/tests_complete_support.rs does and set stage_type and plan_version); JobKind is crate::host_verify::JobKind (Check, Complete, Freeze, VerdictComplete); CachePolicy is crate::verify::criteria::CachePolicy (Use, Refresh, Bypass); CriterionOutcome is crate::host_verify::CriterionOutcome with the existing fields label, passed, summary, log and the new fields duration_ms: Option<u64> and origin: Option<RunOrigin> (crate::host_verify::RunOrigin: Ran, Cached, Kept); acceptance labels are "acceptance-<index>". The file also covers outcome-carries-duration-and-origin: it calls super::child_progress::Progress (new(work_dir, stage_id, job_id), acceptance(index, &CriterionResult, &[]), take_outcomes(), all pub(super) in loom/src/host_verify/child_progress.rs); CriterionResult is crate::verify::criteria::CriterionResult with public fields (success, duration: Duration, cached: bool, ...), built as a struct literal; set up the temporary work dir the way an existing test that calls Progress::new does (rg -n 'Progress::new' loom/src/host_verify).
        - loom/src/commands/plan/verify/dry_run_breadth_contract_tests.rs, a child module of commands::plan::verify, calls the new sibling module dry_run_breadth: pub(super) struct TestRun { pub stage_id: String, pub stage_type: StageType, pub index: usize, pub adapter: &'static str, pub dir: PathBuf, pub full: bool, pub executed: Option<u64> }; pub(super) fn broad_runs(runs: &[TestRun]) -> Vec<String>; constants BROAD_SHARE_PERCENT = 50 and MIN_SUITE_TESTS = 200. StageType is crate::models::stage::StageType (Standard, IntegrationVerify, Knowledge, KnowledgeDistill). The warning text is: dry run: stage `<id>` acceptance #<n> ran <x> of the <y> tests of the whole suite (<adapter>); narrow it to the stage's own code, the whole suite runs in integration-verify (n is index + 1).
        - loom/tests/dry_run_breadth_contracts.rs, a new integration test target holding breadth-reaches-report. It declares the same support modules as loom/tests/dry_run_contracts.rs (its mod plans; and mod support; lines with their attributes), builds a committed version 2 plan with their helpers (committed_plan, v2_plan, standard, stage, exited_stdout), and calls loom::commands::plan::verify::dry_run::run_dry_run_with(&path, &mut report, &mut |command: &DryCommand| ...) with an executor closure that answers by command text, as dry_run_contracts.rs does; it reads the warnings of loom::plan_check::report::VerifyReport. It uses cargo commands (a bun run test command needs a package.json in the checkout to be recognised). This target compiles whether or not the lib test target does.
        The contracts are red at freeze: neither module exists, CriterionOutcome has no origin, and no warning reaches the report.
      dependencies: []
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::plan::verify::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib status::data::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::verify_timing"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test host_verification_contracts --test daemon_completion_contracts --test dry_run_contracts --test writer_choices_contracts --test dry_run_breadth_contracts --test freeze_static_gate_contracts --test plan_lints_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - "bun web/node_modules/.bin/markdownlint-cli2 skills/loom-plan-writer/references/verification-rules.md"
      files:
        - "loom/src/host_verify/**"
        - "loom/src/verify/criteria/**"
        - "loom/src/commands/plan/verify/**"
        - "loom/src/commands/plan/verify.rs"
        - "loom/src/commands/verify_timing_tests.rs"
        - "loom/src/testrun/recognize.rs"
        - "loom/src/status/data/**"
        - "loom/tests/**"
        - "skills/loom-plan-writer/references/verification-rules.md"
      working_dir: "."
      artifacts:
        - "loom/src/host_verify/kept.rs"
        - "loom/src/host_verify/store/kept.rs"
        - "loom/src/commands/plan/verify/dry_run_breadth.rs"
        - "loom/src/host_verify/tests_kept.rs"
        - "loom/src/host_verify/tests_outcome_facts.rs"
      before_stage:
        - command: "test ! -e loom/src/host_verify/kept.rs"
          description: "kept passes do not exist before the stage"
      after_stage:
        - command: "rg -qF '(kept)' loom/src/host_verify/wait_report.rs && rg -qF 'MIN_SUITE_TESTS' loom/src/commands/plan/verify/dry_run_breadth.rs && rg -qF 'half of the integration-verify suite' skills/loom-plan-writer/references/verification-rules.md"
          description: "the report marks kept passes, the breadth thresholds exist and the plan-writer reference states the breadth rule after the stage"
      reachable:
        - symbol: kept_indices
          from: run_job
          description: "a Complete host job consults the kept passes"
        - symbol: confirm_kept
          from: run_job
          description: "a Complete host job runs its kept criteria before it can pass"
        - symbol: located_invocations
          from: run_dry_run_with
          description: "the breadth observation takes runner and directory from one located invocation"
        - symbol: broad_runs
          from: run_dry_run_with
          description: "the plan dry run reports broad standard-stage test runs"
      contracts:
        - id: kept-needs-matching-digest
          file: loom/src/host_verify/kept_contract_tests.rs
          scenario: "stored passes {0: 'aaa', 1: 'bbb'} under binding (s1, p1, b1); kept_indices with the same binding and digests [Some('aaa'), Some('ccc'), Some('ddd')] returns exactly {0}"
          rejects: "a kept_indices that keeps by index alone, so a criterion whose command or timeout was amended is skipped"
        - id: kept-needs-same-session-policy-base
          file: loom/src/host_verify/kept_contract_tests.rs
          scenario: "stored passes {0: 'aaa'} under binding (s1, p1, b1); kept_indices with digests [Some('aaa')] returns {0} for binding (s1, p1, b1) and the empty set for each of (s2, p1, b1), (s1, p2, b1) and (s1, p1, b2), and for stored None"
          rejects: "a kept_indices that ignores the session, the policy hash or the merge base, so a retried stage or a changed check definition inherits old passes"
        - id: kept-only-for-eligible-jobs
          file: loom/src/host_verify/kept_contract_tests.rs
          scenario: "eligible is true for a Standard stage with plan_version 2, JobKind::Complete and CachePolicy::Use; false when exactly one of these changes: stage_type IntegrationVerify, stage_type Knowledge, plan_version 1, JobKind::Check, JobKind::VerdictComplete, CachePolicy::Refresh, CachePolicy::Bypass"
          rejects: "an eligible that applies the standard-stage rule to integration-verify or to loom check, or honours kept passes under --no-cache, or decides the job kind by exclusion so a kind added later keeps passes"
        - id: failed-and-uncacheable-never-kept
          file: loom/src/host_verify/kept_contract_tests.rs
          scenario: "passes_of with digests [Some('aaa'), Some('bbb'), None] and outcomes acceptance-0 passed, acceptance-1 failed, acceptance-2 passed, plus a passed outcome labelled test-integrity: the result holds only {0: 'aaa'}"
          rejects: "a passes_of that records a failed criterion, a criterion without a digest, or a non-acceptance outcome as a pass"
        - id: kept-carries-forward
          file: loom/src/host_verify/kept_contract_tests.rs
          scenario: "passes_of with digests [Some('aaa'), Some('bbb'), Some('ccc')] and outcomes acceptance-0 passed with origin Some(RunOrigin::Kept), acceptance-1 passed with origin Some(RunOrigin::Ran) and acceptance-2 passed with origin Some(RunOrigin::Cached): the result holds {0: 'aaa', 1: 'bbb', 2: 'ccc'} under the given binding"
          rejects: "a passes_of that drops a pass kept from the earlier run, so a third completion reruns what the second one kept, or drops a pass the pass cache served for the run's own tree"
        - id: kept-confirmed-before-pass
          file: loom/src/host_verify/kept_contract_tests.rs
          scenario: "confirm_kept over an empty slice is true; over acceptance-1 passed and acceptance-2 passed it is true; over acceptance-1 passed and acceptance-2 failed it is false; over acceptance-1 passed plus a failed outcome labelled test-integrity it is true"
          rejects: "a confirm_kept that never asks for the kept criteria to run, so a fix that breaks a kept criterion completes the stage, or one that asks for it while a first-phase criterion still fails, so a failing retry saves nothing"
        - id: breadth-warns-at-half-suite
          file: loom/src/commands/plan/verify/dry_run_breadth_contract_tests.rs
          scenario: "runs: stage 'iv' IntegrationVerify index 0 adapter 'vitest' dir 'web' full true executed Some(1000); stage 'a' Standard index 2 same adapter and dir full false executed Some(500); stage 'b' Standard index 0 same adapter and dir executed Some(499): broad_runs returns one string, naming stage `a`, acceptance #3, 500 and 1000 and vitest; with the suite at Some(199) and stage 'a' at Some(150) it returns none"
          rejects: "a broad_runs that reports zero-based indexes, warns below half, or warns on a suite under 200 tests"
        - id: breadth-compares-same-runner-and-dir
          file: loom/src/commands/plan/verify/dry_run_breadth_contract_tests.rs
          scenario: "an IntegrationVerify full run of 1000 tests for adapter 'cargo-test' in dir 'loom'; Standard runs of 900 tests for adapter 'vitest' in dir 'loom' and for adapter 'cargo-test' in dir 'other'; an IntegrationVerify run with full false and 5000 tests for 'cargo-test' in 'loom'; a Standard run of 600 for 'cargo-test' in 'loom': exactly one warning, for the last run, against 1000"
          rejects: "a broad_runs that compares across runners or directories, or takes a filtered integration-verify run as the suite"
        - id: breadth-ignores-unknown-counts
          file: loom/src/commands/plan/verify/dry_run_breadth_contract_tests.rs
          scenario: "a Standard run with executed None beside an IntegrationVerify full run of 1000, a Standard run of 900 with no IntegrationVerify run at all, and an IntegrationVerify full run of 1000 alone: broad_runs returns no warning in each case"
          rejects: "a broad_runs that treats a missing count as zero or as the whole suite, or reports the integration-verify stage itself"
        - id: outcome-carries-duration-and-origin
          file: loom/src/host_verify/kept_contract_tests.rs
          scenario: "on a Progress over a temporary work dir, acceptance(0, ..) with a passed CriterionResult whose duration is 1500 ms and cached false, and acceptance(1, ..) with a passed result whose cached is true; take_outcomes returns acceptance-0 with duration_ms Some(1500) and origin Some(RunOrigin::Ran) and acceptance-1 with origin Some(RunOrigin::Cached)"
          rejects: "fields that are declared and serialized but never set where outcomes are recorded, which leaves every gate statistic empty"
        - id: breadth-reaches-report
          file: loom/tests/dry_run_breadth_contracts.rs
          scenario: "run_dry_run_with over a committed version 2 plan whose standard stage 'a' has the acceptance command 'cargo test --lib x' and whose integration-verify stage has 'cargo test --all-targets', both in working_dir '.'; the executor answers the standard command with exit code 101 and stdout 'running 600 tests' plus 'test result: FAILED. 599 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out', and the integration-verify command with exit code 0 and stdout 'running 1000 tests' plus 'test result: ok. 1000 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out': exactly one warning of the report, over all its buckets, contains 'of the 1000 tests of the whole suite', and it names stage 'a' and '600'; with 400 tests in place of 600 no warning contains that text"
          rejects: "a broad_runs fed a list that nothing fills, or a warning computed and never added to the report that --strict counts"

    - id: gate-stats
      name: "Gate run history and gate time in plan statistics"
      summary: "Each stage's verification runs are recorded as they end, and a finished plan's overview shows gate time, runs and failures in the web dialog, the statistics page and the terminal."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-frontend-design"]
      implementers: ["claude"]
      subagent_timeout_secs: 2400
      description: |
        Implement the gate run history, StageStats.gates and its display (doc/plans/IN_PROGRESS-PLAN-gate-pass-reuse.md once loom run has started, doc/plans/PLAN-gate-pass-reuse.md before; Sibling plans and Decisions D6-D8). doc/plans/briefs/gate-pass-reuse/gate-stats/common.md holds the decisions, the pinned wire shape, the fixture rule and the display text; every worker reads it first.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml, web commands through cd web.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the "Design direction" section of doc/plans/briefs/gate-pass-reuse/gate-stats/s2-overview.md: keep the plan overview's design language (web/src/components/plan-overview/plan-overview.css and plan-overview-data.css, theme tokens in web/src/aurora-ui/shared/styles/tokens*.css, the statistics exceptions in web/src/plan/ui/DESIGN.md; reference screen: the plan overview dialog). Stage-time UI checks are jsdom tests only: the binary embeds web/dist, which no implementation stage rebuilds, so the rendered check at the skill's viewport widths runs in integration-verify.
        LANES: Claude only. In ONE message spawn S1 and S2 as loom-software-engineer (sonnet); S2 loads loom-frontend-design, loom-react and loom-typescript. They work against the pinned wire shape, never against each other's half-written code. ESCALATION: a worker that misses clear acceptance is respawned one tier up with every attempt and its evidence (sonnet, loom-senior-software-engineer at effort medium, then effort high, then loom-advisor for a diagnosis only); UI and CSS fixes stay on sonnet with loom-frontend-design loaded. Debugging a failure of unknown cause goes to loom-senior-software-engineer (opus).

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | S1 | history file, daemon call sites, GateStats, build and sanitize, fixtures, TUI total | sonnet | loom/src/host_verify/history.rs; loom/src/host_verify/tests_history.rs; loom/src/host_verify/mod.rs; loom/src/orchestrator/core/host_jobs.rs; loom/src/plan_stats/**; loom/src/commands/status/web/model_tests_plan_stats.rs; loom/src/daemon/wire_plan_stats_tests.rs; loom/src/commands/status/ui/tui/plan_overview.rs; loom/src/commands/status/ui/tui/plan_overview_tests.rs; loom/src/orchestrator/core/host_jobs_tests.rs; loom/src/commands/status/ui/tui/plan_overview_format.rs; web/src/api/fixtures/plan-stats-snapshot.json | common.md | doc/plans/briefs/gate-pass-reuse/gate-stats/s1-history-stats.md |
        | S2 | zod schema, gate totals, the sixth totals tile, timeline tooltip, sample record | sonnet | web/src/api/schema.ts; web/src/api/schema-gates.ts; web/src/components/plan-overview/plan-math.ts; web/src/components/plan-overview/plan-math.test.ts; web/src/components/plan-overview/plan-totals.tsx; web/src/components/plan-overview/plan-overview.css; web/src/components/plan-overview/timeline-layout.ts; web/src/components/plan-overview/timeline-layout.test.ts; web/src/components/plan-overview/plan-timeline.tsx; web/src/components/plan-overview/sample-record.ts; web/src/components/plan-overview/plan-overview-dialog.test.tsx; web/src/components/plan-overview/plan-overview-css.test.ts; web/src/components/plan-overview/plan-stats-schema.test.ts; web/src/components/statistics/plan-detail.test.tsx | common.md | doc/plans/briefs/gate-pass-reuse/gate-stats/s2-overview.md |

        AFTER THE WAVE (main agent): cargo build --manifest-path loom/Cargo.toml; cargo fmt --manifest-path loom/Cargo.toml --all; cd web && bun run format; confirm web/src/api/fixtures/plan-stats-snapshot.json parses under S2's schema through loom check gate-stats --criterion <n> for the web test criterion; run loom map --impact record_ended --depth 6, loom map --impact gate_stats --depth 6 and loom map --impact gateTotals --depth 6 and confirm tick_host_jobs, finish_plan and PlanKpis appear; then one loom check beside the final review round: one loom-code-reviewer (opus) for the Rust, one that loads loom-frontend-design for the web files. Do NOT rebuild web/dist; integration-verify does.
        REVIEW FOCUS (paste into the reviewer prompts): history keeps only labels that parse as acceptance-<n> with a canonical index and writes them rebuilt from the index; a run over MAX_RUN_CRITERIA keeps its slowest and logs the drop, and a spool-cap failure is logged; a skipped timeline row with gate runs carries the gate title and screen-reader text; one history line per ended Check, Complete or VerdictComplete job that ran acceptance, and none for Freeze, a contracts-only or base check, a non-terminal record or any other kind; reading keeps one run per job id; gate_stats is fed from the history files of the work dir finish_plan builds from; a history failure never changes how a job is applied; the history path cannot leave verification/<stage>/ (stage id validated, symlinks refused); no command text, path or output in the history or the record; a record without gates parses on both sides and schema_version is 1; the Rust fixture and the JSON fixture agree; the sixth tile leaves no empty ruled cell at the three container widths; gate time is never added to or subtracted from execution time.
        INVARIANTS: an ended job produces at most one history line and a retried apply produces none; a job recorded twice counts once; the statistics record never carries command text; a StageStats without gates parses and a stage without runs serializes without the key; the history write runs before apply_record and its failure is only logged.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents report theirs; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests; each Rust test fn at most 50 lines, rustfmt- or oxfmt-clean):
        - loom/src/host_verify/history_contract_tests.rs, a child module of host_verify, calls the new module crate::host_verify::history: pub fn record_ended(work_dir: &Path, record: &JobRecord) -> Result<()>; pub fn read(work_dir: &Path, stage_id: &str) -> Result<Vec<GateRun>>; pub const HISTORY_FILE: &str = "history.jsonl"; pub struct GateRun { pub job_id: String, pub kind: JobKind, pub state: JobState, pub started_at: Option<DateTime<Utc>>, pub finished_at: Option<DateTime<Utc>>, pub criteria: Vec<GateCriterionRun> }; pub struct GateCriterionRun { pub label: String, pub passed: bool, pub duration_ms: Option<u64>, pub origin: Option<RunOrigin> }. Build a temporary work dir, a JobRecord literal and a saved result the way loom/src/host_verify/tests_store.rs does (store::save_current, store::save_result with a JobResult whose criteria are CriterionOutcome literals carrying duration_ms and origin). The history file is <work_dir>/verification/<stage_id>/history.jsonl. record_ended writes only for the kinds Check, Complete and VerdictComplete and skips record.contracts or record.at_base jobs and non-terminal states.
        - loom/src/plan_stats/gates_contract_tests.rs, a child module of plan_stats, calls crate::plan_stats::gates::gate_stats(runs: &[GateRun]) -> Option<GateStats> and parses StageStats JSON with serde_json. GateStats { runs: u32, failed: u32, wall_secs: i64, criteria_run: u32, criteria_cached: u32, criteria_kept: u32, slowest: Vec<GateCriterion> } and GateCriterion { label: String, secs: i64, runs: u32 } are in crate::plan_stats (record.rs, re-exported as the other record types are); StageStats gains gates: Option<GateStats>. The key table in common.md defines every number. The file also calls crate::plan_stats::build::build(work_dir: &Path) -> Result<PlanStatsRecord> (loom/src/plan_stats/build.rs) on a work dir made with super::tests_fixture::work_dir(root, plan_table, stages) and the stage builders beside it (loom/src/plan_stats/tests_fixture.rs), after crate::host_verify::history::record_ended wrote a run for one of the stages.
        - web/src/components/plan-overview/gate-time.contract.test.tsx renders PlanKpis (web/src/components/plan-overview/plan-totals.tsx) with records built by spreading sampleRecordJson (web/src/components/plan-overview/sample-record.ts) through planStatsSchema.parse, the way plan-overview-dialog.test.tsx renders the dialog, and calls planStatsSchema (web/src/api/schema.ts) directly. The Totals group is role group with accessible name Totals. The file also calls stageGateText(stage: PlanStageStats): string | null exported from web/src/components/plan-overview/plan-math.ts and renders the plan overview dialog the way plan-overview-dialog.test.tsx does.
        The contracts are red at freeze: no history module, no gates field on either side, no Gate time tile.
      dependencies: ["gate-reuse"]
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_stats::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_overview"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_stats_fixture"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::host_jobs"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib wire_plan_stats"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && bun run typecheck"
          timeout_secs: 900
        - "cd web && bun run lint"
        - "cd web && bun run format:check"
        - command: "cd web && bun run test src/components/plan-overview src/components/statistics src/api/plan-stats-fixture.test.ts src/api/schema.test.ts src/routes/shell-overview.test.tsx src/api/working-schema.test.ts"
          timeout_secs: 1200
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cd web && d=$(mktemp -d \"${TMPDIR:-/tmp}/gate-stats-dist.XXXXXX\") && node_modules/.bin/vite build --outDir \"$d\" --emptyOutDir --logLevel error && LOOM_BUNDLE_CHECK_DIST=\"$d\" node scripts/bundle-check.mjs"
          timeout_secs: 900
      files:
        - "loom/src/host_verify/**"
        - "loom/src/orchestrator/core/host_jobs.rs"
        - "loom/src/plan_stats/**"
        - "loom/src/commands/status/web/model_tests_plan_stats.rs"
        - "loom/src/daemon/wire_plan_stats_tests.rs"
        - "loom/src/commands/status/ui/tui/plan_overview.rs"
        - "loom/src/commands/status/ui/tui/plan_overview_tests.rs"
        - "loom/src/orchestrator/core/host_jobs_tests.rs"
        - "loom/src/commands/status/ui/tui/plan_overview_format.rs"
        - "web/src/api/schema.ts"
        - "web/src/api/schema-gates.ts"
        - "web/src/api/fixtures/plan-stats-snapshot.json"
        - "web/src/components/plan-overview/**"
        - "web/src/components/statistics/plan-detail.test.tsx"
      working_dir: "."
      artifacts:
        - "loom/src/host_verify/history.rs"
        - "loom/src/plan_stats/gates.rs"
        - "loom/src/host_verify/tests_history.rs"
        - "loom/src/plan_stats/tests_gates.rs"
      before_stage:
        - command: "test ! -e loom/src/host_verify/history.rs"
          description: "the run history does not exist before the stage"
      after_stage:
        - command: "rg -qF 'gates' web/src/api/schema.ts && rg -qF 'Gate time' web/src/components/plan-overview/plan-totals.tsx && rg -qF 'record_ended' loom/src/orchestrator/core/host_jobs.rs"
          description: "the web schema and totals tile carry gate time and the daemon records ended jobs after the stage"
      reachable:
        - symbol: record_ended
          from: tick_host_jobs
          description: "the daemon records a host job when it observes its end"
        - symbol: gate_stats
          from: finish_plan
          description: "a finished plan's record is built with gate statistics"
        - symbol: gateTotals
          from: PlanKpis
          description: "the totals box computes the plan's gate time"
      contracts:
        - id: history-one-line-per-gate-job
          file: loom/src/host_verify/history_contract_tests.rs
          scenario: "in a temporary work dir, a Complete job record for stage 'alpha' in state Failed with started_at and finished_at 90 s apart and a saved result holding acceptance-0 (passed, duration_ms 4000, origin Ran), acceptance-1 (failed, duration_ms 80000, origin Ran) and a 'test-integrity' outcome; record_ended is called once for it, a second time for the same Complete job, once for a Freeze job of the same stage, and once for a Check job of the stage whose contracts flag is true: read(work_dir, 'alpha') returns exactly one GateRun with the job id, kind Complete, state Failed, both timestamps and exactly the two acceptance criteria with their passed, duration_ms and origin values"
          rejects: "a record_ended that writes Freeze jobs, keeps non-acceptance outcomes, drops the duration and origin of an outcome, writes a contracts-only check as a gate run, or counts a job recorded twice as two runs"
        - id: history-refuses-symlink-and-bad-stage
          file: loom/src/host_verify/history_contract_tests.rs
          scenario: "verification/alpha/history.jsonl is created as a symlink to a file in a second temporary directory, then record_ended is called for a Check job of stage 'alpha': it returns an error and the link target stays empty; record_ended for a job record whose stage_id is '../escape' returns an error and creates nothing outside <work_dir>/verification"
          rejects: "a record_ended that follows a symlink out of the state directory or joins an unvalidated stage id into the path"
        - id: gate-stats-sums-runs-and-origins
          file: loom/src/plan_stats/gates_contract_tests.rs
          scenario: "gate_stats over three runs: a Check in state Passed lasting 200 s with acceptance-0 (ran, 100000 ms) and acceptance-3 (ran, 90600 ms); a Complete in state Failed lasting 300 s with acceptance-0 (cached, 5000 ms) and acceptance-3 (ran, 250600 ms, failed); a Complete in state Passed lasting 100 s with acceptance-0 (kept, no duration) and acceptance-3 (ran, 70600 ms): runs 3, failed 1, wall_secs 600, criteria_run 4, criteria_cached 1, criteria_kept 1, slowest [acceptance-3 411 s over 3 runs, acceptance-0 100 s over 1 run]; an empty slice gives None; a run with a missing started_at adds a run and zero seconds"
          rejects: "a gate_stats that counts cached or kept outcomes as run, adds their durations, rounds each duration to seconds before summing, or returns Some for a stage with no runs"
        - id: record-without-gates-still-parses
          file: loom/src/plan_stats/gates_contract_tests.rs
          scenario: "a StageStats JSON object with the eleven keys written today (id, name, stage_type, status, started_at, completed_at, execution_secs, model, effort, phases, tokens) and no gates key deserializes with gates None and serializes back without a gates key; the same object with a gates object holding an unknown key fails to deserialize"
          rejects: "a required gates field that makes every statistics record already on disk unreadable, or a None written as gates: null that changes the pinned fixture of every stage"
        - id: gate-tile-shows-plan-total
          file: web/src/components/plan-overview/gate-time.contract.test.tsx
          scenario: "PlanKpis rendered with a record whose first stage has gates {runs 3, failed 1, wall_secs 600, ...} and whose last stage has gates {runs 1, failed 0, wall_secs 300, criteria counts 0, slowest []}: the Totals group shows a tile labelled 'Gate time' with value '15m' and sub text '4 runs, 1 failed', and the 'Stage execution' tile still shows the record's execution time; rendered with a record where no stage has gates, the 'Gate time' tile is present with sub text 'no gate runs recorded'"
          rejects: "a tile that shows one stage's gate time, derives the figure from execution_secs, or disappears when no stage has gates so the totals grid changes shape"
        - id: gates-schema-is-strict-and-optional
          file: web/src/components/plan-overview/gate-time.contract.test.tsx
          scenario: "planStatsSchema.safeParse succeeds for sampleRecordJson with every gates key removed and for a copy whose first stage has the pinned gates object; it fails for a copy whose gates object has an extra key 'command', and for one whose wall_secs is -1"
          rejects: "a schema that requires gates (rejecting every stored record), or a loose gates object that lets command text through"
        - id: gate-stats-built-from-history-file
          file: loom/src/plan_stats/gates_contract_tests.rs
          scenario: "in a temporary work dir with two finished fixture stages, record_ended writes one ended Complete job with a saved result for the first stage; build(work_dir) returns a record whose first stage has gates with runs 1 and whose second stage serializes without a gates key"
          rejects: "a build that calls gate_stats with an empty slice or reads a directory the daemon does not write, so every record ships without gates"
        - id: timeline-row-carries-gate-text
          file: web/src/components/plan-overview/gate-time.contract.test.tsx
          scenario: "stageGateText for a stage with gates {runs 3, failed 1, wall_secs 600, criteria_run 14, criteria_cached 5, criteria_kept 4, slowest [{label 'acceptance-3', secs 410, runs 2}]} returns 'Gate 10m in 3 runs, 1 failed; slowest acceptance-3 6m'; with failed 0 it returns 'Gate 10m in 3 runs; slowest acceptance-3 6m'; with an empty slowest list and failed 1 it returns 'Gate 10m in 3 runs, 1 failed'; for a stage without gates it returns null; the plan overview dialog rendered with a record whose first stage carries that object contains an SVG title element with the first sentence, and rendered with a record whose skipped stage carries it, that row also contains an SVG title element with the first sentence"
          rejects: "a tooltip that leaves out the slowest criterion, or text that is computed and never rendered in the timeline, including on a skipped row"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Rebuilds the web bundle, runs the full Rust and web suites, reviews the whole change, and checks with the built binary that a repeated completion keeps passes, a finished plan shows gate time, and the dry run warns on a broad test command."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-frontend-design"]
      implementers: ["claude"]
      description: |
        Final verification of the plan (doc/plans/IN_PROGRESS-PLAN-gate-pass-reuse.md). Verify FUNCTIONAL INTEGRATION, not only tests passing. NEVER Claude Code auto-memory.
        Use parallel subagents and skills to maximize performance.
        CONTEXT: read the plan's Overview, Non-goals and Decisions, doc/plans/briefs/gate-pass-reuse/gate-stats/common.md, loom memory show --all, doc/loom/knowledge/INDEX.md and only the verification and statistics sections it points to.
        LOGIC PROBE: before loom check and the reviewers, one loom-logic-prober over loom/src/host_verify/kept.rs, loom/src/host_verify/store/kept.rs, loom/src/host_verify/child_complete.rs, loom/src/verify/criteria/runner*.rs, loom/src/host_verify/history.rs and loom/src/plan_stats/gates.rs with the INVARIANTS lines of both implementation stages; its Probe Report goes into exactly one first-round reviewer brief, the reviewer covering those files.
        FIRST: cd web && bun run build, so web/dist matches the merged sources; rebuild again (cd web && bun run build) after every later change under web/ that is not a test or markdown file: loom/tests/web_bundle_fresh.rs fails the full suite when web/dist/.source-hash does not match the web inputs, and an untracked, non-ignored file left under web/ changes that hash; then run loom check integration-verify once. Zero tolerance; nothing is pre-existing.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting.
        CODE REVIEW: spawn parallel loom-code-reviewer subagents (opus): correctness and concurrency of kept passes (binding, eligibility, store lock, the confirmation phase that runs kept criteria before a completion can pass, the job result listing every criterion), security (the history path, symlinks, no command text in records), test coverage, and UI (loads loom-frontend-design: the totals box at three widths, tooltip and screen-reader text). Fix every finding with an engineer agent of the tier that wrote the piece (sonnet or haiku first; one tier up only after a failed fix; opus for a bug of unknown cause); every finding is fixed or disputed, never deferred. Weigh every pending reviewer suggestion; resolve each implemented one with loom memory resolve <id> --outcome implemented --reason <what changed>.
        FUNCTIONAL (after cd web && bun run build, then cargo build --manifest-path loom/Cargo.toml, in that order because the binary embeds web/dist; bin is the debug loom under the target directory cargo metadata reports): (1) run cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_kept -- --nocapture and confirm the failed-then-repeated completion test ran (no skip line) and passed; then in loom/tests/host_verification_e2e.rs name the test that drives completions through the daemon, or add one beside the existing completion tests with criteria [true, test -f a, test -f b]: the first loom stage complete fails; with a committed the second fails, its stdout lists acceptance-0 with (kept) and its exit status is non-zero; with b committed the third exits 0 and the job result holds no outcome with origin kept; run cargo test --manifest-path loom/Cargo.toml --test host_verification_e2e -- --nocapture and say whether it ran or skipped (its skip guard returns early where loom's confinement cannot start; a skipped test is not a pass). (2) In a scratch directory under $LOOM_SCRATCH_DIR run git init, create a cargo library crate with 200 generated #[test] functions, a_0 to a_99 and b_0 to b_99, and write a version 2 plan with sandbox.command_confinement: inherit and no provision whose standard stage has the criteria cargo test --lib a_ (filtered, so the static unfiltered-command lint stays silent) and test -e missing.txt (red at base, so no already-passing warning hides the result) and whose integration-verify stage runs cargo test; commit everything; confirm "$bin" plan verify --strict passes without --dry-run; then run "$bin" plan verify --strict --dry-run --json (check "$bin" plan verify --help for the exact flag spelling) and confirm a warning contains "ran 100 of the 200 tests of the whole suite" and names the stage; rename a_99 to b_100, commit, rerun, and confirm no warning contains "of the 200 tests of the whole suite" (99 of 200; judge by the warning text, never the exit code, since other warnings may remain). Where the session's sandbox refuses the dry run, say so; the breadth-reaches-report contract covers the path. (3) The overview dialog renders in the status dashboard shell (web/src/routes/shell.tsx shows PlanOverviewDialog when plan statistics exist), never in the planner server scripts/plan-screens.sh starts. Build a scratch work dir whose finished plan record carries gates produced from host-job history (run the build of loom/src/plan_stats/build.rs over history.jsonl lines record_ended wrote, as the gate-stats-built-from-history-file contract does, with one stage skipped after recorded gate runs), serve it with "$bin" status --web the way scripts/smoke-web-dashboard.sh launches the dashboard, and look at the six-tile totals box and the timeline tooltips (the skipped row included) at the loom-frontend-design widths in one light and one dark theme; the plan sets allow_local_binding false, so where the dashboard cannot bind or no browser can start here, say so and rely on the jsdom contracts. Say which of the three could not run and why.
        Record discoveries to loom memory for knowledge-distill, including every knowledge file contradicted by the tree: loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>".
      dependencies: ["gate-stats"]
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cd web && bun run typecheck"
          timeout_secs: 900
        - "cd web && bun run lint"
        - "cd web && bun run format:check"
        - command: "cd web && bun run test"
          timeout_secs: 2400
        - command: "cd web && d=$(mktemp -d \"${TMPDIR:-/tmp}/planner-dist.XXXXXX\") && node_modules/.bin/vite build --outDir \"$d\" --emptyOutDir --logLevel error && LOOM_BUNDLE_CHECK_DIST=\"$d\" node scripts/bundle-check.mjs && diff -r -x .source-hash \"$d\" dist"
          timeout_secs: 900
        - "git ls-files '*.md' | rg -v '^doc/plans/' | rg -v '^loom/tests/fixtures/' | xargs bun web/node_modules/.bin/markdownlint-cli2"
      files:
        - "web/dist/**"
        - "loom/**"
        - "web/src/**"
        - "skills/loom-plan-writer/**"
      working_dir: "."

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Records how completion keeps passes, where gate time is recorded and shown, and how the dry run measures breadth, in the verification and statistics knowledge."
      stage_type: knowledge-distill
      implementers: ["claude"]
      description: |
        Curate all stage memories into permanent knowledge; update user docs. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; memories are compact summaries; lean on them and keep code spot-reads narrow.
        START with loom memory pending --group; read the plan's Overview and Decisions and the knowledge sections they touch: architecture/verification-v2-gates.md (completion order, the pass cache), patterns/stage-lifecycle-and-verification.md (the dry run), concerns/stage-throughput-followups.md (close the items this plan settles; record that keeping passes proved only by loom check stays open, to be judged from the gate statistics), mistakes/completion-runtime.md only if a memory records a mistake, and the plan statistics topic INDEX.md points to. Rewrite each to the merged behaviour with replace-section: a Complete job keeps the passes of the stage's previous completion run under the D2 binding while a rerun criterion still fails, and runs them on its own tree before it can pass (D11); history.jsonl and StageStats.gates; the breadth warning and its thresholds. Current truth only outside the mistakes files.
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; confirm no heading got duplicated.
        Then curate mistakes (prevention rules), patterns, decisions and conventions via loom knowledge update. TIER ROUTING: about 40 lines or fewer inline in the tier-1 file; larger via loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary plus link.
        Update README.md where it describes loom stage complete, loom check --no-cache, loom plan verify --dry-run and the plan overview, relevant sections only; if nothing there changed, record why in memory.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      dependencies: ["integration-verify"]
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
        - "git ls-files '*.md' | rg -v '^doc/plans/' | rg -v '^loom/tests/fixtures/' | xargs bun web/node_modules/.bin/markdownlint-cli2"
      files: ["doc/loom/knowledge/**", "README.md", "CONTRIBUTING.md"]
      working_dir: "."
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-08: Claude fable, Codex gpt-6.2-astra; 1 round, review addressed
