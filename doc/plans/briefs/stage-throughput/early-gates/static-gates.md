# Brief: static-gates (D4)

Read `doc/plans/briefs/stage-throughput/common.md` first. Working directory of the stage is `loom`; every path
below is relative to it. Agent type: `loom-software-engineer`.

DEVIATION 1: D4 says `--static` is "exempt from both refusals of `verify_timing.rs`". It is exempt because it never
reaches the relay: it runs locally in the operator shell and in a session, with no host job. No `HostJobRequest`,
`JobRecord` or `WaitSite` field is added (each is built by literal in about 50 test sites).

DEVIATION 2: in a session `--static` reads the worktree directly. It cannot run criteria and does not need to.

Pinned cross-worker signature (worker `scoped-rounds` adds it to `src/verify/review/store.rs`; you only call it):

```rust
/// True when a recorded round of `stage_id` is well-formed and has no `scope`.
pub fn has_unscoped_round(work_dir: &Path, stage_id: &str) -> Result<bool>
```

## Goal

- `loom check <stage-id> --static` runs only the gates that read the tree, prints one line per gate, notes deferred
  wiring entries and the review gate's state, runs no criterion command, stores no pass, and exits non-zero when a
  gate has a gap.
- `loom stage complete` (operator shell and the daemon's completion job) runs the same gates before acceptance. A
  gap fails the run at once with every gap listed and the line `acceptance not run: fix the static gaps first`.
- `verify_timing::round_recorded` counts only an unscoped round.

## Files owned (only these)

| File | Change |
| --- | --- |
| `src/verify/completion/static_gates.rs` | new: `run_static`, `StaticOutcome`, `STATIC_GAPS_LINE`, `ensure_clean` |
| `src/verify/completion/static_gates_tests.rs` | new: unit tests for the frozen-file gate |
| `src/verify/completion/mod.rs` | `pub(crate) mod static_gates;` (one line) |
| `src/verify/goal_backward/static_gaps.rs` | new: `static_goal_gaps`, `StaticGoal` |
| `src/verify/goal_backward/mod.rs` | `pub(crate) mod static_gaps;` (one line) |
| `src/verify/goal_backward/plan.rs` | `LoadedGoal::static_gaps` |
| `src/commands/verify_static.rs` | new: `report`, `run`, `StaticReport` (`report` and `StaticReport` with its fields are `pub(crate)`) |
| `src/commands/verify_static_tests.rs` | new: the non-contract selection tests, declared in `verify_static.rs` with `#[cfg(test)] #[path = "verify_static_tests.rs"] mod tests;` |
| `src/commands/verify_selection.rs` | `static_only` flag, `CheckSelection::Static`, refusals |
| `src/commands/verify.rs` | `mod static_check;`, `execute` arm, and the re-export `pub(crate) use static_check::{report as static_report, StaticReport};` the frozen contract imports |
| `src/commands/verify_relay.rs` | `run` returns `Ok(())` for `Static` |
| `src/commands/verify_timing.rs` | `round_recorded` uses `has_unscoped_round` (whole file is yours) |
| `src/host_verify/child_complete.rs` | static phase before acceptance |
| `src/host_verify/tests_child_complete_static_clean.rs` | new: the non-contract test that a clean static phase lets acceptance run |
| `src/host_verify/mod.rs` | `#[cfg(test)] mod tests_child_complete_static_clean;` (the contract session adds the plain `mod tests_child_complete_static;` line) |
| `src/host_verify/tests_child_base.rs` | add `static_only: false` to its one `CheckArgs { .. }` literal (L264) |
| `src/commands/stage/complete_pipeline.rs` | static phase before `verify_acceptance` |
| `maintainability-baseline.txt` | lower a row only for a function of yours that shrank; never raise a row |

Frozen, read-only (written by the contract session; `doc/plans/briefs/stage-throughput/early-gates/contracts.md` items 5 and 6 list what
they assert): `src/commands/verify_static_contract_tests.rs` (declared in `src/commands/mod.rs`) and
`src/host_verify/tests_child_complete_static.rs`. The first reaches `report` through the re-export above, so keep that line and keep
`report`, `StaticReport` and its two fields `pub(crate)`.

Read-only: `src/verify/completion/complete_verification_v2.rs`, `src/verify/goal_backward/{wiring,wiring_v2,reachable,gap_labels}.rs`,
`src/verify/contracts/{drift,store,completion}.rs`, `src/verify/integrity/gate.rs`, `src/verify/review/gate.rs`,
`src/host_verify/{child,child_progress,tests_complete_support}.rs`, `src/commands/verify_contract_tests.rs` (frozen
pattern), `src/commands/verify_timing_tests.rs` (worker `scoped-rounds` owns it).

## Changes

### 1. `src/verify/goal_backward/static_gaps.rs` (new, parent-private helpers are visible to a child module)

```rust
pub(crate) struct StaticGoal {
    pub gaps: Vec<VerificationGap>,
    /// One line per wiring entry whose source file does not exist yet.
    pub deferred: Vec<String>,
}

pub(crate) fn static_goal_gaps(
    stage_def: &StageDefinition,
    working_dir: &Path,
    plan_version: u32,
) -> Result<StaticGoal>
```

For each `(index, check)` of `stage_def.wiring`: when `source_absent(check, working_dir)` push
`format!("[wiring {index}] {} (source `{}` does not exist yet)", check.description, check.source)` to `deferred`;
otherwise `verify_wiring(std::slice::from_ref(check), working_dir, plan_version)?` and
`gaps.extend(super::indexed_gaps(CriterionField::Wiring, index, found))`. Then
`gaps.extend(super::reachable_gaps(stage_def, working_dir, plan_version)?)` (it returns empty unless
`plan_version == 2` with `reachable` entries). Pattern to follow: `wiring_gaps` in `goal_backward/mod.rs` (one
entry at a time so each gap starts `[wiring <n>]`). Property NOT to copy: `wiring_gaps` also runs
`wiring_tests`, which execute commands; this module never calls `verify_wiring_tests`, `verify_artifacts`,
`run_dead_code_check`, `verify_regression_test` or `verify_truth_checks`.

`source_absent`: a `source` containing `*`, `?` or `[` is absent when
`glob::glob(&format!("{}/{}", glob::Pattern::escape(&working_dir.to_string_lossy()), source))` yields no path whose
`is_file()` is true; any other source is absent when `!working_dir.join(source).exists()`. A bad glob is not absent
(let `verify_wiring` report it).

`src/verify/goal_backward/plan.rs`: add to `impl LoadedGoal`

```rust
pub(crate) fn static_gaps(&self, verification_dir: &Path, plan_version: u32) -> Result<StaticGoal>
```

calling `static_goal_gaps(&self.definition, verification_dir, plan_version)`. `verification_dir` is
`checks.acceptance_dir.unwrap_or(Path::new("."))`, as `run_goal_checks` passes it.

### 2. `src/verify/completion/static_gates.rs` (new)

```rust
/// The line a completion that stopped on static gaps ends with.
pub(crate) const STATIC_GAPS_LINE: &str = "acceptance not run: fix the static gaps first";

pub(crate) struct StaticOutcome {
    /// Gates that reported a gap.
    pub failed: usize,
    /// Deferred wiring entries and the review gate's state, one line each.
    pub notes: Vec<String>,
}

pub(crate) fn run_static(checks: &VerificationChecks<'_>, sink: &mut CheckSink<'_>) -> Result<StaticOutcome>

/// `Ok` when no gate failed, else an error whose message is `STATIC_GAPS_LINE`.
pub(crate) fn ensure_clean(outcome: &StaticOutcome) -> Result<()>
```

`run_static` follows `run_checks` (`completion/mod.rs` L88-130): resolve `repo_root` with
`WorkDir::new(checks.work_dir)?.main_project_root()` and `base_branch` with
`resolve_target_branch_from_config`, require `checks.worktree_root` (bail `"Stage '<id>': no worktree to read the
static gates from"`), then hand each gate's `(label, Result<()>)` to `sink`, counting an `Err` into `failed`
before passing it on. A sink `Err` stops the run, as in `run_checks`. Gates, in this order, with these labels:

1. `"knowledge"`: `knowledge::check(root, &base_branch)`.
2. `"goal-backward"`: `plan::load_optional(checks.stage_id, checks.work_dir, checks.expected_policy)?`; for a
   `LoadedGoal` with `has_checks()` call `static_gaps(...)`, push each `deferred` line to `notes`, and on gaps return
   `Err(CompletionFailure::GoalBackwardFailed { stage_id, gaps: gap_list(&gaps) }.into())` (`gap_list` is a private
   fn of the parent module and visible here). Emit each gap with `(checks.emit)(OutputStream::Stderr, ...)`
   exactly as `run_goal_checks` does (`✗ {gap_type:?}: {description}` then `    → {suggestion}`). The message shape
   matters: `goal_gap_ids` reads `[wiring n]` labels from it, so the daemon's completion records `wiring-n`
   outcomes. No `loom stage dispute-criteria` route exists for a gap that is not in that shape.
3. `"unwired"`: `run_unwired_check(checks, root, &base_branch)` and 4. `"duplicates"`: `run_duplicate_check(...)`,
   both private fns of the parent module, reused unchanged.
5. `"frozen-files"`: for a `Standard` stage with a non-empty `contracts` list and `store::load_freeze(work_dir,
   &stage.id)?` returning `Some(record)`, `drift_lines(&record, acceptance_dir, root)?`; a non-empty result is
   `bail!("{}", lines.join("; "))`. Put this in `fn frozen_files_gate(stage, work_dir, acceptance_dir, root) ->
   Result<()>` so a unit test calls it without a `VerificationChecks`. It runs no contract (do not call
   `contracts::completion::check` or `run`).
6. `"test-integrity"`: only when `!checks.daemon_gates` and `gate::covers(stage)`: `integrity::check(stage,
   work_dir, root, &base_branch)`. With `daemon_gates` the daemon runs it itself at apply, as `run_v2` documents.

After the gates, when `!checks.daemon_gates && gate::covers(stage)`, push a note: `gate::check_at_completion(...)`
`Ok` gives `review gate (information): satisfied for the current tree`, `Err(e)` gives
`review gate (information): not satisfied: <first line of e>`. It never counts as a failure.

Not run: `artifacts`, `wiring_tests`, `dead_code`, regression tests, truths, after-stage checks, impact tests,
contracts, `reachable` of integration-verify, the review gate as a failure. They stay in `run_checks`, unchanged.
`static_gates.rs` stays under 400 lines; split a helper file if it does not.

### 3. `loom check --static`

`src/commands/verify_selection.rs`:

- `CheckArgs`: add `#[arg(long = "static")] pub static_only: bool` with the help text "Run only the gates that read
  the tree (wiring, reachable, knowledge, unwired files, duplicate symbols, frozen-file hashes, test integrity) and
  no acceptance criterion; report the review gate's state; exit non-zero on any gap. Not refused by the timing rules."
- `CheckSelection`: add variant `Static`.
- `check_selection`: first branch `if args.static_only { ... }`: refuse with
  `bail!("--static runs the tree-reading gates alone: drop --criterion, --contracts, --replacement and --at-base")`
  when any of those is set; otherwise return `Ok(CheckSelection::Static)`. `--no-cache` and `--force` are
  accepted and ignored. Pattern to follow: the `at_base` branch right above. Property NOT to copy: that branch needs
  a session; this one runs everywhere.

`src/commands/verify_relay.rs` `run`: first statement `if matches!(selection, CheckSelection::Static) { return Ok(()); }`
with a comment "a static check reads the worktree and needs no host job", so a session falls through to the local run.

`src/commands/verify.rs`: add `#[path = "verify_static.rs"] mod static_check;` beside the other three, and in
`execute`'s `match selection` add `CheckSelection::Static => return static_check::run(&stage, &execution_paths, &work_dir),`.

`src/commands/verify_static.rs` (new):

```rust
pub(crate) struct StaticReport { pub lines: Vec<String>, pub failed: usize }

/// Run the static gates for `stage` over `paths` and render the result; nothing is printed here.
pub(crate) fn report(stage: &Stage, paths: &StageExecutionPaths, work_dir: &Path) -> Result<StaticReport>

/// `report`, printed, then an error naming the number of gates with gaps.
pub(super) fn run(stage: &Stage, paths: &StageExecutionPaths, work_dir: &Path) -> Result<()>
```

`report` builds a `VerificationChecks { daemon_gates: false, fail_closed: false, cache: None, expected_policy: None,
emit: print_event-like fn, .. }` (copy the struct literal from `complete_pipeline.rs` `run_verification_phase`), calls
`run_static` with a sink that pushes `"  ✓ <label>"` or `"  ✗ <label>: <error:#>"` to `lines` and returns `Ok(())`,
then appends each `notes` line as `"  - <note>"`. `run` prints `Static gates for '<id>':` then the lines and, when
`failed > 0`, `bail!("{failed} static gate(s) found gaps; fix them before `loom stage complete`")`. A passing run
ends with `Static gates passed. No certified pass is recorded: run `loom check <id>` for the full gate.`

### 4. Completion runs the same gates first

`src/host_verify/child_complete.rs`: extract the `VerificationChecks { .. }` literal of `run_completion_checks`
into `fn completion_checks<'a>(stage, tree, work_dir, cache, policy: Option<&'a str>) -> VerificationChecks<'a>` and
use it from both callers. In `verify`, after `learned.policy = Some(snapshot.policy.clone());` and before
`run_acceptance`, add for `!tree.knowledge`:

```rust
run_static_phase(&stage, &tree, work_dir, explicit_policy(record.cache), progress)?;
```

`run_static_phase` calls `run_static(&checks, &mut |label, checked| { progress.record(check_outcome(label, &checked),
None); record_goal_gaps(progress, label, &checked); Ok(()) })?`, then `progress.take_failure()?`, then
`ensure_clean(&outcome)`. The error propagates through `finish`, so the job result's `error` is exactly
`acceptance not run: fix the static gaps first` and each gap is a failed criterion outcome (`goal-backward`,
`wiring-0`, `unwired`, ...). Print the outcome's `notes` with `log_event(OutputStream::Stdout, ..)`.

`src/commands/stage/complete_pipeline.rs` `complete_normal_stage`: after the snapshot and before `verify_acceptance`,
when `!no_verify`, call a new `fn run_static_phase(stage: &Stage, paths: &StageExecutionPaths, cache: Option<CachePolicy>,
work_dir: &Path) -> Result<()>` defined in the same file. It builds the `VerificationChecks` literal with
`daemon_gates: false, fail_closed: false, emit: print_event`, runs `run_static` with a sink that eprintlns
`✗ <label>: <error:#>` for a failure, calls `print_acceptance_failure_guidance(stage_id)` for a failed
`goal-backward`, and returns `Ok(())`; then prints the `notes` and `ensure_clean(&outcome)`. Keep the file under
400 lines (246 now).

### 5. `verify_timing.rs`, last step

`round_recorded` becomes `store::has_unscoped_round(work_dir, stage_id).unwrap_or(false)`. This compiles only after
worker `scoped-rounds` has added the helper. Do this edit last. If `cargo build` then fails solely on the missing
symbol `has_unscoped_round`, finish everything else, record `loom memory note "blocked: has_unscoped_round absent"`,
and report; do not add the helper yourself. The refusal text for a recorded round is unchanged. A malformed or
scoped round no longer counts: that is intended.

## Tests

- `static_gaps.rs` inline: `a_wiring_entry_with_a_missing_source_is_deferred_not_a_gap` (tempdir with no
  `src/x.rs`, one entry on it; `gaps` empty, `deferred.len() == 1`), `a_found_pattern_is_no_gap`,
  `a_missing_pattern_in_an_existing_file_is_a_wiring_zero_gap` (assert the description starts `[wiring 0] `),
  `a_glob_source_matching_nothing_is_deferred`. Fails an implementation that reports a missing source as a gap.
- `static_gates_tests.rs` (declare with `#[cfg(test)] #[path = "static_gates_tests.rs"] mod tests;` in
  `static_gates.rs`): `frozen_files_gate` with a freeze record holding one file (build it as
  `src/verify/contracts/drift_contract_tests.rs` does; `write_freeze` and `FreezeRecord` are in
  `verify::contracts::store`), `a_changed_frozen_file_is_a_gap`, `a_missing_frozen_file_is_a_gap`,
  `an_untouched_frozen_file_passes`, `ensure_clean_names_the_static_line` (assert the message equals
  `STATIC_GAPS_LINE`).
- Contracts (frozen, `contracts.md` items 5 and 6): `commands::verify_static_contract_tests::the_static_check_reports_the_wiring_gap_and_runs_no_criterion`
  and `host_verify::tests_child_complete_static::static_gaps_stop_completion_before_acceptance`. Nothing of yours declares them.
- `verify_static_tests.rs`, `static_refuses_a_mix` (`--static --criterion 0`, `--static --contracts`, `--static --at-base` are
  `Err`; `--static` alone is `CheckSelection::Static`). Parse flags with a `clap::Parser` wrapper as
  `src/commands/verify_contract_tests.rs` does, importing `crate::commands::verify::{check_selection, CheckArgs, CheckSelection}`.
- `tests_child_complete_static_clean.rs`, `a_clean_static_phase_lets_acceptance_run`, `#[serial]`, with the
  `confinement_unavailable` guard copied from `tests_child_complete.rs`: `Fixture::new(StageType::Standard, 1)`; a plan and stage
  with acceptance `touch acceptance-ran` and one wiring entry that is found (`.gitignore`, pattern `loom`); `fx.record(JobKind::Complete,
  JobState::Running)`, `run_job(&fx.work_dir, STAGE, &record.id)`; assert `result.passed` and that the sentinel exists. It fails an
  implementation that always bails.

## Traps

- `run_static` must not call `run_checks`; the checks that follow acceptance stay exactly as they are.
- `CheckSelection` gains a variant: every `match` on it outside wildcards must be updated (`verify.rs`). `rg
  "CheckSelection::" src` lists them; `verify_relay.rs` and `verify_timing.rs` use wildcards or `matches!`.
- `fail_closed`: the daemon's completion passes `true` (detection that cannot run fails the run); the on-demand
  `--static` and the operator completion pass `false` and the reused gates warn.
- `child_complete.rs` is 211 lines and `complete_pipeline.rs` 246; neither may pass 400 or any function 50 lines.
- Do not change `HostJobRequest`, `JobRecord`, `WaitSite` or `SubmitRequest`.
- The relay guard (`src/hooks/guard/relay/relay_guard/kind.rs`) classifies every `loom check` as relaying until the
  `doctrine` stage's `help-exempt` worker makes it return `None` for a call that names `--static`. Do not touch that
  file; a `--static ... | head` call from a session is refused until that stage lands, and `| tail -N` is allowed
  already.

## Verify (module filters only, never the full suite)

```text
cargo test --lib verify::completion
cargo test --lib verify::goal_backward
cargo test --lib commands::verify
cargo test --lib commands::verify_static_contract_tests
cargo test --lib commands::stage::complete
cargo test --lib host_verify::tests_child_complete
cargo test --lib host_verify::tests_child_complete_static
cargo test --lib host_verify::tests_child_base
cargo test --test check_timing_contracts
cargo test --test completion_gates_contracts
cargo test --test daemon_completion_contracts
cargo test --test host_verification_contracts
cargo clippy --lib --tests -- -D warnings
cargo fmt --check
```
