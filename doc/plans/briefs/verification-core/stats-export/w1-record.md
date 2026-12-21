Read doc/plans/briefs/verification-core/common.md first, in full: decision D2.6 and the rules bind you. This brief is otherwise self-contained.

# stats-export / w1-record

Statements about the repository were read at 62beb743c, before plan 1 (`PLAN-tail-and-shape`) and this plan's `verification-skeleton` stage ran. Both rewrite files named here. Before you edit, run `loom map --outline <file>` on every file you own and read the ranges again; anchor every edit by symbol or sentinel, never by line number. A name this brief takes from plan 1 or from the skeleton that you do not find at the stage base: stop and report the name you found; change no decision on your own.

Rules that bind every worker of this stage: production files at most 400 lines and functions at most 50 (`loom/tests/maintainability.rs`); no compatibility code and no reader for an older record shape (an added field is optional on read through `#[serde(default)]`, the repository convention for additive fields, and `SCHEMA_VERSION` does not change); errors are `anyhow::Result` with `.context(..)`; log through `tracing`, never `println!`; comments and test names hold for a project in any language; no names of people, no home or scratch paths in code, tests or fixtures. You write no git and nothing under `.loom/`. Run no whole-suite command; the scoped commands below are yours.

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you.

## Problem

The export lists the review rounds of each stage and the languages loom detected for the plan's project. The archive record has neither. You add TWO optional fields to the record, fill them when the plan finishes, and update the tests of this crate that construct the record. `SCHEMA_VERSION` stays as the stage base has it (2 at 62beb743c). Plan 1 also leaves in `record.rs` the constant `OLDEST_READABLE_VERSION` (1), a version check in `PlanStatsRecord::from_json` that accepts 1 and 2 and returns the record in the current shape, and a serde default on `WorkingStats.agy`: keep all three exactly as you find them. Your two fields are optional with a default, so a version 1 record still parses; `SCHEMA_VERSION` stays 2: a bump would empty every installed user's statistics view. w2 updates literals of other modules, w3 the web schema; the values pinned below are shared.

## Foundation the main agent applied before you started

`record.rs`: `StageStats` gains `pub review_rounds: Option<u32>` (after `tokens`, before `gates`) and `PlanStatsRecord` gains `pub languages: Option<Vec<String>>` (after `models`, before `working`), both with `#[serde(default, skip_serializing_if = "Option::is_none")]`; `build.rs` sets `review_rounds: None` in the `stage_stats` literal and `languages: None` in the `assemble` literal. The non-test library compiles; the test build stays red until you and w2 return. If the foundation is absent, apply it first.

## Files you own

- loom/src/plan_stats/record.rs
- loom/src/plan_stats/build.rs (the contract session adds the plain line `#[cfg(test)] mod contract_tests;` to it, for the frozen file loom/src/plan_stats/build/contract_tests.rs; keep that line)
- loom/src/plan_stats/sanitize.rs
- loom/src/plan_stats/tests.rs
- loom/src/plan_stats/tests_files.rs
- loom/src/plan_stats/tests_working.rs (only if a literal needs a field)
- loom/src/plan_stats/contract_tests.rs (frozen: one line, see the table)
- loom/src/plan_stats/agy_contract_tests.rs (frozen: one line, see the table)

Read-only: `loom/src/plan_stats/build/contract_tests.rs` (new, frozen by the contract session), `gates_contract_tests.rs`, `publish.rs`. You do not touch `plan_stats/mod.rs`, `export.rs` or `export/**`.

## Design

1. `StageStats.review_rounds: Option<u32>`. Doc: "Well-formed review rounds recorded for the stage, scoped rounds included; `None` when the record predates the field or the stage's review store could not be read." `Some(0)` is a true answer (a stage that had no round). One integer: scoped and unscoped rounds are not counted apart.
2. `PlanStatsRecord.languages: Option<Vec<String>>`. Doc: "Language kinds detected in the project at plan finish, sorted, no duplicates; an empty list when none was detected; `None` when the record predates the field."
3. `build.rs`, review rounds: a private `fn review_round_counts(work_dir: &Path, ids: &BTreeSet<String>) -> BTreeMap<String, u32>` next to `gate_histories`, same shape: for each stage id call `crate::verify::review::store::load_rounds(work_dir, id)` (rounds under `<work_dir>/reviews/<stage>/round-<n>.json`); on `Ok` count `round.is_well_formed()` (`u32::try_from(n).unwrap_or(u32::MAX)`); on `Err` log `tracing::warn!(stage = %id, error = %format!("{error:#}"), "plan statistics leave out the stage's review rounds")` and leave the id out. `build()` calls it beside `gate_histories`; after `assemble` and before the closing `sanitize` it sets each `record.stages[i].review_rounds` to `counts.get(&stage.id).copied()` in a small private fn. A stage whose store answers `Ok(vec![])` (no rounds, or no directory) gets `Some(0)`; an unreadable store stays `None`. `assemble` keeps its signature (eleven test call sites stay unchanged) and does no file access; comment the literals' `None` with that reason.
4. `build.rs`, languages: `project_of` derives the project root from `work_dir` (`<root>/.loom/work`); split out a private `project_root(work_dir) -> Option<PathBuf>` that both it and the new code use. Add `fn project_languages(root: &Path) -> Vec<String>`: `crate::skills::project::ProjectProfile::discover(root)` (the discovery `loom project detect` runs, `commands/project.rs`), take every `profile.types[..].kind` that is one of the 15 language kinds (the `project_kind()` values of `language::evidence::LanguageEvidence`: `rust typescript javascript python golang java kotlin scala csharp ruby php swift elixir cpp dart`; Go is `golang`; the other kinds the discovery reports, such as `docker` or `react`, are not languages and are left out), sorted and deduplicated. Keep the 15 ids as one private `const LANGUAGE_KINDS: [&str; 15]` with a comment naming `LanguageEvidence::project_kind` as their source, and a test that each variant's `project_kind()` is in it (the type is `pub(crate)`; `ALL` is private, so list the 15 variants in the test). `build()` sets `record.languages = project_root(work_dir).map(|root| project_languages(&root))` (so a root that cannot be resolved gives `None` and an empty project gives `Some(vec![])`). No new detector; no command text, no file name, no path is read into the record.
   Why this source and not the languages of the runner adapters that recognised the plan's check commands (`TestRunnerAdapter::language`): it needs one call on a path the build step already has, it covers a project whose checks no adapter recognises, and it reads no command text. The project's languages describe the project, not what its checks ran; a monorepo reports every package's languages.
5. `sanitize.rs`: in `sanitize`, flatten each language string with the module's `flatten` and keep at most 32 entries (a planted file cannot swell the frame); do NOT drop an id outside the 15: the export maps it to `other`. `is_displayable` and `has_known_names` are unchanged.
6. Nothing else writes the fields: `finish_plan` calls `build` for a plan without an archive and uses an existing archive verbatim.

## Pinned example values (shared with w2 and w3)

In the `loom/src/commands/status/web` fixture: stage `server` has `review_rounds: Some(3)`, `docs` has `None` (key absent in JSON), the record has `languages: Some(["rust", "typescript"])`.

## Tests (names are pinned; the stage's acceptance names them)

In `tests_files.rs` (it builds a work directory and calls `super::build::build`; write rounds with `crate::verify::review::store::write_round` and a `ReviewRound` literal; read the struct at the stage base):

- `build_counts_the_well_formed_rounds_of_each_stage`: alpha has round 1 (unscoped), round 2 (scoped) and round 3 (`malformed: Some(..)`, no findings); beta has no `reviews` directory. Alpha `Some(2)`, beta `Some(0)` (`load_rounds` answers `Ok(vec![])` for an absent directory, `round_numbers` in `store.rs`; a stage that had no round is a recorded zero).
- `an_unreadable_review_store_leaves_the_stage_unrecorded`: `reviews/alpha/round-1.json` holds `{not json`; `build` returns `Ok`, alpha `None`, beta (two good rounds) `Some(2)`.
- `build_records_the_detected_languages_of_the_project`: a root holding `Cargo.toml` and `go.mod` gives `Some(["golang","rust"])`; an empty root gives `Some([])`; a root with a `Dockerfile` only gives `Some([])`. Read `skills/project/scan.rs` (`checkout_root`) first: mark the fixture root so discovery stays inside it.
- `review_rounds_and_languages_survive_the_archive_round_trip`: publish the built record, `read_archived` it, compare equal.
- `a_record_written_before_the_fields_still_reads`: JSON without `review_rounds` and `languages` parses at the current `SCHEMA_VERSION` with both `None`, and serialising it writes neither key.

In `tests.rs` or `tests_files.rs`: `sanitize_flattens_languages_and_caps_them` (a language with a newline and control character is flattened; 40 entries are cut to 32; an id outside the 15 stays).

Every other literal of `StageStats` and `PlanStatsRecord` in your files names the fields: `None` unless a test says otherwise. JSON rows need no new key. Search: `rg -n "StageStats \{|PlanStatsRecord \{" loom/src/plan_stats`.

## Planned edits of frozen tests

| File | Edit |
| --- | --- |
| `loom/src/plan_stats/contract_tests.rs` | the `record()` literal gains `languages: None,` (a struct literal must name the field) |
| `loom/src/plan_stats/agy_contract_tests.rs` | the `record()` literal gains `languages: None,` |

No assertion changes. `gates_contract_tests.rs` needs no edit: its `stage_json()` round trip stays equal because a `None` field is not written.

## Commands

```text
cargo check --manifest-path loom/Cargo.toml --lib
rustfmt --edition 2021 loom/src/plan_stats/record.rs loom/src/plan_stats/build.rs loom/src/plan_stats/sanitize.rs loom/src/plan_stats/tests.rs loom/src/plan_stats/tests_files.rs loom/src/plan_stats/tests_working.rs loom/src/plan_stats/contract_tests.rs loom/src/plan_stats/agy_contract_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib plan_stats::
```

The last needs w2's edits to compile the test crate; if it does not build because of a file you do not own, report the file and the error and stop.

## Report

Files changed, test names added, command output, any literal found outside your files, lines added and deleted outside tests.
