# Brief: c1-apply-freeze-tests

Stage `retry-bounds` of plan `PLAN-loom-priority-fixes`. Wave C, `loom-software-engineer`. This row exists because codex runs no fixture-backed test: the production code of `f2c-charge-sites` and `w5-freeze-give-up` is written; you write the tests that need a stage file, job directories and the daemon's retry tick, run them, and converge. Start after f2c-charge-sites and w5-freeze-give-up have reported. You also take every failure in those two rows' production code that the tests expose (fix it in place and report it).

## INVARIANTS (the stage's; each test below aims at one clause)

Every failed completion run is charged once to the stage-wide failed-run counter whatever its fingerprint, and a failed check run is charged only when its failing fingerprint (after duration normalization) equals the previous failed run's, so a check fix loop whose failures change is never capped; the stored fingerprint and job id follow every failed run, charged or not, so each job id is charged at most once across apply retries and daemon restarts; a freeze give-up writes its marker after at most 5 failed refusal writes and its note says whether a refusal was filed.

## Files you own

- loom/src/host_verify/tests_apply.rs, loom/src/host_verify/apply_rejection_tests.rs
- loom/src/orchestrator/core/host_jobs_tests.rs, loom/src/commands/stage/contracts/freeze_follow_tests.rs
- You may fix production code of `loom/src/host_verify/churn.rs`, `apply.rs`, `apply_retry.rs`, `freeze.rs`, `freeze_refuse.rs` and `commands/stage/contracts/freeze_follow.rs` when a test you wrote shows a defect there; report each fix.

## Read-only

- Frozen contract files loom/tests/retry_bounds_contracts.rs and loom/src/host_verify/apply_retry_contract_tests.rs: never edit them. If one fails, the production code is wrong (or the contract disagrees with the stage's design: report it, do not edit the contract).
- Fixtures: `loom/src/host_verify/tests_complete_support.rs`, `loom/tests/host_job_fixture/mod.rs` `build_fixture` for how jobs, results and stage files are built.

## Tests to write (the first column is the pinned behaviour)

1. Pinned edits in host_jobs_tests.rs: `exhausted_freeze_retry_publishes_an_infrastructure_refusal` now expects the marker to start with `refused the contract run: infrastructure:`; `an_application_that_fails_ten_times_is_marked_failed` (one tick with refusal storage unavailable, then writable) now expects `refused the contract run:` and the refusal on record. One failed refusal write stays inside the 5-attempt bound. Change nothing else in them.
2. freeze_follow_tests.rs: a marker `refused the contract run: infrastructure: the contract run could not be applied: ...` maps to the refused advice; `apply failed: ...; the refusal could not be recorded: ...` maps to the ignored advice ("filed nothing; run the freeze again").
3. tests_apply.rs (through `apply_finished`): eight failed Complete jobs with distinct failing text reach `stage.retry.failed_runs == 8`; the same eight with identical text and different durations too; a first failed Check job charges nothing and stores its fingerprint, an identical second one charges; ten Check jobs with different failing text charge nothing; the same job id applied twice (marker deleted between) changes the counter once, for a counted and for an uncounted run; a Check job with `at_base` or `contracts` charges nothing; a Check job of a session that does not own the stage charges nothing; a cancelled Complete job charges nothing; a failed check that follows a different completion failure is bounded from its second identical run.
4. apply_rejection_tests.rs: a rejection of a passing run leaves `rejection.txt` in the job directory with every line of a three-line reason (control characters stripped except newline and tab), writes the checkpoint after it, and clears `failed_runs` (fingerprint `None`, job set); a held outcome (`origin == Some(RunOrigin::Kept)`) records `held: true` in the checkpoint's criteria and a run outcome `held: false`; a failure charges once (retry of the same record leaves the counter unchanged).

## Rules

- Tests use `tempfile` directories; they never touch `.loom/` of the repository or the network. Use two ecosystems' failure text in at least one fixture (a libtest line and a pytest or go test line) to prove the fingerprint does not depend on cargo output.
- A test file has no length cap; each test function stays under 50 lines (use helpers).
- Run only the scoped commands below; never the whole suite.

## Check commands

```bash
cargo test --manifest-path loom/Cargo.toml --lib -- host_verify::tests_apply host_verify::apply_rejection orchestrator::core::host_jobs commands::stage::contracts::
cargo test --manifest-path loom/Cargo.toml --lib -- host_verify::
cargo test --manifest-path loom/Cargo.toml --test retry_bounds_contracts
cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed; tests added with results; production defects found and fixed (file and what); mistakes or surprises for the main agent to record with `loom memory`; anything unresolved.
