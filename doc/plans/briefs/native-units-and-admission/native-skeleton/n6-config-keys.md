# native-skeleton / n6-config-keys

Lane: codex terra, effort high; common.md rule 13 binds you.

Read `doc/plans/briefs/native-units-and-admission/common.md` (rule 10, SK1 to SK8, NS1 to NS9), `queue-skeleton/shared-types.md` and `queue-skeleton/merge-list.md` first. The merge list's settlements S1 to S9 bind you. Statements about the tree were read at 62beb743c: read each file again at your stage base and anchor every edit by symbol name or a sentinel for `rg -F`, never by line number. A declaration that does not compile against the base is reported, never bent. This worker belongs to stage `native-skeleton`, which shares no file with stage `queue-skeleton` and does not depend on it: name nothing of `crate::units`.

## Goal

SK7: seven keys, registered with field, getter, lenient parse, render arm, range and tier, and every registry test and fixture that names the key set, in one merge. Defaults: `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers` 0 (no ceiling); `ceilings.stages_at_once` 4 (minimum 1); `ceilings.shift_percent` 75 (1 to 100); `native.codex_subagents`, `native.agy_subagents` true. No getter of this worker bounds anything by default.

## Files you own

- `loom/src/user_config/keys.rs`, `mod.rs`, `loaded.rs`, `render.rs`, `parse.rs`, `value.rs`, `workspace.rs`, plan 2's `ceilings.rs`, `tests.rs`, `units_keys_tests.rs` (new)
- `loom/src/commands/status/web/config_api/tests.rs`, `config_api/tests/typed_values.rs`
- `web/src/api/fixtures/config.json`, `web/src/components/settings-model.test.ts`
- any other test that counts keys or sections (`commands/config/tui/tests*`), listed in your report

## Read first

- Plan 2's `ceilings.check_commands` everywhere: `rg -n "check_commands" loom/src web/src`. Copy its pattern for each of the five `ceilings.*` keys, project tier included (`workspace::resolve` and the section readability check).
- `native-subagents/skeleton-surface.md` section 1: the two `native.*` rows mirror `update.check` (user tier only).
- `user_config/keys.rs::number_min`, `parse.rs::get_u32`, `value.rs::at_least_min`.
- `config_api/tests.rs::the_config_fixture_matches_a_real_payload`: its doc says how to regenerate the fixture (`REGEN_FIXTURE`, then `oxfmt` from `web/`).

## What to build

1. The five `ceilings.*` rows after `ceilings.check_commands` (`ValueKind::Number`), then a section `[native]` with the two rows of the surface (`ValueKind::Bool`). Fields, getters with the defaults above (getters `ceilings_claude_workers`, `ceilings_codex_workers`, `ceilings_agy_workers`, `ceilings_stages_at_once`, `ceilings_shift_percent`, `native_codex_subagents`, `native_agy_subagents`), lenient parse, render arms, `--print` section.
2. Range: `number_min` gives 1 for `ceilings.stages_at_once` and `ceilings.shift_percent`. When the base has no upper bound mechanism, add `pub fn number_max(name: &str) -> Option<u32>` beside `number_min` (`Some(100)` for `ceilings.shift_percent`) and check it in `parse::get_u32` and `value::at_least_min` with the message `{number} is above the maximum of {max}`; when plan 2 left one, use it.
3. Tests and fixtures: regenerate `config.json` through the test's own path; update the settings model test's section list and row counts, `typed_values.rs`'s number-key count, the project-scope section lists in `config_api/tests.rs` (`ceilings` project, `native` user only), and any count test the compiler or the suite run shows.

## Tests to write (`units_keys_tests.rs`)

`each_new_key_has_its_default`; `each_new_key_parses`; `stages_at_once_refuses_zero`; `shift_percent_refuses_0_and_101_and_accepts_1_and_100` (both `KeySpec::parse` and the lenient file parse); `a_negative_worker_count_is_refused`; `the_native_keys_are_user_tier_only`; `the_ceiling_keys_are_project_scoped`.

Contract files (merge list, "Contract files the skeleton declares"): you declare and create, each with one doc line and its `#[cfg(test)] mod` line in the parent the table names: `loom/src/commands/config/ceilings_contract_tests.rs`, `loom/src/commands/config/tui/tests/ceilings.rs`, `loom/src/commands/status/web/config_api/ceilings_contract_tests.rs`. The parent files of those lines are yours for that line.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib user_config
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::config_api
cargo test --manifest-path loom/Cargo.toml --lib commands::config
(cd web && bunx vitest run src/components/settings-model.test.ts)
```

## Traps

- `README.md` lists keys; it is doctrine text (rule 2): leave it and list the sentence in your report.
- `user_config/mod.rs` is at 300 lines at 62beb743c; put the native fields in a new `user_config/native.rs` section module following `docs.rs` when the file would pass 360.

## Report

Files changed; every existing test you edited and why; lines added and deleted outside tests.
