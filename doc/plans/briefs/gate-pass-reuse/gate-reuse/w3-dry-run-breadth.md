# W3: the dry run measures how broad a standard stage's test run is

Tier: `loom-software-engineer` (sonnet). Starts, beside W2, after W1 has reported.

Line numbers are as of authoring; locate code by the symbol named beside them.

Compile fact: after the contract freeze, `loom/src/commands/plan/verify.rs` declares the breadth contract module and `loom/src/host_verify/mod.rs` declares `#[cfg(test)] mod kept_contract_tests;` (W2's module `crate::host_verify::kept`). The crate's lib test target (`cargo test --lib`, `cargo check --all-targets`) compiles only once both `dry_run_breadth.rs` and W2's `kept.rs` exist. Your first step is the pure module `dry_run_breadth.rs`; until W2's `kept.rs` exists, only `cargo check --lib` builds. Never create `kept.rs`. A compile error in a `CriterionOutcome` literal is W2's to fix: report it and do not fix it.

## Goal

`loom plan verify --dry-run` already runs every acceptance command of every stage once. It also
compares how many tests each standard stage's command executed with how many the
integration-verify stage's whole-suite command of the same runner executed, and warns when a
standard stage runs half the suite or more. The static lint
(`loom/src/plan/schema/validation_suite.rs`) recognises only an unfiltered command; it cannot see
that `cargo test --lib` or `vitest run src/a src/b src/c` is most of a suite, and no token rule can
across 23 runners. A count can. The static lint file stays read-only.

## Decisions already made

1. `TestRunnerAdapter::is_full_run` does not change (the integration-verify full-suite lint in
   `loom/src/plan/schema/validation/v2_lints/contracts.rs:224-258` depends on it).
2. The finding is a warning (it fails `--strict`). The bucket is `report.warnings.baseline`
   (`VerifyWarnings`, `loom/src/plan_check/report.rs:40-46`; see `run_stage` in
   `loom/src/commands/plan/verify/dry_run.rs`); no new bucket. `report.rs` and the human printer are not yours.
3. Thresholds are constants: `BROAD_SHARE_PERCENT: u64 = 50`, `MIN_SUITE_TESTS: u64 = 200`.
4. A run is compared only with a suite of the same adapter name and the same directory. Runner,
   `full` and `dir` all come from ONE invocation: the single argv of the command, after
   package-script expansion, that the adapter recognises, with the directory that argv runs in
   (`located_invocations`, step 2). For adapters `cargo-test` and `cargo-nextest` a
   `--manifest-path <p>` in that argv adds the parent of `<p>`. Other spellings of one directory
   stay unequal: a missed warning, never a false one.
4a. Ambiguous commands are not observed (`observe` returns `None`): a command with two or more
   argvs the adapter recognises (`cd a && bun run test; cd b && bun run test`, or a package script
   that runs the runner twice), because one count cannot be split between them; and an argv that
   names a runner configuration file (`--config`, `--config=<f>`, `-c <f>` for a non-cargo adapter,
   `--config-file`), because two runs of one runner in one directory with different configurations
   select different suites.
5. No count, no finding: a command no adapter recognises, output without a count, a timeout or
   incomplete output (`executed` is `None` when `result.timed_out || !result.output_complete`), a
   missing integration-verify whole-suite run. For an `IntegrationVerify` run `executed` is also
   `None` unless `result.success` (a red or aborted whole-suite run undercounts the suite and would
   inflate every share); a failed Standard run keeps its count (an undercount there can only hide
   a warning). When several whole-suite integration-verify runs share adapter and directory, the
   largest is the suite (a suite split across commands is understated; accepted). The dry run stays silent.
6. Message text, one line:
   ``dry run: stage `<id>` acceptance #<n> ran <x> of the <y> tests of the whole suite (<adapter>); narrow it to the stage's own code, the whole suite runs in integration-verify``
   `<n>` is the one-based criterion number, matching the static lint's `#{n}`.

## Public surface (frozen contracts call exactly this)

New module `loom/src/commands/plan/verify/dry_run_breadth.rs`, declared in the `verify` module file
beside `dry_run_classify`:

```rust
pub(super) const BROAD_SHARE_PERCENT: u64 = 50;
pub(super) const MIN_SUITE_TESTS: u64 = 200;

/// One acceptance command the dry run executed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TestRun {
    pub stage_id: String,
    pub stage_type: StageType,
    /// Zero-based acceptance index.
    pub index: usize,
    /// Adapter name, `TestRunnerAdapter::name()`.
    pub adapter: &'static str,
    /// Directory the runner ran in: the directory of its argv after every `cd` (package scripts included), and for cargo the parent of `--manifest-path`.
    pub dir: PathBuf,
    /// Whether the adapter reads the command as a whole-suite run.
    pub full: bool,
    /// Tests executed, when the output carried a count.
    pub executed: Option<u64>,
}

/// One warning per standard-stage run that executed at least `BROAD_SHARE_PERCENT` of a
/// whole-suite integration-verify run of the same adapter and directory holding at least
/// `MIN_SUITE_TESTS` tests.
pub(super) fn broad_runs(runs: &[TestRun]) -> Vec<String>;
```

The frozen contract file is
`loom/src/commands/plan/verify/dry_run_breadth_contract_tests.rs`. Read it first; never edit it.

## Files you own

- `loom/src/commands/plan/verify/dry_run_breadth.rs` (new) and `dry_run_breadth_tests.rs` (new)
- `loom/src/commands/plan/verify/dry_run_describe.rs` (new)
- `loom/src/commands/plan/verify/dry_run.rs`
- `loom/src/commands/plan/verify.rs`, for `mod` lines only (the contract module's `mod` line is already there after the freeze)
- `skills/loom-plan-writer/references/verification-rules.md`
- `loom/src/testrun/recognize.rs`: the new `located_invocations`, `invocations` rewritten over it, and their unit tests only

Read-only: every other file under `loom/src/testrun/`, `loom/src/verify/criteria/**` (W2 edits there), all of `loom/src/plan/schema/**`
(including `loom/src/plan/schema/validation_suite.rs`).

## Steps

1. `broad_runs`: for each run with `stage_type == StageType::Standard` and `executed == Some(x)`,
   find the largest `executed` among runs with `stage_type == StageType::IntegrationVerify`,
   `full == true`, the same `adapter` and `dir`. With a suite of `y >= MIN_SUITE_TESTS` and
   `x * 100 >= y * BROAD_SHARE_PERCENT` (use `saturating_mul`), push the message of decision 6.
   Order: the order of `runs`. Integration-verify, knowledge and knowledge-distill runs are never reported.

2. Collect the runs. In `dry_run.rs`, `outcome_of` (about lines 253-270) is the one place that holds
   both the `DryCommand` and its `CriterionResult`. For a command whose `field == "acceptance"`,
   resolve the adapter and count there:

   ```rust
   let adapter = crate::testrun::registry::recognize(&command.command, &command.dir)?;
   let output = RunOutput { stdout: &result.stdout, stderr: &result.stderr, exit_code: result.exit_code };
   let executed = adapter.parse(&output).executed;
   ```

   (`loom/src/verify/criteria/zero_tests.rs` shows the same three lines.)

   - `full`: `classify` in `loom/src/plan/schema/validation_suite.rs` is private, returns a private
     struct, lives in a private module (`loom/src/plan/schema/mod.rs:9`) and hard-codes
     `Path::new(".")` as the directory, so it would read the wrong `package.json`: do not reuse
     it and do not edit that file. Take the one entry of
     `crate::testrun::recognize::located_invocations(&command.command, &command.dir)` whose argv
     `adapter.recognizes(argv)` (two or more such entries: not observed, decision 4a), so the argv
     and its directory come from the same entry; `full = adapter.is_full_run(argv)`, false when
     the argv carries `--no-run`, and for `adapter.language() == "rust"` also false when the
     options before `--` carry `--package`, `-p`, `-p=<x>` or `-p<x>`. Copy the two-line rule of `scopes_package`
     (`validation_suite.rs:57,68-71`; the lookup pattern is `runs_full_suite` in
     `loom/src/plan/schema/validation/v2_lints/contracts.rs:249-257`).
   - `executed`: `adapter.parse(&output).executed`, taken from the `CriterionResult` fields
     (`loom/src/verify/criteria/result.rs`) `timed_out`, `output_complete` and `success`: `None`
     when `result.timed_out || !result.output_complete`; for an `IntegrationVerify` run also `None`
     unless `result.success`. A failed Standard run keeps its count. The settle path (`settled`,
     `dry_run.rs`) calls `outcome_of` twice after a timeout: observe a command once, from its final result.
   - `dir`: the directory `located_invocations` returns with the recognised argv and, for adapters
     `cargo-test` and `cargo-nextest`, joined with the parent of a `--manifest-path <p>` in it.
     `located_invocations` is new in `loom/src/testrun/recognize.rs` (you own this one addition):
     `pub fn located_invocations(command: &str, cwd: &Path) -> Vec<(PathBuf, Vec<String>)>`, the
     same walk as `invocations` (`expand`, about lines 71-100) that also returns the `dir` each argv
     runs in, so a `cd` inside a package script counts too. `invocations` becomes
     `located_invocations(..).into_iter().map(|(_, argv)| argv).collect()`; its callers
     (`loom/src/verify/contracts/format_gate.rs`, `loom/src/plan/schema/validation/v2_lints/contracts.rs`)
     keep their behaviour and are not edited. `recognize.rs` is 361 lines; stay under 400. Every
     other file under `loom/src/testrun/` is read-only.

   Thread a `Vec<TestRun>` from `run_stage` up to `run_dry_run_with` (line 77) the way the report is
   threaded; `outcome_of` returns only a `DryOutcome` today, so either return a pair or pass
   `&mut Vec<TestRun>`. Compute `stage_type` once in `run_stage` with `detect_stage_type(definition)`
   and pass it down. The collection code is
   `pub(super) fn observe(command: &DryCommand, stage_type: StageType, result: &CriterionResult) -> Option<TestRun>`
   in `dry_run_breadth.rs`; import it with
   `use crate::commands::plan::verify::dry_run_breadth::{broad_runs, observe, TestRun};`.
   Keep every function at or under 50 lines (`run_dry_run_with` is 43 lines).
   File size: `dry_run.rs` is 393 lines against a 400-line limit, inline test `mod` lines included.
   Move `describe`, `failed_tests_text` and `covering_token` (`dry_run.rs`, about lines 313-382) to
   the new `loom/src/commands/plan/verify/dry_run_describe.rs`, declared in
   `loom/src/commands/plan/verify.rs` beside the other `mod dry_run_*` lines, and re-import them in
   `dry_run.rs` with `pub(super) use`. Do not move `record`, `severity`, `outcome_of` or `settled`:
   `dry_run_tests.rs` and `dry_run_real_tests.rs` reach them through `use super::*`.

3. At the end of `run_dry_run_with`, before `report.valid` is set, push every string of
   `broad_runs(&runs)` into the warnings bucket of decision 2. Import the function with the
   `use crate::commands::plan::verify::dry_run_breadth::{broad_runs, observe, TestRun};` line of step 2, never through `super::`:
   the source graph binds a call only through a `use` of a `crate::` path or a fully qualified
   `crate::` call, and the stage has a reachability check from `run_dry_run_with` to `broad_runs`.

4. Tests in `dry_run_breadth_tests.rs`, declared in `dry_run_breadth.rs` as
   `#[cfg(test)] #[path = "dry_run_breadth_tests.rs"] mod tests;`: threshold edges (49%, 50%), suite
   of 199 and 200, different directory, different adapter, `executed: None`, two integration-verify
   suites (largest wins), a knowledge stage never reported, a timed-out run has no count, an
   incomplete output has no count, a failed integration-verify run is not a suite while a failed
   standard run keeps its count, the `cd` fold and the `--manifest-path` fold (unit-test the
   helper: `cd web && bun run test src/a` under working_dir `.` equals `bun run test` under
   working_dir `web` at the `TestRun` level), a `-p` scoped cargo command is not `full`; with
   `crate::test_git::TestRepo` holding two real package directories `a` and `b`, each with a
   `package.json` whose `scripts.test` is `vitest run`: `cd a && bun run test` and
   `cd b && bun run test` from working_dir `.` give different `dir`s, `cd a && bun run test` and
   `bun run test` from working_dir `a` give the same `dir`, a package script whose `test` is
   `cd sub && vitest run` gives `dir` `a/sub`, `cd a && bun run test && cd ../b && bun run test`
   is not observed (ambiguous), and `vitest run --config other.ts` is not observed; a
   `located_invocations` unit test in `recognize.rs`'s existing test module (or a new
   `#[cfg(test)]` file beside it that you own) pins the directory of each argv; and one
   test through the dry-run executor seam (`DryExecutor`; the fake executor of the existing dry-run
   tests) proving a plan with a broad standard criterion gets the warning in `report.warnings` and
   that `--strict` then fails. Build that end-to-end fixture with `crate::test_git::TestRepo` and a
   local plan string: the helpers of `dry_run::dry_run_tests` are private to `dry_run`. The frozen
   `loom/tests/dry_run_breadth_contracts.rs` proves the warning reaches the report; read it and do not edit it.

5. `skills/loom-plan-writer/references/verification-rules.md`: find the full-suite paragraph of
   numbered item 6 (`rg -n 'whole test suite|full suite|unfiltered' skills/loom-plan-writer/references/verification-rules.md`;
   about lines 56-68) and add at its end an indented continuation inside item 6, not a new
   top-level paragraph, of at most three lines: the dry run counts the tests each standard stage's
   command executed and warns at `half of the integration-verify suite` (200 tests or more), so a
   target-wide run such as `cargo test --lib` or a list of top-level directories is caught there;
   narrow it to the modules the stage changes. Say that runners whose output reports no test count
   are not checked, and that the comparison is per runner and directory. Use the exact words
   `half of the integration-verify suite`. Current-state wording only, no history.
   The file has no size ceiling; keep it markdownlint-clean.

## Acceptance for this unit

```bash
cargo check --manifest-path loom/Cargo.toml --lib --message-format short
cargo test --manifest-path loom/Cargo.toml --test dry_run_breadth_contracts --test dry_run_contracts
cargo test --manifest-path loom/Cargo.toml --lib commands::plan::verify::dry_run_breadth
cargo test --manifest-path loom/Cargo.toml --lib commands::plan::verify::dry_run
cargo test --manifest-path loom/Cargo.toml --lib testrun::recognize
bun web/node_modules/.bin/markdownlint-cli2 skills/loom-plan-writer/references/verification-rules.md
```

The two integration test targets compile without the lib test target. The two `--lib` test commands compile only once W2's `loom/src/host_verify/kept.rs` exists: rerun them then. If W2 has not written it by the time everything else is done, report them as not run.

## Traps

- A standard-stage criterion that fails at the base commit still prints a count in most runners; use
  it. An integration-verify run that fails is no suite: it has no count. A build failure prints
  none; stay silent.
- Never compare across adapters or directories: a monorepo's web suite and its server suite differ.
- Do not make the finding an error or a note.
- No new plan field, flag or opt-out.
- Run `cargo fmt --manifest-path loom/Cargo.toml --all`. Never run the whole suite.

## Report

Files changed, each command and its result (including those not run because W2's module was
missing), which warnings bucket you used and why, any `CriterionOutcome` literal that failed to
compile, anything in the frozen contract file you believe is wrong.
