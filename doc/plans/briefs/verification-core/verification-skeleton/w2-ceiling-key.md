# w2-ceiling-key: the key ceilings.check_commands

Read `doc/plans/briefs/verification-core/common.md` in full first. Stage `verification-skeleton` of plan `verification-core`: it merges the shared types, registrations and stubs that four later stages touch, so they run side by side. A stub is `todo!("replaced by stage <id>")` behind an entry point nothing reaches before that stage merges. You settle no design question: where this brief is silent or the tree contradicts it, stop and report.

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you.

Statements about the repository were read at commit 62beb743c; the files named here are identical at 3d7d3271f. Plan 1 rewrites `loom/src/host_verify/{mod,child,child_complete,store,history}.rs` and `loom/src/plan_stats/{record,gates}.rs` before this stage runs: read every file again at the stage base (`loom map --outline <file>`, then the range) and anchor by symbol, never by line number. A listed name that is missing at the stage base: stop and report the name you found.

Rules: production files at most 400 lines, functions at most 50 (`wc -l` each file you grow; over the limit, report instead of editing past it). Compile with `cargo check --manifest-path loom/Cargo.toml --lib --profile test`; format only your own files with `rustfmt --edition 2021 <files>`. Never run clippy, the whole suite or a formatter over the project. Never run git commit or loom stage commands. Edit only the files under "Files you own". No fetch, no install.

## Files you own

- `loom/src/user_config/ceilings.rs`
- `loom/src/user_config/ceilings_tests.rs`
- `loom/src/user_config/keys.rs`
- `loom/src/user_config/mod.rs`
- `loom/src/user_config/loaded.rs`
- `loom/src/user_config/render.rs`
- `loom/src/user_config/workspace.rs`
- `loom/src/user_config/tests.rs`
- `loom/src/user_config/value.rs`
- `loom/src/user_config/parse.rs`
- `loom/src/commands/config/tests.rs`
- `loom/src/commands/status/web/config_api/tests.rs`
- `web/src/api/fixtures/config.json`
- `web/src/components/settings-model.ts`
- `web/src/components/settings-model.test.ts`

## Task

Register one key, `ceilings.check_commands`: a number, minimum 1, maximum 256, default 4, with a user value and a project override (the project value wins). It sits in a new section `[ceilings]`, the last section of the registry. Nothing reads it yet: stage `check-concurrency` reads it through `check_commands_in_force` at each slot attempt, and stage `check-settings` shows a figure beside it. After your stage the key is settable with `loom config -k ceilings.check_commands 6` (and `--project`), in the settings screen that bare `loom config` opens and in the web settings dialog, because all three list every registered key. README rows are another stage's.

Template for a section file: `loom/src/user_config/docs.rs` (53 lines). The worked example of a number with a minimum of 1 and a project tier: `pressure.step_timeout_secs` (`keys.rs` row, `number_min`, `pressure.rs`, `workspace.rs`).

### Edits

1. `keys.rs`: a `CEILINGS_KEYS` group with one `KeySpec` { name `ceilings.check_commands`, section `ceilings`, field `check_commands`, kind `ValueKind::Number`, help `How many project commands loom runs at once (1 to 256; default 4)` }; add it last to `KEY_COUNT` and to the `groups` array of `all_keys` (after `HOSTED_KEYS`); add the name to the minimum-1 arm of `number_min` and to its doc comment. Beside it add `pub fn number_max(name: &str) -> u32`: `super::ceilings::MAX_CHECK_COMMANDS` for this key, `u32::MAX` for every other. `value.rs`: `at_least_min` also refuses a number above `number_max` (`{name}: {number} is above the maximum of {max}`); rename it `in_range` with its callers. `parse.rs` `get_u32`: the same check with the same wording as its minimum. The pool that enforces the ceiling (stage `check-concurrency`) takes its bound from the same constant, so no screen can show a value the pool does not use.
2. New `ceilings.rs` (module `pub(crate) mod ceilings;` in `mod.rs`, beside `mod docs;`): `pub(super) struct CeilingsSection { check_commands: Option<u32> }` with `parse(doc: &parse::Doc)` using `parse::get_u32(doc, "ceilings", "check_commands")` (it applies the minimum), `pub const DEFAULT_CHECK_COMMANDS: u32 = 4;`, `pub const MAX_CHECK_COMMANDS: u32 = 256;` (doc: the bound guards against a typo that would open thousands of lock files), `impl UserConfig { pub fn ceiling_check_commands(&self) -> u32 }` (value or default), `pub(super) fn ceilings_value_of(&self, spec) -> Option<(ConfigValue, Origin)>`, `pub(super) fn ceilings_toml(&self) -> String` (`[ceilings]\ncheck_commands = N\n`), all shaped like `docs.rs`.
3. `ceilings.rs`: `pub(crate) fn check_commands_in_force(work_dir: &Path) -> usize`. `work_dir` is the `.loom/work` directory. Order: the integer `ceilings.check_commands` of `<work_dir>/config.toml` when it is in 1 to `MAX_CHECK_COMMANDS`; else `UserConfig::load().ceiling_check_commands()`; else 4; the result is at least 1. It never fails and reads both files at every call: read the project file with `crate::fs::work_dir::read_config(work_dir)` and treat any error, a missing table or a wrong type as "not set". Mark it `#[allow(dead_code)] // read by the slot taker of stage check-concurrency, which removes this allow`: nothing calls it before that stage.
4. `mod.rs`: `ceilings: ceilings::CeilingsSection` in `UserConfig`; `#[cfg(test)] mod ceilings_tests;`. `loaded.rs`: `ceilings: ceilings::CeilingsSection::parse(&doc),` in `parse_document_lenient`.
5. `render.rs`: `value_of` gains an `if let Some(resolved) = self.ceilings_value_of(spec)` step; `to_toml_string` renders `[ceilings]` first (alphabetical, before `[context]`), and its doc comment names the new order.
6. `workspace.rs`: in `resolve`, add `"ceilings"` to the arm `"models" | "plan" | "docs"`; in `section_readable`, `"docs" | "ceilings" => section.is_table()`; the module doc lists the sections that shadow: add `[ceilings]`. Check `ConfigValue::from_toml_value`: if it does not apply the minimum, a hand-written `check_commands = 0` in the project file is shown as in force while `check_commands_in_force` ignores it; report this, do not fix it.
7. `user_config/tests.rs`: `("ceilings.check_commands", "4")` in `LITERAL_DEFAULTS`; the section-order test `to_toml_string_renders_every_key_resolved` asserts `ceilings` before `context` (update its comment). `commands/config/tests.rs`: it enumerates `keys::KEYS`; no edit expected, run it and report.
8. `commands/status/web/config_api/tests.rs`: the two hard-coded lists `matches!(key.section, "pressure" | "models" | "plan" | "docs")` (in `only_the_workspace_backed_keys_carry_a_project_scope` and `project_scoped_covers_the_workspace_backed_keys`) gain `| "ceilings"`, because the key has a project scope. Without that edit both tests go red.
9. Fixture `web/src/api/fixtures/config.json` is regenerated, never hand-edited. The crate must compile first (stage worker `w1-exclusive` is fixing every `TruthCheck` literal in parallel: if the compile fails there, finish your edits, then report the first error and the commands still to run; the orchestrator runs them). From the repository root:

```text
REGEN_FIXTURE=$PWD/web/src/api/fixtures/config.json cargo test --manifest-path loom/Cargo.toml --lib the_config_fixture_matches_a_real_payload
cd web && node_modules/.bin/oxfmt src/api/fixtures/config.json
cargo test --manifest-path ../loom/Cargo.toml --lib the_config_fixture_matches_a_real_payload
```

Then `git diff --stat web/src/api/fixtures/config.json`: only one new entry (`ceilings.check_commands`, scopes user and project, default 4) may be added; any other change means a different key moved: stop and report.
10. Web: `settings-model.test.ts` test "groups the fixture into six sections in registry order": seven sections, `"ceilings"` last, title updated. `settings-model.ts`: add `ceilings: "ceilings"`? No: a section without a title shows its prefix, which reads `ceilings`; add only `SECTION_CAPTIONS.ceilings = "how many project commands loom runs at once"`. Run the other settings tests and fix only an expectation that enumerates sections or counts entries; `web/node_modules` is provisioned by the plan.

### Tests (new file `user_config/ceilings_tests.rs`; hermetic: use `redirect_user_config` and a `tempfile` directory for the project file, as `docs_contract_tests.rs` does)

- `the_default_is_four`, `a_user_value_applies`, `the_project_value_wins_over_the_user_value`, `a_project_value_of_zero_is_ignored`, `the_maximum_is_accepted_and_one_more_is_not` (256 and 257, through the parser, the user file and the project file: 256 is in force, 257 is refused by the parser and in a file counts as not set), `an_unreadable_project_file_falls_back_to_the_user_value`, `the_result_is_never_below_one`, `the_key_is_registered_last_with_minimum_one` (`KEYS.last()`, `number_min`), `to_toml_string_renders_ceilings`.
- In `commands/config/tests.rs`: `setting_ceilings_check_commands_to_zero_is_refused` through `set_key("ceilings.check_commands", "0")`, the error names the key.

## Commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --profile test
cargo test --manifest-path loom/Cargo.toml --lib user_config
cargo test --manifest-path loom/Cargo.toml --lib commands::config
cargo test --manifest-path loom/Cargo.toml --lib config_api
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::tests::config_api
cd web && node_modules/.bin/vitest run src/components/settings-model.test.ts src/components/settings-dialog.test.tsx
cd web && bun run typecheck && bun run lint && node_modules/.bin/oxfmt --check src/components/settings-model.ts src/components/settings-model.test.ts src/api/fixtures/config.json
rustfmt --edition 2021 --check <each Rust file you edited>
```

The last Rust command runs `loom/src/commands/status/web/tests/config_api.rs`, which compares the payload entry count to `KEYS` minus the operator keys.

## Report

Files changed; the commands you ran with their results; anything the tree contradicted; assumptions; any file outside your list that needed an edit (name it, do not edit it).
Name every test that went red when the key was added and what you changed for it.
