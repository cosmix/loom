# k2-vouch-plumbing: the impact gate reports what it vouches for

Lane: codex, `gpt-6.2-astra`, effort high. Unit id `k2-vouch-plumbing`, started with
`--after codex:k1-vouch-rules`. You write code and unit tests. You run at most the two compile
checks under Done; the orchestrator runs the tests after you return. No git command, no path
under `.loom/`.

## Goal

Unit k1 wrote `vouchable` in `loom/src/verify/impact_tests/reach/vouch.rs`: which changed files a
test run can vouch for, each with the test functions that witness it. You call it from the
impact-selected tests gate, keep a path only when the run shows a witness of it ran and passed,
report `None` whenever the run proved less than a full pass of every selected test, and return
the result in `ImpactOutcome::vouched`. Worker k3 carries it from there to the completion job.
A set that is too large lets a broken stage complete, so every doubt removes a path or the
whole answer.

Every change you make is additive: the crate compiles when you finish, and no existing caller
changes behaviour.

## Files you own

- `loom/src/verify/impact_tests.rs` (379 lines)
- `loom/src/verify/impact_tests/runs.rs` (396 lines), `runs_tests.rs`, `report.rs`,
  `report_tests.rs`
- `loom/src/verify/impact_tests/replay.rs` (it builds a `Plan` literal in
  `ReplayPlan::of_selection`, so a new `Plan` field needs a value there)
- `loom/src/verify/impact_tests_tests.rs`
- New, only if you need the room: `loom/src/verify/impact_tests/changes.rs` (for `Changes`,
  `merge_base_changes` and `stage_changes` moved out of `impact_tests.rs`) and
  `loom/src/verify/impact_tests/inconclusive.rs` (for the `Inconclusive` type moved out of
  `runs.rs`). A moved item keeps its path through a re-export (`pub use changes::stage_changes;`,
  `pub(super) use inconclusive::Inconclusive;`), so no file outside this list changes.

Read only: `loom/src/verify/impact_tests/reach.rs` and `reach/vouch.rs` (k1 wrote them in this
stage, so the base layer does not show them: open the files),
`loom/tests/impact_vouch_contracts.rs` (frozen), every `*_contract_tests.rs` under
`loom/src/verify/` (frozen contracts of earlier plans: `bind_refusal_contract_tests.rs`,
`accepted_contract_tests.rs` and `verify/environment_contract_tests.rs` call `Selection::new`
and `Report::judge`), everything under `loom/src/host_verify/` and
`loom/src/verify/completion/` (worker k3 owns both), `loom/src/testrun/**` (worker k6 adds
`TestRunnerAdapter::passed_tests` there, pinned below).

## Entry points

- `run`, `check`, `Changes::list`, `run_with` and `plan` in `loom/src/verify/impact_tests.rs`.
  `check` lists the changes under the checkout root (`checkout_git(working_dir).work_tree()`),
  calls `run_with(&check, &graph, &changes.paths)`, and pushes `changes.note` onto the report
  afterwards; the note is `Some` when the merge-base listing failed and the graph's own
  changes were used. `plan` computes `contracts`, calls `reached_test_nodes`, notes a degraded
  graph, and returns `Plan { root, groups, notes }`.
- `group_targets` and `target_of` in the same file turn selected nodes into runner targets. A
  selected node whose package has no detected runner, and a function whose libtest path cannot
  be derived, are dropped with a note; no group is made for them.
- `Selection::new(root, runner, notes)` and `Selection::run_group` in
  `loom/src/verify/impact_tests/runs.rs`: each group ends `Run::Passed { note, .. }`,
  `Run::Inconclusive` (a note) or `Run::Failed`. `Run::Passed.note` is `Some` only for a pass
  that rests on the exit code because the adapter's output was not parsed. A group passes when
  at least one test ran (`testrun/outcome.rs::classify`): a selected name that matched nothing
  and an ignored test do not fail it. `judge_cached` answers a group from the pass cache with
  no runner output at all.
- A scoped cargo group runs `cargo test <target> -- --exact <name>...`
  (`testrun/adapters/cargo_test.rs:151-163`). A helper function of a test file is selected like
  a test (the graph cannot tell them apart), gets a libtest path, and matches nothing.
- `Report::judge(selection, accepted, base)` and `Report::into_outcome` in
  `loom/src/verify/impact_tests/report.rs`: a failure matching an accepted dispute, or one that
  also fails at the base, becomes a note. `ImpactOutcome` is built in one place, inside
  `judge`.
- `run_impact_tests` in `loom/src/verify/completion/complete_verification_v2.rs` is the one
  production reader of `ImpactOutcome`. It reads `ran` and `notes` by field, so a new field
  does not break it; worker k3 changes it to keep `vouched`.

## The interface (pinned: worker k3 compiles against it)

```rust
// loom/src/verify/impact_tests.rs (k1 declared `pub(super) mod vouch;` inside reach.rs)
pub use reach::vouch::{vouchable, Witnesses};

pub struct ImpactOutcome {
    pub ran: Vec<String>,
    pub notes: Vec<String>,
    /// Checkout-relative paths of the stage's changed files this run vouches for.
    /// `None` when the run was not conclusive: it then vouches for nothing, and a caller
    /// must not read that as "nothing changed".
    pub vouched: Option<BTreeSet<String>>,
}

// loom/src/testrun/mod.rs, a provided method of `TestRunnerAdapter` (worker k6 adds it; until
// it exists, leave the one call for last and keep the crate compiling)
/// The names of the tests this output reports as run and passed, in the form
/// `select_command` takes them; `None` when the adapter cannot tell.
fn passed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> { None }
```

`Selection::new`, `Report::judge`, `run_with`, `run` and `check` keep their signatures: frozen
tests outside your files call the first two.

The call to `vouchable` is a bare `vouchable(` inside `plan` in
`loom/src/verify/impact_tests.rs`. A wiring check reads that file for the text, and a
`reachable` check walks the graph from `vouchable` back to `host_verify::child::run_job`
through `plan`, so the call must sit in a function that chain already reaches and must be
spelled as a bare call behind the `pub use`.

## Rules

`plan` computes the candidates, `vouchable(graph, &root, changed, &contracts)`, right after
`reached_test_nodes`, with the `contracts` set it already holds and the checkout root the
`changed` paths are relative to (confirm that `Plan::root` is that directory; `check` derives
it with `checkout_git`). `Plan` carries them with one fact: whether the selection is complete.

`ImpactOutcome::vouched` is `Some` when ALL of these hold, and `None` otherwise:

- the merge-base listing succeeded (`Changes::note` is `None`); set `None` in `check`, where
  the note is added;
- the graph is not degraded;
- the selection is complete: no selected node was dropped by the no-runner branch of
  `group_targets`, and `target_of` returned `None` for no `SourceNodeKind::Function` node (the
  underivable libtest path, and any other `None` for a function). A file or module node a
  libtest runner cannot name is no drop;
- at least one group ran;
- every group ended `Run::Passed` with `note: None`: no `Run::Inconclusive` group (missing
  environment, no `select_command`, exit 127, a runner error, a timeout, no test selected, a
  refusal by the environment), no pass on the exit code alone;
- no group failed, whatever became of the failure afterwards: an accepted dispute, a failure
  that also fails at the base, a base that could not run and a waived failure all give `None`.
  Read this from the selection before `judge` turns failures into notes.

When it is `Some`, it holds these candidates and no other:

- every key of `vouchable` whose path is a test file (rule 1 of k1): each of its function
  nodes was handed to a runner by exact name, or the selection would not be complete;
- a rule 2 key only when at least one of its witness nodes has a runner target whose name is
  in the list `passed_tests` returned for the output of that target's group. A group whose
  adapter returns `None`, a group answered from the pass cache (no output), a witness that is
  a helper function, an ignored test and a name that matched nothing are no evidence, and the
  path is left out. Keep the node id to target name mapping where `group_targets` builds the
  targets; `Run::Passed` carries the passed names (`Option<Vec<String>>`) beside its note.
  Call the adapter in `runs.rs`, spelled `.passed_tests(`: a wiring check reads that file
  for the text `passed_tests(`.

A conclusive run can therefore vouch for nothing (`Some` of an empty set).

## Constraints the graph cannot show you

- Carry each fact as data: a flag set where the note is inserted today, from `plan` to
  `run_with`, and from `Selection` through `Report` to the outcome. Never derive it by
  matching note text.
- `ImpactOutcome` has exactly one construction, in `report.rs`; `rg -n 'ImpactOutcome \{'
  loom/src` confirms it.
- `impact_tests.rs` is 379 lines and `runs.rs` 396. Files stay under 400 lines and functions
  under 50, with a 10% margin because `cargo fmt` runs after you. Move code into the two new
  files named above before adding to a full file.
- `loom/src/verify/impact_tests_tests.rs` has a comment above `LIB_TESTS` saying the Rust
  extractor does not look inside macro arguments. Another worker makes that false in this
  stage: reword it to say the fixture keeps its calls outside macros so it does not depend on
  macro-argument edges.
- Literal braces inside `format!` are doubled. A placeholder such as `<n>` in a doc comment
  goes in backticks. `cargo clippy --all-targets -- -D warnings` must stay clean.

## Unit tests to write

`runs_tests.rs`, `report_tests.rs` or `impact_tests_tests.rs` (its `repo_with_base` fixture
publishes a base layer, so the graph is not degraded, and `select` runs `run_with` with a
recording runner):

- each of these gives `vouched: None`: an inconclusive group (the `NotFound` runner), an
  exit-code-only pass, a group that selected no test, a degraded graph (a repository with no
  published base layer), a failed merge-base listing, an accepted failure, a failure that also
  fails at the base, a selected function whose libtest path cannot be derived (a test file no
  `mod` declares), a selected node whose package has no runner, a change that reaches no test
  (no group);
- a clean run of one group over `repo_with_base`, with a recording runner whose output names
  every selected test as passed, carries exactly the keys of `vouchable`;
- two changed source files, one reached by a test the output reports as passed and one whose
  only witness the output does not report (run it three ways: reported as ignored, a helper
  function no line names, an adapter whose `passed_tests` is `None`): `vouched` is `Some` and
  holds the first path only;
- a group answered from the pass cache vouches for no rule 2 path.

## Done

`cargo check --manifest-path loom/Cargo.toml --lib` and
`cargo check --manifest-path loom/Cargo.toml --lib --profile test` pass. Never add `--tests` or
`--all-targets`: the frozen `loom/tests/kept_ledger_contracts.rs` imports the ledger worker k3
is still writing. The orchestrator then runs
`cargo test --manifest-path loom/Cargo.toml --lib verify::impact_tests` and
`cargo test --manifest-path loom/Cargo.toml --test impact_vouch_contracts`. Report: files
changed, the compile result, where each fact travels, any rule you could not implement as
written.
