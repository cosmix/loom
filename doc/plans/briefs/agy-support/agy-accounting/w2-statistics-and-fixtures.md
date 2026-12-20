# agy-accounting w2: plan and global statistics, fixtures

Read doc/plans/briefs/agy-support/common.md first. This brief repeats nothing from it.

## Goal

Plan statistics and global statistics carry agy: the working series gains an agy column,
the lane "agy" is kept by the sanitizer, and the plan-statistics record moves to schema
version 2. The three web wire fixtures and the Rust builders that pin them follow.

## Files you own

loom/src/plan_stats/mod.rs, record.rs, build.rs, sanitize.rs, tests.rs, tests_working.rs,
contract_tests.rs; loom/src/global_stats/wire.rs, working.rs, working_tests.rs, tests.rs,
contract_tests.rs; loom/src/commands/status/web/model_tests_tokens.rs, model_tests_codex.rs,
model_tests_plan_stats.rs, statistics_contract_tests.rs, tests/statistics.rs;
web/src/api/fixtures/snapshot.json, plan-stats-snapshot.json, statistics.json.

Read-only: everything else. Frozen contract you must not edit: loom/src/plan_stats/agy_contract_tests.rs
(add #[cfg(test)] mod agy_contract_tests; in loom/src/plan_stats/mod.rs beside
gates_contract_tests at :39 if the contract session did not). The older contract files you
own (plan_stats/contract_tests.rs, global_stats/contract_tests.rs,
statistics_contract_tests.rs) change in one place each: the schema_version literal of the
plan-stats record they write, 1 to 2. Nothing else in them changes.

Other workers edit the crate at the same time: w1 adds AgentKind::Agy, WorkingCounts.agy
and CodexJob.provider; w3 and w4 edit loom usage and the TUI. Your Rust builders compile
once w1's step 1 is in; a compile error in a file you do not own is theirs: rerun later
and report it if it outlasts your own work.

## Pinned interfaces

- From w1: crate::tokens::WorkingCounts { main, subagent, codex, agy: Vec<u32> };
  crate::status::data::CodexJob gains pub provider: crate::native_worker::model::Provider
  (wire "codex" | "agy"); crate::tokens::plan_totals::AGY_LANE = "agy".
- You provide: plan_stats::WorkingStats { start, bucket_secs, main, subagent, codex, agy:
  Vec<u32> } (agy last); SCHEMA_VERSION = 2 (loom/src/plan_stats/record.rs:16);
  global_stats::WorkingCells gains pub agy: Vec<u32> after codex; the global wire
  SCHEMA_VERSION stays 1 (it is built per request by the binary that also serves the
  bundle, and is never stored).

## Tasks

1. record.rs: WorkingStats.agy (:56-67, doc comment says four arrays); coarsen halves agy
   too (:71-76; not compiler-checked: a missed column keeps double length). ModelStats'
   lane comment (:139) names agy. SCHEMA_VERSION 2.
2. build.rs:194-200: agy: history.counts.agy.clone().
3. sanitize.rs: has_displayable_series columns (:58-60), sanitize_working columns
   (:104-112) and has_known_names (:69-80, accept AGY_LANE from crate::tokens::plan_totals
   beside the import at :20; fix its doc comment). None of these three is checked by the
   compiler. Tests in tests_working.rs: a planted series whose agy column is the longest
   is bounded and made equal (extend the test at :112-130 or add one beside it); a record
   with a lane agy model row is displayable; a record with lane "gemini" is not; a series
   whose agy column spans past DISPLAYABLE_SECS is refused.
4. global_stats/wire.rs:64-72 WorkingCells.agy; rewrite the quota order comment at :23 unconditionally
   (agy-quota leaves it, global_stats/quota.rs PROVIDERS holds three entries after that stage):
   the doc comment reads: In the order `claude`, `codex`, `agy`; a provider without a point is left out.
   working.rs: cell_span's even check (:58-63) includes agy, on_grid's literal (:80-86)
   and the raise lines (:93-95) add agy. working_tests.rs: a series with an uneven agy
   column is skipped (skipped.working counts it); agy counts are raised by maximum on the
   grid like codex. global_stats/tests.rs working_record (:459-467) gains "agy": [0];
   its :32 record literal follows 4c (SCHEMA_VERSION). The working literals near :329 and :375
   of the same file (the `"main": [1], "subagent": [0], "codex": [0]` objects) gain `"agy": [0]`
   after codex, because the global working series are refused when a column is missing; check
   every `"codex": [` hit of the file with rg and fix each working literal.
4b. plan_stats/tests_working.rs: the struct literals (`codex: column` near :21 and
   `codex: vec![1; MAX_HISTORY_LEN + 5]` near :119) gain an agy column; the expected JSON near
   :76 (`"main": [1, 2], "subagent": [1, 2], "codex": [1, 2]`) gains `"agy": [1, 2]`; the column
   loops (`for column in [&working.main, ...]`) include agy.
   plan_stats/tests.rs (owned by you): unknown_keys_and_other_schema_versions_are_refused
   (:278-289) round-trips the record, then sets version 2 and requires failure, then sets 1
   and adds `extra`. After the bump version 2 is the record's own version, so the first
   check would fail on the identical value and the second would fail on the version before it
   reaches the key. Rewrite it with SCHEMA_VERSION (import it from super::record) and no
   version literal except the deliberately unsupported previous format:
   - `assert_ne!(SCHEMA_VERSION, 1)`; the record round-trips at SCHEMA_VERSION;
   - version 1 (the previous format) is refused and the error text names "schema version 1";
   - version SCHEMA_VERSION + 1 (a future format) is refused and the error text names it;
   - SCHEMA_VERSION with an added key `extra` is refused for the key: the error chain
     (`format!("{error:#}")`) contains "unknown field" and not "schema version", so the test
     fails when the version check, not the key, does the refusing.
   The separate quota history version (global_stats/contract_tests.rs:127, tests.rs:147,
   quota/history) stays 1 and is not touched.
4c. global_stats/tests.rs (:104-129) classifies a "future" record: version 2 plus an added key,
   expecting skipped.unsupported 1. The scanner checks the version first (plan_stats/publish.rs
   :225, `probe.schema_version != u64::from(SCHEMA_VERSION)`), so after the bump version 2 is
   current and the added key makes that record unreadable instead. In
   plans_are_newest_first_by_end_and_refusals_are_classified: record() (:32) writes
   `"schema_version": SCHEMA_VERSION` (import crate::plan_stats::SCHEMA_VERSION); the future
   record c uses SCHEMA_VERSION + 1 and keeps its added key; add a previous-format record
   (version 1, written with a plain json! literal override) and a current-version record with
   an added key `added_now`. Expected counts: unsupported 2 (future and previous),
   oversize 1, unreadable 3 (the planted bad status, the directory, the added key at the
   current version). The ids list stays ["a", "b"].
5. Version literal 1 -> 2 in the plan-stats records written by
   loom/src/global_stats/contract_tests.rs:35, loom/src/plan_stats/contract_tests.rs:37, loom/src/commands/status/web/statistics_contract_tests.rs:17
   and loom/src/commands/status/web/tests/statistics.rs:23. Leave the quota rows'
   schema_version (global_stats/contract_tests.rs:127, tests.rs:147) alone: they are the
   quota history version. Leave loom/src/daemon/wire_plan_stats_tests.rs:21 and
   loom/src/commands/status/ui/tui/plan_overview_tests.rs:69 alone: they never pass through
   from_json or the archive reader.
6. Rust fixture builders: model_tests_tokens.rs fixture_working (:117-125) gains agy, a
   vector of zeros as long as main; model_tests_codex.rs (:7-40) gives every CodexJob
   provider: Provider::Codex; model_tests_plan_stats.rs fixture_record (:87-116) uses
   schema_version 2 and its WorkingStats (:108-113) gains agy, zeros as long as codex.
7. JSON fixtures, edited by hand in their existing layout (2-space indent, one key per
   line where the file does so):
   - snapshot.json: every object in the codex_jobs array of stage server gains
     "provider": "codex" as its first key; status.tokens.plan.working gains "agy" after
     "codex" with as many zeros as "main" has.
   - plan-stats-snapshot.json: the same two edits; plan_stats.schema_version 2;
     plan_stats.working gains "agy" after "codex" (:825) with as many zeros as "codex".
   - statistics.json: every non-null plans[].working gains "agy" after "codex" with as
     many zeros as "codex" (:46 and :147 today). schema_version stays 1.
   Add no agy agent, job or model row to any fixture: 148 web test files read
   snapshot.json, several pin lane counts and order, and a frozen contract
   (web/src/components/unmatched-codex-job.contract.test.tsx) finds exactly one job row.
   The agy rendering is tested on the web side by cloning the fixture.
8. Run the pins: commands::status::web::model (fixture_matches_serde_output at
   model_tests.rs:151 and fixture_deserializes_into_web_snapshot at :163),
   commands::status::web::feed_split (feed_split_tests.rs:18 reads
   plan-stats-snapshot.json), global_stats (contract_tests.rs:241 wire_fixture_round_trips).
   On a mismatch the test prints the expected JSON; fix whichever side is wrong against
   this brief, never by copying serde output blindly.
9. Format your Rust files with rustfmt --edition 2021 <paths>.

## Traps

- doc/loom/knowledge/architecture/global-statistics.md, "Wire Contract and Frozen
  Fixture": a field change edits the Rust type, the web schema (w5) and the fixture
  together. "Agents Working Series": the uneven-column rule you extend.
- doc/loom/knowledge/mistakes/web-dashboard.md, "A worker formatted a web fixture with
  prettier": never run prettier or any formatter on the JSON fixtures; edit them by hand.
- doc/loom/knowledge/concerns/codex-accounting-followups.md, "Proposed Checks From the
  Codex Accounting Plan" (old literals in sibling tests): run rg -n 'schema_version'
  loom/src loom/tests and rg -n 'WorkingStats \{|WorkingCells \{' loom/src and account
  for every hit in your report.
- doc/loom/knowledge/mistakes/retrieval-adoption-delivery.md, "Formatting Named Files With
  cargo fmt --manifest-path Is Blocked for a Subagent".

## Commands

```bash
cargo test --manifest-path loom/Cargo.toml --lib plan_stats
cargo test --manifest-path loom/Cargo.toml --lib global_stats
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::model
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::feed_split
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::statistics
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::tests::statistics
rustfmt --edition 2021 <your edited .rs files>
```

Never the full suite. Record mistakes and decisions with loom memory note / loom memory
decision; never edit doc/loom/knowledge.

## Report

Files changed; tests added, each with the wrong behaviour it rejects (the rewritten version test must fail when the version check, not the unknown key, refuses a record); each command's
result; every schema_version and WorkingStats or WorkingCells hit outside your files.
