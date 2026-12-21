Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

Stage `contract-freeze`, worker `w4-rule`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you. Builds F3 (D8, D9, D10, D11, D12). Wave 2: you start with w2-base and w3-binding, after w1-extract returned. w3 owns the job flow in `host_verify/freeze.rs`; you own the rule and the refusal.

Why above the floor: you rewrite tests that pin today's behaviour across four test files and iterate on them until they pass.

## Files you own

- `loom/src/verify/contracts/mod.rs` (`RED_OUTCOMES`; the module list)
- `loom/src/verify/contracts/freeze.rs` (`judge_run`, its helpers and `has_base`; w1 moved `check_site_changes` and the other site checks out to `freeze_site.rs`, which is w3's)
- `loom/src/verify/contracts/freeze/prepared.rs` (the caller of `judge_run`: `judge_prepared_result_at`). Another file under `loom/src/verify/contracts/freeze/` that needs an edit is reported, not edited
- `loom/src/stage_service/contracts_check.rs` (w1 created it by moving `check_reports` and `check_changes` here): you edit `check_reports` only
- `loom/src/host_verify/freeze_refuse.rs`, `loom/src/host_verify/freeze_memo.rs`
- `loom/src/host_verify/tests_freeze_memo.rs`, `loom/src/host_verify/tests_freeze_refusal.rs`
- `loom/src/verify/contracts/freeze_red_contract_tests.rs`, `loom/src/verify/contracts/freeze_environment_tests.rs`, `loom/src/verify/contracts/freeze/prepared.rs` test module (`a_compile_rejection_is_not_warned`)
- `loom/src/verify/contracts/refusal/static_return.rs` only if step 6 says so

## Files you read only

- `loom/src/host_verify/freeze.rs` and `freeze_run.rs` (w3: the job that calls `has_base` and passes the flag)
- `loom/src/testrun/mod.rs` (`TestRunnerAdapter::compile_rejected`, default `self.parse(out).build_failed`), `loom/src/testrun/adapters/**`
- `loom/src/models/stage/types.rs` (`Stage.dependencies`, `StageType`), `loom/src/fs/stage_store.rs` (`load_stage`)
- `loom/src/models/dispute.rs` (`tail_to_byte_limit`, `truncate_to_byte_limit`)

## Code map (read at 3d7d3271f)

Read it again at the stage base before the first edit, anchor by symbol and sentinel phrase, never by line number, and report a name that moved.

- `verify/contracts/freeze.rs` `judge_run(contract, adapter, summary, exit, streams, compile_rejected) -> Result<ContractRunReport, String>`: `classify(&summary, exit)` gives a `RunOutcome`; `BuildFailed if compile_rejected` gives outcome `BUILD_FAILED` (an accepted red); `BuildFailed` otherwise returns `stopped_build_refusal` (the toolchain stopped before the compiler judged: refused today with its own text); `signal_stopped_refusal`; `refuse_environment_red` for every outcome except `BUILD_FAILED`. `BUILD_FAILED` and `UNVERIFIED` are the outcome strings.
- `verify/contracts/freeze/prepared.rs` `judge_prepared_result_at`: parses the run, `compile_failed = adapter.compile_rejected(&output)`, calls `judge_run(contract, adapter, summary, exit, Some((stdout, stderr)), compile_failed)`, then `refuse_unresolved` for JavaScript, `warn_if_unverified`; returns `JudgedRun { judged, compile_failed }`. Its public callers `judge_prepared_result`, `judge_prepared_result_at`, `run_prepared` and `prepare_contract` are re-exported from `freeze.rs`.
- `verify/contracts/mod.rs`: `RED_OUTCOMES = ["failed", "build_failed", "exit_nonzero_unverified"]`.
- `stage_service/contracts_check.rs` `check_reports(stage, reports)`: one report per contract, each outcome in `RED_OUTCOMES`, known adapter names.
- `host_verify/freeze_refuse.rs`: `failure_message` joins each failing outcome as `label: summary`; `static_failure(work_dir, record)` is true when the saved result has no error, the `format` outcome failed and every other outcome passed; `refuse_failed` calls `return_to_writer` for a static failure (counted by `record_static_refusal` against `STATIC_RETURN_LIMIT` = 3, shared with infrastructure returns) and `refuse` (a dispute) for anything else. `REFUSAL_MAX_BYTES` = 4 KiB.
- `host_verify/freeze.rs` `run_contracts` (moved to `freeze_run.rs` by w1): each judged `Err(problem)` becomes the outcome `contract:<id>` with `passed = false` and `summary = problem`; `CriterionOutcome { label, passed, summary }`.
- `verify/contracts/refusal/static_return.rs`: `record_static_refusal` returns `StaticRefusal::{Returned{count}, Filed, Superseded}`.
- Adapters at 3d7d3271f (`rg --files-without-match build_failed loom/src/testrun/adapters/`, then the files that only write `build_failed: false`): the adapters that never set `build_failed` to true are bun_test, jest, vitest, mocha, node_test, pest (no mention at all), and unittest, phpunit, minitest (only `build_failed: false`). The adapters that set it: cargo_test, cargo_nextest, ctest, dart_test, dotnet_test, flutter_test, go_test, gradle, maven, mix_test, pytest (collection error), rspec, sbt, swift_test. Verify again at the stage base before you put the list in the code comment of step 3; the list in the comment is the verified one, not this text.

## Pinned signatures

```rust
// loom/src/verify/contracts/freeze.rs
pub(crate) fn judge_run(contract: &ContractSpec, adapter: Option<&dyn TestRunnerAdapter>,
    summary: RunSummary, exit: Option<i32>, streams: Option<(&str, &str)>,
    compile_rejected: bool, build_failed_is_red: bool) -> Result<ContractRunReport, String>;
pub(crate) fn has_base(work_dir: &Path, stage: &Stage) -> Result<bool>;
```

`has_base` is true when some id in `stage.dependencies` loads (`load_stage`) to a stage whose `stage_type` is `StageType::Standard`. `build_failed_is_red = !has_base`. The main agent pinned `has_base` as a stub; you implement it. The foundation may also have added `StaticRefusal::BuildAtBase`, `FilesMoved`, `BaseUnavailable` in `static_return.rs`: `StaticRefusal` is the answer `record_static_refusal` gives about the count, so a `BuildAtBase` variant has no use in your path (`return_to_writer` counts it already). Leave variants in place and report that `BuildAtBase` is unused; do not invent a use for it.

Texts tests assert (substrings), D10:

```text
does not build at the stage's base, and this stage has a base
```

Full text: `contract \`{id}\` does not build at the stage's base, and this stage has a base: a contract must build against the merged skeleton and fail. Build output (last 40 lines, control characters stripped):\n{output}`.

## Steps

1. `has_base` in `verify/contracts/freeze.rs`: iterate `stage.dependencies`, `load_stage(dep, work_dir)`; a dependency that fails to load is an error (propagate with context naming the id); return true on the first `StageType::Standard`. Import `StageType` from `crate::models::stage`.
2. `judge_run`: the stage's main agent added the parameter `build_failed_is_red: bool`, and every caller passes `true`. In the match, `Some(RunOutcome::BuildFailed) if compile_rejected && !build_failed_is_red` returns `Err(build_at_base_refusal(id, streams))` before the `BUILD_FAILED` arm. Order: this arm first, then the existing `if compile_rejected => BUILD_FAILED`, then `stopped_build_refusal`. A stopped build (not a compile rejection) keeps its refusal in both cases.
3. `build_at_base_refusal(id, streams)`: output = `combined_output(&RunOutput{stdout, stderr, exit_code: None})` of the streams (`(no output)` when `None`); keep the last 40 lines, then `tail_to_byte_limit(.., 4000)`; apply control-character stripping: read `run_output_line` (`verify/contracts/refusal`) first and reuse it when it already strips or quotes control characters; otherwise add a private `strip_control` in this file that drops every `char::is_control` except `\n` and `\t`. Put the sentence from D10 above. Above `has_base` or `judge_run`, a doc comment states the rule and lists the adapters that never set `build_failed` (the verified list from the code map): for them a missing import reads as `failed` or `exit_nonzero_unverified`, both accepted red, with or without a base.
4. `freeze/prepared.rs` `judge_prepared_result_at` and `judge_prepared_result`: the main agent added `build_failed_is_red: bool` to both and passes it on to `judge_run`; every caller passes `true`. The freeze job's caller is in w3's files, and w3 passes `!has_base(work_dir, &stage)?` there. You change no signature. Read every other caller (`rg -F 'judge_prepared_result' loom/src`): one that judges a frozen contract's run outside the freeze (`verify/contracts/trial*.rs`, `child_contracts.rs`) keeps `true`, since `build_failed` stays red there. Name each in your report.
5. `stage_service/contracts_check.rs` `check_reports`: after the `RED_OUTCOMES` test, `if report.outcome == BUILD_FAILED && has_base(work_dir, stage)?` bail with the D10 text (the same first sentence, without the output). `check_reports` takes `work_dir` (the main agent added the parameter with its caller in `prepare` before any worker started). `RED_OUTCOMES` keeps `build_failed`: the second line is the stage-dependent check.
6. Return to the writer (D9): in `freeze_refuse.rs` `static_failure`, a result with no error is static when every failed outcome is either the `format` outcome or a `contract:<id>` outcome whose summary contains the constant `BUILD_AT_BASE_MARK` (`"does not build at the stage's base"`, defined in `verify/contracts/freeze.rs` and used by `build_at_base_refusal`), and at least one failed outcome exists. Such a failure goes through `return_to_writer` (so it counts against `STATIC_RETURN_LIMIT`, and the third is filed as before); it is never a dispute on its own. `failure_message` already quotes each failed outcome as `label: summary`: the build output travels in the summary; `return_to_writer` cuts at `REFUSAL_MAX_BYTES`.
7. `freeze_memo.rs`: no behaviour change; its header comment names `judge_run`; edit only if the new parameter is mentioned. `only_build_failed_is_shared` and the sharing tests stay.
8. Rewrite the tests that pin build_failed as red (D12) to two cases each: without a base (accepted red) and with a base (refused with the D10 sentence): `a_compiler_rejection_is_an_accepted_red` (`freeze_red_contract_tests.rs`), `a_build_failure_stays_an_accepted_red_even_with_a_marker_in_its_output` (`freeze_environment_tests.rs`), `a_compile_rejection_is_not_warned` (`freeze/prepared.rs`). Every other call of `judge_run` or `judge_prepared_result*` in tests gets the new argument.

## Tests

- `verify/contracts/freeze_red_contract_tests.rs`: `build_failed_is_refused_with_a_standard_dependency` and `build_failed_is_red_without_one`, each over three fixtures: a cargo compile error (`error[E0432]: unresolved import` and `could not compile`, exit 101, adapter `cargo-test`), a pytest collection error (`ERROR collecting tests/test_x.py`, `ImportError`, `Interrupted: 1 error during collection`, exit 2, adapter `pytest`) and a go build error (`# example.com/m [build failed]`, `undefined: Foo`, `FAIL example.com/m [build failed]`, exit 1, adapter `go-test`). Take the exact output shapes from each adapter's own tests (`loom/src/testrun/adapters/pytest.rs`, `go_test.rs`, `cargo_test.rs` test modules) and check `registry::by_name` names. With `build_failed_is_red = false`: `Err` containing the D10 sentence and the output tail. With `true`: `Ok` with outcome `build_failed`. Rejects accepting build_failed always and refusing always, in each ecosystem.
- `has_base` tests (same file or `verify/contracts/freeze/` tests): a stage with a standard dependency is true; one whose only dependency is a knowledge stage, or none, is false. Uses stage files in a temp work dir as `verify/contracts/test_support.rs` does.
- `host_verify/tests_freeze_refusal.rs`: `the_build_refusal_counts_as_a_static_return`: three jobs of one session, each with a failed `contract:<id>` outcome carrying the D10 sentence and no error, return to the writer twice (`Returned { count: 1 }`, `2`) and the third is filed (`Filed`). Rejects routing it to a dispute at once. Read how `tests_freeze_static.rs` builds the same shape for the `format` outcome and copy it.
- same file: `the_build_refusal_strips_control_characters`: build output with an ESC sequence and a NUL; the refusal text holds neither. Unit-level on `build_at_base_refusal` if the file cannot reach it. Rejects quoting raw output.
- same file: `a_build_refusal_beside_a_failed_dependency_check_is_not_static`: a failed outcome that is neither `format` nor build-at-base makes the failure a dispute as today. Rejects widening `static_failure`.
- `stage_service/contracts_check.rs` tests (or the existing `stage_service/contracts/tests`): `check_reports` rejects a `build_failed` report with a standard dependency and accepts it without. Rejects dropping the second line.
- Python (pytest) and Go (go build) cases appear beside the Rust (cargo) one in every test above that reads a run's output.

## Checks to run

```bash
cd loom
cargo check --lib --tests
cargo test --lib verify::contracts
cargo test --lib host_verify::tests_freeze_memo
cargo test --lib host_verify::tests_freeze_refusal
cargo test --lib host_verify::tests_freeze_static
cargo test --lib stage_service::contracts
rustfmt --check --edition 2021 src/verify/contracts/mod.rs src/verify/contracts/freeze.rs src/verify/contracts/freeze/prepared.rs src/stage_service/contracts_check.rs src/host_verify/freeze_refuse.rs src/host_verify/freeze_memo.rs src/host_verify/tests_freeze_memo.rs src/host_verify/tests_freeze_refusal.rs src/verify/contracts/freeze_red_contract_tests.rs src/verify/contracts/freeze_environment_tests.rs
```

Do not run the whole suite.

## Traps

- `compile_rejected` defaults to `self.parse(out).build_failed` (`testrun/mod.rs`); cargo overrides it to require `could not compile`. The rule keys on `compile_rejected`, so a killed rustc stays the stopped-build refusal with or without a base.
- A contract that must name a symbol its own stage adds, in a stage with a base, is the case for a freeze-refusal dispute, as at the stage base. Do not add an escape hatch.
- `unittest`, `phpunit` and `minitest` write `build_failed: false` literally: they are in the never-sets list.
- The sharing tests of `tests_freeze_memo.rs` stay: sharing a failed build is correct where it is red. The with-base refusal happens in `judge_run`, after the memo shares the run.
- Messages are quoted in a refusal the writer reads: the contract writer's own test output can carry control characters; strip them before quoting (rule 12 of the stage).
- `record_static_refusal` counts one session's returns together, infrastructure returns included.

## Report back

Files changed; the verified adapter list as the code comment holds it; every caller of `judge_prepared_result*` and what it passes; sentences made false for the doctrine stage: the doc comment at `stage_service/mod.rs` on `build_failed` (`outcome` is `failed`, `build_failed` or `exit_nonzero_unverified`) and contract signal rule 3 (`A compile or collection failure counts as failing`); `StaticRefusal::BuildAtBase` unused; anything unresolved.

## Test names added by the plan author

`has_base_is_true_with_a_standard_dependency` and `has_base_is_false_without_one` (the second covers no dependency and a knowledge-stage dependency); in `contracts_check.rs` `check_reports_rejects_build_failed_with_a_standard_dependency` and `check_reports_accepts_build_failed_without_one`. The `check_reports` and `has_base` tests carry a pytest and a go fixture beside the cargo one.
