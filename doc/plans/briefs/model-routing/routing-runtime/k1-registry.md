# K1: key registry and resolvers

Lane: codex, `gpt-6.2-astra`, effort high. First read `common.md` in this directory: it pins every
key name, default and signature you implement.

## Files owned

- `loom/src/claude.rs`
- `loom/src/user_config/mod.rs` (only the `mod` lines for the split files below)
- `loom/src/user_config/models.rs`
- `loom/src/user_config/keys.rs`
- `loom/src/user_config/tests.rs`
- `loom/src/fs/work_dir/config_sections.rs`
- `loom/src/fs/work_dir/config_sections/models_config.rs`
- `loom/src/fs/work_dir/config_sections/models_config/tests.rs`
- `loom/src/fs/work_dir/config_sections/routing.rs` (new)
- `loom/src/models/dispute.rs`
- On the size routes named below: `loom/src/user_config/keys_models.rs` and
  `loom/src/models/dispute_slot.rs` (both certain), `loom/src/user_config/models_toml.rs`
  (only if `models.rs` passes 360 lines), `loom/src/models/mod.rs` (only if the `#[path]`
  route below cannot work)
- `loom/src/user_config/workspace.rs` (item 7)

Read-only: `loom/src/models/stage/defaults.rs` (unit D changes it beside you),
`loom/src/models/integrity.rs`, the frozen contract files.

## Pattern to follow

`models.contract_writer_model` / `models.contract_writer_effort` is the most recent key pair.
Trace it and repeat every site for the seven new keys:

1. `loom/src/claude.rs`: `DEFAULT_CONTRACT_WRITER_MODEL` / `_EFFORT`. Add
   `DEFAULT_ADJUDICATION_MODEL`, `DEFAULT_ADJUDICATION_EFFORT`, `DEFAULT_ADJUDICATION_EDIT_MODEL`,
   `DEFAULT_ADJUDICATION_EDIT_EFFORT`, `DEFAULT_MERGE_MODEL`, `DEFAULT_MERGE_EFFORT` with the
   values in `common.md`. In the same file change the four existing constants `common.md` lists
   under "Changed built-in defaults" (`DEFAULT_CODE_REVIEWER_EFFORT`,
   `DEFAULT_CONTRACT_WRITER_MODEL`, `DEFAULT_CONTRACT_WRITER_EFFORT`, the pressure Claude effort
   constant) and their doc comments.
2. `loom/src/user_config/models.rs`: struct field, parse (`parse::get_enum`), getter, the
   `session_slot` arm, and one slot in `models_toml` (a single hand-ordered `format!`: extend the
   string and the argument list together). The getter of `standard_code_reviewer_model` is
   `self.models.standard_code_reviewer_model.as_deref().unwrap_or_else(|| self.code_reviewer_model())`.
   Add a second accessor that returns the raw `Option<&str>`, which the resolver needs to tell
   "set" from "unset". The file is 259 lines: if the additions pass 360, move `models_toml` and
   its helpers into a new sibling file `loom/src/user_config/models_toml.rs` and add it to your
   report.
3. `loom/src/user_config/keys.rs`: one `KeySpec` per key in `BASE_KEYS`, right after the
   contract writer pair, in this order: `adjudication_model`, `adjudication_effort`,
   `adjudication_edit_model`, `adjudication_edit_effort`, `merge_model`, `merge_effort`,
   `standard_code_reviewer_model`. The `KEYS` order of `loom config --list`, the TUI table and
   the web payload stays: every `models.*` entry sits between `pressure.rounds` and
   `plan.document_summary_model`; unit W's expected row list depends on it. Help texts: "Model a dispute adjudication session runs on", "Reasoning effort
   of a dispute adjudication session", "Model that adjudicates an integrity dispute made only of
   assertion edits", "Reasoning effort for an integrity dispute made only of assertion edits",
   "Model a merge conflict resolver starts on", "Reasoning effort a merge conflict resolver
   starts on", "Model of the first review round in a standard stage; unset uses
   models.code_reviewer_model". The file is 369 lines and seven entries add about 49, so the
   split is certain: move the `models.*` entries into `loom/src/user_config/keys_models.rs`
   (declared in `loom/src/user_config/mod.rs` beside `pub mod keys_hosted;` at line 67) as a
   `pub const MODELS_KEYS: &[KeySpec]`, split `BASE_KEYS` (`keys.rs:72`) into the entries before
   the models block and the entries after it, and extend the const fn `all_keys`
   (`keys.rs:334-345`, which today copies `BASE_KEYS` then `HOSTED_KEYS` in `while` loops) to
   copy head, `MODELS_KEYS`, tail, then `HOSTED_KEYS`, so the key order above does not change.
   Never append the models entries after the hosted ones.
4. `loom/src/fs/work_dir/config_sections/models_config.rs`: the seven fields on `ModelsConfig`
   and a validated accessor for each, like the contract writer accessors near line 117, each
   `pub(super)` so `routing.rs` can call it. Make `resolve_from` (`:148`),
   `resolve_contract_writer_from` (`:243`) and the `#[cfg(test)]` method
   `ModelsConfig::from_section_toml` (`:47`) `pub(crate)` (keep `from_section_toml` behind
   `#[cfg(test)]`): the frozen `routing_contract_tests.rs` is a child of `config_sections`,
   a sibling of `models_config`, and calls all three.
5. `loom/src/fs/work_dir/config_sections/routing.rs` (new): the six functions pinned in
   `common.md`. The `_from` functions are pure. Re-export all six with `pub use` from
   `loom/src/fs/work_dir/config_sections.rs` where `resolve_contract_writer_model_effort` is
   re-exported, and add
   `#[cfg(test)] pub(crate) use models_config::{resolve_contract_writer_from, resolve_from};`
   (a non-test re-export nothing uses fails clippy `-D warnings`). The contract file imports
   all of them with `use super::{...}`.
6. `loom/src/models/dispute.rs`: `AdjudicationSlot` and `DisputeKind::adjudication_slot`,
   written with `matches!` or a wildcard arm so a `DisputeKind` variant another plan adds
   judges on `General`. The file is 384 lines, so the split is certain: put both in
   `loom/src/models/dispute_slot.rs`, declared from `dispute.rs` with
   `#[path = "dispute_slot.rs"] mod dispute_slot;` the way `dispute.rs:19-24` declares
   `dispute_criterion.rs` and `dispute_replacement.rs`, and `pub use dispute_slot::AdjudicationSlot;`
   so the contract tests import it from `crate::models::dispute`. `loom/src/models/mod.rs` then
   needs no change. `AdjudicationSlot` also derives `Serialize, Deserialize` with
   `#[serde(rename_all = "snake_case")]`: unit K2 stores it on `Session`.
7. `loom/src/user_config/workspace.rs`: `loom config --list`, `loom config --print` and the
   dashboard report through `Workspace::value_of` (`:116`) and `Workspace::shadows` (`:125`).
   For `models.standard_code_reviewer_model`, when the project file does not set it,
   `value_of` today falls through to the user tier's getter, which ignores a project
   `code_reviewer_model`; the reviewer hook would then run sonnet while the report says opus.
   Name the inheritance once in this file (the standard key inherits from
   `models.code_reviewer_model`). When the project does not set the standard key and the user
   file does not set it either, `value_of` returns `value_of(models.code_reviewer_model)` and
   `shadows` returns `shadows(models.code_reviewer_model)`; when the user file sets it,
   `value_of` returns the user value as today. `has_key` is unchanged, so the dashboard's
   explicit-set flag stays false for an inherited value. Add tests in
   `loom/src/user_config/tests.rs` (workspace.rs has no test module; open a `Workspace` on a
   temporary root the way `loom/src/commands/status/web/config_api/tests.rs` does): project `code_reviewer_model = "sonnet"` with an empty user config
   reports sonnet with project source; adding `standard_code_reviewer_model = "haiku"` reports
   haiku; removing it again reports sonnet. The frozen contract
   `config-list-reports-routing-defaults` (`loom/tests/routing_config_cli_contracts.rs`) checks
   the same through the built binary.

## Tests in files you own

- `loom/src/user_config/tests.rs`: `assert_default_value` panics on a key without an arm. Add
  the seven arms (`models.standard_code_reviewer_model` expects `opus`, the resolved default).
  Update the default literals `common.md` changes in `defaults_when_the_file_is_absent` and in
  `assert_default_value`: reviewer effort, contract writer model and effort, pressure Claude
  effort, and also the values unit D changes in files it owns (standard effort, knowledge
  model, knowledge-distill effort, integration-verify model and effort, pressure codex effort,
  plan authoring effort, overview model), since this test file reads them.
- `loom/src/fs/work_dir/config_sections/models_config/tests.rs`: the same literal updates
  (`falls_back_to_the_stage_type_built_in_when_nothing_is_set`,
  `a_project_key_absent_from_a_present_section_falls_through`,
  `an_out_of_set_project_value_is_ignored`, `code_reviewer_defaults_to_opus_high`,
  `contract_writer_defaults_to_opus_high`; rename the last two to state the new values). Add a
  test that a project `[models]` section using each new key still parses.

Change a pinned literal only to the value `common.md` gives. Never delete an assertion.

## Done

`cargo check --manifest-path loom/Cargo.toml --all-targets` passes for the files you own (errors
in `loom/src/orchestrator/adjudication`, `loom/src/orchestrator/terminal/launch` and
`loom/src/commands/hook` belong to K2, which runs after you). Your report lists every new
public name, so K2 can be told of any deviation from `common.md`.
