# k3-kept-reuse: checks record passes, completion re-runs only what a change can affect

Agent: `loom-senior-software-engineer`. Wave 1, beside the codex units k1 and k2 and the
workers k4, k5 and k6.

## Goal

Today a check job never touches `kept.json`, a kept pass holds only its criterion's contract
digest, and a completion re-runs every kept criterion before it can pass. After your change:

- a kept pass names the stage change set it ran on (content and file mode) and the execution
  identity the pass cache binds (environment, containment policy, executables);
- a check job records its passes;
- a completion of a version 2 standard stage accepts an earlier pass of a test-runner criterion
  without running it when its execution identity is unchanged and a conclusive run of the
  impact-selected tests gate vouches for every file changed since that pass. Every other kept
  criterion still runs before the job can pass.

This is a trust decision: a pass wrongly kept lets a broken stage complete. Where a rule below
does not cover a case, choose the branch that runs the criterion and record it with
`loom memory decision`.

## Files you own

- `loom/src/host_verify/kept.rs` (96 lines), `loom/src/host_verify/kept/tests.rs` (new),
  `loom/src/host_verify/kept_contract_tests.rs`
- `loom/src/host_verify/store/kept.rs` (31 lines)
- `loom/src/host_verify/child_kept.rs` (new: the kept flow moves here)
- `loom/src/host_verify/child_complete.rs` (399 lines: it must shrink), `child.rs` (356 lines)
- `loom/src/host_verify/mod.rs` (module declarations, and the doc line of `RunOrigin::Kept`,
  which says a pass of the previous completion run was kept), `submit_coverage.rs` (one
  comment), `tests_submit.rs` (two tests of `covers`)
- `loom/src/host_verify/tests_kept.rs`, `tests_kept_vouched.rs` (new), `tests_child_reuse.rs`,
  `tests_wait.rs`, `tests_complete_support.rs`
- `loom/src/verify/criteria/runner_digests.rs` (80 lines), `cache_fingerprint.rs` (198 lines),
  `mod.rs` (one re-export), `tests_contract_digests.rs`, `cache_fingerprint_tests.rs`: the
  execution digest, below
- `loom/tests/host_verification_e2e.rs`
- `loom/src/verify/completion/mod.rs`, `loom/src/verify/completion/complete_verification_v2.rs`,
  `loom/src/verify/completion/vouch_slot_tests.rs` (new; declare it in `completion/mod.rs`)

Read only: `loom/src/verify/impact_tests.rs` and `loom/src/verify/impact_tests/**` (codex units
k1 and k2 are writing the vouched set there), `loom/src/testrun/**` (worker k6 adds
`TestRunnerAdapter::selection_equivalent` there),
`loom/tests/kept_ledger_contracts.rs` and `loom/src/host_verify/kept_reuse_contract_tests.rs`
(frozen contracts your code must make pass; the `mod` line for the second is already in
`host_verify/mod.rs`).

## Ground truth (read these ranges first)

- `kept.rs` whole: `KeptBinding`, `KeptPasses { binding, passes: BTreeMap<usize, String> }`,
  `keeps_passes`, `eligible` (completion jobs only), `kept_indices`, `passes_of`, `confirm_kept`.
- `store/kept.rs`: `save_kept`, `load_kept` (an unparsable file reads as `None`; the read cap is
  `RECORD_MAX_BYTES`, 1 MiB), `remove_kept`.
- `child_complete.rs:102-149` `verify`: static phase, `run_completion_acceptance`,
  `progress.take_failure()?`, then `run_completion_checks` only when nothing failed.
  `:163-270` `run_completion_acceptance`, `run_keeping`, `run_in_phases`, `run_selected`,
  `kept_outcome`. `:333-349` `run_completion_checks` calls `run_checks`.
- `child.rs:94-135` `check`: a check runs on the live worktree, takes no
  `VerificationSnapshot`, and returns early through `?` at line 120 when the run errors.
  `at_base` and `contracts` checks branch off before acceptance.
- The binding: `session_id` from `record.session_id`; the policy from
  `handoff::completion::policy::effective_policy_hash(&stage, work_dir)` (the value
  `VerificationSnapshot::capture` stores as `snapshot.policy`); the base from
  `verify::contracts::changes::stage_base(&tree.git, work_dir)`.
- The current change set: `verify::review::fingerprint::compute_local(&tree.git, <target
  branch>)` returns `ChangeFingerprint { value, base, files }`; `value` is the tree id and
  `files`: the SHA-256 of the working-tree content of every path changed since
  the merge base (committed, staged, unstaged, untracked and not ignored), or `"deleted"`. A
  check's uncommitted tree and a completion's committed tree are therefore comparable. Its
  `base` must equal the binding's base; when it does not, or when `compute_local` fails (a
  changed file over 10 MiB, no merge base), keep nothing: a check records nothing and removes
  the stored record, a completion forgets the stored record and runs every criterion.
- `compute_local` hashes content only, so a mode-only change (an executable bit on a script a
  test invokes) leaves `files` and `value` equal. The pass cache records the mode
  (`verify/criteria/cache_manifest.rs:42-45`, `is_executable` at `:218-222`). The ledger's
  change set therefore is NOT `files` as it stands. One function in `child_kept.rs` builds it:
  for every entry of `files` that is not `"deleted"`, the value is `"<mode>:<hash>"` with mode
  `100755` when the working-tree file has an executable bit and `100644` otherwise (always
  `100644` off unix); a path that is not a regular file (a symlink, a directory) makes the
  whole computation fail, which keeps nothing as above. The tree id is the SHA-256 of the base
  and the resulting map in key order, never `ChangeFingerprint::value`: two trees that differ
  only in a mode must not share an id. Do not edit `verify/review/fingerprint.rs`; the review
  gate reads it.
- The pass cache key also binds an execution identity
  (`verify/criteria/cache_fingerprint.rs:30-60` `ExecutionIdentity::from_prepared`: the
  environment digest, the containment policy revision and each resolved executable's path and
  content digest). It is `None` under `CommandConfinement::Inherit` (`:43-45`), for a dynamic
  command and for a removed environment variable, and the runner then never caches the
  criterion (`runner.rs:209-211`). `contract_digests` (`runner_digests.rs:59-79`), which the
  kept record uses today, covers the criterion's contract and the confinement variant only.
  Add beside it:

  ```rust
  // loom/src/verify/criteria/runner_digests.rs, re-exported from verify/criteria/mod.rs
  /// Per criterion, a digest of the execution identity the pass cache binds; `None` where
  /// the cache would not serve the criterion.
  pub fn execution_digests(stage: &Stage, working_dir: Option<&Path>, config: &CriteriaConfig)
      -> Vec<Option<String>>;
  ```

  It prepares each criterion as `contract_digests` does, returns `None` where that returns
  `None` or `from_prepared` does, and otherwise the SHA-256 of the identity's environment
  digest, containment policy and executables (add a `digest` method to `ExecutionIdentity`;
  the tree manifest and the git state are not part of it, the change set covers the tree).
  Call it from `child_kept.rs`, spelled `execution_digests(`; the test-runner function in
  the same file calls `.selection_equivalent(`; `run_checks_with(` is called from
  `child_complete.rs` (in `run_completion_checks`, which stays there); and `run_impact_tests`
  reads the field as `.vouched`. A wiring check reads each of those files for that text.
  Unit tests in `tests_contract_digests.rs` and `cache_fingerprint_tests.rs`: `None` under
  `Inherit`; equal for two calls on one stage; different when an environment value of the
  prepared command differs.
- `ChangeFingerprint` also carries a `behaviour` map; the ledger does not use it.
- A criterion is a test-runner criterion when ALL of these hold; write it as one function in
  `child_kept.rs` with a unit test per clause:
  - `testrun::recognize::invocations(command, acceptance_dir)` is not empty and for every
    argv in it some adapter both recognises it and answers that the gate's own command stands
    in for it (`testrun::registry::all().iter().any(|a| a.recognizes(argv) &&
    a.selection_equivalent(argv))`). `testrun::registry::recognize` answers for the first
    recognised simple command of a compound, so `cargo fmt --check && cargo test` and a
    package script `tsc && vitest` would pass it; never use it for this.
    `selection_equivalent` is a provided trait method worker k6 adds
    (`fn selection_equivalent(&self, argv: &[String]) -> bool`, default `false`): the impact
    gate builds its command from the adapter alone (`verify/impact_tests/scoped.rs`), with
    none of the criterion's flags or environment, so `cargo test --features slow`,
    `cargo test -- --ignored` and `RUN_E2E=1 cargo test` must run. Until k6 has returned the
    method does not exist: write the function with the call last, as for `vouched`.
  - the criterion declares no output expectation and expects exit code 0
    (`models/stage/checks.rs::TruthCheck`: `stdout_contains` and `stdout_not_contains` empty,
    `stderr_empty` unset or false, `exit_code` unset or 0). The impact gate evaluates none of
    them. `timeout_secs` alone does not disqualify a criterion.

## The ledger interface (pinned: the frozen `loom/tests/kept_ledger_contracts.rs` calls it)

```rust
// loom/src/host_verify/kept.rs
/// A stage change set: checkout-relative path to content hash, or "deleted".
/// The shape of `verify::review::fingerprint::ChangeFingerprint::files`.
pub type TreeFiles = BTreeMap<String, String>;

/// What identifies a criterion's run apart from the tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CriterionDigest {
    /// The criterion's contract digest (`contract_digests`).
    pub contract: String,
    /// Its execution identity (`execution_digests`); `None` when it cannot be bound.
    pub execution: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptPass {
    /// The criterion's digests when it passed.
    pub digest: CriterionDigest,
    /// Key into `KeptPasses::trees`: the change set the criterion ran on.
    pub tree: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptPasses {
    pub binding: KeptBinding,
    pub passes: BTreeMap<usize, KeptPass>,
    pub trees: BTreeMap<String, TreeFiles>,
}

/// The change set a job ran on: its id and its files.
#[derive(Debug, Clone, Copy)]
pub struct StageTree<'a> {
    pub id: &'a str,
    pub files: &'a TreeFiles,
}

pub fn eligible(stage: &Stage, kind: JobKind, cache: CachePolicy) -> bool;

pub fn kept_indices(
    stored: Option<&KeptPasses>,
    binding: &KeptBinding,
    digests: &[Option<CriterionDigest>],
) -> BTreeSet<usize>;

pub fn record_passes(
    stored: Option<KeptPasses>,
    binding: KeptBinding,
    digests: &[Option<CriterionDigest>],
    outcomes: &[CriterionOutcome],
    tree: StageTree<'_>,
) -> KeptPasses;

/// What a job knows when it decides which kept criteria must still run.
#[derive(Debug, Clone, Copy)]
pub struct Evidence<'a> {
    /// Per criterion: whether it is a test-runner criterion.
    pub test_runner: &'a [bool],
    /// Per criterion: its digests now.
    pub digests: &'a [Option<CriterionDigest>],
    /// The job's change set.
    pub now: &'a TreeFiles,
    /// What the impact gate vouches for; `None` when it gave no conclusive answer.
    pub vouched: Option<&'a BTreeSet<String>>,
}

pub fn must_run(stored: &KeptPasses, kept: &BTreeSet<usize>, evidence: Evidence<'_>)
    -> BTreeSet<usize>;
```

`digests[n]` is `Some(CriterionDigest { contract, execution })` when `contract_digests` gives
`Some(contract)` for criterion `n`, with `execution` from `execution_digests`; otherwise `None`.

`KeptBinding`, `keeps_passes` and `confirm_kept` keep their present definitions. `passes_of` is
deleted: `record_passes` replaces it.

Ledger rules:

1. `eligible`: `keeps_passes(stage) && cache == CachePolicy::Use` and `kind` is
   `JobKind::Complete` or `JobKind::Check`. Compare by equality, never by exclusion.
2. `kept_indices`: as today on the `contract` half alone (a criterion under
   `command_confinement: inherit` has no execution digest and is still held while another
   fails, as `tests_kept.rs` pins), and the pass's `tree` key must exist in `stored.trees`.
3. `record_passes`:
   - Start from `stored` when its binding equals `binding`, otherwise from an empty record.
   - For every outcome labelled `acceptance-<n>`: not passed removes pass `n`; passed with
     origin `Some(RunOrigin::Kept)` leaves the stored pass `n` untouched, tree included; passed
     with any other origin and `digests[n] == Some(d)` stores `KeptPass { digest: d, tree:
     tree.id }`; passed with `digests[n] == None` removes pass `n`.
   - A criterion with no outcome keeps its stored pass (a `--criterion` check selects a subset).
     The job code removes the passes of the criteria it selected before it runs them (below),
     so this rule only ever protects a criterion the job did not select.
   - Drop every pass whose `contract` differs from the `contract` of `digests[n]`, and every
     pass for which `digests[n]` is `None`.
   - `trees` holds exactly the change sets the remaining passes reference.
4. `must_run`: the indexes in `kept` that must run before the job may pass.
   - `evidence.test_runner.get(i) != Some(&true)`: in the result.
   - The pass or its tree is missing from `stored`: in the result.
   - `evidence.vouched` is `None`: in the result, whatever the drift. An inconclusive gate is
     no evidence, and an unchanged change set is then served by the pass cache when the cache
     can bind it.
   - The stored pass's `execution` is `None`, `evidence.digests.get(i)` is not `Some(Some(d))`,
     or `d.execution` differs from the stored one: in the result.
   - Otherwise the drift is every path whose value differs between the pass's tree files and
     `now`, a path present in only one of them included. In the result unless every drift path
     is in `vouched`. With an empty drift the index is not in the result.
5. `save_kept`: when the serialized record is larger than `RECORD_MAX_BYTES`, remove the stored
   file and write nothing. A file in the old shape fails to parse and reads as `None`; no
   migration code.

## The vouched set

Codex unit k2 adds one field (pinned in its brief; it exists once k2 has returned):

```rust
// loom/src/verify/impact_tests.rs
pub struct ImpactOutcome {
    pub ran: Vec<String>,
    pub notes: Vec<String>,
    /// Checkout-relative paths of the stage's changed files this run vouches for.
    /// `None` when the run was not conclusive.
    pub vouched: Option<BTreeSet<String>>,
}
```

You carry it to the job. `run_impact_tests` in
`loom/src/verify/completion/complete_verification_v2.rs` (lines 85-103) prints the outcome and
drops it, and `run_checks` (`verify/completion/mod.rs:87`) returns `Result<()>`. Build:

```rust
// loom/src/verify/completion/mod.rs
/// Where a completion's impact gate leaves the files it vouches for.
#[derive(Debug, Default)]
pub(crate) struct VouchSlot { /* a Mutex<Option<BTreeSet<String>>> */ }

impl VouchSlot {
    pub(crate) fn set(&self, files: BTreeSet<String>);
    /// `None` when the impact gate did not run, failed, was not conclusive, or the value
    /// has been taken already.
    pub(crate) fn take(&self) -> Option<BTreeSet<String>>;
}

/// `run_checks`, with the impact gate's vouched set left in `slot`.
pub(crate) fn run_checks_with(
    checks: &VerificationChecks<'_>,
    sink: &mut CheckSink<'_>,
    slot: Option<&VouchSlot>,
) -> Result<()>;
```

`run_checks(checks, sink)` stays and becomes `run_checks_with(checks, sink, None)`, so its other
two callers (`commands/stage/complete.rs:293`, `verify/completion/resolved.rs:55`) do not
change. `run_impact_tests` sets the slot only when the run returned `Ok` with
`vouched: Some(..)`. Never turn a `None` into an empty set anywhere on the way: `must_run`
treats the two differently.

The vouched paths are in `file_node_id` form, checkout-relative, as the keys of
`ChangeFingerprint::files` are; confirm both use the same form and normalise in one place if
they do not.

Write the ledger, the check recording, the slot and the first two completion phases first.
Until k2 has returned, `ImpactOutcome` has no `vouched` field: leave the one line that reads it
for last, and keep the crate compiling as you go (add before you remove), because k4 and k5 run
tests in this worktree.

## Behaviour to build

### Check jobs record passes

`pub(super) fn record_check_passes(..)` is defined in `child_kept.rs` and called from `check`
in `child.rs`, spelled `child_kept::record_check_passes(`. A wiring check reads `child.rs` for
the text `record_check_passes(`, and a `reachable` check walks the source graph from
`record_check_passes` back to `run_job`, so the call must be a plain path call the graph
binds, as `child_complete::run` is today. `check` is 42 lines and the limit is 50: keep the
new code in `child_kept.rs`.

- Eligible: `kept::eligible(&stage, record.kind, cache)`, and the check is neither `at_base`
  nor `contracts`. `cache` is the value `check_cache_policy(work_dir, record)` returns
  (`child_policy.rs:22`), never `record.cache`: a merge resolver's check resolves to
  `CachePolicy::Bypass` and stores no kept pass, because the completion a handback starts
  must run every criterion (`land_stage_merge` runs no gate of its own).
- Capture the change set once, right after the first `tree.differences(record)` check and
  before any criterion runs.
- Invalidate before running: load the stored record, remove the pass of every criterion this
  check selected (`record.criteria`, or all of them), prune `trees`, and save (or
  `remove_kept` when nothing is left). A check that is killed, or whose run stops with `Err`
  before the observer saw a selected criterion (`verify/criteria/runner.rs:42-50` returns at
  the first execution error), then leaves no older pass for a criterion it was asked to
  prove again. Unselected criteria keep theirs.
- Record after acceptance ran. When the run returned `Ok` and the final
  `tree.differences(record)` reports no change, store `record_passes(..)` over the
  invalidated record. When the run returned `Err`, the final tree comparison never happens
  (`child.rs:120` returns first), so store no new pass: the invalidated record stands, minus
  the pass of any criterion whose outcome failed.
- Record nothing when the binding cannot be built (no stage base, no policy hash), when the
  change set cannot be computed or its base differs from the binding's, or when the final
  `tree.differences(record)` reports a change.
- A check of a `keeps_passes` stage that ran acceptance and stores no record, for any reason
  (not eligible, one of the cases above, a failed `save_kept`, an oversized record), calls
  `remove_kept`. The stored passes may include one this check has just seen fail, and removing
  is always safe: the next completion runs every criterion. `at_base` and `contracts` checks
  run no acceptance and leave the file alone.
- A check never skips a criterion because of a kept pass. It runs what was asked.

### Completion phases (eligible completions only)

1. Load the stored record, compute `kept = kept_indices(..)`, remove the stored file (as
   today), run every criterion not in `kept`. When one fails or the run errors, record the
   kept ones as held and fail the job. This is today's first phase.
2. Run the kept criteria that are not test-runner criteria. When one fails, record the kept
   test-runner criteria as held and fail the job.
3. Run the completion checks through `run_checks_with(.., Some(&slot))`.
4. When the checks passed: `rerun = must_run(&stored, &kept_test_runner, Evidence {
   test_runner, digests, now, vouched: slot.take().as_ref() })`. Run `rerun` through the
   ordinary acceptance runner (the pass cache may answer it); record every other kept
   test-runner criterion as vouched. When the checks failed: record the kept test-runner
   criteria as held.
5. Store `record_passes(..)` for the tree this job ran on, also when a criterion failed, but
   only once the job's tree is known not to have moved: after the second
   `tree.differences(record)` in `verify` (`child_complete.rs:144`) returned no change and
   `snapshot.validate` passed. Today `run_keeping` saves before both; a completion whose tree
   moved then stores passes for a change set they did not run on. A moved tree, a failed
   validation and every `?` exit store nothing, and the file is already removed.

Settled details of the phases:

- Phases 1 and 2 run inside what `run_completion_acceptance` calls today; phases 4 and 5 run
  in `verify` after `run_completion_checks`. Carry the state across in one value defined in
  `child_kept.rs` (the stored record, `kept`, the digests, the binding, the test-runner flags,
  `now` and its tree id), returned by phases 1 and 2 and consumed by a function for phase 4
  and one for phase 5. `verify` is 48 lines and the limit is 50: move code out as you add the
  calls.
- Phase 4's decision is a pure function in `child_kept.rs`, apart from the code that runs
  criteria: `fn last_phase(state: &.., vouched: Option<&BTreeSet<String>>) -> LastPhase`
  with `LastPhase { rerun: BTreeSet<usize>, vouched: BTreeSet<usize> }` (your names for the
  state type). The stage's acceptance requires its test by name (under Tests), because the
  job-level proof needs loom's confinement and skips inside a stage.
- `now` is computed once, before any criterion runs. When it cannot be computed or its base
  differs from the binding's, the job forgets the stored record and runs every criterion.
- "The checks passed" means `!progress.any_failed()` after `run_completion_checks` returned
  `Ok`. The checks run only when phases 1 and 2 left no failure, as today.
- A `?` exit of `verify` (a progress-recording failure from `progress.take_failure()`, an
  error from the checks) skips phase 5. Nothing is stored then and the file is already
  removed, so the next job keeps nothing; that is the intended result.
- A criterion that phase 4 runs and that fails makes the job fail after the checks passed.
  The completion checks are not run a second time.
- `slot.take()` is `None` when the impact gate did not run, erred, failed or was not
  conclusive (a degraded graph, an inconclusive group, no group). `must_run` then returns
  every kept test-runner criterion, drift or none.
- `kept::must_run(` is called from `child_kept.rs`, spelled with the module path, so the
  `reachable` check from `must_run` to `run_job` binds.

A completion that is not eligible (verdict completion, `--no-cache`, bypass, integration-verify,
knowledge stage, version 1 plan) keeps today's behaviour: it forgets the stored passes and runs
every criterion.

The two outcome summaries (both `origin: Some(RunOrigin::Kept)`, no duration, no log):

```text
  ✓ passed (kept while another check fails): <command>
  ✓ passed (kept: the impact-selected tests cover the change since it ran): <command>
```

`child_complete.rs` must end under 400 lines: move `run_keeping`, `run_in_phases`,
`run_selected`, `kept_outcome` and `forget_kept` into `child_kept.rs`.

## Tests

`kept/tests.rs` (declare from `kept.rs` with `#[cfg(test)] mod tests;`): one test per ledger
rule, including: a kept outcome keeps its original tree across two `record_passes` calls on
different trees; an unselected criterion survives a subset record; unreferenced trees are
pruned; `must_run` returns a non-test index whatever `vouched` holds; `must_run` returns every
kept index when `vouched` is `None`, an empty drift included; a pass stored without an
execution digest, and one whose execution digest differs now, must run; a path deleted since
the pass is drift; a path whose value differs only in its mode prefix is drift; `save_kept`
of an oversized record leaves no file.

`child_kept.rs` unit tests (in a sibling test file you declare, inside `kept/` or beside
`child_kept.rs` as `child_kept_tests.rs`; both are in the stage's files):

- `a_vouched_fix_reruns_no_kept_test_criterion`: `last_phase` over a state with two kept
  test-runner criteria and one kept non-test criterion already run, bound execution digests,
  a drift of one source path and `vouched = Some({that path})`: `rerun` is empty and `vouched`
  holds both test-runner indexes. The stage's acceptance requires this test's `ok` line.
- the same state with `vouched = None`, with an unvouched second drift path, and with one
  criterion's execution digest changed: `rerun` holds what the ledger rules say.
- the test-runner function, one test per clause: `cargo fmt --check && cargo test` (no),
  `cargo test --lib a::` (yes), `cargo test --features slow` (no), `cargo test -- --ignored`
  (no), `RUN_E2E=1 cargo test` (no), a criterion with `stdout_contains` (no), with
  `exit_code: 1` (no), `sh run.sh` (no).
- the change-set function: an executable file and its non-executable twin give different
  values and different tree ids; a symlink among the changed paths fails the computation.

`kept_contract_tests.rs`: `kept_only_for_eligible_jobs` asserts a check is not eligible, and
several tests build `passes` as `BTreeMap<usize, String>` or call `passes_of`. Rewrite them to
the new shape and rules; keep every other assertion.

`tests_kept.rs`: its criteria are `sh run.sh c<n> <check>`, which no adapter recognises, so
they are non-test criteria and still run before a pass.

- `a_check_neither_reads_nor_writes_the_kept_passes` is replaced by a test that a check stores
  its passes and a later failing completion holds them.
- The held summary string changes (line 143).
- Every other test keeps its assertions unless the rules above change the expected value; say
  which ones changed and why in your report.
- Add one job-level test for each of these, by name:
  - a passing check, an unrelated file committed, then a completion: the job passes, every
    `sh run.sh` criterion ran again (its counter is 2) and no outcome has origin `Kept`;
  - a check with a stored pass for a criterion still runs that criterion;
  - a check in which one criterion fails removes that criterion's pass and keeps the others;
  - a `--criterion` check whose run returns `Err` before the selected criterion produced an
    outcome leaves no pass for it, and keeps the pass of a criterion it did not select;
  - a completion whose tree moves while it runs (a criterion that writes an untracked, not
    ignored file) leaves no `kept.json`;
  - a check whose tree moves while it runs (a criterion that writes an untracked, not ignored
    file inside the checkout) leaves no `kept.json`, also when one existed before;
  - a `--no-cache` check (`CachePolicy::Refresh`) leaves no `kept.json` when one existed;
  - a check run that returns `Err` after some criteria ran still removes the pass of a
    criterion that failed.
- The counting harness at the top of the file is private; the frozen
  `kept_reuse_contract_tests.rs` carries its own copy. If you change `Fixture` in
  `tests_complete_support.rs`, keep every existing method and field as it is: that frozen file
  uses them.

`tests_kept_vouched.rs` (declare in `host_verify/mod.rs`), with this test, whose name the
integration-verify stage looks for:

`a_small_fix_keeps_the_test_criteria_the_impact_gate_vouches_for`: a fixture stage whose
worktree is a small cargo crate with no dependencies (two modules `alpha` and `beta`, each with
a sibling test file that matches the Rust test-file globs and calls its module's function by a
unique name), acceptance `cargo test --lib alpha::`, `cargo test --lib beta::` and a third
criterion no adapter recognises (`sh -c true`), under the default confinement
(`CommandConfinement::Confined`): a criterion under `inherit` has no execution digest and is
never kept past a passing job, so `tests_kept.rs`'s setting cannot be used here. The test
therefore starts with the guard the confined tests of this directory use
(`process::sandbox_probe::{confined_commands_runnable, skip_unless}`, as
`host_verify/tests_child.rs:17-27`), which fails instead of skipping under
`LOOM_TEST_REQUIRE_SANDBOX_FREE=1`. It skips inside a stage's own confinement; the operator's
strict host run after the plan is its proof. A full check job passes all three. Commit a
change to the body of the `alpha` function. Run a completion job. Assert: the job passed;
both cargo outcomes have origin `Kept` and the vouched summary; the shell criterion's outcome
has no `Kept` origin; the `impact-tests` outcome passed and its log or summary names the
`alpha` test (the witness ran). Then commit a comment line added to `Cargo.toml` and run
another completion: no acceptance outcome has origin `Kept`.

The fixture needs all of this, or the gate vouches for nothing and the test cannot pass:

- The crate is committed on the target branch before the stage branch forks, so the merge
  base holds it.
- A source-graph base layer is published for the merge base. Without one
  `build_for_worktree` returns a degraded graph (`context/worktree_graph.rs`), and k2 empties
  nothing for a degraded graph. `repo_with_base` in
  `loom/src/verify/impact_tests_tests.rs` publishes one with `reconcile_source_graph(&store,
  &graph_store, root, SourceGraphScope::Base { revision })`; publish into the store that
  `build_for_worktree` reads for the fixture's worktree, and assert
  `build_for_worktree(<worktree>).degraded.is_none()` before the first job.
- The committed tree holds a `.gitignore` with `target/` and `Cargo.lock`. The nested cargo
  writes both, and an untracked file that is not ignored changes the tree digest
  (`host_verify/digest.rs`) while the job runs: the check would record nothing and the
  completion would stop on a moved tree.
- The calls bind and the crate compiles. Follow `LIB` and `LIB_TESTS` in
  `loom/src/verify/impact_tests_tests.rs`: `src/alpha.rs` declares
  `#[cfg(test)] #[path = "alpha_tests.rs"] mod tests;`, and `src/alpha_tests.rs` has
  `use super::*;` and calls the function in a `let` outside any macro, then asserts on the
  value. Function and test names are unique in the crate. `src/alpha.rs` and `src/beta.rs`
  hold no `#[test]` and no `assert` macro, or they count as holding inline tests.
- The crate builds without warnings (CI sets `RUSTFLAGS=-Dwarnings`).
- Before the first job, run `cargo --version` through the same runner the job uses and fail
  the test with its output if it does not start.

Add to the same file, each behind the same guard and each asserting the job passed and the
named outcome has no `Kept` origin:

- the change is to a source file no test reaches: both cargo criteria run;
- the acceptance is `cargo fmt --check && cargo test --lib alpha::`: it runs after the `alpha`
  fix;
- the acceptance is `cargo test --lib alpha:: --features extra` (the fixture's manifest
  declares an empty feature `extra`): it runs;
- the acceptance is `cargo test --lib alpha::` with `stdout_contains: ["test result: ok"]`: it
  runs;
- the fixture publishes no base layer (the graph is degraded, so the gate is not conclusive)
  and the completion follows the check with no change at all: both cargo criteria go through
  the ordinary runner (origin `Ran` or `Cached`, never `Kept`);
- the `alpha` fix also sets the executable bit on a tracked script already changed in the
  stage: both cargo criteria run;
- `beta`'s only test is `#[ignore]`d and the fix is to `beta`: `cargo test --lib beta::` runs.

One test in `tests_kept.rs` (unconfined, so it runs inside a stage): under
`command_confinement: inherit` a passing check followed by a passing completion on the same
change set keeps nothing (no outcome has origin `Kept`).

Every test that uses `Fixture` is `#[serial_test::serial]`: `Fixture::new` pins `HOME` and
`XDG_CACHE_HOME` for the process (`loom/src/test_cache_env.rs`).

`verify/completion/vouch_slot_tests.rs`: `take` returns what `set` stored, then `None`;
`run_checks_with` on a stage whose impact gate errs leaves the slot unset, and so does one
whose gate returns `vouched: None`. Follow the fixtures
the existing tests under `loom/src/verify/completion/` use.

`tests_child_reuse.rs`: `a_resolvers_check_stores_no_pass_a_complete_could_reuse` stays green
unchanged. Add its kept analogue: after a merge resolver's passing check, no `kept.json` exists
for the stage.

`loom/tests/host_verification_e2e.rs:338` asserts the report line `acceptance-0 (kept)`; it
stays true. Adjust only what the new summaries change.

## Traps

- Search every reader of a passing completion result for an assumption that no outcome is
  `Kept` (`rg -n 'RunOrigin::Kept|origin' loom/src/host_verify loom/src/plan_stats`), for
  example `apply.rs`, `verdict_reuse.rs`, `history.rs`. Report what you found; fix what sits in
  your files and name anything outside them.
- `submit_coverage.rs:34` says a completion "runs every criterion". Correct the comment: a
  completion verifies every criterion, so it still answers a check request for any selection.
  The settled semantics: a check under the cache policy `Use` accepts a stored pass (the pass
  cache answers it today), so it may join a live `Use` completion and read a kept outcome,
  which the report marks `(kept)`. A `--no-cache` check asks for a run: `covers` already
  refuses it a weaker job (`strength(current.cache) >= strength(request.cache)`), and a
  `Refresh` or `Bypass` completion keeps nothing. No test covers the completion half of
  `covers`. Add two to `tests_submit.rs`: a `Use` check joins a live `Use` completion on the
  same head and tree digest; a `Refresh` check does not.
- `child_complete.rs:219` (the doc of `run_in_phases`) says a passing job has run every
  criterion on its own tree. It moves with the function; rewrite it to the phases above. The
  module doc at the top of `child_complete.rs` says the checks run only once acceptance
  passes: after your change the last acceptance phase runs after them.
- `host_verify/verdict_reuse.rs` completes a held stage from its stored passing completion
  run without a new run. That run can now hold `Kept` outcomes. It needs no change (it binds
  the run, it does not read origins); say in your report that you checked it.
- Rewrite the module doc of `kept.rs` (it says a kept pass never certifies a tree) to current
  truth.
- The nested cargo run in `tests_kept_vouched.rs` must work offline: no dependencies, no
  network, a target directory inside the fixture's TempDir. The only skip is the confinement
  guard named above; where confined commands run, a failure to start cargo fails the test.
- Files under 400 lines, functions under 50, `deny_unknown_fields` on all three record structs.

## Verify before you return

```bash
cargo test --manifest-path loom/Cargo.toml --lib host_verify::
cargo test --manifest-path loom/Cargo.toml --lib verify::completion
cargo test --manifest-path loom/Cargo.toml --lib verify::criteria
cargo test --manifest-path loom/Cargo.toml --test kept_ledger_contracts
cargo test --manifest-path loom/Cargo.toml --test host_verification_e2e
```

The first covers every `host_verify` test module, `tests_wait`, `tests_child_*`,
`tests_submit` and the frozen `kept_reuse_contract_tests` included;
`tests_complete_support.rs` is their shared fixture. Read its output for
`a_vouched_fix_reruns_no_kept_test_criterion ... ok`.

Report: files changed, the five results, whether the confined tests of
`tests_kept_vouched.rs` ran or skipped where you ran them, the tests whose expectations
changed, the readers of `Kept` outcomes you checked.
