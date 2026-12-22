Read doc/plans/briefs/verification-core/common.md first (decision D2.5, part c, and the rules). Then this brief. Every decision is settled below: if one is not, or the tree contradicts a statement, stop and report; change nothing on your own.

# verification-skeleton / w6-unproven-mark

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you. You add one trait method, one constant, two record fields and the lines that fill them. Other workers of this stage edit other files beside you; none shares a file with you.

Statements about the repository were read at commit 62beb743c. Plan 1 (`PLAN-tail-and-shape`) ran before you and rewrote `host_verify/history.rs`, `plan_stats/record.rs` and `plan_stats/gates.rs`: the names below are the ones plan 1 pins (`GateCriterionRun.by_name: Option<u32>`, `GateStats.reruns_by_name`, `reruns_whole`, `gate_stats`, `history::record_ended`). Run `loom map --outline` on each file you own and read the ranges again. A name you do not find: stop and report the name you found.

## Why

Eight adapters of this plan get a parser for failed-test names that was written from the runner's documented output and never run against the runner: rspec, gradle, maven, sbt, phpunit, pest, swift-test, mix-test (decision D2.5 c, "unproven"). Such a parser can name the wrong tests while its count agrees. A continued gate run then executes tests that pass, and the check holds a pass it did not earn until the confirming run of integration-verify. The user must see which results rest on such a parser, and the statistics must count them. You build the three shared pieces; stage `check-concurrency` writes the line the user reads, and stage `stats-export` exports the count.

## Files you own

- loom/src/testrun/mod.rs
- loom/src/host_verify/history.rs
- loom/src/host_verify/tests_history.rs
- loom/src/host_verify/history_contract_tests.rs
- loom/src/plan_stats/record.rs
- loom/src/plan_stats/gates.rs
- loom/src/plan_stats/tests_gates.rs
- loom/src/plan_stats/gates_contract_tests.rs
- loom/src/plan_stats/tests_files.rs
- loom/src/commands/status/ui/tui/plan_overview_tests.rs
- loom/src/commands/status/web/model_tests_plan_stats.rs
- loom/src/host_verify/results.rs
- loom/src/host_verify/results_tests.rs
- loom/src/host_verify/child_results.rs (the one `CriterionFact` literal)
- web/src/api/schema-gates.ts
- web/src/api/fixtures/plan-stats-snapshot.json
- web/src/components/plan-overview/sample-record.ts

The last three are web files; touch them only as step 5 says. Two of the Rust test files were frozen contracts of plan 1 (`history_contract_tests.rs`, `gates_contract_tests.rs`): you add the new field to their struct literals and change no assertion; the stage's INTEGRITY paragraph names the two edits.

## Steps

1. **loom/src/testrun/mod.rs.** Beside the trait, add:

```rust
/// Adapters whose `failed_tests` parser was written from the runner's documented
/// output and has not been run against the runner. Remove a name here, and the
/// "Unproven:" line at the top of its `adapters/<stem>/failed.rs`, when a real
/// capture of that runner's failure output is among its fixtures.
pub const UNPROVEN_FAILED_PARSERS: [&str; 8] = ["rspec", "gradle", "maven", "sbt", "phpunit", "pest", "swift-test", "mix-test"];

/// First words of the note a gate outcome's summary carries, as its second line,
/// for a rerun by name that rests on such a parser. For a reader only: the
/// history line and the report take the fact from `CriterionFact::unproven`.
pub const UNPROVEN_RERUN_MARK: &str = "rerun by name from an unproven parser";
```

   and in `trait TestRunnerAdapter`, after `failed_tests`:

```rust
/// Whether this adapter's `failed_tests` was proven against real output of its
/// runner. `false` for the adapters in [`UNPROVEN_FAILED_PARSERS`]: a rerun by
/// name that rests on them is marked in the gate report and counted.
fn failed_tests_proven(&self) -> bool {
    !UNPROVEN_FAILED_PARSERS.contains(&self.name())
}
```

   No adapter overrides it. The eight names are the values `name()` returns for those adapters: check each with `rg -n '"<name>"' loom/src/testrun/adapters/<stem>.rs` and stop if one differs.
2. **loom/src/host_verify/history.rs.** `GateCriterionRun` gains, after `by_name`, `pub unproven: bool` with `#[serde(default, skip_serializing_if = "std::ops::Not::not")]` and a doc line: true for a rerun by name that rested on an unproven parser. In `acceptance_runs` (called by `record_ended`), where each `GateCriterionRun` is built from an outcome and its fact: `unproven: fact.is_some_and(|fact| fact.by_name.is_some() && fact.unproven)`. The fact is data: `results.rs` `CriterionFact` gains `#[serde(default, skip_serializing_if = "std::ops::Not::not")] pub(crate) unproven: bool` after `by_name` (doc: the rerun by name rested on an unproven parser), and its literals in `child_results.rs`, `results_tests.rs` and `tests_history.rs` gain `unproven: false`. Never search a summary for the mark: a failure excerpt can quote it, and a long command can push it past the summary's cap. Nothing sets the fact before stage `check-concurrency` merges, so the field is false until then.
3. **loom/src/plan_stats/record.rs.** `GateStats` gains, after `reruns_whole` and before `slowest`, `pub reruns_unproven: Option<u32>` with `#[serde(default, skip_serializing_if = "Option::is_none")]` and the doc line: reruns by name that rested on an unproven parser; `None` in a record written before the counter existed, which is "not recorded" and never zero. Keep `deny_unknown_fields`.
4. **loom/src/plan_stats/gates.rs.** `gate_stats` is exactly 50 lines at 1d0bfb57d, the limit, so one more field in its literal passes it. Move the `GateStats { .. }` literal into `fn empty_stats() -> GateStats` with `reruns_unproven: Some(0)` (a record this build writes recorded the counter, zero included) and call it. In `count_criterion`, in the `Some(count)` arm of `match criterion.by_name`, add: `if criterion.unproven { stats.reruns_unproven = stats.reruns_unproven.map(|n| n.saturating_add(1)); }`. That function also stays at or under 50 lines.
5. **Literals.** Add `unproven: false` to every `GateCriterionRun` literal and `reruns_unproven: None` to every `GateStats` literal the compiler names (at 1d0bfb57d: `history.rs`, `history_contract_tests.rs`, `plan_stats/gates.rs`, `gates_contract_tests.rs`, `tests_gates.rs`, `tests_files.rs`, `plan_overview_tests.rs`, `model_tests_plan_stats.rs`; list them again with `rg -l 'GateStats \{|GateCriterionRun \{' loom/src loom/tests`). A literal in a file that is not in your list above: stop and report it, edit nothing there. Where a test compares the whole result of `gate_stats` with a literal, its expected value becomes `reruns_unproven: Some(0)`; that is a change of an expected value the new field forces, and you name each such test in your report. Two literals decide what a pinned file holds, and both take `None`: `server_gates()` in `model_tests_plan_stats.rs` (two tests there require the serde output of `fixture_record()` to equal `web/src/api/fixtures/plan-stats-snapshot.json`; `None` is skipped, so the snapshot stands), and every literal of a hand-built record. Only the value `gate_stats` itself returns is `Some`. After plan 1 every `GateStats` literal also carries `retired_kept: None` and the field order ends `reruns_whole`, `reruns_unproven`, `slowest`, `retired_kept`. `web/src/components/plan-overview/gate-time.contract.test.tsx` pins example values (`PINNED_GATES`) that plan 1 keeps equal to the Rust pinned example: it is not yours; if it fails, report it and change nothing in it. Web: add the optional number `reruns_unproven` to the gate schema in `web/src/api/schema-gates.ts`, written as plan 1 wrote `reruns_whole` there but optional; change `plan-stats-snapshot.json` and `sample-record.ts` only if a test that pins them fails, and then by adding the one key.
6. **Tests you write** (in `loom/src/plan_stats/tests_gates.rs` and `loom/src/host_verify/tests_history.rs`; names pinned):
   - `a_rerun_on_an_unproven_parser_is_counted_apart`: a `Continued` run with three acceptance outcomes, two with `by_name: Some(2)` of which one has `unproven: true`, one rerun whole: `reruns_by_name 2`, `tests_by_name 4`, `reruns_unproven Some(1)`.
   - `a_record_without_the_counter_reads_as_not_recorded`: the JSON text of a `GateStats` as plan 1's binary writes it (no `reruns_unproven` key) parses with `reruns_unproven == None`, and serialises without the key.
   - `the_history_line_takes_the_mark_from_the_run_facts` (tests_history.rs): an ended job whose fact has `by_name: Some(1)` and `unproven: true` gives `unproven: true`, with a summary cut before the note too; `by_name: Some(1)` and `unproven: false` with a summary that quotes `UNPROVEN_RERUN_MARK`, and `by_name: None`, give `false`; a line with `unproven: false` serialises without the key.

## Commands (scoped; run nothing wider)

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
cargo test --manifest-path loom/Cargo.toml --lib plan_stats::
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_history
cargo test --manifest-path loom/Cargo.toml --lib testrun::tests
bun run --cwd web test src/api
rustfmt --edition 2021 <each .rs file you edited>
```

The crate compiles only when the stage's other workers have returned too; run the tests then.

## Report

Files changed with lines added and deleted; each literal site; each test whose expected value changed and why; any literal outside your files; any name of plan 1 you found different.
