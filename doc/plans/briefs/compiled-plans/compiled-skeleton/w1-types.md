Read doc/plans/briefs/compiled-plans/common.md in full first, then this brief.

# w1-types: the unit types, the keys, the stage record

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you. About 20 minutes. Wave 1, beside w2-regenerated and w4-registrations. w3-claims starts after you return, because it compiles against your types.

## What you build and why

Decisions U1, U2 and U6 of common.md. `UnitSpec`, `UnitFacts`, `RiskClass`, `Lane` and `WaivedPath` live in `loom/src/models/stage/units.rs`. `StageDefinition` gains `units` and `waive`; `LoomConfig.regenerated` is declared by the main agent first. The runtime `Stage` carries the units, the waived paths and the contract writer's session id in one flattened sub-struct, `UnitRecord`, so the ledgered `Stage::default` literal grows by one line. The two plan keys travel between `StageDefinition` and `Stage` through `copy_shared_stage_fields!`, in both directions. A plan without the new keys parses and serialises as before.

## Done by the main agent before you start

- `loom/src/plan/schema/types_v2.rs`: `RegeneratedPath` (the three required keys, `deny_unknown_fields`; derives Debug, Clone, PartialEq, Eq, Serialize, Deserialize).
- `loom/src/plan/schema/mod.rs`: `RegeneratedPath` added to the `pub use types_v2::{...}` line.
- `loom/src/plan/schema/types.rs`: `LoomConfig.regenerated` (`#[serde(default, skip_serializing_if = "Vec::is_empty")] pub regenerated: Vec<RegeneratedPath>`, after `provision`) and the `RegeneratedPath` import; you own the file afterwards and leave that field as it is.
- `loom/src/plan/mod.rs`: `pub mod claims;` and `pub mod regenerated;`; both files exist holding one `//!` line.

## Files you own (exhaustive)

- loom/src/models/stage/units.rs (new)
- loom/src/models/stage/units_tests.rs (new)
- loom/src/models/stage/mod.rs
- loom/src/models/stage/types.rs
- loom/src/models/stage/defaults.rs
- loom/src/models/stage/shared_fields.rs
- loom/src/plan/schema/types.rs
- loom/src/plan/schema/mod.rs
- loom/src/plan/schema/tests/mod.rs
- loom/src/plan/schema/tests/unit_keys_tests.rs (new)
- loom/src/fs/tests_stage_loading_round_trip.rs

`models/stage/methods.rs` and `fs/stage_loading.rs` need no edit: `Stage::from_definition` and `definition_from_stage` both call the macro. Do not touch them. Never edit `regenerated.rs`, `claims/mod.rs`, `busy.rs`, `sandbox/settings.rs` (other workers).

## Code map (read at d1f0d20c6, after plans tail-and-shape and verification-core merged; read it again at the stage base, anchor by symbol, report a name that moved)

| File | Symbol | Hint |
| --- | --- | --- |
| models/stage/shared_fields.rs | `copy_shared_stage_fields!` | the field list ends with `subagent_timeout_secs` |
| models/stage/defaults.rs | `impl Default for Stage` | the group commented `// Plan` ends with `consumer_deferred: None, phases: Vec::new(),` |
| models/stage/types.rs | `pub struct Stage` | flattened sub-structs `merge`, `tally`, `retry`; the last field is `phases` |
| models/stage/mod.rs | module list, `pub use` block | |
| plan/schema/types.rs | `StageDefinition` (ends with `dependency_why`, after `consumer_deferred`), `LoomConfig` (ends with `provision`, then `stages`) | `pub use crate::models::stage::{...}` near the top; the file is 361 lines |
| plan/schema/mod.rs | `pub use types::{...}` | |
| fs/tests_stage_loading_round_trip.rs | `build_full_stage_definition` | the only `StageDefinition` literal that lists every field; it already holds `dependency_why: BTreeMap::new(),` (the file is 396 lines, a test file by its `tests_` name) |

## Pinned signatures (other workers and the contract session compile against these)

```rust
// loom/src/models/stage/units.rs; re-exported from crate::models::stage and (all but UnitRecord) from crate::plan::schema
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitSpec {
    pub id: String,
    pub owns: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub creates: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub changes: Vec<String>,
    pub brief: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub after: Vec<String>,
    pub lane: Lane,
    #[serde(default, skip_serializing_if = "UnitFacts::is_default")] pub facts: UnitFacts,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub check: Vec<AcceptanceCriterion>,
    #[serde(default, skip_serializing_if = "String::is_empty")] pub why: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnitFacts { pub settled: bool, pub mechanical: bool, pub risk: RiskClass }   // Default: true, false, RiskClass::None
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RiskClass { #[default] None, CrossModule, Concurrency, Security, OpenDesign }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lane { Haiku, Sonnet, Opus, CodexLuna, CodexTerra, CodexSol, CodexAstra, AgyHelium, AgyNeon, AgyCarbon }  // each variant renamed to its as_str spelling
impl Lane {
    pub const ALL: [Lane; 10];
    pub fn as_str(self) -> &'static str;     // "haiku", "sonnet", "opus", "codex luna", "codex terra", "codex sol", "codex astra", "agy helium", "agy neon", "agy carbon"
    pub fn provider(self) -> Implementer;    // Haiku, Sonnet, Opus -> Claude; Codex* -> Codex; Agy* -> Agy
    pub fn is_floor(self) -> bool;           // Haiku, CodexLuna, CodexTerra, AgyHelium
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaivedPath { pub path: String, pub reason: String }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UnitRecord {
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub units: Vec<UnitSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub waive: Vec<WaivedPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub contract_session: Option<String>,
}
// on Stage:           #[serde(flatten)] pub unit_record: UnitRecord,
// on StageDefinition: #[serde(default, skip_serializing_if = "Vec::is_empty")] pub units: Vec<UnitSpec>, pub waive: Vec<WaivedPath>
// on LoomConfig:      #[serde(default, skip_serializing_if = "Vec::is_empty")] pub regenerated: Vec<RegeneratedPath>
```

The error for an unknown lane is serde's own: `unknown variant \`<value>\`, expected one of \`haiku\`, \`sonnet\`, \`opus\`, \`codex luna\`, \`codex terra\`, \`codex sol\`, \`codex astra\`, \`agy helium\`, \`agy neon\`, \`agy carbon\``. Write no custom deserialiser: the derive renames give that text. The unit `id` pattern, `after` references and every other rule are stage `units-verify`'s; add none.

## Steps

1. Create `units.rs` with the signatures above, each field and type carrying a one-line doc comment. Implement `UnitFacts::default` by hand (`settled: true, mechanical: false, risk: RiskClass::None`) and `pub(crate) fn is_default(&self) -> bool { *self == Self::default() }`. Write `Lane::as_str`, `provider` and `is_floor` as plain `match` and `matches!` tables, and `ALL` in the order of the enum. Rename each `Lane` variant with `#[serde(rename = "...")]` to its `as_str` text.
2. Add the two inherent methods the macro calls, in `units.rs`:

```rust
impl StageDefinition {
    pub(crate) fn unit_fields(&self) -> (Vec<UnitSpec>, Vec<WaivedPath>) {
        (self.units.clone(), self.waive.clone())
    }
    pub(crate) fn set_unit_fields(&mut self, (units, waive): (Vec<UnitSpec>, Vec<WaivedPath>)) {
        self.units = units;
        self.waive = waive;
    }
}
```

   and the same two methods on `Stage`, reading and writing `self.unit_record.units` and `self.unit_record.waive` (leave `contract_session` alone). Imports: `use super::{AcceptanceCriterion, Implementer, Stage};`, `use crate::plan::schema::StageDefinition;`.
3. `models/stage/mod.rs`: `pub mod units;` (public on purpose: plan 4 writes `use crate::models::stage::units::Lane;`), `#[cfg(test)] mod units_tests;`, and `pub use units::{Lane, RiskClass, UnitFacts, UnitRecord, UnitSpec, WaivedPath};` in the `pub use` block.
4. `models/stage/types.rs`: add to `Stage`, after `phases`, a doc comment (the stage's units and waived paths copied from the plan, and the session id of its contract writer, set by the daemon) and `#[serde(flatten)] pub unit_record: UnitRecord,`. Import `UnitRecord` as the neighbouring flattened types are imported.
5. `models/stage/defaults.rs`: append `unit_record: UnitRecord::default(),` to the last line of the literal (the `// Plan` group) and import `UnitRecord`. One line of growth, no ledger raise.
6. `models/stage/shared_fields.rs`: add `to.set_unit_fields(from.unit_fields());` as the last line of the macro and a sentence to its doc comment: units and waive sit in `Stage::unit_record`, so the two inherent methods carry them. `contract_session` is runtime state and is not copied.
7. `plan/schema/types.rs`: add `units` and `waive` to `StageDefinition` after `dependency_why`, its last field with the attributes above and doc comments (`LoomConfig.regenerated` is already there). Re-export `Lane, RiskClass, UnitFacts, UnitSpec, WaivedPath` from `crate::models::stage` in the existing `pub use` block there.
8. `plan/schema/mod.rs`: add the five names to the `pub use types::{...}` list.
9. `tests_stage_loading_round_trip.rs`: add to `build_full_stage_definition` one unit (`lane` `CodexTerra`, one `owns`, `creates`, `changes`, `after`, `why`, non default facts, and a `check` with one string criterion and one `AcceptanceCriterion::Extended` with `timeout_secs: Some(90)` and `exit_code: Some(0)`) and one `WaivedPath`. The function is 40 lines and may not pass 50: build the unit in a helper `fn full_unit() -> UnitSpec`. Add the test below.
10. `loom/src/plan/schema/tests/mod.rs`: add `pub(crate) fn fixture_unit(stage_id: &str) -> UnitSpec` (id `<stage_id>-work`, empty `owns`, `brief` `doc/plans/briefs/fixture/<stage_id>.md`, `lane` `Lane::Haiku`, every other field at its default) and give the standard stage that `create_valid_metadata_v2` builds `units: vec![fixture_unit(<its id>)]`. A later stage of the plan makes a unit mandatory for a standard stage of a version 2 plan; the builder and the helper carry one before that rule exists, so the tests built on them keep passing (decision U7). The workers w6-fixtures-src and w7-fixtures-tests use the helper.

## Tests to write

`units_tests.rs` (use `crate::yaml::from_str` and `crate::yaml::to_string`, the project's YAML entry points):

- `lane_strings_are_exactly_the_ten`: for each of `Lane::ALL`, `yaml::to_string` of the lane trims to `as_str()` and parsing that text returns the lane; `Lane::ALL` holds ten distinct values. Rejects a rename that drifts from `as_str`.
- `an_unknown_lane_lists_the_ten`: for `opus-4`, `Haiku`, `codex-terra`, `claude-haiku`, `codex`, `gpt-6.1-terra`, an empty string, each in a `lane:` line of a unit, parsing fails and the message holds the value and all ten spellings. Rejects a lenient parser (case folding, hyphen aliases, model names).
- `provider_and_floor_tables_are_whole`: all ten rows spelled out in the test: provider and floor flag per lane. Rejects a floor that includes `codex sol` or `agy neon`.
- `facts_default_to_settled_unmechanical_no_risk`: `UnitFacts::default()` is `true, false, None`; a unit without `facts` has that value.
- `a_partial_facts_map_keeps_the_other_defaults`: `facts: {mechanical: true}` gives `settled: true, risk: None`; `risk: cross-module` and `risk: open-design` parse; `risk: Security` and `risk: crossmodule` fail.
- `unit_spec_rejects_unknown_keys_by_name`: a unit holding `model: opus` fails with `model` in the message; `facts: {speed: fast}` fails with `speed`; a `waive` entry with `why` fails with `why`; a unit without `lane`, `brief`, `id` or `owns` fails naming the missing key.
- `a_unit_check_keeps_both_criterion_forms`: `check: ["pytest tests/store"]` and a map with `command`, `timeout_secs`, `exit_code` and `stdout_contains` both parse and serialise back unchanged. Rejects a `Vec<String>` check.
- `an_empty_unit_serialises_without_optional_keys`: the serialised minimal unit holds no `creates`, `changes`, `after`, `facts`, `check` or `why` key.
- `risk_class_is_kebab_case`: the five wire names.

`plan/schema/tests/unit_keys_tests.rs` (add `mod unit_keys_tests;` to `tests/mod.rs`):

- `a_stage_definition_reads_units_and_waive`: a stage mapping parses with two units and one waive entry; a unit `after` list and `owns` globs come back as written.
- `a_loom_config_reads_regenerated`: `regenerated` with two entries (one `working_dir: web`, one `working_dir: .`) parses on a `LoomConfig`.
- `a_plan_without_the_keys_serialises_as_before`: a `StageDefinition::default()` and a `LoomConfig` with no entries serialise with no `units`, `waive` or `regenerated` key.
- `the_keys_parse_for_a_python_and_a_typescript_stage`: one stage of Python paths (`src/store/load.py`, `tests/store/test_load.py`, check `pytest tests/store/test_load.py`) and one of TypeScript paths (`web/src/lib/store.ts`, check `bunx vitest run web/src/lib/store.test.ts`) parse; nothing in the types reads an extension.

`tests_stage_loading_round_trip.rs`: add `units_and_waive_survive_the_stage_file_round_trip` beside `v2_fields_survive_stage_file_round_trip`: the units and waived paths of `build_full_stage_definition` come back equal from `extract_stage_definition`; `parse_stage_from_markdown` gives a `Stage` whose `unit_record.units` and `unit_record.waive` equal them and whose `contract_session` is `None`; a `Stage` with `unit_record.contract_session = Some("s1".into())` keeps it through `serialize_stage_to_markdown` and `parse_stage_from_markdown`, while the definition projected from it is unchanged. Rejects a macro line that copies one direction only, and a flatten that drops the `Extended` check.

Also assert in the same file that a stage built from a definition with no units serialises to a document with no line starting `units:`, `waive:` or `contract_session:`.

## Checks

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/models/stage/units.rs loom/src/models/stage/units_tests.rs loom/src/plan/schema/tests/unit_keys_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib models::stage::units
cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests::unit_keys
cargo test --manifest-path loom/Cargo.toml --lib fs::stage_loading::tests_round_trip
cargo test --manifest-path loom/Cargo.toml --lib models::stage::methods::tests
```

Do not run git, the whole suite, or clippy over the project.

## Traps

- knowledge `architecture/plan-lifecycle-and-fields.md`, section "Plan Version 2: Fields, Validation, and plan verify Lints": a new `Stage` field grows the ledgered `Stage::default` literal; pay with the flattened sub-struct. The macro copies same-named fields: `Stage.units` does not exist, which is why two inherent methods carry the pair.
- `StageDefinition` is `deny_unknown_fields` and has no `PartialEq`: assert fields one by one, and compare units through `UnitSpec`'s own `PartialEq`.
- `#[serde(flatten)]` buffers the input. If `yaml::from_str` of a stage file holding a map-form `check` fails inside `UnitRecord`, stop and report the error text and the failing key: do not move the fields onto `Stage` yourself.
- `RiskClass::None` shadows nothing inside `units.rs` as long as the file never imports `Option::None` by glob; write `RiskClass::None` qualified everywhere.
- `models/stage/types.rs` and `plan/schema/types.rs` sit under the 400-line limit; stay under it.
- `from_definition_copies_all_runtime_policy_fields` in `methods_tests.rs` ends in `..Default::default()` and needs no edit; leave it (its function sits in the maintainability ledger).

## Report

Files changed, the exact serde error text for an unknown lane and for an unknown unit key as printed, any name that moved, compile and test tails. Sentences made false (for the doctrine stage): none expected.