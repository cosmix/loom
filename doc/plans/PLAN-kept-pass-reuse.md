# Plan: Completion Re-runs Only What a Change Can Affect

Implements: none

## Overview

A standard stage runs its acceptance criteria twice or more: once in the orchestrator's
`loom check`, and again in `loom stage complete` whenever anything changed in between, because
the pass cache is keyed on the whole tree. This plan lets a check record its passes with the
stage change set they ran on, and lets a completion of a version 2 standard stage accept an
earlier pass of a test-runner criterion when its execution identity is unchanged and a
conclusive run of the impact-selected tests gate vouches for every file changed since, each
through a test the runner reports as run and passed. Criteria no test runner recognises
(formatters, linters, type checkers, scripts) still run on the final tree, and
integration-verify still runs every criterion on the merged tree. A runner adapter has to
supply two facts for a pass to be kept (which tests passed, and whether the gate's command
stands in for the criterion's). This plan implements them for `cargo test`; every other
adapter answers "cannot tell", so its criteria run at every completion as today.

## Evidence

Gate figures of the one finished plan that recorded them (three standard stages, read from the
archived plan statistics on 2026-12-09):

| Stage | Gate runs | Failed runs | Criteria run | Cached | Kept | Gate wall time |
| --- | --- | --- | --- | --- | --- | --- |
| first | 2 | 1 | 40 | 0 | 0 | 481 s |
| second | 2 | 1 | 46 | 0 | 0 | 654 s |
| third | 2 | 1 | 30 | 0 | 0 | 518 s |

Every stage ran each criterion twice and the pass cache served nothing. Read from the code:

- The pass cache key is the criterion plus a content manifest of the whole tree
  (`loom/src/verify/criteria/cache.rs:94-105`, `cache_fingerprint.rs:69-95`), so any edit voids
  every pass.
- A check job neither reads nor writes kept passes (`loom/src/host_verify/kept.rs:43-45`,
  pinned by `tests_kept.rs::a_check_neither_reads_nor_writes_the_kept_passes`).
- A completion that keeps passes re-runs all of them before it can pass
  (`loom/src/host_verify/child_complete.rs:221-241`).
- The impact-selected tests gate already runs, at every completion of a version 2 standard
  stage, the tests that reach the stage's changed files through bound graph edges
  (`loom/src/verify/impact_tests.rs:126-176`, `impact_tests/reach.rs:28-95`). It names no
  language: each test-runner adapter declares how it selects.
- The Rust extractor records no call written inside a macro invocation
  (`loom/src/context/extract/rust.rs:21-22`), so a test that calls changed code only inside
  `assert_eq!(...)` is never selected.

## Goals

- A check job records its passes; a `--criterion` re-check updates only the criteria it ran.
- After a fix, a completion runs the criteria that failed or never ran, every criterion that
  is not a test-runner criterion, the impact-selected tests, and the test-runner criteria whose
  change the impact gate does not vouch for. It keeps the other test-runner passes.
- A test-runner criterion is one whose every simple command a test-runner adapter recognises
  and declares equivalent to the gate's own command, and that declares no output expectation.
  `cargo fmt --check && cargo test`, a package script that chains a type checker before the
  runner, a criterion with `stdout_contains` or a non-zero `exit_code`,
  `cargo test --features slow`, `cargo test -- --ignored` and `RUN_E2E=1 cargo test` always
  run.
- A change the gate cannot vouch for (a manifest, lockfile, configuration or fixture file, a
  markdown or other prose file, a deleted file, a file without symbol-level graph coverage, a
  source file no test function reaches, a source file with inline tests or assertions, a
  source file that an unchanged source file with inline tests calls, a file whose reaching
  tests the runner does not report as passed, a mode-only change) re-runs the kept test
  criteria it drifts from, as today. A gate run that is not conclusive (a degraded graph, an
  inconclusive or failed group, a test the gate selected and could not hand to a runner, no
  group) re-runs every kept criterion, also on an unchanged change set. So does a criterion
  whose execution identity (environment, containment policy, executables) cannot be bound
  or has changed.
- A check removes the stored pass of every criterion it selected before it runs them, and
  stores new passes only after its tree is known not to have moved, so a killed, failed or
  interrupted re-check never leaves an older pass for a criterion it was asked to prove
  again. A completion stores its record only after its final tree comparison.
- Rust calls inside macro invocations become graph edges, so the gate selects tests that
  assert on changed code.
- Non-goals: no change to the pass cache key; no change to integration-verify, knowledge
  stages, version 1 plans, verdict completions or the operator's local completion, which run
  every criterion; no change to when the orchestrator runs `loom check`; frozen contract tests
  still run at every completion whose first two acceptance phases pass (an acceptance failure
  ends the job before the contract phase, as today); no runner name or flag in the kept-pass
  code (each adapter answers for its own command) and no file-count threshold.

## Decisions

- **The existing impact gate decides which passes hold.** A proposal to parse
  each criterion's filter and match it against changed paths was rejected: it needs a list of
  runner names and flags per language and keeps a pass silently on a wrong match. The gate
  already maps changed files to the tests that reach them for every adapter.
- **File-level vouching.** A changed source file is vouched for when a function of a test
  file other than itself reaches it through bound edges. The reaching node must be a function:
  `walk_tests` also returns file and module nodes of test files, and an `Imports` edge runs
  from the importing file node, so a test file that only imports the changed file would
  otherwise vouch for it. A second function in the same file that no bound test reaches is
  not detected; integration-verify's full suite is the backstop.
- **A witness has to have run.** A group passes when one test ran (`testrun/outcome.rs`), a
  helper function of a test file is selected like a test (the graph has no attribute to tell
  them apart) and matches nothing under `--exact`, and an ignored test is subtracted from the
  count. `vouchable` therefore returns each path with its witness functions, and the gate
  keeps a source path only when the adapter's new `passed_tests` names one of its witnesses
  in the output of its group. An adapter that cannot tell (`None`, the default), a group
  answered from the pass cache and a witness that did not run leave the path out.
- **An unchanged caller with inline tests voids the vouch.** A changed file with no inline
  test can be called by an unchanged source file whose inline tests exercise it; the gate
  never selects those tests and the kept criterion would run them. A file is vouchable only
  when no hit of its reverse walk lies in a source file that holds inline tests.
- **Source files with inline tests are never vouched for.** The gate selects tests only in
  files matching a language's test-file globs (`reach.rs:70`), so it never runs inline tests.
  A source file counts as holding inline tests when its content matches its language's
  `test_declaration` or `assertion` pattern (`testrun/languages.rs`): the Rust declaration
  pattern is `#\[(?:tokio::)?test\]` and misses `#[tokio::test(flavor = ..)]`, `#[rstest]`,
  `#[test_case(..)]` and doctests, while nearly every such test asserts. In this repository
  569 of 2546 non-test Rust files match the declaration pattern and 581 the assertion pattern,
  so the wider rule costs little. A language without a profile is never vouched for. Projects
  that write tests inline keep today's full re-run.
- **Prose is never vouched for.** No test run vouches for a markdown file, and tests read
  prose: `orchestrator/signals/delegation_doctrine_contract_tests.rs` includes `README.md`,
  and a crate that sets `#![doc = include_str!("../README.md")]` runs its README as doctests.
  A docs edit between the check and the completion re-runs the kept test criteria.
- **Vouching needs every selected test to reach a runner.** `group_targets` and `target_of`
  (`verify/impact_tests.rs`) drop a selected test whose package has no detected runner or
  whose libtest path cannot be derived, leaving only a note; the surviving groups can still
  pass. Any such drop, a degraded graph, a failed merge-base listing, a group that did not end
  in a parsed pass, a failure of any kind (accepted, pre-existing at the base or waived
  included) and a run with no group at all each make the run not conclusive.
- **Not conclusive is a different answer from "vouches for nothing".**
  `ImpactOutcome::vouched` is an `Option`. The gate returns `Ok` with a note for a degraded
  graph and an inconclusive group, and with an empty set a criterion whose change set did not
  move would be skipped on the word of a gate that proved nothing. `None` travels unchanged
  to `must_run`, which then returns every kept criterion; the ordinary runner serves an
  unchanged tree from the pass cache where the cache can bind it.
- **The ledger binds what the pass cache binds.** The review fingerprint hashes content only,
  so the ledger's change set adds each file's mode, and its tree id is computed from that
  map. A pass also stores the digest of the cache's execution identity (environment,
  containment policy, executables: `verify/criteria/cache_fingerprint.rs`), through a new
  `execution_digests` beside `contract_digests`. Where the cache refuses to bind
  (`command_confinement: inherit`, a dynamic command) the digest is `None` and the criterion
  is never kept past a passing job; it is still held while another criterion fails, as today.
- **The job-level proof needs confinement.** A consequence of the line above: the test that
  drives a check and two completions over a real crate cannot run unconfined, and loom's
  confinement does not start inside a stage's own. It skips there behind the existing guard
  and fails under `LOOM_TEST_REQUIRE_SANDBOX_FREE=1`, which the operator runs before
  installing. Inside the stage the decision is proved by the ledger contracts and by a
  required unit test of the pure function that picks the last phase's criteria.
- **A check may join a completion and read a kept outcome.** A check under the cache policy
  `Use` already accepts a stored pass from the pass cache, and
  `host_verify/submit_coverage.rs::covers` lets it join a live `Use` completion. The joined
  result marks the criterion `(kept)`. A `--no-cache` check is never answered by a weaker job
  (`strength`), and a `Refresh` or `Bypass` completion keeps nothing, so an explicit request
  to run is always run.
- **What counts as a test-runner criterion.** `testrun::registry::recognize` answers for the
  first recognised simple command of a compound (`registry.rs:22-26`), so it accepts
  `cargo fmt --check && cargo test`. Keeping such a pass would keep its formatter half. A
  criterion is a test-runner criterion only when every simple command
  `testrun::recognize::invocations` lists is recognised by an adapter and the criterion has no
  `stdout_contains`, `stdout_not_contains` or `stderr_empty` expectation and expects exit
  code 0: the impact gate evaluates none of those. Recognition alone is still too wide: the
  cargo adapter recognises any `cargo test` whatever its flags and strips a leading
  `VAR=x`, while the gate's command (`verify/impact_tests/scoped.rs`) carries no feature,
  profile, package, `--ignored` or environment. The adapter trait gains
  `selection_equivalent(argv)`, default `false`, and the cargo adapter answers it from an
  allowlist of flags that only select targets or tests. The flag knowledge stays in the
  adapter that owns the runner.
- **Macro arguments need a hook in the shared walk.** tree-sitter-rust parses a macro's
  arguments, and an attribute's, as `token_tree` nodes of raw tokens, and a query anchor skips
  anonymous tokens, so `(identifier) . (token_tree)` also matches `matches!(..)` nested in
  another macro, `x, (1, 2)` and `#[cfg(not(test))]`. A query cannot exclude them. The
  harness (`context/extract/treesitter/`) gains one hook that lets a dialect accept or name a
  call capture; the Rust extractor decides there. A false bound edge would let a file be
  vouched for by a test that never runs its code. For the same reason only macros that
  evaluate their arguments yield edges, by a fixed list of names (`assert*`, `matches`,
  `vec`, the formatting macros, `dbg`, `panic` and its kin):
  `assert!(!stringify!(compute()).is_empty())` holds the tokens of a call and never makes
  it, and a project's own macro is unknown.
- **The extractor contract is an integration test.** `context/extract/mod.rs` declares
  `#[cfg(feature = "source-graph")] pub mod rust;`, and the contract collector refuses a
  module chain with any `cfg` other than `#[cfg(test)]`
  (`verify/contracts/collection/rust/chain.rs`), so a contract file under
  `loom/src/context/extract/rust/` could never freeze. It lives in `loom/tests/`.
- **`reachable` from `run_job`.** The walk from the kept-pass code stops at
  `commands/stage/verify_host.rs::execute`, so `main` is not a usable origin, but
  `host_verify/child.rs::run_job`, the entry of every host job, is: on 2026-12-09
  `loom map --impact kept_indices` reached it at depth 5 and
  `loom map --impact reached_test_nodes` at depth 11, both through bound edges. The finished
  gate-pass-reuse plan used the same origin.
- **A kept pass keeps the change set of its real run.** Drift is always measured from the tree
  the criterion ran on, so several small fixes accumulate.
- **The pre-completion check stays.** It is the first run of the workers' combined edits, and
  it runs beside the review. All three measured stages had a failed gate run.
- **`--no-cache` remains the way to force a full completion.** `CachePolicy::Refresh` and
  `Bypass` are not eligible to keep passes (`kept.rs:43-45`).
- **Lanes.** The operator asked on 2026-12-09 for part of the backend work on
  `gpt-6.2-astra` at effort high, with Codex quota at 84% of its 7-day window. The two units
  that compute the vouched set go to codex: their rules and interfaces are pinned and their
  changes are additive. `loom subagents start` accepts the model
  (`loom/src/codex.rs:24-29`, `commands/subagents/native_start.rs:72`). The trust decision in
  the job code, the extractor change, the adapter methods and the guidance text go to Claude
  workers.
- **No knowledge-bootstrap stage.** `doc/loom/knowledge/` maps this codebase and the seams were
  traced while planning.

## Execution Diagram

```mermaid
graph LR
    kept-pass-reuse --> integration-verify
    integration-verify --> knowledge-distill
```

## Stages

### 1. kept-pass-reuse

Stage Necessity Test: one implementation stage. The six workers depend on each other only in
compile order (pinned interfaces), no file has two owners, and no checkpoint is needed between
them.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| k1-vouch-rules | which changed files a test run can vouch for | codex astra (gpt-6.2-astra, effort high) | loom/src/verify/impact_tests/reach.rs, loom/src/verify/impact_tests/reach/vouch.rs, loom/src/verify/impact_tests/reach/vouch_tests.rs, loom/src/verify/impact_tests/reach_tests.rs, loom/src/context/resolve/impact.rs, loom/src/context/resolve/tests_impact_from.rs | pinned `vouchable` signature and `Witnesses` | doc/plans/briefs/kept-pass-reuse/kept-pass-reuse/k1-vouch-rules.md |
| k2-vouch-plumbing | the gate returns the set it vouches for | codex astra (gpt-6.2-astra, effort high), after k1 | loom/src/verify/impact_tests.rs, loom/src/verify/impact_tests/runs.rs, loom/src/verify/impact_tests/runs_tests.rs, loom/src/verify/impact_tests/report.rs, loom/src/verify/impact_tests/report_tests.rs, loom/src/verify/impact_tests/replay.rs, loom/src/verify/impact_tests/changes.rs (new, optional), loom/src/verify/impact_tests/inconclusive.rs (new, optional), loom/src/verify/impact_tests_tests.rs | pinned `ImpactOutcome::vouched` (an `Option`); calls k6's `passed_tests` | doc/plans/briefs/kept-pass-reuse/kept-pass-reuse/k2-vouch-plumbing.md |
| k3-kept-reuse | kept-pass ledger, change set with modes, execution digest, check recording, completion phases, the slot that carries the vouched set | opus (loom-senior-software-engineer) | loom/src/host_verify/kept.rs, loom/src/host_verify/kept/tests.rs, loom/src/host_verify/kept_contract_tests.rs, loom/src/host_verify/store/kept.rs, loom/src/host_verify/child_kept.rs, loom/src/host_verify/child_kept_tests.rs, loom/src/host_verify/child_complete.rs, loom/src/host_verify/child.rs, loom/src/host_verify/mod.rs, loom/src/host_verify/submit_coverage.rs, loom/src/host_verify/tests_submit.rs, loom/src/verify/criteria/runner_digests.rs, loom/src/verify/criteria/cache_fingerprint.rs, loom/src/verify/criteria/cache_fingerprint_tests.rs, loom/src/verify/criteria/tests_contract_digests.rs, loom/src/verify/criteria/mod.rs, loom/src/host_verify/tests_kept.rs, loom/src/host_verify/tests_kept_vouched.rs, loom/src/host_verify/tests_child_reuse.rs, loom/src/host_verify/tests_wait.rs, loom/src/host_verify/tests_complete_support.rs, loom/tests/host_verification_e2e.rs, loom/src/verify/completion/mod.rs, loom/src/verify/completion/complete_verification_v2.rs, loom/src/verify/completion/vouch_slot_tests.rs | pinned ledger interface; reads k2's `ImpactOutcome::vouched`; calls k6's `selection_equivalent` | doc/plans/briefs/kept-pass-reuse/kept-pass-reuse/k3-kept-reuse.md |
| k4-rust-macro-calls | calls inside Rust macro invocations become edges | sonnet (loom-software-engineer) | loom/src/context/extract/rust.rs, loom/src/context/extract/rust/tests.rs, loom/src/context/extract/rust/tests_macros.rs, loom/src/context/extract/treesitter/mod.rs, loom/src/context/extract/treesitter/collect.rs, loom/src/context/extract/treesitter/collect_text.rs, loom/src/context/extract/treesitter/tests.rs, loom/src/verify/impact_tests/rust_import_tests.rs | none | doc/plans/briefs/kept-pass-reuse/kept-pass-reuse/k4-rust-macro-calls.md |
| k6-runner-evidence | adapter methods `passed_tests` and `selection_equivalent`, implemented for `cargo test` | sonnet (loom-software-engineer) | loom/src/testrun/mod.rs, loom/src/testrun/adapters/cargo_test.rs, loom/src/testrun/adapters/cargo_test/evidence.rs, loom/src/testrun/adapters/cargo_test/evidence_tests.rs, loom/src/testrun/tests.rs | pinned trait methods | doc/plans/briefs/kept-pass-reuse/kept-pass-reuse/k6-runner-evidence.md |
| k5-guidance-text | texts that say what completion runs | sonnet (loom-software-engineer) | loom/src/commands/verify_timing.rs, loom/src/commands/verify_timing_tests.rs, loom/src/orchestrator/signals/format/helpers.rs, loom/src/orchestrator/signals/v2_section_review.rs, loom/src/orchestrator/signals/v2_section_tests.rs, loom/src/orchestrator/signals/tests_doctrine_v2.rs, loom/src/orchestrator/signals/tests_doctrine_gate.rs, loom/src/orchestrator/signals/tests_doctrine_blocks.rs, skills/loom-orchestration/SKILL.md, skills/loom-usage/SKILL.md | none | doc/plans/briefs/kept-pass-reuse/kept-pass-reuse/k5-guidance-text.md |

All six start together; k2 is queued behind k1 with `--after`. k6 adds its two trait methods
with their defaults first, so k2 and k3 can call them. k3 writes the ledger and the first two
completion phases while the codex units run, and wires the last phase once
`ImpactOutcome::vouched` exists. k1 is about 4 file-sized changes and k2 about 7, each inside
one codex job. The codex units compile the library and its unit tests only
(`cargo check --lib` and `cargo check --lib --profile test`): the frozen integration tests
import `vouchable` and the ledger, which k2 and k3 export later, so `--tests` and
`--all-targets` do not compile until both have returned. The orchestrator runs the contract
targets and `cargo clippy --all-targets` after the last worker. The four frozen contract files (`loom/src/host_verify/kept_reuse_contract_tests.rs`,
`loom/tests/kept_ledger_contracts.rs`, `loom/tests/impact_vouch_contracts.rs`,
`loom/tests/macro_call_contracts.rs`) belong to the contract session and are read-only for
every worker. k3 is the longest worker, estimated at 70 minutes. With the logic
probe, one review round and its fixes the stage is estimated at 110 to 120 minutes, above the
90-minute target: the ledger, the check recording and the completion phases are one trust
decision in files that compile together, so splitting them would be a split by layer.

Risk-checklist walk:

- Lifecycle and concurrency (a second run, a subset check, a retried completion, an
  interrupted run, a tree that moves under a job, a check joining a completion):
  `criterion-check-keeps-unselected-passes`, `kept-pass-keeps-the-tree-it-ran-on`,
  `check-pass-is-held-by-a-failing-completion`, and the k3 job tests of a check whose run
  errs before its selected criterion, a check and a completion whose tree moves, and the two
  `covers` tests.
- Check-then-use and rule scope (a pass proved on one tree, used for another; a rule for test
  criteria applied to non-test criteria): `unvouched-drift-reruns-test-criterion`,
  `non-test-criterion-always-runs`, `vouch-needs-a-test-that-reaches-the-file`. The ledger
  contracts pin `must_run` alone, an inconclusive gate and a changed execution digest
  included. How a job computes the test-runner flags is pinned by one unit test per clause
  of that function (a compound command, a feature flag, `--ignored`, an environment
  assignment, an output expectation), which run inside the stage; the confined job tests in
  `tests_kept_vouched.rs` repeat them through `run_job` where confinement starts. The
  conditions that make a run not conclusive and the witness rule are pinned by the k2 unit
  tests, the adapter's two answers by the k6 unit tests.
- Evidence weaker than the claim (a pass counted for a test that did not run, a pass under
  other flags, another environment or another file mode): the witness rule, the
  `selection_equivalent` allowlist, the execution digest and the mode in the change set,
  each with the tests named above.
- External data correctness (tree-sitter's node shapes for macro arguments):
  `rust-call-inside-assert-macro-is-an-edge`, which also pins four shapes that must yield no
  edge, a call spelled inside `stringify!` among them; the worker prints the real tree before
  writing patterns.
- Reachability from the entry point: the two job-level contracts drive `run_job`, the entry
  of every host job; `reachable` checks from `run_job` cover the three new call sites, and
  `wiring` names the files they sit in. A `reachable` check from `main` is not used: the walk
  from `kept_indices` stops at `commands/stage/verify_host.rs::execute` (measured with
  `loom map --impact kept_indices --depth 40`), so the command dispatch is not a bound edge.
  A `reachable` gap has no dispute route, so the orchestrator runs `loom check kept-pass-reuse
  --static` once the workers have returned and has the call respelled if a path does not bind.
- The behaviour the stage exists to add: `vouched-drift-keeps-test-criterion`; the unit test
  `a_vouched_fix_reruns_no_kept_test_criterion` of the function that picks the last phase's
  criteria, which the stage's acceptance and integration-verify's full-suite criterion
  require by name; and at job level
  `a_small_fix_keeps_the_test_criteria_the_impact_gate_vouches_for`, which needs loom's
  confinement, skips inside a stage and is required by the operator's strict host run.
- Filesystem paths and symlinks: the record is written through the existing `save_kept`
  (`replace_file` under the stage lock); no new path.
- Process I/O volume and scale: the record is capped at `RECORD_MAX_BYTES`; an oversized
  record is dropped (a k3 unit test). Untrusted input, configuration propagation: no new
  parser and no new setting.

### 2. Integration Verification

Full suite, lint, rustdoc and format with zero tolerance; reviewers on the trust decision, the
vouch rules and the extractor change; every finding fixed or disputed. The web checks and
browser tests, the hook shell tests, `cargo audit`, `cargo deny`, `scripts/flake-check.sh` and
the macOS jobs stay with CI (`.github/workflows/ci.yml`): this plan touches no web file and
adds no dependency. The stage cannot start loom's confinement inside its own, so
`loom/tests/host_verification_e2e.rs` and the confined tests of
`loom/src/host_verify/tests_kept_vouched.rs` skip there; the operator's strict host run under
"After the plan completes" covers them.

### 3. Knowledge Distillation

Curates the stage memories and rewrites the knowledge sections this plan makes stale.

## Residual risks

- A behavioural change that breaks a test with no bound graph path to the changed file
  (dynamic dispatch, reflection, fixture injection, a call the extractor cannot bind) is not
  caught in the stage; integration-verify's full suite catches it, after dependent stages may
  have started on the merged result.
- A language without a grammar or without a test-language profile, or a file the graph holds
  only lexically, is never vouched for: those projects keep today's cost. So does a project
  with no published source-graph base layer for the stage's base, whose graph is degraded.
- Published base layers are re-extracted for every Rust file on each worktree graph build
  until they are republished, because the extractor's query digest changes. The persisted
  base view is dropped with them (`context/worktree_graph.rs::base_view`), so each build
  relinks from scratch until then.
- Only `cargo test` criteria are kept past a passing job. Every other adapter answers the
  defaults of `passed_tests` and `selection_equivalent`, so projects on other runners keep
  today's cost until their adapter implements both; knowledge-distill records it as open work.
- A changed file one of whose witnesses ran is vouched for although another test that
  reaches it was ignored, was a namesake reached only through an ambiguous call's candidate
  set, or sits in a group whose adapter reports no names.
- A source file whose tests live in many files is vouched for less often than before this
  rule set tightened: any unchanged caller with inline tests, at any depth of the reverse
  walk, voids it. In this repository 569 of 2546 non-test Rust files hold a test declaration.
- A doctest or an inline test that neither the declaration nor the assertion pattern matches
  (`#[test ]` with a space, a doctest with no `assert`) is not seen, and its file can be
  vouched for. A plain `cargo test` criterion also runs doctests, which the gate never
  selects.
- A user macro that shares a name with a listed standard macro and does not evaluate its
  arguments yields a false edge.
- A file a test reads as data (`include_str!` of a source file) and that a test function
  also reaches by a call is vouched for on the call alone.
- A kept test criterion that produced a declared `artifacts` path is not re-run; the path is
  still checked, and a missing one fails the job.

## Before `loom run`

- Run this plan after `retrieval-adoption` has completed: both edit
  `skills/loom-orchestration/SKILL.md` and files under `loom/src/orchestrator/signals/`.
- Run it alone and before these four plans, none of which is sequenced against it. Each edits
  files this plan owns and must be re-grounded once this one has merged:
  - `vm-test-devices` (`loom/src/**` and `loom/tests/**`; its line counts for
    `verify/completion/mod.rs` and `host_verify/child.rs` are stale, and this plan adds
    `VouchSlot` and `run_checks_with` to the first). BLOCKING amendment for that plan: its
    `command-boundary` stage changes what the pass cache's execution identity holds; this
    plan adds `ExecutionIdentity::digest` and `verify::criteria::execution_digests`, which
    must cover every input that stage adds to the identity, or a kept pass binds less than
    the cache again;
  - `live-test-lane` (`host_verify/mod.rs`, `child.rs`, `loom/tests/host_verification_e2e.rs`;
    its `confinement-hardening` stage removes `CommandConfinement::Inherit`, which
    `host_verify/tests_kept.rs` uses today). BLOCKING amendment for that plan: its brief
    `h2a-inherit.md` must also convert the frozen `host_verify/kept_reuse_contract_tests.rs`
    and the test this plan adds to `tests_kept.rs`, "under `inherit` nothing is kept past a
    passing job", to its `TestUnconfined` variant, and
    `execution_digests` must stay `None` for that variant. The new `tests_kept_vouched.rs`
    runs confined and needs no conversion;
  - `autonomous-recovery` (`host_verify/**`, `signals/v2_section_review.rs`,
    `skills/loom-orchestration/SKILL.md`; its new `JobKind::Land`, like `live-test-lane`'s
    `JobKind::Live`, must stay outside `kept::eligible`, which compares by equality);
  - `remove-legacy-codex-lane` (`orchestrator/signals/**`, both skill files; it sets the skill
    byte ceilings to the exact file sizes, so it counts after this plan's text edits).
- Start from a green suite. On 2026-12-09 three tests fail on the base branch, all from that
  plan's merged stages, whose integration-verify was still executing:
  `context::tests::rank_prior::plan_prose_is_demoted_by_the_plan_prior_on_top_of_the_prose_prior`,
  `context::tests::rank_prior::the_plans_directory_follows_the_configured_docs_root` and
  `only_cli_and_commands_import_commands` in `loom/tests/layering_contracts.rs`
  (`loom/src/map/quick.rs` references `crate::commands`). This plan's integration-verify runs
  the full suite and fails on them if they are still red.
- Commit this plan and `doc/plans/briefs/kept-pass-reuse/` on the base branch.

## After the plan completes

The skills and signal text are embedded in the binary; installed copies change on reinstall.
Before installing, the operator runs
`LOOM_TEST_REQUIRE_SANDBOX_FREE=1 cargo test --manifest-path loom/Cargo.toml --lib host_verify:: --test host_verification_e2e`
on a host where loom's confinement starts; no stage can. This run is the only one in which
`a_small_fix_keeps_the_test_criteria_the_impact_gate_vouches_for` and the other tests of
`tests_kept_vouched.rs` execute: a failure there means completions keep a pass they should
run, or never keep one. Compare `criteria_run`,
`criteria_cached` and `criteria_kept` in the next plans' statistics with the table above.
`criteria_kept` keeps its schema and widens in meaning: it counted passes held while another
criterion failed, and now also counts test passes a passing completion accepted without a run.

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
    - id: kept-pass-reuse
      name: "Keep unaffected test passes at completion"
      summary: "Lets loom check record its passes and lets loom stage complete skip the test criteria a small fix cannot affect, while formatters, linters and the tests that reach the change still run."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["claude", "codex"]
      working_dir: "."
      dependencies: []
      description: |
        Give kept passes the stage change set they ran on, let check jobs record them, and let a
        completion of a version 2 standard stage accept a kept test-runner pass when its
        execution identity is unchanged and a conclusive run of the impact-selected tests
        gate vouches for every file changed since. Read the plan's
        Overview, Decisions and stage 1 section (doc/plans/, by line range) before starting.
        Use parallel subagents and skills to maximize performance.

        PUBLIC SURFACE (the contract session writes against these):
        - loom::host_verify::kept (loom/src/host_verify/kept.rs), all pub:
          type TreeFiles = BTreeMap<String, String> (checkout-relative path to an opaque
          value, "<mode>:<content hash>" in production, or "deleted"; a contract test may use
          any strings);
          struct CriterionDigest { contract: String, execution: Option<String> };
          struct KeptPass { digest: CriterionDigest, tree: String };
          struct KeptPasses { binding: KeptBinding, passes: BTreeMap<usize, KeptPass>,
          trees: BTreeMap<String, TreeFiles> };
          struct StageTree<'a> { id: &'a str, files: &'a TreeFiles } (Clone, Copy);
          struct Evidence<'a> { test_runner: &'a [bool],
          digests: &'a [Option<CriterionDigest>], now: &'a TreeFiles,
          vouched: Option<&'a BTreeSet<String>> } (Clone, Copy; all fields pub);
          fn record_passes(stored: Option<KeptPasses>, binding: KeptBinding,
          digests: &[Option<CriterionDigest>], outcomes: &[CriterionOutcome],
          tree: StageTree<'_>) -> KeptPasses;
          fn must_run(stored: &KeptPasses, kept: &BTreeSet<usize>, evidence: Evidence<'_>)
          -> BTreeSet<usize>.
          KeptBinding { session_id, policy, base } and
          loom::host_verify::{CriterionOutcome, RunOrigin} exist today (CriterionOutcome has
          label "acceptance-<n>", passed, summary, log, duration_ms, origin).
          record_passes: starts from stored when its binding equals binding; a failed
          acceptance outcome removes its pass; a passed outcome with origin Kept leaves the
          stored pass and its tree untouched; a passed outcome with any other origin stores
          KeptPass { digest: digests[n], tree: tree.id }, or removes pass n when digests[n] is
          None; a criterion with no outcome keeps its stored pass; a pass whose
          digest.contract differs from that of digests[n], or for which digests[n] is None,
          is dropped; trees holds exactly the referenced change sets. A contract test passes
          digests equal to the stored ones, each with execution Some, unless it tests a drop.
          must_run: returns the indexes of kept that must run before a job may pass: every
          index whose test_runner flag is not true; every index whose pass or tree is
          missing; every index when evidence.vouched is None, whatever the drift; every index
          whose stored digest.execution is None or differs from the execution of
          evidence.digests[i] (a missing or None entry counts as differing); and every
          remaining index for which some path differs between its pass's tree files and
          evidence.now (present in only one counts) and is not in the vouched set. An index
          with no differing path, an equal Some execution digest and a Some vouched set is
          not returned.
        - loom::verify::impact_tests::vouchable(graph: &WorktreeGraph, root: &Path,
          changed: &[PathBuf], contracts: &BTreeSet<String>) -> Witnesses, pub, with
          pub type Witnesses = BTreeMap<String, BTreeSet<String>> re-exported beside it. The
          graph comes from loom::context::worktree_graph::build_for_worktree(root). Its keys
          are the changed paths (file_node_id form) a passing run of the impact-selected tests
          can vouch for; each value is the non-empty set of ids of the test-file function
          nodes that witness the path. One kind is a test file: a path under a language's test-file globs, with
          full symbol coverage, at least one function node, a test declaration in its content,
          and not a contract file. The other is any other file with full symbol coverage whose
          content holds neither a test declaration nor an assertion of its language, that a
          function of a test file other than itself reaches through bound edges, and that no
          other source file holding a test declaration or an assertion reaches. Markdown and
          other prose, manifests, lockfiles, build scripts no test reaches, source files with
          inline tests, source files an inline-test file calls, files without full symbol
          coverage and deleted files are never keys. A fixture is not compiled, and package
          names are not indexed. The spelling known to bind (LIB and LIB_TESTS in
          loom/src/verify/impact_tests_tests.rs) is a sibling test file mounted from the
          source file with #[cfg(test)] #[path = "<name>_tests.rs"] mod tests; that starts
          with use super::*; and calls the function in a let statement outside any macro. A
          bare call (no use, no path) of a name defined once in the fixture binds by unique
          name; a use of the package's own name from tests/*.rs never binds.
        - Host jobs through loom::host_verify child::run_job (crate-internal; the fixture in
          loom/src/host_verify/tests_complete_support.rs and the counting-script harness at the
          top of loom/src/host_verify/tests_kept.rs show how a job is run and how often a
          criterion ran is counted; that harness is private to tests_kept.rs, which the
          contract session may not edit, so the contract file carries its own copy). A Check
          job of a version 2 standard stage under the cache policy Use stores its acceptance
          passes in verification/<stage>/kept.json; a check with
          record.criteria = Some(vec![n]) updates only criterion n. A later completion of the
          same session reports a criterion it does not run with origin RunOrigin::Kept. The
          counting criteria are shell scripts, which no test-runner adapter recognises: a
          completion keeps one only while another criterion fails. That fixture runs under
          command_confinement: inherit, where no criterion is ever kept past a passing job;
          holding a pass while another criterion fails does not depend on it.
        - The Rust extractor, from an integration test:
          loom::context::extract::rust::RustExtractor::new() and the trait method
          loom::context::extract::SourceGraphExtractor::extract(&self, path: &Path,
          bytes: &[u8]) -> Result<FileExtraction>. FileExtraction.edges is a Vec<SourceEdge>
          (loom/src/context/source_graph/edge.rs) with pub from (the node id of the enclosing
          function), symbol (the called name) and kind (SourceEdgeKind::Calls). A call written
          inside a macro invocation's arguments yields a calls edge from the enclosing
          function, as the same call outside a macro does, when every macro around it is one
          that evaluates its arguments (assert, assert_eq, assert_ne, their debug_ forms,
          assert_matches, matches, vec, dbg, format, print, println, eprint, eprintln, write,
          writeln, panic, unreachable, todo, unimplemented). A nested macro's own name, an
          identifier separated from a parenthesised group by another token, the arguments of
          an attribute, and a call spelled inside any other macro (stringify!, a project's
          own macro) yield none.
        Contract files hold only contract tests. The three integration-test contract files
        call only the pub items above.

        WORKERS: the table in the plan's stage 1 section is authoritative. Start 2 codex
        units on gpt-6.2-astra at effort high (the operator asked for astra): k1-vouch-rules,
        then k2-vouch-plumbing with --after codex:k1-vouch-rules once k1 is admitted. In the
        same message spawn BY AGENT TYPE k3-kept-reuse as loom-senior-software-engineer and
        k4-rust-macro-calls, k5-guidance-text and k6-runner-evidence as
        loom-software-engineer, each with "Your brief: <path>. Read it in full before
        anything else." Briefs:
        doc/plans/briefs/kept-pass-reuse/kept-pass-reuse/k1-vouch-rules.md,
        k2-vouch-plumbing.md, k3-kept-reuse.md, k4-rust-macro-calls.md, k5-guidance-text.md,
        k6-runner-evidence.md
        (same directory); hand each codex unit its brief's absolute path in this worktree.
        The codex units compile with cargo check --lib and cargo check --lib --profile test
        only: the frozen loom/tests/impact_vouch_contracts.rs and kept_ledger_contracts.rs
        import items k2 and k3 export later, so no --tests or --all-targets build compiles
        before both have returned. Run the contract targets, the k1 and k2 proof commands
        that name them, and cargo clippy --all-targets after the last worker.
        Territories are disjoint; workers never spawn subagents; the frozen contract files are
        read-only for every worker. After each codex unit returns, check git status --short
        for edits outside its files, then run its proof commands (named at the end of its
        brief); a failing test or clippy finding in code codex wrote goes to a
        loom-software-engineer fix worker, never back to codex. Once every worker has
        returned, run loom check kept-pass-reuse --static before the review: it runs the
        reachable checks, which have no dispute route. A "not reachable from run_job" gap
        means a call the graph did not bind: have the fix worker spell it as the owning brief
        says (child_kept::record_check_passes(, kept::must_run(, a bare vouchable( behind
        the pub use) and run --static again.

        SKIPPED PROOF: the tests of loom/src/host_verify/tests_kept_vouched.rs need loom's
        confinement and skip inside this stage's own. Do not remove the guard and do not
        count their ok lines as proof. The in-stage proof of the keep decision is the
        ledger contracts and a_vouched_fix_reruns_no_kept_test_criterion.

        SIZE: the stage is estimated at 110 to 120 minutes, above the 90-minute target. The
        ledger, the check recording and the completion phases are one trust decision in
        files that compile together (k3, about 70 minutes); moving k4, k5 and k6 to a second
        stage would not shorten that path.

        INVARIANTS: a job passes only when every acceptance criterion either ran on the job's
        tree or holds a kept pass with an unchanged, bound execution digest whose every
        changed file since its run (content or mode) is vouched for by a conclusive
        impact-selected test run of this job; only a test-runner criterion is ever
        kept past a passing job, and a criterion is one only when an adapter recognises every
        simple command of it and answers selection_equivalent for it, and it declares no
        output expectation; a kept pass keeps the change set of the run that proved it; the
        gate's answer is None, and every kept criterion runs, when the gate failed, was
        inconclusive, ran no group, dropped a selected test without a runner or a derivable
        name, ran on a degraded graph or could not list the stage's changes, and None is
        never turned into an empty set; a source file is vouched for only through a witness
        test the runner reports as run and passed, and never when an unchanged source file
        with inline tests reaches it; prose is never vouched for; a check removes the passes
        of the criteria it selected before running them and stores a new pass only when its
        run returned Ok on an unmoved tree; a completion stores its record only after its
        final tree comparison and snapshot validation; a
        check that ran acceptance without storing its record removes the stored one; a
        check under the cache policy Use may join a live Use completion and read a kept
        outcome, and a --no-cache check never does;
        integration-verify, knowledge stages, version 1 plans, verdict completion jobs and
        --no-cache completions run every criterion (a verdict that completes a held stage
        from its stored passing run, host_verify/verdict_reuse.rs, runs nothing and inherits
        that run's outcomes, kept ones included).

        INTEGRITY: expected events. TI-edit on loom/src/host_verify/tests_kept.rs (the test
        that pinned a check leaving kept.json untouched is replaced by one that pins a check
        recording its passes; the held summary string changes). TI-edit on
        loom/src/host_verify/kept_contract_tests.rs (the record gains per-pass trees and a
        check becomes eligible; the assertions follow the new shape). Possible TI-edit on
        loom/tests/host_verification_e2e.rs, only where an assertion quotes the held summary.
        None is expected on loom/src/commands/verify_timing_tests.rs: no assertion there
        quotes the clauses that change, and the worker adds assertions without altering one.
        Paste this line into every reviewer prompt.

        GATE: run loom check kept-pass-reuse once beside the final review round; fix failures
        and re-check with --criterion <n>.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, Claude
        subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code
        auto-memory.
      files:
        - "loom/src/host_verify/kept.rs"
        - "loom/src/host_verify/kept/**"
        - "loom/src/host_verify/kept_contract_tests.rs"
        - "loom/src/host_verify/kept_reuse_contract_tests.rs"
        - "loom/src/host_verify/store/kept.rs"
        - "loom/src/host_verify/child_kept.rs"
        - "loom/src/host_verify/child_kept_tests.rs"
        - "loom/src/host_verify/tests_submit.rs"
        - "loom/src/verify/criteria/runner_digests.rs"
        - "loom/src/verify/criteria/cache_fingerprint.rs"
        - "loom/src/verify/criteria/cache_fingerprint_tests.rs"
        - "loom/src/verify/criteria/tests_contract_digests.rs"
        - "loom/src/verify/criteria/mod.rs"
        - "loom/src/testrun/mod.rs"
        - "loom/src/testrun/tests.rs"
        - "loom/src/testrun/adapters/cargo_test.rs"
        - "loom/src/testrun/adapters/cargo_test/**"
        - "loom/src/host_verify/child_complete.rs"
        - "loom/src/host_verify/child.rs"
        - "loom/src/host_verify/mod.rs"
        - "loom/src/host_verify/submit_coverage.rs"
        - "loom/src/host_verify/tests_kept.rs"
        - "loom/src/host_verify/tests_kept_vouched.rs"
        - "loom/src/host_verify/tests_child_reuse.rs"
        - "loom/src/host_verify/tests_wait.rs"
        - "loom/src/host_verify/tests_complete_support.rs"
        - "loom/src/verify/impact_tests.rs"
        - "loom/src/verify/impact_tests_tests.rs"
        - "loom/src/verify/impact_tests/reach.rs"
        - "loom/src/verify/impact_tests/reach/**"
        - "loom/src/verify/impact_tests/reach_tests.rs"
        - "loom/src/verify/impact_tests/runs.rs"
        - "loom/src/verify/impact_tests/runs_tests.rs"
        - "loom/src/verify/impact_tests/report.rs"
        - "loom/src/verify/impact_tests/report_tests.rs"
        - "loom/src/verify/impact_tests/replay.rs"
        - "loom/src/verify/impact_tests/changes.rs"
        - "loom/src/verify/impact_tests/inconclusive.rs"
        - "loom/src/verify/impact_tests/rust_import_tests.rs"
        - "loom/src/verify/completion/mod.rs"
        - "loom/src/verify/completion/complete_verification_v2.rs"
        - "loom/src/verify/completion/vouch_slot_tests.rs"
        - "loom/src/context/resolve/impact.rs"
        - "loom/src/context/resolve/tests_impact_from.rs"
        - "loom/src/context/extract/rust.rs"
        - "loom/src/context/extract/rust/**"
        - "loom/src/context/extract/treesitter/mod.rs"
        - "loom/src/context/extract/treesitter/collect.rs"
        - "loom/src/context/extract/treesitter/collect_text.rs"
        - "loom/src/context/extract/treesitter/tests.rs"
        - "loom/src/commands/verify_timing.rs"
        - "loom/src/commands/verify_timing_tests.rs"
        - "loom/src/orchestrator/signals/format/helpers.rs"
        - "loom/src/orchestrator/signals/v2_section_review.rs"
        - "loom/src/orchestrator/signals/v2_section_tests.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_v2.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_gate.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_blocks.rs"
        - "loom/tests/kept_ledger_contracts.rs"
        - "loom/tests/impact_vouch_contracts.rs"
        - "loom/tests/macro_call_contracts.rs"
        - "loom/tests/host_verification_e2e.rs"
        - "skills/loom-orchestration/SKILL.md"
        - "skills/loom-usage/SKILL.md"
      before_stage:
        - command: "rg -qF 'reuses passes on an unchanged tree' loom/src/commands/verify_timing.rs"
          exit_code: 0
          description: "the check's messages say completion reuses passes only on an unchanged tree"
      after_stage:
        - command: "rg -qU 'reuses passes on an\\s+unchanged tree' loom/src skills"
          exit_code: 1
          description: "no message or skill limits reuse to an unchanged tree, the copies wrapped across two lines included"
        - command: "rg -qF 'verifies every criterion' loom/src/commands/verify_timing.rs && rg -qF 'verifies every criterion' loom/src/orchestrator/signals/v2_section_review.rs && rg -qF 'verifies every criterion' skills/loom-orchestration/SKILL.md && rg -qF 'verifies every criterion' skills/loom-usage/SKILL.md"
          exit_code: 0
          description: "the check's messages, the review-order signal and both skills carry the new wording"
        - command: "rg -qF 'version 2' loom/src/commands/verify_timing.rs"
          exit_code: 0
          description: "the full-check message limits kept test passes to version 2 plans"
      artifacts:
        - "loom/src/host_verify/child_kept.rs"
        - "loom/src/host_verify/kept.rs"
        - "loom/src/host_verify/kept/tests.rs"
        - "loom/src/host_verify/tests_kept_vouched.rs"
        - "loom/src/verify/impact_tests/reach/vouch.rs"
        - "loom/src/verify/impact_tests/reach/vouch_tests.rs"
        - "loom/src/verify/completion/vouch_slot_tests.rs"
        - "loom/src/context/extract/rust/tests_macros.rs"
        - "loom/src/testrun/adapters/cargo_test/evidence.rs"
      reachable:
        - symbol: record_check_passes
          from: run_job
          description: "a Check host job records its passes"
        - symbol: must_run
          from: run_job
          description: "a Complete host job asks the ledger which kept criteria must run"
        - symbol: vouchable
          from: run_job
          description: "a Complete host job's impact gate computes the files it vouches for"
      wiring:
        - source: "loom/src/host_verify/child.rs"
          pattern: "record_check_passes("
          literal: true
          description: "the check job records its passes after acceptance"
        - source: "loom/src/host_verify/child_kept.rs"
          pattern: "must_run("
          literal: true
          description: "the completion phases ask the ledger which kept criteria must run"
        - source: "loom/src/verify/impact_tests.rs"
          pattern: "vouchable("
          literal: true
          description: "the impact gate computes the files it vouches for"
        - source: "loom/src/verify/completion/complete_verification_v2.rs"
          pattern: ".vouched"
          literal: true
          description: "the completion checks read the gate's vouched answer instead of dropping it"
        - source: "loom/src/host_verify/child_complete.rs"
          pattern: "run_checks_with("
          literal: true
          description: "the completion job runs its checks with the slot that receives the vouched answer"
        - source: "loom/src/host_verify/child_kept.rs"
          pattern: "execution_digests("
          literal: true
          description: "a kept pass binds the execution identity the pass cache binds"
        - source: "loom/src/host_verify/child_kept.rs"
          pattern: "selection_equivalent("
          literal: true
          description: "the test-runner flag asks the adapter whether the gate's command stands in for the criterion"
        - source: "loom/src/verify/impact_tests/runs.rs"
          pattern: "passed_tests("
          literal: true
          description: "a passed group keeps the names of the tests the runner reports as passed"
      contracts:
        - id: check-pass-is-held-by-a-failing-completion
          file: loom/src/host_verify/kept_reuse_contract_tests.rs
          scenario: "a version 2 standard stage fixture with two counting criteria (shell scripts, with a copy of the counting harness of tests_kept.rs in this file), the first passing and the second failing (test -f on a file that never exists); a full Check job runs both; an unrelated file is committed; a Complete job of the same session runs; checks the first criterion's counter is still 1 and its outcome has origin Kept while the second ran and failed"
          rejects: "a check job that leaves kept.json untouched, so the completion runs the passed criterion again while another still fails"
        - id: criterion-check-keeps-unselected-passes
          file: loom/src/host_verify/kept_reuse_contract_tests.rs
          scenario: "the same fixture with three counting criteria (two passing, the third failing); a full Check job; an unrelated file committed; a Check job whose record selects only criterion 1; a Complete job; checks criteria 0 and 1 both have origin Kept in the completion, criterion 0 ran once in total and criterion 1 twice"
          rejects: "a subset check that rewrites the stored passes from its own outcomes and drops the criteria it did not select"
        - id: unvouched-drift-reruns-test-criterion
          file: loom/tests/kept_ledger_contracts.rs
          scenario: "a KeptPasses with a pass for index 0 (digest with contract c0 and execution Some(e0)) on a tree holding src/a.rs at value h1, kept = {0}, and an Evidence with test_runner = [true], digests = [the stored digest], now holding src/a.rs at value h2, and vouched = Some(empty set), passed to must_run; checks the result is {0}; then the same with now lacking src/a.rs and with now gaining src/b.rs; then with now equal to the pass's tree files but the pass's tree key absent from trees, and with kept = {1} for which no pass is stored; checks each result is the whole kept set; then with now equal to the pass's tree files and vouched = None; checks the result is {0}"
          rejects: "a must_run that accepts a kept test-runner pass whenever one is stored, without comparing the change set it ran on with the current one, or one that reads an inconclusive gate (None) as an empty vouched set and skips a criterion whose change set did not move"
        - id: vouched-drift-keeps-test-criterion
          file: loom/tests/kept_ledger_contracts.rs
          scenario: "the same record, trees and digests with vouched = Some({src/a.rs}), passed to must_run; checks the result is empty; then with two drifted paths of which only one is vouched; checks the result is {0}; then the first case again with the evidence digest's execution set to Some(e1), with it set to None, with digests = [] and with the stored pass's execution None; checks each result is {0}"
          rejects: "a must_run that returns every kept index after any change, so a completion never skips a criterion; or one that keeps a pass proved under another environment or toolchain, or one whose execution identity was never bound"
        - id: non-test-criterion-always-runs
          file: loom/tests/kept_ledger_contracts.rs
          scenario: "a KeptPasses with passes for indexes 0 and 1 on the same tree, each with execution Some, kept = {0, 1}, and an Evidence with test_runner = [false, true], digests equal to the stored ones, a now that differs in src/a.rs and vouched = Some({src/a.rs}), passed to must_run; checks the result is {0}; then test_runner = [] (no flag known); checks the result is {0, 1}"
          rejects: "a must_run that applies the vouched-change rule to every kept criterion, so a formatter or linter pass is accepted for a tree it never ran on"
        - id: kept-pass-keeps-the-tree-it-ran-on
          file: loom/tests/kept_ledger_contracts.rs
          scenario: "record_passes called with a stored record holding pass 0 on tree t1, the same binding, digests equal to the stored ones (Some for both indexes, each with execution Some), outcomes where acceptance-0 passed with origin Kept and acceptance-1 passed with origin Ran, and tree t2; checks pass 0 still references t1, pass 1 references t2 and trees holds both; then record_passes again with an acceptance-0 outcome that failed; checks pass 0 and tree t1 are gone"
          rejects: "a record_passes that stamps every passed criterion, kept ones included, with the current tree, so files changed before the last job are never compared again"
        - id: vouch-needs-a-test-that-reaches-the-file
          file: loom/tests/impact_vouch_contracts.rs
          scenario: "a TempDir git repository, committed, holding a Rust crate (Cargo.toml, build.rs, src/lib.rs declaring modules covered, inline, orphan, shadowed and caller; src/covered.rs with a uniquely named function and the line #[cfg(test)] #[path = \"covered_tests.rs\"] mod tests; src/covered_tests.rs starting with use super::*; and holding one #[test] function that calls the functions of covered.rs, inline.rs and shadowed.rs, each in a let statement outside any macro, the last two by a bare call with no path; src/inline.rs with a uniquely named function and a #[test] function of its own; src/orphan.rs with a uniquely named function nothing calls; src/shadowed.rs with a uniquely named function; src/caller.rs with a function that calls the function of shadowed.rs by a bare call and a #[test] function of its own) and notes.md; the graph built with build_for_worktree; vouchable called with every one of those paths except src/caller.rs, plus src/gone.rs (never created), as changed and no contract file; checks the result's keys contain src/covered.rs and src/covered_tests.rs, that the value for src/covered.rs is not empty, and that the keys contain none of src/inline.rs, src/orphan.rs, src/shadowed.rs, src/gone.rs, src/lib.rs, build.rs, Cargo.toml and notes.md"
          rejects: "a vouchable that accepts every changed file the graph parsed with symbols, whether or not a test function reaches it, or one that vouches for a source file holding inline tests the gate never runs, or for a file an unchanged source file with inline tests calls"
        - id: rust-call-inside-assert-macro-is-an-edge
          file: loom/tests/macro_call_contracts.rs
          scenario: "a Rust source extracted with RustExtractor::new().extract(Path::new(\"src/lib.rs\"), bytes): a function compute under the attribute #[cfg(not(test))], and a function hidden, and a test function that binds a local named pair and whose only uses of compute are assert_eq!(compute(2), 4) and assert!(matches!(compute(3), 6)), whose only mention of hidden is assert!(!stringify!(hidden()).is_empty()), and that also holds vec![1, 2] and assert_eq!(pair, (1, 2)); checks the extraction holds a calls edge from the test function with symbol compute, and no calls edge whose symbol is hidden, matches, stringify, pair, vec or not"
          rejects: "an extractor that skips macro arguments, so a test that asserts on changed code has no edge to it and is never selected; or one that reads every identifier before a parenthesised token group as a call; or one that records a call spelled inside a macro that never evaluates it, so a test witnesses code it does not run"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - "web/node_modules/.bin/markdownlint-cli2 skills/loom-orchestration/SKILL.md skills/loom-usage/SKILL.md"
        - "web/node_modules/.bin/markdownlint-cli2 skills/loom-orchestration/SKILL.md skills/loom-usage/SKILL.md 2>&1 | rg -q 'markdownlint-cli2 v'"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::"
          timeout_secs: 1800
          stdout_contains: ["a_vouched_fix_reruns_no_kept_test_criterion ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::criteria"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::impact_tests"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::completion"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::goal_backward"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib context::extract"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib context::resolve"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test edge_quality_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::verify::timing"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::v2_section"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test host_verification_e2e"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test check_timing_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200

    - id: integration-verify
      name: "Integration Verification"
      summary: "Runs the full suite on the merged tree, reviews the rule that lets completion skip a test criterion, and confirms a small fix keeps the unaffected test passes through a real check and completion."
      stage_type: integration-verify
      skills: ["loom-rust"]
      working_dir: "."
      dependencies: ["kept-pass-reuse"]
      description: |
        Final verification after all stages. Verify FUNCTIONAL INTEGRATION as well as passing
        tests. NEVER Claude Code auto-memory.
        CONTEXT: read the plan's Overview, Decisions, Residual risks and stage sections by line
        range (doc/plans/), loom memory show --all, doc/loom/knowledge/INDEX.md and only the
        relevant sections.
        LOGIC PROBE: before loom check and the reviewers, one logic prober over the plan's
        changed files in logic-risk areas (review-loop step 0); its ## Probe Report goes into
        exactly one first-round reviewer brief, the reviewer covering those files. INVARIANTS:
        a job passes only when every acceptance criterion either ran on the job's tree or
        holds a kept pass with an unchanged, bound execution digest whose every changed file
        since its run (content or mode) is vouched for by a conclusive impact-selected test
        run of this job; a criterion no test-runner adapter recognises is never kept past a
        passing job; a kept pass keeps the change set of the run that proved it; the gate's
        answer is None, and every kept criterion runs, when the gate failed, was
        inconclusive, ran no group, dropped a selected test without a runner or a derivable
        name, ran on a degraded graph or could not list the stage's changes; a source file
        is vouched for only through a witness test the runner reports as run and passed,
        and never when an unchanged source file with inline tests reaches it; only a
        test-runner criterion (every simple command recognised by an adapter that answers
        selection_equivalent for it, no output expectation) is kept past a passing job;
        prose is never vouched for; a check removes the passes of the criteria it selected
        before running them; a job stores passes only for a tree it knows did not move; a
        check that ran acceptance without storing its record removes the stored one;
        integration-verify, knowledge stages, version 1 plans, verdict completion jobs and
        --no-cache completions run every criterion.
        BUILD & TEST (zero tolerance, fix ALL warnings and errors): run loom check
        integration-verify once (full suite, clippy as errors, rustdoc, format).
        CODE REVIEW: spawn parallel loom-code-reviewer subagents: (1) the kept flow in
        loom/src/host_verify (kept.rs, child_kept.rs, child.rs, child_complete.rs): every path
        by which a completion can pass with a criterion it did not run, how the test-runner
        flag of a criterion is computed (a compound command, an output expectation, the
        adapter's selection_equivalent), the execution digest and the mode in the change
        set, any place a None vouched answer could become an empty set, the order of the
        phases, what is stored after a failed, killed or interrupted job and after a tree
        that moved, a check that could not store its record; (2) the vouch rules and their
        plumbing in loom/src/verify/impact_tests, loom/src/verify/completion and
        loom/src/testrun: each exclusion, the inline-test caller rule, the witness rule and
        cargo's passed_tests parsing (ignored, should-panic, several binaries), the
        selection_equivalent allowlist (a flag that changes what is built or selected and
        is on the list is a finding), each condition that must give None (a dropped
        selected test and a run with no group included), path normalisation between the
        vouched set and the change-set keys; (3)
        the Rust extractor change and its harness hook: false edges (nested macro names,
        attribute arguments, patterns, a macro outside the evaluating list), effect on
        reachable checks and unwired-file
        detection, that every other dialect extracts as before; (4) test coverage and the
        guidance text (writing style per CLAUDE.md.template Rule 19, byte ceilings
        unchanged): confirm the job-level tests the k3 brief names exist and assert what
        their names say. Fix every finding with an engineer agent; every finding is fixed or
        disputed, never deferred.
        SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; resolve each one
        implemented with loom memory resolve <id> --outcome implemented --reason <what changed>.
        FUNCTIONAL: the test that drives real jobs,
        a_small_fix_keeps_the_test_criteria_the_impact_gate_vouches_for (a check job and two
        completion jobs over a real cargo crate), needs loom's confinement and SKIPS in this
        stage; its ok line proves nothing here and the operator's strict host run after the
        plan executes it. The full-suite criterion instead requires the ok line of
        a_vouched_fix_reruns_no_kept_test_criterion, the unit test of the function that
        picks the last phase's criteria. Read both tests. Confirm the job-level one has no
        skip but the confinement guard, asserts the fixture's graph is not degraded,
        asserts origin Kept for both cargo criteria and a run for the shell criterion after
        a source fix, that the impact-tests outcome names the alpha test, and no Kept
        origin after a manifest change; confirm its negative siblings exist (a compound
        command, a feature flag, an output expectation, a degraded graph on an unchanged
        change set, a mode-only change, an ignored witness). Record in loom memory that the
        operator's strict run is still owed. Then, with the binary the full-suite criterion built (the installed loom on
        PATH still has the old extractor, so this is the one use of
        ./loom/target/debug/loom), run ./loom/target/debug/loom map --impact <function> on a
        function of this repository that a test calls only inside assert_eq! (find one with
        rg) and record in loom memory whether the test now appears; if the sandbox refuses
        the command, record that and rely on the selection test in
        loom/src/verify/impact_tests/rust_import_tests.rs.
        Record discoveries to loom memory for knowledge-distill, including any knowledge file
        the tree contradicts: loom memory note "stale-knowledge: ...".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
          stdout_contains: ["a_vouched_fix_reruns_no_kept_test_criterion ... ok"]
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Records how completion decides which criteria to re-run and corrects the knowledge sections this plan makes stale."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; lean on the memories and keep code spot-reads
        narrow.
        START with loom memory pending --group; read the plan's Overview, Evidence, Decisions,
        Residual risks and stage sections by line range, and the knowledge sections they touch.
        CORRECTIONS FIRST: apply every stale-knowledge: memory in place with loom knowledge
        replace-section <file> "<heading>" "<body>", never with loom knowledge update.
        KNOWN STALE SECTIONS to rewrite to current truth:
        - architecture/verification-v2-gates.md "Kept Passes After a Failed Completion": a
          pass names the change set it ran on; check jobs record passes; the completion
          phases; which kept passes a passing completion accepts without running; rename the
          heading to match and fix the links to it (the same file near "Child Run", and
          concerns/stage-throughput-followups.md).
        - architecture/verification-v2-gates.md "Check Timing Refusals in Standard Stages" and
          "Verification v2 Gates: Order, Owners, and What Each Gate Reads": what a completion
          runs after a fix round.
        - architecture/verification-v2-gates.md "Impact-Selected Tests: Selection, Base
          Comparison, Observed Record": the vouched answer (None against an empty set), the
          witness rule and its conditions; Rust calls inside macros that evaluate their
          arguments are edges (drop the advice to write fixture calls outside macros).
        - wherever knowledge describes the test-runner adapter trait or the pass cache's
          execution identity: the two new adapter methods, and that a kept pass binds the
          same identity through execution_digests.
        - concerns/stage-throughput-followups.md "Keeping Passes Proved Only by a Check": the
          question is settled; replace the section, under a new heading, with what remains
          open.
        - patterns/stage-lifecycle-and-verification.md "Testing the Pass Cache, Kept Passes
          and Gate History", and any line rg -n 'runs every criterion|kept from the last'
          doc/loom/knowledge README.md finds that the new behaviour makes false (the README's
          --no-cache sentences stay true).
        NEW ENTRIES: a mistakes entry on the measured cost (three stages, every criterion run
        twice, nothing cached) and why moving or dropping the pre-completion check would not
        have helped; a concerns entry listing the plan's Residual risks, with the open work
        that every adapter but cargo-test answers the defaults of passed_tests and
        selection_equivalent, and that the job-level tests of tests_kept_vouched.rs run only
        where loom's confinement starts.
        Then curate mistakes, patterns, decisions and conventions via loom knowledge update.
        TIER ROUTING: findings of about 40 lines or fewer go inline in the tier-1 file; larger
        ones go to loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary and
        link.
        Update the README where it describes loom check, loom stage complete or kept passes.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic,
        then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome
        promoted|merged|discarded|deferred right after the write that used it; finish with
        loom memory pending --strict and resolve whatever it lists.
        LAST, if this stage removed structural issues, ratchet the baseline:
        loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
        - command: "rg -q '^## Kept Passes After a Failed Completion' doc/loom/knowledge/architecture/verification-v2-gates.md"
          exit_code: 1
        - command: "rg -q '^## Keeping Passes Proved Only by a Check' doc/loom/knowledge/concerns/stage-throughput-followups.md"
          exit_code: 1
      files: ["doc/loom/knowledge/**", "README.md"]
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-09: Claude opus, Codex gpt-6.2-astra; 1 round, review addressed
