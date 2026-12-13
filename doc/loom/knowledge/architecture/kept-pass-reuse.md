# Kept Pass Reuse

> Kept-pass ledger, check recording, completion phases, vouching, decisions

## Kept Passes: Ledger

A version 2 standard stage keeps the acceptance passes of its earlier host jobs, so a completion runs again only what a change since can affect. The ledger is `kept.json` (`host_verify/store/kept.rs`), a `KeptPasses` (`host_verify/kept.rs`):

- **`binding`** (`KeptBinding`): session id, policy hash and merge base. A new session, a changed check definition or a moved base voids every pass.
- **`passes`**: criterion index to `KeptPass`, the criterion's `CriterionDigest` (`contract` from `contract_digests`, `execution` from `execution_digests`) and the id of the change set the criterion ran on. An amended criterion changes its contract digest and loses its pass (`kept_indices`).
- **`trees`**: change-set id to `TreeFiles`, each file the stage changed since its merge base mapped to a content hash and mode, or `deleted` (`kept::change_set`, `tree_id`). A pass names the change set of its own run, so drift is always measured from the tree the criterion really ran on and several small fixes accumulate. `prune` drops a change set no pass names.
- **Execution digest** (`verify/criteria/runner_digests.rs::execution_digests`): the SHA-256 of `ExecutionIdentity::digest`, the environment, containment policy and executables the pass cache binds (`verify/criteria/cache_fingerprint.rs`). It is `None` where the cache would not serve the criterion: `cache::is_cacheable` refuses it (`$`, `git`, `mktemp`, a URL, an ignored path), `command_confinement` is `inherit`, the command is dynamic, an environment variable was removed, or memory journals are granted. `contract_and_execution_digests` prepares each criterion once for both digests. A criterion without an execution digest is held while another criterion fails and never kept past a passing job.
- **Who keeps passes** (`kept::eligible`): a `check` or `complete` job of a version 2 standard stage under cache policy `Use`. Integration-verify, knowledge stages, version 1 plans, verdict completions, `--no-cache` (`Refresh`), `Bypass` (a merge resolver's check) and the operator's local completion run every criterion and keep nothing. A completion job that keeps nothing removes the file first (`child_complete.rs::forget_unless_eligible`, before any early exit).

## Kept Passes: Check Jobs Record Passes

`child_kept.rs::record_check_passes` wraps a check's pipeline:

- Before the run it removes the stored pass of every criterion the check selects (`kept::forget_selected`; no `--criterion` selects all) and saves the result, so a killed or failed re-check never leaves an older pass for a criterion it was asked to prove again. A check that cannot open a ledger (no binding, no change set, differing bases) removes the file.
- After the run, only when the pipeline returned `Ok(None)` (its tree did not move), it records the check's outcomes on its change set (`kept::record_passes`): a failed criterion loses its pass, a passed one is stored with its digests, a criterion the check did not select keeps its pass. A pass that is itself an outcome of origin `Kept` keeps its earlier change set.
- A pipeline that returned `Err` leaves the invalidated ledger; any other end removes it.
- A `--criterion` re-check updates only the criteria it ran. A check under `Use` can join a live completion (`host_verify/submit_coverage.rs::covers`) and then reads a kept outcome marked `(kept)`; a `--no-cache` check is never answered by a weaker job.

## Kept Passes: Completion Phases

An eligible `complete` job (`child_kept.rs::run_keeping`, `run_in_phases`, `run_last_phase`; `child_complete.rs::run_after_acceptance`) removes the stored ledger as soon as it loads it, then runs in this order:

1. **Phase one:** every criterion with no kept pass (failed before, never ran, amended). When one fails, the kept ones are held and the job fails.
2. **Phase two:** the kept criteria that are not test-runner criteria run again. A failure holds the kept test-runner criteria.
3. **Completion checks** (`run_completion_checks`): goal-backward, contracts, the impact-selected tests, `after_stage`, unwired and duplicate checks, on the final tree. The impact gate leaves its vouched set in a `VouchSlot` (`verify/completion/`).
4. **Last phase** (`child_kept::last_phase`, `kept::must_run`): when a check failed, the pending test-runner criteria are held. Otherwise a pending criterion is accepted without a run when all of these hold: it is a test-runner criterion, its stored execution digest is `Some` and equals the one now, the gate's vouched set is `Some`, and every path whose value differs between its pass's change set and the job's (a path in only one of them included) is in the vouched set. Every other pending criterion runs through the ordinary runner, which serves an unchanged tree from the pass cache. A certified cached hit keeps the passed test names the original run's adapter read (`verify/impact_tests/runs.rs::judge_cached`, bounded by the cache record's name budget) and vouches for the same files a fresh run would.
5. **Store:** `store_passes` writes the job's passes only after the final tree comparison and snapshot validation, so a run that was killed or whose tree moved stores nothing.

A held or accepted pass is an outcome with origin `RunOrigin::Kept` and summary `✓ passed (kept while another check fails)` or `✓ passed (kept: the impact-selected tests cover the change since it ran)`. A kept pass of a test-runner criterion is never run on the final tree, so a completion proves it through the vouched set alone. Integration-verify runs every criterion on the merged tree and is the backstop.

**A test-runner criterion** (`child_kept.rs::is_test_runner`) expects exit code 0 and no `stdout_contains`, `stdout_not_contains` or `stderr_empty`; its command holds none of `$`, a backtick, braces, `~` or glob characters; the stage has no `setup`; and every simple command (`testrun::recognize::located_invocations`) is recognised by an adapter that also answers `selection_equivalent` and `selection_closed` ([adapter methods](verification-v2-gates.md#impact-selected-tests-selection-base-comparison-observed-record)). `cargo fmt --check && cargo test`, `cargo test --features slow`, `cargo test -- --ignored` and `RUN_E2E=1 cargo test` are not test-runner criteria and run at every completion. The flag knowledge sits in the adapter that owns the runner; kept-pass code names no runner.

## Kept Passes: Decisions Behind the Shape

- **The impact gate decides which passes hold.** Parsing each criterion's filter against changed paths would need runner names and flags per language and would keep a pass silently on a wrong match.
- **Not conclusive differs from vouching for nothing.** `ImpactOutcome::vouched` is an `Option`: `None` travels unchanged to `must_run`, which runs every pending criterion, where an empty set would let an unchanged change set skip a criterion on the word of a gate that proved nothing.
- **The change-set computation lives in `kept.rs`**, beside the ledger, because `child_kept.rs` is at the file size cap.
- **A check whose pipeline returned `Err` keeps the invalidated ledger.** The selected criteria were already removed, and the unselected passes stand.
- **`run_job` is the `reachable` origin** for kept-pass code (`host_verify/child.rs::run_job`, the entry of every host job); the walk from the code stops at `commands/stage/verify_host.rs::execute`, so `main` is no origin.
- **The job-level proof needs confinement.** A kept pass needs an execution digest and `inherit` has none, so the tests that drive a check and two completions over a real crate (`host_verify/tests_kept_vouched.rs`) run confined. They skip where loom's confinement cannot start (inside a stage session) and fail under `LOOM_TEST_REQUIRE_SANDBOX_FREE=1`. The host's `loom check` job runs them, so a gate run through `loom check integration-verify` exercises them; the operator's strict host run before installing is still the proof where the host cannot confine. Inside a stage the ledger decisions are proved by the ledger contracts and by unit tests of `last_phase` and `is_test_runner`.

Open work: [stage-throughput-followups](../concerns/stage-throughput-followups.md#kept-passes-open-work-and-residual-risks).
