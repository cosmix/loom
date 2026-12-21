Read doc/plans/briefs/tail-and-shape/common.md first (section "Stage `gate-results`" and the rules of the plan).

# gate-results / r5-gate-counters

Lane: agy helium (gemini-helium), effort high. You write the first implementation; a Claude worker fixes any failing test or finding afterwards. All six workers of this stage start together. Every decision is settled below; if one is not, stop and report it instead of choosing.

Statements about the repository in this brief were read at eb75f61ec. Where your tree differs, the symbol names win over any description here; report the difference.

## Problem

Decision G-R9: the plan's statistics must say which gate runs were first, continued, confirming, forced or answered from a recorded result, how many checks were executed, held and answered, how many seconds went on executing checks that already held a pass, how many failed tests were rerun by name against criteria rerun whole, and how long a job waited for a slot. At eb75f61ec `GateStats` has one counter for this, `criteria_kept`, which counted the kept-pass ledger's output and goes. You extend the per-run history line, replace the counter and update the web schema and the fixtures that pin it.

## Files you own

- loom/src/host_verify/history.rs, loom/src/host_verify/tests_history.rs, loom/src/host_verify/history_contract_tests.rs (add the new fields to its two literals)
- loom/src/plan_stats/record.rs, loom/src/plan_stats/gates.rs, loom/src/plan_stats/gates_contract_tests.rs, loom/src/plan_stats/tests_gates.rs, loom/src/plan_stats/tests_files.rs
- loom/src/plan_stats/publish.rs (the version check of `read_record`, nothing else), loom/src/plan_stats/tests.rs and loom/src/global_stats/tests.rs (one assertion each, step 3)
- loom/src/commands/status/ui/tui/plan_overview_tests.rs, loom/src/commands/status/web/model_tests_plan_stats.rs
- web/src/api/schema-gates.ts, web/src/api/fixtures/plan-stats-snapshot.json, web/src/components/plan-overview/sample-record.ts, web/src/components/plan-overview/gate-time.contract.test.tsx

Read-only: loom/src/host_verify/results.rs (r1), loom/src/plan_stats/build.rs (reads `history::read` and calls `gate_stats`), web/src/api/plan-stats-fixture.test.ts (reads the snapshot fixture; run it).

## Settled decisions this brief rests on

- G-R9: the child writes the job file `run-facts.json` (r1's `RunFacts`, `CriterionFact`); `history::record_ended` keeps its signature and reads it; a job answered from a recorded result carries the job file `recorded-from` (written by gate-autorun, decision C2).
- `RunClass` (r1, `crate::host_verify::results::RunClass`: `First`, `Continued`, `Confirming`, `Forced`, `Answered`; serde lowercase).
- Wording holds for any language and runner; no test runner is named in the code or the tests you write.

## Pinned APIs you consume (r1, `crate::host_verify::results`)

```rust
pub(crate) struct RunFacts { pub(crate) class: RunClass, pub(crate) criteria: Vec<CriterionFact> }
pub(crate) struct CriterionFact { pub(crate) label: String, pub(crate) held_pass: bool, pub(crate) by_name: Option<u32> }
pub(crate) fn load_run_facts(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<RunFacts>>;
```

## Steps, in order

1. **history.rs.** `GateRun` gains `class: RunClass` and `waited_secs: i64`; `GateCriterionRun` gains `held_pass: bool` (`#[serde(default, skip_serializing_if = "std::ops::Not::not")]`, as `duration_ms` is written) and `by_name: Option<u32>` (`#[serde(default, skip_serializing_if = "Option::is_none")]`). The two run fields are required: no default, no reader for a line without them. In `record_ended` (signature unchanged):
   - `facts` = `results::load_run_facts(work_dir, &record.stage_id, &record.id)`; an error is logged with `tracing::warn!` and gives `None`.
   - `answered` = `store::load_job_file(work_dir, &record.stage_id, &record.id, RECORDED_FROM_FILE)` is `Ok(Some(_))`, with a private `const RECORDED_FROM_FILE: &str = "recorded-from";` and a comment that it is the name `host_verify::submit::recorded` writes (gate-autorun) and that the seam test pins both. An error reading it is logged and counts as not answered.
   - `class` = `RunClass::Answered` when answered, else `facts.class`, else `RunClass::First` (a job that wrote no facts executed nothing a record could have held; comment it).
   - `waited_secs` = the whole seconds from `record.queued_at` to `record.started_at`, never below zero, and zero when `started_at` is `None`.
   - Each `GateCriterionRun` takes `held_pass` and `by_name` from the fact with the same label, else `false` and `None`.
2. **plan_stats/record.rs, gates.rs.** `GateStats` drops `criteria_kept` and has these fields in this order (all `u32` except `slowest` and the three `i64` fields `wall_secs`, `wait_secs` and `held_pass_secs`): `runs`, `failed`, `wall_secs: i64`, `runs_first`, `runs_continued`, `runs_confirming`, `runs_forced`, `runs_answered`, `wait_secs: i64`, `criteria_run`, `criteria_cached`, `criteria_held`, `criteria_answered`, `held_pass_secs: i64`, `reruns_by_name`, `tests_by_name`, `reruns_whole`, `slowest`. Keep `deny_unknown_fields` and the doc comment style; one doc line per new field saying what is counted. Archived records stay readable (operator's decision of 2026-12-20, the one exception to "no reader for an older shape", common.md G-R9): each of the twelve new counters carries `#[serde(default)]`, and a last field `#[serde(default, skip_serializing, rename = "criteria_kept")] pub retired_kept: Option<u32>` reads the retired key of a record written before this stage and is never written; its doc comment says so and names the decision. Schema version 1 is read as well (operator's decision of 2026-12-20, the second half of the same exception; facts read at 30ecfcef1). The build writes version 2 and at the stage base refuses every other version, while every record archived before the version changed is version 1. Between the two versions one field was added and made required, `WorkingStats.agy` (a fourth array beside `main`, `subagent` and `codex`); `ModelStats.lane` gained the value `agy`, which a version 1 record never holds; nothing else of the record differs, and the three keys added while the version was 1 (`project`, `working`, `gates`) already have a default. So:
   - record.rs: add `pub const OLDEST_READABLE_VERSION: u32 = 1;` beside `SCHEMA_VERSION`, which stays 2 and stays the only version written (`build.rs` is not touched). Reword the doc comment of `SCHEMA_VERSION` to "the version this build writes; it reads this one and every one from `OLDEST_READABLE_VERSION`". Give `WorkingStats.agy` `#[serde(default)]` and a doc line saying a version 1 record has no such array.
   - record.rs, `PlanStatsRecord::from_json`: accept a record whose `schema_version` lies in `OLDEST_READABLE_VERSION..=SCHEMA_VERSION` and refuse every other with the error text it has at the stage base (`plan stats schema version {} is not {SCHEMA_VERSION}`). A record it accepts is returned in the current shape: when it has a `working` series, `agy` is extended with zeros to the length of the longest of the four arrays, and `schema_version` is set to `SCHEMA_VERSION`. Say in the doc comment that the file is never rewritten and why the version is set: the web schema validates the same record (`web/src/api/schema.ts`, `planStatsSchema`, `schema_version: z.literal(2)`, reached through `/api/statistics/plans/<id>`), and one reading in the reader keeps that schema strict. Do not edit the web schema for this.
   - publish.rs, `read_record`: the probe refuses with `Refused::Unsupported` only a version outside the same range (compare as `u64`, as it does at the stage base). Change nothing else in publish.rs: no function there writes a record it read, and `publish` writes only the record the build made. Add `pub fn has_run_classes(&self) -> bool`: false when `runs > 0` and the five `runs_*` counters sum to zero, true otherwise. A record from before this stage counted its runs and no class, so the method tells such a record, whose new counters were never recorded and read as zero, from a recorded zero; its doc comment says that. In `gate_stats` (all sums are `saturating_add`):
   - per counted run (the existing filter): `runs`, `failed`, `wall_secs` as now; the `runs_*` counter of its `class`; `wait_secs` += `run.waited_secs.max(0)`.
   - criteria of an `Answered` run (acceptance labels only): each adds one to `criteria_answered` and nothing else.
   - criteria of any other run: origin `Cached` adds to `criteria_cached`; `Kept` to `criteria_held`; `Ran` or no origin to `criteria_run` and, when `duration_ms` is `Some`, to the label's timing as now. For a criterion with origin `Ran` or none: `held_pass` adds its `duration_ms` to a millisecond sum that ends as `held_pass_secs` (whole seconds, rounded down); `by_name` `Some(n)` adds one to `reruns_by_name` and `n` to `tests_by_name`; in a `Continued` run a criterion with origin `Ran` or none and `by_name` `None` adds one to `reruns_whole`. Say in the doc comment of `reruns_whole` that it also counts a criterion that had no earlier result, because the history line cannot tell the two apart.
   - `slowest` as now (it counts every timed execution; a held pass has no duration).
3. **Rust tests.** Add the new fields to every literal the compiler names (`tests_gates.rs`, `gates_contract_tests.rs`, `tests_files.rs`, `plan_overview_tests.rs`, `model_tests_plan_stats.rs`, `history_contract_tests.rs`, `tests_history.rs`), with `retired_kept: None` in each `GateStats` literal; drop `criteria_kept` from them and from the JSON text in `gates_contract_tests.rs`. The pinned example of `tests_gates.rs` (`the_pinned_example_comes_out_of_its_history`) becomes: first run class `First` and `waited_secs` 5 (its outcomes unchanged), second run class `Continued` and `waited_secs` 7 with its `acceptance-3` outcome carrying `by_name: Some(2)`, third run class `Answered`, `waited_secs` 0, with three outcomes of origin `Ran`. Its expected `GateStats`: `runs 3, failed 1, wall_secs 600, runs_first 1, runs_continued 1, runs_confirming 0, runs_forced 0, runs_answered 1, wait_secs 12, criteria_run 14, criteria_cached 5, criteria_held 4, criteria_answered 3, held_pass_secs 0, reruns_by_name 1, tests_by_name 2, reruns_whole 0` and the same `slowest`. New tests (names pinned; the stage's acceptance names them):
   - `held_pass_seconds_are_zero_outside_forced_and_confirming_runs` in tests_gates.rs: `First`, `Continued` and `Answered` runs whose outcomes all have `held_pass false` and durations give `held_pass_secs 0`; a `Forced` run with one `held_pass` outcome of 3 400 ms and a `Confirming` run with one of 1 600 ms give `5`; a `held_pass` outcome with origin `Kept` adds nothing.
   - `an_answered_job_counts_as_answered` in tests_gates.rs: an `Answered` run with two outcomes (origins `Ran` and `Kept`) gives `runs_answered 1`, `criteria_answered 2` and `criteria_run`, `criteria_cached` and `criteria_held` 0.
   - `wait_seconds_come_from_queue_and_start` in tests_gates.rs: runs with `waited_secs` 5 and 7 give `wait_secs 12`; a negative value counts as 0.
   - `a_record_from_before_the_run_classes_still_parses` in tests_gates.rs: the JSON text of a `GateStats` in the shape before this stage (`{"runs":2,"failed":1,"wall_secs":600,"criteria_run":14,"criteria_cached":5,"criteria_kept":3,"slowest":[]}`, none of the new keys) parses with `serde_json::from_str`; every new counter is 0, `retired_kept` is `Some(3)` and `has_run_classes()` is false; serializing it again gives text with no `criteria_kept`; a value with `runs 1` and `runs_first 1` has `has_run_classes()` true, and one with `runs 0` too; a JSON text with any other unknown key still fails to parse.
   - `a_version_1_record_reads_in_the_current_shape` in tests_files.rs (it has the temporary-home helpers): write the JSON text of a whole version 1 record, as a string constant, to `<home>/stats/plans/<plan_id>.json` (`"schema_version":1`, the required keys of `PlanStatsRecord` as record.rs lists them, a `working` object with `start`, `bucket_secs` and the three arrays `main`, `subagent`, `codex` of three counts each and no `agy`, one model of lane `codex`, and one stage whose `gates` is `{"runs":2,"failed":1,"wall_secs":600,"criteria_run":14,"criteria_cached":5,"criteria_kept":3,"slowest":[]}`). Then: `read_archived(home, plan_id)` returns the record with `schema_version == SCHEMA_VERSION`, `working.agy == [0, 0, 0]`, the stage's gates with `retired_kept == Some(3)`, every new counter 0 and `has_run_classes()` false; `scan_archive(home, 10)` holds that one record and counts 0 `unsupported`; the bytes of the file equal the text written (a read rewrites nothing); `serde_json::to_value` of the record has `schema_version` 2 and no `criteria_kept` key; the same text with `"schema_version":0`, and with `SCHEMA_VERSION + 1`, written under two other plan ids, are each counted `unsupported` by a second scan. This one test covers both halves of the exception.
   - Two existing tests pin version 1 as refused and change by one assertion each. loom/src/plan_stats/tests.rs, `unknown_keys_and_other_schema_versions_are_refused`: drop the `assert_ne!(SCHEMA_VERSION, 1, ..)` line; the value with `schema_version` 1 now parses and equals `record` (`from_json` returns it at the current version); the refused earlier version becomes 0 with the needle `schema version 0`; the future-version and unknown-key parts stay. loom/src/global_stats/tests.rs, `plans_are_newest_first_by_end_and_refusals_are_classified`: the record `g` gets `schema_version` 0 in place of 1 and the message reads "a future version and one before the oldest readable"; every count stays. Change nothing else in either file.
   - In tests_history.rs: `a_run_records_its_class_and_the_seconds_it_waited` (a job with `queued_at` 40 s before `started_at` and a saved `RunFacts` of class `Continued` gives `class Continued` and `waited_secs 40`; a job with no facts gives `First` and its criteria `held_pass false`, `by_name None`), `a_criterion_takes_its_facts_by_label` (facts naming `acceptance-1` with `held_pass true` and `by_name Some(3)` reach only that outcome) and `a_job_with_a_recorded_from_file_is_recorded_as_answered` (the job file `recorded-from` saved with `store::save_job_file` gives `Answered` even when facts say `Forced`).
4. **Web.** web/src/api/schema-gates.ts: replace `criteria_kept: count` by the new fields in the same order and name, each `count` (`z.number().int().nonnegative()`). `sample-record.ts`, `plan-stats-snapshot.json` and `gate-time.contract.test.tsx` (`PINNED_GATES` and the `Object.assign` line) carry the same pinned example values as the Rust test above (`wall_secs 600`, `criteria_run 14`, `criteria_cached 5` stay). The gate tile and dialog text of the contract test do not change (`Gate 10m in 3 runs, 1 failed; slowest acceptance-3 6m`). Read `plan-stats-fixture.test.ts` to see what it asserts about the fixture and keep it passing without editing it.
5. Run the commands below. Then read the loaders in `plan_stats/current.rs` and `plan_stats/publish.rs` once more and report any path on which a version 1 record is still refused, or on which a record that was read is written back. If a struct of the record other than `WorkingStats` and `GateStats` refuses your version 1 text, report the struct and the field and change nothing more. The history lines (`GateRun`, `GateCriterionRun`) keep their required fields: they belong to a plan in flight, and no plan is in flight across the install.

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --edition 2021 --check loom/src/host_verify/history.rs loom/src/host_verify/tests_history.rs loom/src/host_verify/history_contract_tests.rs loom/src/plan_stats/record.rs loom/src/plan_stats/gates.rs loom/src/plan_stats/gates_contract_tests.rs loom/src/plan_stats/tests_gates.rs loom/src/plan_stats/tests_files.rs loom/src/plan_stats/publish.rs loom/src/plan_stats/tests.rs loom/src/global_stats/tests.rs loom/src/commands/status/ui/tui/plan_overview_tests.rs loom/src/commands/status/web/model_tests_plan_stats.rs
cargo test --manifest-path loom/Cargo.toml --lib plan_stats::
cargo test --manifest-path loom/Cargo.toml --lib global_stats::tests
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_history
cargo test --manifest-path loom/Cargo.toml --lib host_verify::history_contract_tests
bun run --cwd web test src/components/plan-overview/gate-time.contract.test.tsx src/api/plan-stats-fixture.test.ts
bun run --cwd web typecheck
rg -n 'criteria_kept' loom/src web/src loom/tests
```

The Rust tests need the crate to compile, which needs r1, r3, r4 and r6; run them once it does and report if a file outside yours blocks them. The web commands need `web/node_modules` (the plan provisions it); report if it is absent. The last command must print only lines of loom/src/plan_stats/record.rs and of the test files of loom/src/plan_stats that read the retired key.

## Traps

- `GateStats`, `GateRun` and `GateCriterionRun` all use `deny_unknown_fields`: a literal missing a field does not compile, and a JSON fixture with a stray key fails `planStatsSchema.parse`.
- `criteria_cached` and `criteria_run` keep their meaning for every run except an answered one; do not change how `slowest` reads durations.
- The web test `plan-stats-schema.test.ts` pins `schema_version` to 2 and rejects 1. It stays true and you do not edit it: the reader hands every record on at the current version.
- `sanitize_working` in plan_stats/sanitize.rs (not yours) pads the four arrays on an archive read; `read_current` does not call it, which is why `from_json` pads `agy` itself.
- The `rg` for `criteria_kept` at the end now prints the lines of record.rs and of your tests that read the retired key, and nothing under web/src.
- The history spool caps a line at 64 KiB (`RECORD_LIMIT`); three small fields per criterion stay inside it for 256 criteria, which `tests_history.rs` already exercises with `MAX_RUN_CRITERIA + 1` outcomes: run it.

## Report

Files changed with line counts; each command above and its result; the answer to step 5; anything left undone.
