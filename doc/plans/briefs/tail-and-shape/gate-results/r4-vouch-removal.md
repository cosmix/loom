Read doc/plans/briefs/tail-and-shape/common.md first (section "Stage `gate-results`" and the rules of the plan).

# gate-results / r4-vouch-removal

Lane: agy helium (gemini-helium), effort high. You write the first implementation; a Claude worker fixes any failing test or finding afterwards. All six workers of this stage start together. Every decision is settled below; a symbol the lists do not name that the compiler reports unused in an owned file goes too; in a file you do not own, report it.

Statements about the repository in this brief were read at eb75f61ec. Where your tree differs, the symbol names win over any description here; report the difference.

## Problem

Decision G-R8: the impact-selected tests gate no longer vouches for the changed files it covers; no later completion reads such a set. The gate itself stays: it selects the tests that reach what the stage changed, runs them and fails the completion on a regression. You delete the vouching: the slot that carried the vouched set from the gate to the host child, the set itself, the module that computed which changed files each test witnesses, and the bookkeeping of passed test names that only the set used. The adapter methods `selection_equivalent` and `selection_closed` are r2's; r3 and r6 remove the ledger that read your set (r6 its files, r3 its callers).

## Files you own (all under loom/src/verify unless a path says loom/tests)

- completion/mod.rs, completion/complete_verification_v2.rs, completion/knowledge_contract_tests.rs (one call), completion/vouch_slot_tests.rs (deleted)
- impact_tests.rs, impact_tests_tests.rs
- impact_tests/reach.rs (the `vouch` module line), impact_tests/reach/vouch.rs (deleted), impact_tests/reach/vouch_tests.rs (deleted)
- impact_tests/report.rs, impact_tests/report_tests.rs
- impact_tests/runs.rs, impact_tests/runs_tests.rs, impact_tests/scoped.rs, impact_tests/replay.rs
- impact_tests/runs_contract_tests.rs (deleted: its one contract is the vouching of a cached pass)
- loom/tests/impact_vouch_contracts.rs (deleted)

runs.rs, runs_tests.rs, scoped.rs and replay.rs are not in the plan's first list: at eb75f61ec the vouching reaches them (`Selection::{candidates, names, passed}`, `Run::Passed.passed`, `unambiguous_passes`, `scoped::has_unscoped_part`), and leaving them would leave dead fields that fail the lint. Read-only: everything under loom/src/host_verify (r3 removes its callers) and loom/src/testrun (r2). The `passed_tests` method of the adapters stays: the zero-test check in verify/criteria/zero_tests.rs still calls it.

## Settled decisions this brief rests on

- G-R8: `VouchSlot`, `ImpactOutcome::vouched`, `reach/vouch.rs` and their tests are deleted. The impact gate keeps its selection, its run, its base comparison and its notes.
- r3 calls `run_checks(&checks, sink)` with two arguments from its first step; `run_checks` exists at eb75f61ec with that signature. After your work `run_checks_with` and `run_v2_with` do not exist.
- Anchors below are by symbol; read the range again before editing.

## Steps, in order

1. **completion/mod.rs.** Delete `struct VouchSlot` and its `impl` (with the doc comment `Where a completion's impact gate leaves the files it vouches for`), the `#[cfg(test)] mod vouch_slot_tests;` lines, and `run_checks`'s one-line wrapper; rename `run_checks_with` to `run_checks` and drop its `slot` parameter and its doc line; call `complete_verification_v2::run_v2(checks, &base_branch, sink)?`. Remove imports the compiler reports unused (`Mutex`, `PoisonError`, perhaps `BTreeSet`). Delete completion/vouch_slot_tests.rs. In completion/knowledge_contract_tests.rs replace the import `run_checks_with` by `run_checks` and the call `run_checks_with(&checks, &mut |label, checked| {...}, None)` by `run_checks(&checks, &mut |label, checked| {...})` (drop the trailing `None`).
2. **completion/complete_verification_v2.rs.** Delete the `#[cfg(test)] pub(crate) fn run_v2` wrapper (with its doc comment) and rename `run_v2_with` to `run_v2`, a plain `pub(crate)` function with no `slot` parameter; in its doc comment remove "the impact gate leaves the files it vouches for in `slot`". In `run_impact_tests` drop the `slot` parameter, the two lines `// Never an empty set...` and the `if let (Some(slot), Some(vouched))` block, and the doc sentence about the slot. Drop the `VouchSlot` import. `loom/src/commands/stage/complete_verification_v2_tests.rs` calls `run_v2(&checks, "main", &mut ...)` with three arguments and stays valid.
3. **impact_tests.rs.** Delete the field `vouched` of `ImpactOutcome` (with its doc line); the line `pub use reach::vouch::{vouchable, Witnesses};`; in `check` the line `report.outcome.vouched = None;` (keep the rest of that block); in `run_with` the two lines `selection.candidates = plan.candidates;` and `selection.names = plan.names;`; in `struct Plan` the fields `candidates` and `names`; in `fn plan` the line `let candidates = vouchable(...)` and the two fields in the `Plan { ... }` literal; the type `TargetName`, the struct `WitnessTarget` and the type `TargetNames`; in `group_targets` the `names` map (`let mut names`, the `if node.kind == SourceNodeKind::Function { ... names.insert(...) }` block, and the return value: it returns `(Groups, bool)`, and `plan` destructures `let (groups, complete)`). Remove the imports the compiler reports unused.
4. **impact_tests/reach.rs** line `pub(super) mod vouch;`; delete impact_tests/reach/vouch.rs and impact_tests/reach/vouch_tests.rs. Anything in reach.rs that only vouch.rs used is reported unused by the compiler: delete it.
5. **impact_tests/report.rs.** Delete `impl Selection<'_> { fn vouched }` (the whole impl), in `Report::judge` the line `let vouched = selection.vouched();` and the field `vouched,` of the `ImpactOutcome` literal. Remove an unused `BTreeSet` import if the compiler says so.
6. **impact_tests/runs.rs.** Delete: the fields `candidates`, `names` and `passed` of `Selection` and their initialisers in `Selection::new`; the type imports `TargetName, TargetNames, Witnesses`; in `run_group` the block that computes `unscoped` and extends `self.passed` (the `let unscoped = ...` statement and the `if let Some(passed) = passed.filter(|_| !unscoped) { ... }`), keeping `self.complete &= note.is_none();`, `self.notes.extend(note);` and `self.ran.push(command);`; the function `unambiguous_passes` (with its doc comment); the field `passed` of `Run::Passed` and its four uses (`passed: adapter.passed_tests(&output)`, `passed: None` in `judge_parsed`, `passed: cached.passed.clone()` and `passed: None` in `judge_cached`), and the `Run::Passed { command, note, passed }` pattern in `run_group` (drop `passed`). Remove the `scoped` import use that only `has_unscoped_part` needed if the compiler says so (`scoped::select_command` is still used).
7. **impact_tests/scoped.rs.** Delete `pub(super) fn has_unscoped_part` with its doc comment. `split_by_scope` stays: `select_command` uses it.
8. **impact_tests/replay.rs.** In `ReplayPlan::of_selection` delete the two lines `candidates: Default::default(),` and `names: Default::default(),` of the `Plan { ... }` literal.
9. **Tests.**
   - impact_tests/runs_contract_tests.rs: delete the file and its line `mod runs_contract_tests;` in impact_tests.rs.
   - impact_tests/runs_tests.rs: delete the tests `a_cached_pass_returns_its_recorded_names`, `a_name_shared_by_two_selected_binaries_is_ambiguous_evidence`, `a_group_with_an_unscoped_part_keeps_no_passed_names` and `a_group_whose_every_part_is_scoped_keeps_its_passed_names`, with `struct Reports`, `ONE_OK` and the imports only they used; in `a_cached_pass_is_judged_by_its_recorded_count` delete the line `passed: None,` of the `Run::Passed` pattern.
   - impact_tests/report_tests.rs: in `an_accepted_failure_is_a_note_while_it_fails_exactly_as_accepted` delete the line `assert_eq!(report.outcome.vouched, None);`; rename `a_failure_reproduced_at_base_vouches_for_nothing` to `a_failure_reproduced_at_base_is_a_note`, delete its last line `assert_eq!(report.outcome.vouched, None);` and its two lines `// Another group's pass alone would support a conclusive outcome.` and `selection.ran.push("other group".into());`.
   - impact_tests_tests.rs: delete whole the tests `exit_only_and_zero_tests_vouch_for_nothing`, `cached_pass_keeps_only_the_changed_test_file`, `an_unpublished_graph_vouches_for_nothing`, `a_helper_or_ignored_witness_cannot_vouch_for_its_source`, `a_group_without_pass_names_cannot_borrow_names_from_another_group`, `a_changed_test_file_whose_functions_the_output_does_not_report_is_not_vouched` and `a_changed_test_file_whose_function_the_output_reports_is_vouched`, with `const ONE_PASS` and, when the compiler reports them unused, `struct Output` with its `impl ProbeRunner` and the imports. In `impact_selection_runs_reached_tests` delete the five lines from `let graph = build_for_worktree(&root).unwrap();` through `assert_eq!(outcome.vouched, ...);` (the `vouchable` check). In `exit_127_is_a_note`, `a_js_package_without_node_modules_is_a_note` and `an_unresolvable_target_is_a_note_not_a_failure` delete the line `assert!(outcome.vouched.is_none());`. In `an_undeclared_test_module_invalidates_otherwise_passing_groups` and `a_package_without_a_runner_invalidates_otherwise_passing_groups` delete the line `assert_eq!(result.vouched, None);` and keep their other assertions. Rename `no_group_vouches_for_nothing` to `a_change_no_package_runner_selects_runs_nothing` and delete its `vouched` line. Keep `selected` (retained tests use it).
   - Delete loom/tests/impact_vouch_contracts.rs.
10. Read the owned files for the words `vouch` and `witness` (`rg -n -i 'vouch|witness' <owned files>`) and rewrite each remaining comment or doc line to say what the code does now. A comment outside your files is reported.

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --edition 2021 --check loom/src/verify/completion/mod.rs loom/src/verify/completion/complete_verification_v2.rs loom/src/verify/completion/knowledge_contract_tests.rs loom/src/verify/impact_tests.rs loom/src/verify/impact_tests_tests.rs loom/src/verify/impact_tests/reach.rs loom/src/verify/impact_tests/report.rs loom/src/verify/impact_tests/report_tests.rs loom/src/verify/impact_tests/runs.rs loom/src/verify/impact_tests/runs_tests.rs loom/src/verify/impact_tests/scoped.rs loom/src/verify/impact_tests/replay.rs
cargo test --manifest-path loom/Cargo.toml --lib verify::impact_tests
cargo test --manifest-path loom/Cargo.toml --lib verify::completion
rg -n 'VouchSlot|vouchable|Witnesses|run_checks_with|run_v2_with|unambiguous_passes|has_unscoped_part|\.vouched' loom/src/verify loom/tests
```

The crate compiles once r3 has removed the callers in host_verify (its first step), r6 has deleted the ledger's files and r2 has removed the two adapter methods; until then a compile error in a file you do not own is theirs. The last command must print nothing from your files.

## Traps

- `impact_tests::run`, `ImpactTestsFailed`, `selection_digest`, `load_accepted` and the failure ids stay: the dispute commands read them.
- `CachedRun { tests_executed, passed }` in verify/criteria stays; only the impact gate stopped reading its `passed`.
- A deleted test that held the only assertion on a note stays alive through the line-level edits above; do not delete a test the list says to edit.

## Report

Files changed and deleted with line counts; each command above and its result; any item the compiler reported unused beyond the lists, and what you did; anything left undone.
