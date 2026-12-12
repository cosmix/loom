# Brief: config-key

Stage `foreground-timeout` of `doc/plans/PLAN-loom-priority-fixes.md`. You add one config key, `pressure.step_timeout_secs`, through every layer that `pressure.rounds` already uses. You are a Codex unit (gpt-6.1-terra): the work is mechanical.

Rules you must follow (you open no skills and no CLAUDE.md): no git commands, no `.loom/` paths, no new dependencies, no placeholders or stubs, files at most 400 lines and functions at most 50 lines outside test files, no comments that mention an AI, plain declarative prose in comments, no personal data or absolute paths. Do not run the whole test suite. Finish inside 1500 seconds.

## Files you own (write)

`loom/src/claude.rs`, `loom/src/user_config/keys.rs`, `loom/src/user_config/pressure.rs`, `loom/src/user_config/workspace.rs`, `loom/src/user_config/tests.rs`, `loom/src/user_config/tests/value.rs`, `loom/src/fs/work_dir/config_sections/pressure_config.rs`, `loom/src/pressure/models.rs`, `loom/src/commands/status/web/config_api/tests/pressure_matrix.rs`.

## Read-only

Everything else, including the frozen contract file `loom/tests/foreground_timeout_contracts.rs`. In `loom/src/claude.rs` change only what Step 1 says; you are the only worker that edits that file (it declares `mod idle;` for the `idle-clock` worker).

## Interfaces pinned

```rust
// loom/src/claude.rs
pub(crate) mod idle;                                    // the file is written by the idle-clock worker
pub const DEFAULT_PRESSURE_STEP_TIMEOUT_SECS: u32 = 1800;
// loom/src/user_config/pressure.rs
impl UserConfig { pub fn pressure_step_timeout_secs(&self) -> u32 }
// loom/src/fs/work_dir/config_sections/pressure_config.rs
impl PressureConfig { pub fn step_timeout_secs(&self) -> Option<u32> }   // zero dropped with a warning
// loom/src/pressure/models.rs
pub fn resolve_step_timeout(project: &PressureConfig, user: &UserConfig) -> std::time::Duration;
pub fn step_timeout_for(root: &std::path::Path) -> std::time::Duration;
```

Other workers call `step_timeout_for` and read `crate::claude::idle`; do not rename anything above.

## Steps

1. `loom/src/claude.rs`: add the constant (doc comment: seconds a step of `loom pressure`, `loom knowledge bootstrap` or the planner's pressure run may show no progress before it is stopped) beside `DEFAULT_PRESSURE_ROUNDS`, and `pub(crate) mod idle;` beside `pub mod auth;`. Do not touch `DEFAULT_PRESSURE_ADDRESS_EFFORT` or any other constant.
2. `loom/src/user_config/keys.rs`: add a `KeySpec` after `pressure.rounds` in `HEAD_KEYS`: `name: "pressure.step_timeout_secs"`, `section: "pressure"`, `field: "step_timeout_secs"`, `kind: ValueKind::Number`, help `"Seconds a Claude or Codex step of loom pressure or loom knowledge bootstrap may show no progress before it is stopped (at least 1)"`. In `number_min`, return 1 for this key too (match arm `"pressure.rounds" | "pressure.step_timeout_secs" => 1`), and update the doc comment of `number_min` to name both keys.
3. `loom/src/user_config/pressure.rs`: add `step_timeout_secs: Option<u32>` to `PressureSection`, parsed with `parse::get_u32(doc, "pressure", "step_timeout_secs")?`; add `pressure_step_timeout_secs()` (default `crate::claude::DEFAULT_PRESSURE_STEP_TIMEOUT_SECS`) next to `pressure_rounds`; add the `"pressure.step_timeout_secs" => (ConfigValue::Number(..), self.origin_of(self.pressure.step_timeout_secs))` arm in `pressure_value_of`, copying the `rounds` arm; add `step_timeout_secs = {}` to `pressure_toml` after `rounds`.
4. `loom/src/fs/work_dir/config_sections/pressure_config.rs`: add the field `step_timeout_secs: Option<u32>` to `PressureConfig` and `step_timeout_secs()` copying `rounds()` (same warning, key `pressure.step_timeout_secs`). Add a unit test beside the existing ones: zero is dropped, 45 is returned, an unknown key still fails (`deny_unknown_fields`).
5. `loom/src/user_config/workspace.rs` `pressure_key`: add the arm `"step_timeout_secs" => return config.step_timeout_secs().map(ConfigValue::Number),` beside `"rounds"`.
6. `loom/src/pressure/models.rs`: add `resolve_step_timeout` (project value, else `user.pressure_step_timeout_secs()`, as `Duration::from_secs(u64::from(..))`) and `step_timeout_for(root)` using `project_pressure_config(root)` and `UserConfig::load()`. Add unit tests beside `rounds_resolve_flag_then_project_then_user_then_default`: project beats user beats 1800; a zero in the project falls through.
7. Tests and pinned edits: in `loom/src/user_config/tests.rs` add the default arm `"pressure.step_timeout_secs" => assert_eq!(value, "1800"),` next to `"pressure.rounds"` (about line 368) and `assert_eq!(config.pressure_step_timeout_secs(), 1800);` after the `pressure_rounds` assert (about line 115); where a full printed `[pressure]` block is asserted, add `step_timeout_secs = 1800` after `rounds`. In `tests/value.rs` add a test `pressure_step_timeout_rejects_zero_through_every_entry_point` copying `pressure_rounds_rejects_zero_through_every_entry_point` for `pressure.step_timeout_secs`. In `pressure_matrix.rs` change the array length to 8 and append `("pressure.step_timeout_secs", config.step_timeout_secs().map(ConfigValue::Number))`; extend the loop in the test so the project value is written and compared as `rounds` is (read the test first).

## Patterns

`pressure.rounds` in every file above: copy it exactly. Do not copy `resolve_rounds`'s flag-first order: there is no flag for this key.

## Traps

- An unlisted key panics in the default-value match of `user_config/tests.rs`; edit it.
- The web config fixture and `web/dist` change because of your key; another worker owns them. Do not touch `web/`.
- Do not add a CLI flag, a `--cross-model` option or any change to the `/address` effort default.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib -- pressure::models user_config:: fs::work_dir::config_sections commands::status::web::config_api::tests::pressure
cargo fmt --manifest-path loom/Cargo.toml --all
```

`claude::idle` does not exist until the `idle-clock` worker returns; if `cargo check` fails only on that module, wait a minute and rerun. The `config_api` fixture test (`the_config_fixture_matches_a_real_payload`) fails until the `web-fixture` worker regenerates the fixture: that is expected, do not edit the fixture.

## Report

Files changed; the result of each check command; surprises; anything unresolved.
