Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# w1-store: the unit-claims record and `loom stage units show`

Stage `stage-start-claims`, worker `w1-store`, lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you, wave 1 beside w2, w4, w5 and w6. Builds decision C2 (the record) and the read half of C3. Estimated 25 minutes.

## Files you own

- `loom/src/unit_claims/store.rs` (the main agent created it holding loud stubs; you replace them)
- `loom/src/unit_claims/tests.rs` (stage `compiled-skeleton` created it with the `forget` tests; you append, you delete none of them. If it is absent at your stage base, create it and declare nothing: the main agent declared `#[cfg(test)] mod tests;` in `mod.rs`)
- `loom/src/commands/stage/units.rs` (new file holding a stub `units_show`; you replace it)

Read only: `loom/src/unit_claims/mod.rs` (the main agent owns it: it holds the pinned types, `mod store;`, `pub use store::{load, save, state_path};` and `forget`; never edit it), `loom/src/host_verify/store.rs`, `loom/src/host_verify/store_fs.rs`, `loom/src/commands/stage/contracts/show.rs`, `loom/src/utils/text.rs`, `loom/src/validation.rs`.

## Code map (read at 62beb743c)

| File | Symbols | Today |
| --- | --- | --- |
| `loom/src/host_verify/store_fs.rs` | `canonical_root`, `open_root`, `refuse_unsafe`, `create_dirs`, `replace_file`, `read_in`, `read_json`, `FILE_MODE` | the no-follow primitives, all `pub(super)` or private to `host_verify`. Every path is relative to a descriptor on the canonical state root. |
| `loom/src/host_verify/store.rs` | `stage_rel`, `save_result`, `load_current` | the pattern to copy: validate the stage id, build a relative path, `open_root`, `refuse_unsafe`, `create_dirs`, `replace_file`; read through `read_json(work_dir, &rel, MAX)`. |
| `loom/src/fs/stage_admission.rs` | `lock_for_daemon` | the per-stage admission flock; `start_stage` (stage_executor.rs) holds it around the pre-spawn gates, `apply_worker_control` holds it around a control request. Every caller of `save` holds it already. |
| `loom/src/utils/text.rs` | `single_line(&str) -> String` | control characters and whitespace runs become one space. |
| `loom/src/commands/stage/contracts/show.rs` | `show` | the model of a read command: `crate::commands::common::work_dir_path()?`, load, println. |
| `loom/src/validation.rs` | `validate_id` | rejects ids that climb out of a directory. |

Read the map again at the stage base before the first edit, anchor by symbol and never by line number, and report any name that moved.

## Pinned signatures

```rust
// loom/src/unit_claims/mod.rs (the main agent wrote the types; you read them)
pub enum ClaimState { Resolved, Held, Unchecked }
pub struct AmendedClaims { pub owns: Vec<String>, pub creates: Vec<String>, pub changes: Vec<String> }
pub struct UnitClaim { pub state: ClaimState, pub failures: Vec<String>, pub amended: Option<AmendedClaims>, pub brief: String }
pub struct UnitClaims { pub stage_id: String, pub units: BTreeMap<String, UnitClaim>, pub notes: Vec<String> }
impl UnitClaims { pub fn is_held(&self, unit_id: &str) -> bool; }

// loom/src/unit_claims/store.rs (you write; mod.rs re-exports the three)
pub fn state_path(work_dir: &Path, stage_id: &str) -> PathBuf;               // <work_dir>/unit-claims/<stage_id>/state.json
pub fn load(work_dir: &Path, stage_id: &str) -> Result<Option<UnitClaims>>;
pub fn save(work_dir: &Path, claims: &UnitClaims) -> Result<()>;

// loom/src/commands/stage/units.rs
pub fn units_show(stage_id: String) -> Result<()>;
```

`brief` is the unit's brief path as the plan gives it (repository-relative), stored when the record is first written and never changed by an amend. The JSON of `state.json` carries it per unit: `{"stage_id":"s","units":{"u-py":{"state":"held","failures":["..."],"amended":null,"brief":"doc/briefs/u-py.md"}},"notes":[]}`. `is_held` is in `mod.rs`, written by the main agent: it is true only for a unit whose state is `Held`. If the stub still bails when you read `mod.rs`, report it and stop.

## Steps

1. `store.rs`: replace the loud stubs. Constants: `const DIR: &str = "unit-claims"; const STATE_FILE: &str = "state.json"; const MAX_BYTES: usize = 1024 * 1024;`.
2. Copy into `store.rs`, as private functions, the bodies of `canonical_root`, `open_root`, `refuse_unsafe`, `create_dirs`, `replace_file`, `read_in` and `read_json` from `host_verify/store_fs.rs`, with the constant `FILE_MODE: u32 = 0o600` and `DIR_MODE: libc::mode_t = 0o700`. Copy with their doc comments. Do not widen `host_verify` and do not import from it (decision D4).
3. `fn rel(stage_id: &str) -> Result<PathBuf>`: `crate::validation::validate_id(stage_id)?;` then `Ok(PathBuf::from(DIR).join(stage_id).join(STATE_FILE))`.
4. `state_path`: `work_dir.join(DIR).join(stage_id).join(STATE_FILE)`. It does not validate; `load` and `save` do.
5. `load`: `read_json(work_dir, &rel(stage_id)?, MAX_BYTES)`. An absent file, directory or state root is `Ok(None)`. A symlink, a file over 1 MiB and malformed JSON are `Err`. `read_bounded` (inside `read_in`) already refuses an oversized file and follows no symlink: leave that to it and assert it in the tests.
6. `save`: `let rel = rel(&claims.stage_id)?; let root = open_root(work_dir)?; create_dirs(&root, rel.parent().unwrap())?;` (the parent of `rel` exists by construction, so write it as `rel.parent().context("a unit-claims path has a parent")?`), encode with `serde_json::to_vec_pretty(claims).context("cannot encode the unit claims")?`, then `replace_file(&root, &rel, &bytes)`. The doc comment of `save` states: the caller holds `fs::stage_admission` for the stage (`start_stage` and `apply_worker_control` do); the write is a temp file renamed into place; a symlinked directory or file is refused.
7. Check that the serialised bytes fit `MAX_BYTES` before writing: `anyhow::ensure!(bytes.len() <= MAX_BYTES, "the unit claims of stage '{}' exceed 1 MiB", claims.stage_id)`.
8. `units.rs`: replace the stub. `units_show(stage_id)`: `let work_dir = crate::commands::common::work_dir_path()?;`, `load(&work_dir, &stage_id)?`. For `None` print exactly `Stage '{stage_id}' has no unit claims record.` and return `Ok(())`. Otherwise print through a pure helper `fn render(claims: &UnitClaims) -> String` (so the tests call it without stdout):
   - first line `Unit claims of stage '{stage_id}':`
   - per unit, in map order, one line `  {id}  {state}` where state prints as `resolved`, `held` or `unchecked`; then a line `    brief: {brief}`; for each failure a line `    failure: {text}`; for a held unit one more line `    amend: loom stage units amend {stage_id} {id} --owns <path> [--creates <symbol>] [--changes <symbol>]`; for a unit with `amended` set a line `    amended: owns [{..}] creates [{..}] changes [{..}]` (entries joined with `, `).
   - for each entry of `notes` a line `note: {text}` after the units.
   Every id, brief, failure, note and amended entry goes through `crate::utils::text::single_line` before it is printed (plan text is untrusted: common.md rule 12). The stage id too.
9. The main agent declared `mod units;` and the `pub use units::units_show;` line in `loom/src/commands/stage/mod.rs`. Do not edit that file.

## Tests

`loom/src/unit_claims/tests.rs`, appended. Build records with a helper `fn claims(stage: &str, rows: &[(&str, ClaimState)]) -> UnitClaims` (each unit gets `brief: format!("doc/briefs/{id}.md")`). The work directory is a `tempfile::TempDir`. Fixtures: unit ids and failure texts for a Rust stage ("symbol load_store not found in src/store.rs") and for a Python stage ("path src/store/load.py is not tracked"); every test that stores a record stores both.

| Test | Asserts | Rejects |
| --- | --- | --- |
| `a_record_survives_reload_and_is_cleared` | `save` then `load` returns an equal record, `brief` included (derive `PartialEq` is on the types; compare with `assert_eq!`); `forget(dir, stage)` then `load` is `Ok(None)` and the directory `unit-claims/<stage>` is gone; `load` of a stage never saved is `Ok(None)` | an in-memory record; a store that keeps a stale file |
| `a_symlinked_state_file_is_refused` | with `state.json` a symlink to a file `target.json` holding `{}`: `load` is `Err`, `save` is `Err`, `target.json` still holds `{}`. With the stage directory itself a symlink to a real directory: `save` is `Err` and the real directory holds no `state.json` | `std::fs::write` or `fs::read`, which follow the link |
| `an_oversized_record_is_refused` | a `state.json` of 1 MiB + 1 bytes: `load` is `Err`; a record whose failure text is 1.2 MiB: `save` is `Err` and no `state.json` exists | an unbounded read; a write past the cap |
| `is_held_is_false_for_an_unknown_unit` | `is_held("nope")` is false; true for a `Held` unit; false for `Resolved` and `Unchecked` units | treating an absent or unchecked unit as held |
| `a_stage_id_that_climbs_out_is_refused` | `load` and `save` with the ids `../x`, `a/b` and `` are `Err`; nothing is written outside the directory | a path joined without validation |
| `save_leaves_no_temp_file` | after `save`, the stage directory holds exactly one entry, `state.json` | a temp file left beside the record |

`units.rs` has `#[cfg(test)] mod tests` at its end with two tests, kept short: `render_prints_a_held_unit_with_its_amend_command` (a held unit with a failure holding an ESC byte and a newline prints `held`, the line `brief: doc/briefs/u.md`, the failure on one line, no ESC byte, and `loom stage units amend s u --owns`; rejects printing plan text raw) and `render_of_a_resolved_unit_has_no_amend_line`.

## Checks to run

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/unit_claims/store.rs loom/src/unit_claims/tests.rs loom/src/commands/stage/units.rs
cargo test --manifest-path loom/Cargo.toml --lib unit_claims
cargo test --manifest-path loom/Cargo.toml --lib commands::stage::units
```

The contract tests (`unit_claims/contract_tests.rs`) belong to the main agent; they may fail until every worker returns.

## Traps

- `std::fs::symlink_metadata` then `File::open` is a race; use the copied no-follow primitives. Source: decision D4 and `host_verify/store_fs.rs`.
- `forget` is built by stage `compiled-skeleton`: leave it as it is. Source: decision D5.
- `save` takes no lock itself: the callers hold the admission lock. Never take it again in `save`: `lock_for_daemon` is not reentrant and would deadlock or time out under `start_stage`. Source: `fs/stage_admission.rs`, `stage_executor.rs` (`start_stage`).
- The sandbox lets a stage session read `unit-claims/`, never write it: nothing in a session path calls `save`.
- Files stay under 400 lines and functions under 50.

## Report back

Files changed; any name that moved; whether `tests.rs` existed at the stage base; anything unresolved. Anything for plan 5: none expected.
