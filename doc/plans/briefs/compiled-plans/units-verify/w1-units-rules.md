Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# w1-units-rules: the unit rules of plan verify

Stage `units-verify`. Worker `w1-units-rules`. Lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you (about 30 minutes). Builds decisions V1, V2 and the sentence of V6 of common.md, section "Stage `units-verify`". You run beside w2-delete-table. The tree was read at d1f0d20c6; `compiled-skeleton` has merged before you start and gives you the types (`UnitSpec`, `UnitFacts`, `RiskClass`, `Lane`, `WaivedPath`, `RegeneratedPath`) and `is_regenerated`.

## Files you own

- `loom/src/plan/schema/validation/v2_units.rs` (new; the main agent created it empty and declared `mod v2_units;` in `validation.rs`)
- `loom/src/plan/schema/validation/v2_units_tests.rs` (new)
- `loom/src/plan/schema/validation/v2_units_warn.rs` (new; the main agent created it empty and declared `mod v2_units_warn;`)
- `loom/src/plan/schema/validation/v2_fields.rs` (edit: three lines in `push_v1_uses`, one call at the end of `push_v2_rules`, `path_problem` made `pub(super)`)

Files you read only: `loom/src/plan/schema/validation.rs` (w2 owns it; the call to your warning function is placed there by the main agent after `check_file_ownership`), `loom/src/plan/schema/structural_checks/glob_scope.rs` (w2 fills it), `loom/src/models/stage/units.rs` (the unit types), `loom/src/models/stage/implementers.rs`, `loom/src/plan/regenerated.rs`, `loom/src/models/dispute.rs`, `loom/src/plan/schema/tests/v2_tests.rs` (the form of existing v2 tests).

## Code map (read at d1f0d20c6)

| File | Symbol | Today |
| --- | --- | --- |
| `validation/v2_fields.rs` | `push_v2_field_errors` | dispatches on `metadata.loom.version`: 1 to `push_v1_uses`, 2 to `push_v2_rules` |
| same | `push_v1_uses` | local closure `requires_v2(field, stage_id)` makes `"{field} requires `version: 2`"`; plan-level fields (`ratchet_files`, `provision`) pass `None`; stage-level fields pass the stage id in a loop over `metadata.loom.stages` |
| same | `push_v2_rules` | provision, ratchet_files, then per stage contracts, harness, reachable messages pushed as `ValidationError { message, stage_id: Some(stage.id.clone()) }` |
| same | `path_problem(path) -> Option<&'static str>` | private; `Some("must be a relative path")` for a rooted path, `Some("cannot contain a `..` component")` for `..`, else `None` |
| `models/stage/implementers.rs` | `Implementer` (Claude, Codex, Agy; `Display` prints lowercase), `Implementers::includes_claude/includes_codex/includes_agy` | no `contains` method |
| `models/dispute.rs` | `pub(crate) fn strip_control(s: &str, kept: &[char]) -> String` | drops control characters except those in `kept` |
| `structural_checks/worker_table.rs` | `matches_declared_files`, `normalize_path` | w2 moves them to `structural_checks/glob_scope.rs` unchanged |

Read this map again at the stage base before your first edit. Anchor every edit by symbol or a sentinel phrase, never by line number. Report a name that moved.

## Pinned signatures

```rust
// validation/v2_units.rs
pub(super) fn push_unit_problems(metadata: &LoomMetadata, errors: &mut Vec<ValidationError>);
// validation/v2_units_warn.rs
pub(crate) fn lane_fact_warnings(stages: &[StageDefinition]) -> Vec<String>;
// structural_checks/glob_scope.rs (w2; you call them)
pub(crate) fn matches_declared_files(path: &str, declared_files: &[String]) -> bool;
pub(crate) fn normalize_path(cell: &str) -> Option<String>;
```

`glob_scope` is reached as `crate::plan::schema::structural_checks::glob_scope`. It must be declared `pub(crate) mod glob_scope;`. If it is private, or if the two functions still hold the stub text `replaced by stage units-verify` when you start, finish your edits and compile everything else, then report it with the first error and the commands still to run; the orchestrator runs them.

## Steps

1. `v2_fields.rs`: change `fn path_problem` to `pub(super) fn path_problem`.
2. `v2_fields.rs`, `push_v1_uses`: after the `provision` check add `if !metadata.loom.regenerated.is_empty() { errors.push(requires_v2("`regenerated`", None)); }`. In the stage loop, add `("`units`", stage.units.is_empty())` and `("`waive`", stage.waive.is_empty())` to the array of `(field, empty)` pairs. Messages come out as "`units` requires `version: 2`", "`waive` requires `version: 2`", "`regenerated` requires `version: 2`". A v1 plan gets no other unit rule.
3. `v2_fields.rs`, `push_v2_rules`: as its last statement add `super::v2_units::push_unit_problems(metadata, errors);`.
4. `v2_units.rs`: module doc comment, then these functions, each under 50 lines. Every error is a `ValidationError { message, stage_id }`: stage-level rules carry `Some(stage.id.clone())`, plan-level rules carry `None`. `strip(s)` is `crate::models::dispute::strip_control(s, &[])`; wrap it in a private `fn strip(s: &str) -> String`. Every plan text (unit id, path, lane word, stage id) is printed through `strip`. Message texts below are exact; X is the stripped value, U the stripped unit id, S the stripped stage id.
   - `push_unit_problems`: keeps two plan-wide maps, `ids: HashMap<String, String>` (unit id to the stage id that first used it) and `owners: Vec<(String, String, String, String)>` (stage id, unit id, owns entry mapped to the repository root, owns entry as written) of every unit walked so far, walks `metadata.loom.stages` in order, calls the stage rules below into one `Vec<String>` per stage, pushes each message as a stage error, then calls `regenerated_problems` and `regenerated_listed_problems`. Rules apply to a unit of any stage type; only `units_required` is limited to standard stages.
   - `units_required(stage, hinted, messages)`: when `detect_stage_type(stage) == StageType::Standard` (import from `super::super::detect`) and `stage.units.is_empty()`: "stage requires at least one unit (units: with id, owns, brief, lane); a standard stage may not run without them". A stage that is not standard with no units draws nothing. Decision V6: the first stage of the plan that draws this message gets one more sentence after it, separated by one space, and no later stage does. `hinted: &mut bool` is a local of `push_unit_problems`, false at its start; `units_required` appends the sentence and sets it when it was false. The sentence is the private constant `CONVERSION_HINT` of `v2_units.rs`, word for word: "To convert a plan written with worker tables, load the plan-writer skill (/loom-plan-writer) and follow its reference references/converting-worker-tables.md; `loom install-assets` installs the skill." The reference file is written by the `doctrine` stage of this plan, after this one; a contract of that stage checks that the path in the sentence exists. Change neither the path nor the skill name.
   - `id_problems(stage, ids, messages)`: per unit: id not matching `^[a-z0-9][a-z0-9-]*$` (write it as a small char loop; no regex): "unit id 'X' must match ^[a-z0-9][a-z0-9-]*$"; an id longer than 64 bytes: "unit id 'X' is longer than 64 bytes" (unit ids enter file names and record keys; print at most the first 64 bytes of X). Then, for every unit including a malformed one, if `ids` already holds the id (same stage or an earlier one): "unit id 'U' is also used by stage 'S2'" where S2 is the stage that first used it; otherwise insert it.
   - `after_problems(stage, messages)`: per unit, per `after` entry: equal to the unit's own id: "unit 'U' lists itself in after"; not the id of a unit of this stage: "unit 'U' after entry 'X' names no unit of this stage". Both kinds are left out of the graph below. Then peel: repeatedly remove units with no remaining `after` edges to a remaining unit, then repeatedly remove units that no remaining unit lists in its `after`, until nothing changes. If units remain, push once for the stage: "units 'A' and 'B' form an after cycle" with A and B the first two remaining ids in unit order.
   - `brief_problems(stage, messages)`: per unit, a blank brief or one for which `path_problem` returns `Some`: "unit 'U' brief 'X' must be a relative path inside the repository". Existence of the file and plan-input status are not checked here.
   - `owns_problems(stage, owners, messages)`: per unit, per owns entry: blank (trim): "unit 'U' has a blank owns entry" and skip the rest for it; not `matches_declared_files(entry, &stage.files)`: "unit 'U' owns 'X', which is outside the stage's files"; then ownership, on the text of the entries and never on the files they match. Two entries overlap when `glob_prefixes_overlap(a, b)` holds: the comparison the stage overlap check uses, which the foundation moves to `structural_checks/glob_scope.rs` as `pub(crate)` (the literal prefix of an entry is its text before the first `*`, `?` or `[`, without a trailing slash; equal prefixes overlap, and so do two prefixes one of which is a prefix of the other at a path-component boundary; an entry with no literal prefix overlaps every entry). (a) Within the stage: an earlier unit V of the same stage holds an entry E that overlaps X, and neither of U and V waits for the other through `after`, directly or through other units of the stage (build the transitive `after` relation of the stage's units once per stage; an `after` entry that names no unit of the stage is ignored here and reported by its own rule): "unit 'U' owns 'X', which overlaps 'E' owned by unit 'V' of the same stage; neither unit waits for the other". When one waits for the other there is no message: the earlier unit hands the path over, and the later one is its owner. (b) Across stages: an earlier stage S2 of the plan holds a unit V with an entry E that overlaps X once each is mapped with `from_root` of its own stage's `working_dir` (two packages of one repository may each own `src/app.ts`; push the mapped entry to `owners` and print the written one), and neither stage is among the other's transitive dependencies (`transitive_dependencies` of `structural_checks.rs`, which the foundation makes `pub(crate)`): "unit 'U' owns 'X', which overlaps 'E' owned by unit 'V' of stage 'S2'; neither stage depends on the other". When one of the two stages depends on the other, directly or through other stages, there is no message: the later stage starts after the earlier one has merged, so a skeleton unit and a later stage's unit may own the same file. Then push (stage id, unit id, mapped entry, written entry) to `owners`. A unit whose owns list is empty is allowed.
   - `lane_problems(stage, messages)`: per unit, `provider = unit.lane.provider()`; listed when `match provider { Implementer::Claude => stage.implementers.includes_claude(), Implementer::Codex => includes_codex(), Implementer::Agy => includes_agy() }`; when not listed: "unit 'U' lane 'L' runs on provider P, which the stage's implementers does not list" with L = `unit.lane.as_str()` and P = `provider.to_string()`. An empty implementers list does not occur (the key defaults to Claude); the rule has no special case for it.
   - `waive_problems(stage, messages)`: per entry, N from 1: blank path (trim): "waive entry #N has a blank path"; blank reason (trim): "waive entry 'X' has a blank reason" with X the stripped path.
   - `regenerated_problems(metadata, errors)`: per `metadata.loom.regenerated` entry, N from 1, stage_id `None`: no paths: "regenerated entry #N has no paths"; blank command (trim): "regenerated entry #N has a blank command"; per path: blank: "regenerated entry #N path 'X' is blank"; `path_problem` is `Some(p)`: "regenerated entry #N path 'X' p".
   - `regenerated_listed_problems(metadata, errors)`: for each unit of each stage, for each owns entry text T, find the first single glob G of the plan's regenerated entries for which `crate::plan::regenerated::is_regenerated(&from_root(&stage.working_dir, T), &[RegeneratedPath { paths: vec![G.clone()], command: String::new(), working_dir: String::new() }])` holds. Read the real signature of `is_regenerated` at the base and adapt the call. The message: "regenerated path 'G' is owned by unit 'U' of stage 'S' as 'T'". A `files` entry under a regenerated glob is allowed and draws nothing: a stage may build and commit the output, and the overlap check skips it. `from_root` is `crate::plan::regenerated::from_root` (stage compiled-skeleton): entries are relative to the stage's `working_dir`, globs to the repository root. Stage id `Some(stage.id.clone())`.
   - End the file with `#[cfg(test)]` and `#[path = "v2_units_tests.rs"]` on `mod tests;`.
5. `v2_units_warn.rs`: `lane_fact_warnings(stages)` walks every stage and unit in order and returns the warnings; it runs for a plan of any version that carries units. Per unit, in this order (S stage id, U unit id, L `lane.as_str()`, all stripped through the same `strip`; make `strip` `pub(super)` in v2_units.rs and import it):
   - `Lane::is_floor()` is false, lane is not `CodexAstra`, `why.trim()` is empty: "Stage 'S': unit 'U' runs on lane 'L', above the floor lanes, and its why is blank; state the open decision, the cross-module invariant, or the concurrency or security risk that moved it up".
   - not floor, not `CodexAstra`, `facts.settled` and `facts.risk == RiskClass::None`: "Stage 'S': unit 'U' runs on lane 'L' but its facts say settled with risk none; move it to a floor lane or state the open decision or risk in its facts".
   - lane is `CodexLuna` and `!facts.mechanical`: "Stage 'S': unit 'U' runs on lane 'codex luna' but its facts do not say mechanical: true; luna takes mechanical work only". Luna is a floor lane and this is its one rule.
   - lane is `CodexAstra` and `why.trim()` is empty: "Stage 'S': unit 'U' runs on lane 'codex astra' and its why is blank; state the algorithmically hard part".
   Haiku, codex terra and agy helium draw nothing whatever their facts or why. A sonnet unit with a blank why draws the first message; with settled true and risk none it draws the second too.
6. Format and compile (checks below). Tests next.

## Tests

`v2_units_tests.rs` (a `#[cfg(test)]` file; `use super::*` brings the module's items in; the lane test calls `super::super::v2_units_warn::lane_fact_warnings`). Build each plan from YAML text through the parser the existing v2 tests use (read `schema/tests/v2_tests.rs` and `plan/parser/validation.rs::parse_metadata` and copy their route), then call `validate` and read the messages. Three fixture plans, each version 2 with a knowledge stage, standard stages carrying a summary, `acceptance` and units, and an integration-verify stage:

- Python: stage files `src/store/*.py`, `tests/**/test_*.py`; unit check `pytest tests/store/test_load.py`.
- TypeScript: stage files `web/src/**/*.ts`; unit check `bun test web/src`.
- Rust: stage files `loom/src/store/**`, `loom/tests/store.rs`; unit check `cargo test --test store`.

Write one helper `fn plan_with(flavour: Flavour, edit: impl Fn(&mut LoomMetadata)) -> LoomMetadata` that parses the base fixture of the flavour and applies the edit, so each test mutates one field. Each test below runs over all three flavours.

| Test | Asserts | Rejects |
| --- | --- | --- |
| `a_standard_stage_without_units_is_an_error` | the stage's units emptied: an error with the stage id whose message contains "at least one unit"; an integration-verify stage with no units draws none | a rule that fires only when units is non-empty, or for every stage type |
| `the_first_stage_without_units_names_the_conversion` | the units of two standard stages emptied (add a second standard stage through the edit when the base fixture holds one): both errors contain "at least one unit"; exactly one error contains "/loom-plan-writer", "references/converting-worker-tables.md" and "loom install-assets", and it carries the id of the first of the two stages in plan order; the unedited plan has no error containing "/loom-plan-writer" | the sentence on every stage's error, on none, or on a plan that has units |
| `owns_outside_files_is_an_error` | owns `src/other/x.py` (or the flavour's equivalent) with files not covering it: message contains "outside the stage's files"; owns `src/store/a.py` under files `src/store/*.py` passes | a prefix-only comparison; no comparison |
| `a_brief_must_be_a_relative_path_inside_the_repository` | a unit whose `brief` is blank, one that is absolute and one that climbs with `..` each draw "must be a relative path inside the repository"; a relative path draws nothing, whether or not the file exists | a rule that accepts any string, or one that checks the file's existence here |
| `two_units_of_one_stage_owning_one_path_is_an_error` | two units of one stage own the same path, and in a second case one owns a directory glob and the other a file under it: one error each, containing "of the same stage" (the two units have no `after` between them) | a check that compares entry text for equality only |
| `units_ordered_through_after_may_share_a_path` | two units of one stage own the same path and the second lists the first in `after`; in a second case a third unit sits between them in the `after` chain: no ownership error; the same two units with no `after` between them: one error containing "neither unit waits for the other" | a rule that refuses every overlap inside a stage, which forces a second stage for a handover; or one that reads only direct `after` entries |
| `sibling_stages_owning_one_path_is_an_error` | two stages that both depend on a third and on nothing of each other each hold a unit owning the same path: one error on the later stage, containing "neither stage depends on the other" | a check per stage only |
| `a_skeleton_unit_and_a_later_stage_unit_may_own_one_path` | a first stage's unit and a unit of a stage that depends on it, directly and in a second case through a stage in between, own the same path: no ownership error | a plan-wide rule, which refuses every plan with a skeleton stage |
| `after_cycle_and_unknown_after_are_errors` | unknown entry, self entry, a two-unit cycle: the three texts of step 4 | a cycle check that misses a two-unit cycle or reports a unit downstream of a cycle |
| `unit_ids_must_be_well_formed_and_unique_in_the_plan` | "Upper" and "a_b" fail the pattern; an id of 65 bytes draws "is longer than 64 bytes" and one of 64 does not; the same id in two stages draws "is also used by stage" on the later stage | uniqueness per stage only |
| `lane_provider_must_be_in_implementers` | codex astra with implementers ["claude"] fails with "runs on provider codex"; with ["claude", "codex"] passes; agy helium with ["claude"] names provider agy | a rule that ignores implementers or treats codex as claude |
| `regenerated_path_in_owns_is_an_error` | `regenerated: [{paths: ["web/dist/**"], command: "bun run build", working_dir: "web"}]`, a stage listing `web/dist/app.js` in files and a unit owning it: one message, naming the unit; the entry in files alone: none; a stage with `working_dir: web` whose unit owns `dist/app.js`: one message; with no regenerated key none | a check that ignores owns, refuses files, or reads an entry as if it started at the repository root |
| `stages_of_two_packages_may_own_the_same_relative_path` | two sibling stages with `working_dir` `web` and `api`, each with a unit owning `src/app.ts`: no ownership error; both with `working_dir: web`: one error containing "neither stage depends on the other" | a comparison of the written entries, which refuses a monorepo plan |
| `regenerated_entries_are_checked` | no paths, blank command, blank path, absolute path each give their text with stage id None | none of the four checked |
| `waive_entries_need_a_path_and_a_reason` | blank path and blank reason each give their text | one of the two missing |
| `v1_plan_with_units_waive_regenerated_is_an_error` | version 1: three "requires `version: 2`" errors (units and waive with the stage id, regenerated with none) and no other unit rule fires | unit rules running on v1 |
| `control_characters_are_stripped_from_messages` | a unit id and a path holding U+001B appear in no message with it | printing raw plan text |
| `lane_fact_warnings_per_lane` | luna with mechanical false warns; luna with mechanical true is silent; astra with blank why warns once; astra with a why and settled true, risk none is silent; sonnet with blank why warns once (first message) and, with settled true and risk none, twice; opus with a why, settled true, risk none warns once (second message); opus with a why and risk cross-module is silent; haiku with settled false and risk security is silent; codex terra and agy helium with blank why are silent | a rule that warns floor lanes, ignores risk, or treats astra as floor |

## Checks to run

```bash
rustfmt --check --edition 2021 loom/src/plan/schema/validation/v2_units.rs loom/src/plan/schema/validation/v2_units_tests.rs loom/src/plan/schema/validation/v2_units_warn.rs loom/src/plan/schema/validation/v2_fields.rs
cargo check --manifest-path loom/Cargo.toml --lib --profile test
cargo test --manifest-path loom/Cargo.toml --lib plan::schema::validation::v2_units
```

Run the last one once the code compiles. Never the whole suite.

## Traps

- `push_v2_rules` runs only on version 2 and `push_v1_uses` only on version 1; do not add a version test inside `v2_units.rs` (source: `push_v2_field_errors`).
- `deny_unknown_fields` is on `UnitSpec`, `UnitFacts` and `RegeneratedPath`: a fixture with a key outside the schema fails to parse (source: common.md, "The unit schema").
- Soft checks are skipped when schema validation fails: unit rules are errors and show beside other schema errors; the lane warnings show only for a plan with no schema error. Test the warnings by calling `lane_fact_warnings` directly.
- `v2_fields.rs` is 283 lines at d1f0d20c6: new code goes in the `v2_units*.rs` files, only the four small edits of steps 1 to 3 go in `v2_fields.rs`. Keep `v2_units.rs` under 400 lines and each function under 50.
- `Implementers` has no `contains` method; use `includes_claude`, `includes_codex`, `includes_agy`.
- `glob_scope` bodies come from w2 in parallel. Tests that need them may fail with `replaced by stage units-verify`: finish your edits, then report the first error and the commands still to run; the orchestrator runs them.
- `lane_fact_warnings` is called from `validate_structural_preflight_with` in `validation.rs` by the main agent's foundation edit; you do not edit that file.

## Report back

Files changed; the exact signature of `is_regenerated` you called; whether `glob_scope` was usable; tests that waited for w2; any name that moved.
