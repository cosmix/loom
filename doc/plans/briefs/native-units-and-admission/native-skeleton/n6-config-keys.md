# native-skeleton / n6-config-keys

Lane: codex terra, effort high; common.md rule 13 binds you.

Read `doc/plans/briefs/native-units-and-admission/common.md` (rule 10, SK1 to SK8, NS1 to NS9), `queue-skeleton/shared-types.md` and `queue-skeleton/merge-list.md` first. The merge list's settlements S1 to S9 bind you. Statements about the tree were read at 62beb743c: read each file again at your stage base and anchor every edit by symbol name or a sentinel for `rg -F`, never by line number. A declaration that does not compile against the base is reported, never bent. This worker belongs to stage `native-skeleton`, which shares no file with stage `queue-skeleton` and does not depend on it: name nothing of `crate::units`.

## Goal

SK7: six keys, registered with field, getter, lenient parse, render arm, range and tier, and every registry test and fixture that names the key set, in one merge. Defaults: `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers` 0 (no ceiling); `ceilings.shift_percent` 75 (1 to 100); `native.codex_subagents`, `native.agy_subagents` true. No getter of this worker bounds anything by default. Stages at once has its key already, `ceilings.max_parallel` (DP11): add none, and leave its row, default and bound as they are.

## Files you own

- `loom/src/user_config/keys.rs`, `keys_ceilings.rs` (new), `native.rs` (new), `mod.rs`, `loaded.rs`, `render.rs`, `parse.rs`, `value.rs`, `workspace.rs`, plan 2's `ceilings.rs`, `ceilings_tests.rs`, `tests.rs`, `units_keys_tests.rs` (new)
- `loom/src/commands/status/web/config_api.rs` (the contract module line only), `loom/src/commands/status/web/config_api/tests.rs`, `config_api/tests/typed_values.rs`
- `web/src/api/fixtures/config.json`, `web/src/components/settings-model.test.ts`
- any other test that counts keys or sections (`commands/config/tui/tests*`), listed in your report

## Read first

- Plan 2's `ceilings.check_commands` everywhere: `rg -n "check_commands" loom/src web/src`. Copy its pattern for each of the four new `ceilings.*` keys, project tier included (`workspace::resolve` and the section readability check).
- `native-subagents/skeleton-surface.md` section 1: the two `native.*` rows mirror `update.check` (user tier only).
- `user_config/keys.rs::number_min` and `number_max`, `parse.rs::get_u32`, `value.rs::in_range`; `ceilings.rs` (`CeilingsSection`, `ceilings_value_of`, `ceilings_toml`, `project_ceiling`), which already holds `ceilings.max_parallel` and `ceilings.check_commands`.
- `config_api/tests.rs::the_config_fixture_matches_a_real_payload`: its doc says how to regenerate the fixture (`REGEN_FIXTURE`, then `oxfmt` from `web/`).

## What to build

1. The rows, in a new module `loom/src/user_config/keys_ceilings.rs` after the pattern of `keys_hosted.rs` and `keys_models.rs`: `keys.rs` holds 344 lines and six rows more would leave it no room. `CEILINGS_KEYS` moves there and gains the four new `ceilings.*` rows (`ValueKind::Number`) between `ceilings.max_parallel` and `ceilings.check_commands`; `NATIVE_KEYS` holds the two rows of the surface (`ValueKind::Bool`). In the concatenation of the registry the native group goes before the ceilings group. The frozen contract `ceilings_contract_tests.rs::the_key_is_registered_last_with_minimum_one` requires `ceilings.check_commands` to be the last entry of `KEYS`: this order keeps it true, and you do not edit that file.
2. The section `[native]`, its two fields and its getters in a new module `loom/src/user_config/native.rs`, after the pattern of `docs.rs`; `mod.rs` gains the module line and the field. Fields, getters with the defaults above (getters `ceilings_claude_workers`, `ceilings_codex_workers`, `ceilings_agy_workers`, `ceilings_shift_percent`, `native_codex_subagents`, `native_agy_subagents`), lenient parse, render arms, `--print` section.
3. Range: `number_min` gives 1 for `ceilings.shift_percent`. The upper bound exists: `pub fn number_max(name: &str) -> u32` beside `number_min`, already checked by `parse::get_u32` and `value::ConfigValue::in_range`; add the arm `"ceilings.shift_percent" => 100`.
4. Tests and fixtures: `ceilings_tests.rs::to_toml_string_renders_ceilings` pins the printed `[ceilings]` section, whose keys print in alphabetical order: its expected text gains `agy_workers`, `claude_workers`, `codex_workers` and `shift_percent`, and nothing else in that file changes. Then regenerate `config.json` through the test's own path; update the settings model test's section list and row counts, `typed_values.rs`'s number-key count, the project-scope section lists in `config_api/tests.rs` (`ceilings` project, `native` user only), and any count test the compiler or the suite run shows.

## Tests to write (`units_keys_tests.rs`)

`each_new_key_has_its_default`; `each_new_key_parses`; `check_commands_stays_the_last_key`; `shift_percent_refuses_0_and_101_and_accepts_1_and_100` (both `KeySpec::parse` and the lenient file parse); `a_negative_worker_count_is_refused`; `the_native_keys_are_user_tier_only`; `the_ceiling_keys_are_project_scoped`; `the_native_keys_round_trip` (each of the two keys set to `false`, written, loaded again and rendered: the getter gives `false`, the other key keeps its default `true`, and the printed file holds a `[native]` section with that one value; rejects a key wired to its neighbour or left out of the render arms).

Contract files (merge list, "Contract files the skeleton declares"): you declare and create, each with one doc line and its `#[cfg(test)] mod` line in the parent the table names: `loom/src/commands/config/ceilings_contract_tests.rs`, `loom/src/commands/config/tui/tests/ceilings.rs`, `loom/src/commands/status/web/config_api/ceilings_contract_tests.rs`. The parent files of those lines are yours for that line.

`loom/src/user_config/mod.rs` also holds the line `mod units_keys_contract_tests;` of this stage's contract writer, who works in this worktree: keep exactly one such line, add it if it is absent, and never create, empty or edit `units_keys_contract_tests.rs`.

## Check before reporting

Workers n1 to n5 change the native records at the same time, and a test target compiles only when all of their edits are in: errors in their files are expected, and a command that cannot pass for that reason is named in your report; the main agent runs it after every worker has returned.

```bash
cargo test --manifest-path loom/Cargo.toml --lib user_config
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::config_api
cargo test --manifest-path loom/Cargo.toml --lib commands::config
(cd web && bunx vitest run src/components/settings-model.test.ts)
```

## Traps

- `README.md` lists keys; it is doctrine text (rule 2): leave it and list the sentence in your report.
- The key names a test or a surface lists come from `KEYS`: a row you add out of the order of step 1 fails the frozen contract, never a test of yours.

## Report

Files changed; every existing test you edited and why; lines added and deleted outside tests.
