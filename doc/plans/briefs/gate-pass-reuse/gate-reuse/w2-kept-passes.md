# W2: kept passes across completion runs

Tier: `loom-software-engineer` (sonnet). Starts, beside W3, after W1 has reported (you use `RunOrigin::Kept`).

Line numbers are as of authoring; locate code by the symbol named beside them.

Compile fact: after the contract freeze, `loom/src/host_verify/mod.rs` declares `#[cfg(test)] mod kept_contract_tests;`, which names `crate::host_verify::kept`, and `loom/src/commands/plan/verify.rs` declares the breadth contract module, which names `dry_run_breadth` (W3's module). The crate's lib test target (`cargo test --lib`, `cargo check --all-targets`) compiles only once both `kept.rs` and `dry_run_breadth.rs` exist. Your first step is `loom/src/host_verify/kept.rs`. While W3's module is missing, `cargo check --lib` is the compile check; a `cargo test` that fails only on the unresolved `dry_run_breadth` module is not your error: carry on with the next step and rerun later. Never create `dry_run_breadth.rs`. W1 could not compile test code: add `duration_ms: None, origin: None` to any in-crate `CriterionOutcome` literal W1 missed (the first test-target compile shows them) and name the file in your report.

## Goal

When `loom stage complete` fails and the stage session runs it again after a fix, the second host
job first runs only the acceptance criteria that did not pass in the first one. While any of them
still fails, the passes of the first job are kept and not run. Once every one of them passes, the
job runs the kept criteria on its own tree too (decision 10), so a completion that passes has run
every criterion on the tree it certifies. Everything after acceptance (contracts, impact-selected tests, goal-backward checks,
after-stage, the review gate at apply) runs as it does today.

## Decisions already made (do not reopen)

1. The pass cache key (`loom/src/verify/criteria/cache.rs:94-105`) does not change.
2. Kept passes exist only between completion jobs. A `loom check` JOB never reads or writes
   `kept.json`. A `loom check` request that joins a running completion of the same tree
   (`(JobKind::Complete, JobKind::Check) => true` in `loom/src/host_verify/submit_coverage.rs`)
   reports that completion's result, kept lines included; that coverage rule does not change.
3. Eligible: a job with `kind == JobKind::Complete` of a `StageType::Standard` stage with
   `plan_version == 2`, whose `record.cache` is `CachePolicy::Use`. `eligible` tests the kind by
   equality and never by exclusion: sibling plans add `JobKind::Live` and `JobKind::Land`. Not
   eligible: integration-verify, knowledge and knowledge-distill stages, version 1 plans,
   `JobKind::VerdictComplete`, `CachePolicy::Refresh` (`--no-cache`) and `CachePolicy::Bypass`.
   The operator's local completion (`loom/src/commands/stage/acceptance_runner.rs`) is untouched.
4. A stored pass is kept only when all of these equal the stored values: the job's `session_id`,
   the policy hash (`snapshot.policy`), the stage's merge base (`stage_base(&tree.git, work_dir)`,
   `loom/src/verify/contracts/changes.rs:30`), and the criterion's contract digest at the same index.
5. A criterion `cache::is_cacheable` refuses (`$`, `git`, `mktemp`, a URL, an ignored path) is
   never kept: its digest is `None`. The pass cache's other refusals (commands under
   `CommandConfinement::Inherit`, an unresolved executable or environment identity, granted memory
   journals; `loom/src/verify/criteria/cache_fingerprint.rs`, `runner.rs`) do NOT make a criterion
   unkept: they guard a cache key shared across sessions and trees, and a kept pass never leaves
   its session.
6. `kept.json` always describes the stage's latest completion run. An eligible Complete job saves
   it after its acceptance phase, also when that phase returned an error (from the outcomes
   recorded so far). A Complete or VerdictComplete job of a version 2 standard stage that is NOT
   eligible (verdict completion, `--no-cache`, bypass), and an eligible job that cannot build its
   binding (`stage_base` error), removes `kept.json` before its acceptance phase and saves nothing:
   without the removal, a pass kept in run 1 survives a `--no-cache` run 2 in which that criterion
   failed, and run 3 keeps it. Other stages and kinds never touch the file. No other cleanup hook:
   a new session id makes the stored file inert, and the next eligible Complete job overwrites it.
7. A kept criterion that is not confirmed (decision 10) is recorded as an outcome with
   `passed: true`, `origin: Some(RunOrigin::Kept)`, `duration_ms: None`, `log: None` and summary
   `  ✓ passed (kept from the last completion run): <command>`. The session's list line reads
   `✓ acceptance-<n> (kept)`; it appears in the report of a failed completion (`wait_report`'s
   `finished_text`). A passed completion's result holds no kept outcome, and the relay prints only
   how the daemon applied it, as today (`loom/src/commands/stage/complete_relay.rs` is unchanged).
   The criteria that ran in the first phase are recorded first, then the kept indexes in ascending
   order (each recorded as kept or run in the confirmation phase); the result lists every
   acceptance criterion exactly once.
8. A pass the pass cache served to the completion (origin `Cached`) IS stored by `passes_of`: it
   was proved on that run's exact tree. A pass proved only by a `loom check` on another tree never
   reaches a completion and so is never kept.
9. The kept-pass tests through the host job run with the fixture stage's command confinement
   resolved to `Inherit` (`resolve_confinement(stage.sandbox.command_confinement, plan)` in
   `acceptance_config`, `loom/src/host_verify/child.rs`) and never call
   `confinement_unavailable`. Every existing `run_job` test returns early where loom's confinement
   cannot start (`confinement_unavailable`, `loom/src/host_verify/tests_child.rs:26`), which is the
   case inside a stage session and inside a criterion, so a confined test would pass by skipping at
   every gate. The confined end-to-end test (`loom/tests/host_verification_e2e.rs`, guarded by
   `skip`) proves the flow only on a host run with `LOOM_TEST_REQUIRE_SANDBOX_FREE=1`.
10. A kept pass never certifies a tree. No binding field proves that a criterion's inputs are
   unchanged: two criteria can read one fixture, and the fix that makes the second pass can make
   the first fail with the session, policy, merge base and both digests unchanged; no language-wide
   tool knows which files a criterion reads. So when every acceptance criterion of the first phase
   passed (also when the first phase ran none), the job runs the kept indexes on its own tree in a
   confirmation phase, with the same config (the pass cache may answer them for this exact tree),
   and records their outcomes with origin `Ran` or `Cached`. Kept outcomes are recorded only when
   a first-phase criterion failed or the first phase returned an error; that job fails, so it
   certifies nothing. The saving is the kept criteria not run in each failing retry.

## Public surface (frozen contracts call exactly this)

New module `loom/src/host_verify/kept.rs`, declared `pub mod kept;` in `loom/src/host_verify/mod.rs`:

```rust
/// What a set of kept passes is valid for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptBinding {
    pub session_id: String,
    pub policy: String,
    pub base: String,
}

/// The acceptance criteria that passed in a stage's latest completion run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptPasses {
    pub binding: KeptBinding,
    /// Criterion index to contract digest.
    pub passes: BTreeMap<usize, String>,
}

/// Whether a job may keep passes at all (decision 3).
pub fn eligible(stage: &Stage, kind: JobKind, cache: CachePolicy) -> bool;

/// The criterion indexes whose stored pass still holds (decision 4). Empty when `stored` is `None`
/// or its binding differs from `binding` in any field.
pub fn kept_indices(
    stored: Option<&KeptPasses>,
    binding: &KeptBinding,
    digests: &[Option<String>],
) -> BTreeSet<usize>;

/// The passes a finished acceptance phase leaves behind: every outcome labelled `acceptance-<n>`
/// with `passed == true` whose `digests[n]` is `Some`, kept ones included. Failed outcomes, labels
/// that are not acceptance labels and indexes past `digests` are left out.
pub fn passes_of(
    binding: KeptBinding,
    digests: &[Option<String>],
    outcomes: &[CriterionOutcome],
) -> KeptPasses;

/// Whether the kept criteria must run now (decision 10): every outcome labelled `acceptance-<n>`
/// in `outcomes` passed; true when there is none. Other labels are ignored.
pub fn confirm_kept(outcomes: &[CriterionOutcome]) -> bool;
```

The frozen contract file is `loom/src/host_verify/kept_contract_tests.rs`. Read it first; never
edit it. A wrong contract is reported to the main agent, who disputes it.

## Files you own

- `loom/src/host_verify/kept.rs` (new), `loom/src/host_verify/tests_kept.rs` (new)
- `loom/src/host_verify/store/kept.rs` (new) and the `mod`/`pub use` lines in `loom/src/host_verify/store.rs`
- `loom/src/host_verify/child_complete.rs`, `loom/src/host_verify/child.rs`, `loom/src/host_verify/wait_report.rs`
- `loom/src/host_verify/tests_wait.rs` (one added test)
- `loom/src/host_verify/tests_child.rs` and `loom/src/host_verify/tests_complete_support.rs`: fixture parameters only (plan version, acceptance list, command confinement, job kind); existing callers keep their behaviour; W1 has finished with `tests_complete_support.rs`
- `loom/src/verify/criteria/runner.rs`, `loom/src/verify/criteria/mod.rs`
- `loom/src/verify/criteria/tests_contract_digests.rs` (new), declared `#[cfg(test)] mod tests_contract_digests;` in `loom/src/verify/criteria/mod.rs`
- the `pub mod kept;` and `#[cfg(test)] mod tests_kept;` lines of `loom/src/host_verify/mod.rs` (W1 has finished with that file)

Read-only: `loom/src/host_verify/apply*.rs`, `loom/src/verify/criteria/cache*.rs`, `loom/src/commands/**`.

## Steps

1. **`kept.rs`.** Write this first. The four functions above are pure. `eligible` reads `stage.stage_type` and
   `stage.plan_version`. Parse an acceptance label with a small private function that inverts
   `acceptance_label` (`loom/src/host_verify/child_progress.rs:15`, `format!("acceptance-{index}")`).

2. **Digests.** In `loom/src/verify/criteria/runner.rs` add, and export from
   `loom/src/verify/criteria/mod.rs` beside `run_acceptance_with_config`:

   ```rust
   /// The contract digest of every acceptance criterion as this config would run it, by index;
   /// `None` for a criterion the pass cache refuses.
   pub fn contract_digests(
       stage: &Stage,
       working_dir: Option<&Path>,
       config: &CriteriaConfig,
   ) -> Vec<Option<String>>
   ```

   Build each criterion exactly as the loop in `run_acceptance_with_config` does (lines 34-67; locate
   the loop by that symbol): the same `CriteriaContext`, `expanded_setup`,
   `zero_test_guard = stage.plan_version == 2`, the same confinement value, then
   `prepare_criterion(...)` and `prepared.contract.digest()`
   (`loom/src/verify/criteria/cache_contract.rs:102`, visible inside `verify::criteria`). If the loop
   passes a `CommandBoundary` instead of a confinement value (a sibling plan merged first), pass the
   same value. Return `None` only when `cache::is_cacheable(command, acceptance_dir)` is false, using
   the same arguments `run_with_cache` passes it (`runner.rs:192-247`); the pass cache's other
   refusals do not make a digest `None` (decision 5). Read lines 34-67 to see where the confinement
   and network values come from and share that code with the loop through a private helper, so the
   two cannot drift. `runner.rs` is 349 lines: if the file would pass 400, move the new function
   and the helper to a new `loom/src/verify/criteria/runner_digests.rs` (you own it) and make
   `prepare_criterion` and `expanded_setup` `pub(super)`.

   Parity test in `loom/src/verify/criteria/tests_contract_digests.rs`: `contract_digests` equals
   `prepare_criterion(..).contract.digest()` for each index, and the digest changes when the setup,
   the timeout or `plan_version` changes.

3. **Store.** New `loom/src/host_verify/store/kept.rs` with `use super::*;` as
   `loom/src/host_verify/store/slots.rs` does:

   ```rust
   pub(crate) fn save_kept(work_dir: &Path, stage_id: &str, kept: &KeptPasses) -> Result<()>;
   pub(crate) fn load_kept(work_dir: &Path, stage_id: &str) -> Result<Option<KeptPasses>>;
   pub(crate) fn remove_kept(work_dir: &Path, stage_id: &str) -> Result<()>;
   ```

   File: `verification/<stage>/kept.json`. Write with `create_dirs` then `replace_file`
   (`loom/src/host_verify/store_fs.rs:52,59`), read with `read_json` as `load_current` does
   (`store.rs:82`). All three take `lock_stage` for the duration, as `save_current` callers do; read
   `store.rs:69-96` for the lock order and do not take the lock twice on one path. `read_json`
   (`store_fs.rs:112`) returns `Err` on malformed JSON, so `load_kept` maps the parse error itself:
   a file that does not parse loads as `Ok(None)`; an I/O or symlink error stays `Err`, and the
   caller logs it with `tracing::warn!` and treats it as no stored passes. `remove_kept` treats a
   missing file as `Ok`. Check `STORE_FILES` (`store.rs:37`) and
   `loom/src/host_verify/store/retention.rs`: `kept.json` must survive `prune_jobs` and must not be
   listed as a job directory by `job_ids`; add it wherever stage-level file names are enumerated.
   Declare `mod kept;` and `pub(crate) use kept::{load_kept, remove_kept, save_kept};` in `store.rs`.

4. **The Complete job.** `loom/src/host_verify/child_complete.rs`, `verify` (lines 93-136). Today:

   ```rust
   run_static_phase(&stage, &tree, work_dir, record.cache, progress)?;
   run_acceptance(&stage, &tree, work_dir, record.cache, progress)?;
   progress.take_failure()?;
   ```

   Replace the middle line with a call to a new private function in the same file (or in
   `kept.rs` when `child_complete.rs`, 258 lines, would grow past 400) that:

   1. when `!kept::eligible(&stage, record.kind, record.cache)`: if the stage is a version 2
      standard stage and `record.kind` is `Complete` or `VerdictComplete`, calls `store::remove_kept`
      (log an error with `tracing::warn!`, never fatal) before `run_acceptance`; every other stage
      and kind runs `run_acceptance` as today and touches nothing; then returns;
   2. builds the `CriteriaConfig` (`acceptance_config` in `child.rs:160-187`, plus
      `with_memory_journals` as `run_acceptance` does) and calls `contract_digests`;
   3. builds `KeptBinding { session_id: record.session_id.clone(), policy: snapshot.policy.clone(), base: stage_base(&tree.git, work_dir)? }`;
      a `stage_base` error calls `store::remove_kept`, runs every criterion (log it with
      `tracing::warn!`) and saves nothing; it never fails the job;
   4. loads `store::load_kept` (a load error is logged with `tracing::warn!` and treated as no
      stored passes) and computes `kept_indices`;
   5. runs the remaining indexes through the same config with `.with_only(Some(remaining))`
      (`loom/src/verify/criteria/config.rs:200`); when `remaining` is empty it runs nothing
      (`check_selection` rejects an empty set, `config.rs:212`);
   6. when that run returned `Ok` and `kept::confirm_kept(&progress.outcomes())` holds and the kept
      set is not empty, runs the kept indexes through the same config with
      `.with_only(Some(kept))` (the confirmation phase, decision 10); otherwise records the
      outcome of decision 7 for each kept index through `progress.record(outcome, None)`, in
      ascending index order;
   7. holds the `Result` of the last phase that ran, saves
      `passes_of(binding, &digests, &progress.outcomes())` whatever that `Result` is, then returns
      it; a save error is logged, never fatal.

   `Progress` has no reader for outcomes short of `take_outcomes` (which empties it): add
   `pub(super) fn outcomes(&self) -> Vec<CriterionOutcome>` that clones under the lock
   (`loom/src/host_verify/child_progress.rs`, W1 has finished with it; this one method is yours).
   `run_acceptance` in `child.rs:143-154` gains a parameter or a sibling function for the selection;
   `child.rs` is 345 lines, so keep the addition under 40 lines or place it in `child_complete.rs`.
   The command text for the kept summary is `stage.acceptance[index].command()`.

5. **The report.** `loom/src/host_verify/wait_report.rs`, `finished_text` (lines 103-155), the list
   line at 118-127: append ` (kept)` when `outcome.origin == Some(RunOrigin::Kept)`. Nothing parses
   that line (searched `loom/src`, `loom/tests`, `loom-hooks`, `skills`, `web/src`); two tests assert
   it by `contains` (`tests_wait.rs:226,248`) and stay green.

6. **Tests** in `loom/src/host_verify/tests_kept.rs`, built on the harness of
   `loom/src/host_verify/tests_child_reuse.rs` (read it first). `tests_child::Fixture`
   (`loom/src/host_verify/tests_child.rs`, struct at about line 37) hard-codes `plan_version: 1` in
   its private `stage()` and its `job()` builds a `JobKind::Check` record; `tests_complete_support.rs`
   has `Fixture::new(stage_type, plan_version)` with the acceptance fixed to `["true"]`. Extend one
   of them (you own both for this) so a test can build a version 2 Standard stage with a given
   acceptance list, command confinement `inherit` and a `JobKind::Complete` record. First confirm a
   version 2 Complete job with `["true"]` passes on that fixture; if a completion check (contracts,
   impact tests, goal-backward) cannot pass there, assert on the acceptance outcomes, their origins
   and the counter files, never on `result.passed`, and report which check failed. The tests never
   call `confinement_unavailable` and never skip (decision 9); if the Complete path cannot run
   unconfined in the fixture, report that instead of adding a skip. "Fixed" between two jobs means
   committing the file the failing command tests for (`test -f fixed`), never editing the command
   (an edit changes the digest and the policy hash).
   - criteria `[pass, test -f a, test -f b]`: the first Complete job fails; after `a` is committed a
     second job in the same session runs indexes 1 and 2 only, index 2 still fails, and index 0 is
     reported with origin `Kept` (its counter unchanged); after `b` is committed a third job runs
     index 2, then runs 0 and 1 in the confirmation phase (both counters move), reports no `Kept`
     origin, and passes;
   - shared-input regression: criteria `[test ! -f flag, test -f flag]`: the first job fails on
     index 1; after `flag` is committed the second job runs index 1 (passes), runs index 0 in the
     confirmation phase, records it failed with origin `Ran`, and fails;
   - positive case: criteria `[pass, test -f fixed]`: after `fixed` is committed the second job runs
     index 1, confirms index 0 (counter moves), and passes with both origins `Ran` or `Cached`;
   - the same sequence with a different `session_id` on the second job runs both;
   - changing criterion 0's command between the jobs runs both;
   - `--no-cache` (`CachePolicy::Refresh`) on the second job runs both;
   - an integration-verify stage and a version 1 standard stage never write `kept.json`;
   - every criterion kept (acceptance all passed, a completion check failed): the second job runs
     an empty first phase, confirms every criterion (every counter moves) and still runs the
     completion checks;
   - `kept.json` holding garbage is ignored and overwritten;
   - Use, then `CachePolicy::Refresh` in which criterion 0 fails, then Use runs criterion 0 again;
   - a `VerdictComplete` job between two eligible jobs leaves nothing kept;
   - the acceptance labels of every result are exactly `acceptance-0..n`, each once, first-phase ones first;
   - a passed job's result never holds an outcome with origin `Kept`;
   - a criterion that ran has origin `Ran` and a `duration_ms`;
   - a `stage_base` failure runs everything and leaves no `kept.json`.
   Prove "ran" by a command with a side effect in the test's temporary directory (a counter file),
   as the reuse tests do. One test in `tests_wait.rs` asserts `✓ acceptance-0 (kept)`.

## Acceptance for this unit

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets --message-format short
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_kept
cargo test --manifest-path loom/Cargo.toml --lib host_verify::kept_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_child_reuse
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_wait
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_outcome_facts
cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::
```

These commands compile only once W3's `loom/src/commands/plan/verify/dry_run_breadth.rs` exists; until then `cargo check --manifest-path loom/Cargo.toml --lib --message-format short` is the compile check. Rerun the list when W3's module is in place.

## Invariants (the prober and reviewers check these)

- A criterion that failed in the previous run is never kept.
- A passed completion has run (or had the pass cache answer for its exact tree) every acceptance criterion.
- A pass is kept only for the same session, policy hash, merge base and contract digest.
- A `loom check` job never reads or writes `kept.json`; an integration-verify or knowledge stage never does; a `VerdictComplete` or `--no-cache` completion of the stage removes it.
- After a completion that is not eligible, the next eligible one keeps nothing.
- The stored file is replaced as a whole after each eligible acceptance phase; a crash between the run and the save leaves the older file, whose binding still decides its validity.
- The job's `result.json` lists every acceptance criterion once, kept or run; first-phase outcomes precede the kept indexes.
- A kept pass never certifies a tree: a job records a `Kept` outcome only when a first-phase criterion failed or the first phase errored; otherwise the kept criteria run on the job's tree before the job can pass.

## Traps

- The source graph binds a call only when it is written from `crate::` or through a `use` import,
  never as `super::x::f(...)`. The stage has a reachability check from `run_job` to `kept_indices`:
  import it with `use crate::host_verify::kept::{confirm_kept, kept_indices};` (or call them fully
  qualified); the stage checks `confirm_kept` from `run_job` too. The
  reachability check itself is unbounded, but `loom map --impact kept_indices` needs `--depth 6`
  to show `run_job`.
- `finish()` computes `passed` from the outcomes: a kept criterion that is not recorded disappears from the result.
- Kept outcomes carry no log; pass `None` as the output so no empty log file is written.
- No compatibility code for an older `kept.json` shape: an unparsable file is ignored.
- File limit 400 lines, function limit 50 lines; run `cargo fmt --manifest-path loom/Cargo.toml --all`.
- Never run the whole suite; the commands above only.

## Report

Files changed, each command and its result, where the acceptance selection was placed, anything in
the frozen contract file you believe is wrong (with the reason), anything unresolved.
