Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

Stage `compiled-skeleton`, worker `w5-seams`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you. About 30 minutes. Starts after `w1-types` returns, beside `w2-regenerated`, `w3-claims` and `w4-registrations`. Five seams that later stages of this plan would each touch; you build them whole, with tests. A plan without units behaves exactly as before: nothing you add changes an existing path. There is no design file: this brief is the design. Read at d1f0d20c6, after plans tail-and-shape and verification-core merged.

## Files you own

New: `loom/src/stage_service/ownership_tests.rs`, `loom/src/unit_claims/mod.rs`, `loom/src/unit_claims/tests.rs`, `loom/src/commands/plan/verify/warnings_tests.rs`.

Edited:

- `loom/src/stage_service/ownership.rs`
- `loom/src/lib.rs` (one module line)
- `loom/src/commands/stage/state/loop_recovery/mod.rs`, `loom/src/commands/stage/state.rs`, `loom/src/commands/stage/skip_retry.rs`, `loom/src/orchestrator/core/spawn_setup.rs`, `loom/src/commands/stage/state_host_job_tests.rs`
- `loom/src/commands/stage/complete_relay.rs` (286 lines), `loom/src/commands/stage/complete.rs` (301 lines) and the new `loom/src/commands/stage/complete_held_tests.rs`: the line on held units (step 2.3)
- `loom/src/plan_check/report.rs`, `loom/src/plan_check/checks.rs`
- `loom/src/plan_server/files/validate.rs`, `loom/src/plan_server/wire/files.rs`, `loom/src/plan_server/files/tests/validate.rs`, `loom/src/plan_server/files/tests/doc.rs`, `loom/src/plan_server/wire/files_tests.rs`, `loom/src/plan_server/wire/fixtures/files-doc-plan.json` (the Rust-side wire fixture: its `warnings` object ends at `baseline` and `files_tests.rs` deserialises it into the struct that rejects unknown and missing keys; add `"consumers": []`)
- `web/src/plan/api/schema-files.ts`, `web/src/plan/api/schema-files.test.ts`, `web/src/plan/api/fixtures/files-validation.json`, `web/src/plan/api/fixtures/files-save-saved.json`, `web/src/plan/api/fixtures/files-save-invalid.json`, `web/src/plan/api/fixtures/files-doc-plan.json`, `web/src/plan/editor/validation-panel.test.tsx`, `web/src/plan/files/doc-heading-view.test.tsx`, `web/src/plan/editor/validation-panel.tsx`, `web/src/plan/files/plan/validation-list.tsx`
- `loom/src/commands/plan/verify.rs` (one test module line), `loom/src/commands/plan/verify/tests.rs`, `loom/tests/integration/plan_verify.rs`
- `loom/src/plan/schema/validation/preflight_stage.rs` (stage single-stage later owns it; you add one function and one inline test module), `loom/src/plan/schema/validation.rs` (stage units-verify later owns it; you switch one call)

Read only: `loom/src/models/stage/units.rs` (w1 writes it), `loom/src/host_verify/store_fs.rs`, `loom/src/fs/safe_read.rs`, `loom/src/fs/safe_fs.rs`, `loom/src/commands/plan/verify/human.rs`, `loom/src/validation.rs`.

## Code map (read at d1f0d20c6)

| File | Symbol | Today |
| ---- | ------ | ----- |
| stage_service/ownership.rs | `matches_attempt(stage: &Stage, session_id: &str) -> bool` | `!session_id.is_empty() && stage.session.as_deref() == Some(session_id)`, with the doc line "Check attempt ownership while holding the stage mutation lock." |
| stage_service/ownership.rs | `session_owns_stage_as`, `owns_stage_as` | call `matches_attempt`; unchanged by you |
| host_verify/store_fs.rs | `remove_job_dir(stage: &OwnedFd, name: &str)` | `pub(super)`, so private to `host_verify`: opens the directory with `safe_fs::open_safely` (`O_DIRECTORY | O_RDONLY`), lists it with `list_dir_no_follow`, refuses a nested directory with `ensure!`, unlinks each entry with `unlinkat(.., UnlinkatFlags::NoRemoveDir)` ignoring `ENOENT`, then `unlinkat(stage, name, UnlinkatFlags::RemoveDir)` |
| fs/safe_read.rs | `list_dir_no_follow`, `EntryKind`, `is_not_found` | all `pub(crate)` |
| fs/safe_fs.rs | `safe_open_dirfd` (pub), `open_safely` (`pub(crate)`) | usable from a new top level module |
| validation.rs | `validate_id(id: &str) -> Result<()>` | alphanumerics, `-` and `_` only, length bound, reserved names refused |
| commands/stage/state/loop_recovery/mod.rs | `reset_under_admission` | after `update_stage(.., apply_reset ..)` it calls `close_open_disputes_except_locked(work_dir, stage_id, None)?;` then prints "reset to pending" |
| commands/stage/state.rs | `reset` | builds the runtime, calls `reset_and_cancel(..)?`, then `results::forget(&work_dir, &stage_id).context("cannot drop the recorded gate results of the stage")`; 390 lines. `reset` reads the work directory from the process cwd, and `reset_and_cancel`, which the tests of `state_host_job_tests.rs` call, does not reach this call: step 2.3 moves it |
| commands/stage/skip_retry.rs | `persist_retry_delta` and its caller, the retry function | `persist_retry_delta` calls `crate::host_verify::submit::cancel(..)` after `update_stage`, warning on error; the caller's last expression, after the requeue, is `results::forget(work_dir, &stage_id).context("cannot drop the recorded gate results of the stage")` |
| orchestrator/core/spawn_setup.rs | `Orchestrator::resolve_worktree` | calls `git::get_or_create_worktree(stage_id, &self.config.repo_root, Some(resolved.branch_name()), start_point.as_deref())`; it already computes `existed` (a `.git` under `.worktrees/<stage_id>` that `git::worktree::is_valid_git_worktree` accepts) before that call, then matches `Ok(wt) if !existed => results::forget(&self.config.work_dir, stage_id).context(..).map(\|()\| wt)`, so a failed forget blocks the stage |
| plan_check/report.rs | `VerifyWarnings`, `sections()` | four buckets `structural, knowledge, sandbox, baseline`; `sections()` returns `[(&'static str, &[String]); 4]`; `total()` sums the sections |
| plan_check/checks.rs | the `VerifyWarnings { .. }` literal in the function that builds `warnings` from `validate_structural_preflight` | `baseline: Vec::new(),` last |
| commands/plan/verify/human.rs | `print_warnings` | loops `warnings.sections()` and `continue`s on an empty bucket, so an empty bucket prints nothing and a new empty bucket changes no human output; no edit |
| plan_server/files/validate.rs | `warnings()` | builds `ValidationWarnings` bucket by bucket |
| plan_server/wire/files.rs | `ValidationWarnings` | `#[serde(deny_unknown_fields)]`, four `Vec<String>` fields |
| web/src/plan/api/schema-files.ts | `validationWarningsSchema` | `z.strictObject` of four string arrays |
| plan/schema/validation/preflight_stage.rs | `push_stage_warnings(stage: &StageDefinition, root: &DocsRoot, warnings: &mut Vec<String>)` | `pub(super)`; runs the per-stage warning checks; no test module in the file |
| plan/schema/validation.rs | `validate_structural_preflight` | the loop `for stage in stages { preflight_stage::push_stage_warnings(stage, &docs, &mut warnings); }`; the only caller of `push_stage_warnings` |

Read the map again at the stage base before the first edit. Anchor by symbol or by the sentence quoted, never by line number. Report a name that moved. Plan 1's `results::forget` calls at reset, retry and new worktree are in the tree (rows above).

## Pinned signatures

```rust
// loom/src/stage_service/ownership.rs
pub(crate) fn matches_any_attempt(stage: &Stage, session_id: &str) -> bool;

// loom/src/unit_claims/mod.rs (module line in lib.rs: pub mod unit_claims;)
pub fn forget(work_dir: &Path, stage_id: &str) -> anyhow::Result<()>;
/// The line a completion prints when units of the stage are still held. `None` until stage `stage-start-claims` writes the record.
pub fn completion_note(work_dir: &Path, stage_id: &str) -> Option<String>;

// loom/src/plan_check/report.rs
pub struct VerifyWarnings { /* four existing fields */ pub consumers: Vec<String> }
pub fn sections(&self) -> [(&'static str, &[String]); 5]; // last entry: ("Consumers", self.consumers.as_slice())
```

```rust
// loom/src/plan/schema/validation/preflight_stage.rs
pub(super) fn push_stage_warnings_in_plan(stage: &StageDefinition, stages: &[StageDefinition], root: &DocsRoot, warnings: &mut Vec<String>);
```

`Stage::unit_record.contract_session: Option<String>` is the field w1 adds (sub-struct `UnitRecord`, flattened into `Stage`, see `w1-types.md` "Pinned signatures"). Do not start until `loom/src/models/stage/units.rs` exists in your tree.

## Steps

### 1. matches_any_attempt

1. In `ownership.rs` add, directly below `matches_attempt`:

```rust
/// True when `session_id` is the stage's session or its contract writer's session.
/// `matches_attempt` stays the test for the implementation session alone.
pub(crate) fn matches_any_attempt(stage: &Stage, session_id: &str) -> bool {
    !session_id.is_empty()
        && (stage.session.as_deref() == Some(session_id)
            || stage.unit_record.contract_session.as_deref() == Some(session_id))
}
```

2. Switch no caller. Stage `contract-freeze` switches the freeze admission in `stage_service/contracts.rs`; stage `contract-beside` switches `control_block.rs` and `host_verify/churn.rs`. Until then the function has no caller, so mark it `#[cfg_attr(not(test), allow(dead_code))]` with the comment "callers arrive with stages contract-freeze and contract-beside; remove this attribute with the first switch".
3. At the end of `ownership.rs` add `#[cfg(test)] #[path = "ownership_tests.rs"] mod tests;` (the file has no test module today).

### 2. unit_claims::forget and unit_claims::completion_note

1. `lib.rs`: add `pub mod unit_claims;` in alphabetical place (after `update_check`, before `user_config`).
2. `unit_claims/mod.rs` starts with a `//!` doc: the per attempt claim records of a stage live under `<work_dir>/unit-claims/<stage_id>`; this module only forgets them until stage `stage-start-claims` adds the rest. Write `const DIR: &str = "unit-claims";` and `pub fn forget`:
   - `crate::validation::validate_id(stage_id).context("invalid stage id")?;` first, so `..`, a separator or an empty id fails before any path is built.
   - `let root = safe_fs::safe_open_dirfd(&work_dir.canonicalize().with_context(..)?)?;` (the work directory may itself be a symlink, as in a worktree's `.loom/work`; nothing beneath it may be).
   - Open `unit-claims` under `root` with `safe_fs::open_safely(root.as_raw_fd(), Path::new(DIR), libc::O_DIRECTORY | libc::O_RDONLY, 0)`; when `crate::fs::safe_read::is_not_found(&error)` return `Ok(())`.
   - Open `<stage_id>` under that descriptor the same way; not found returns `Ok(())`. A symlink there fails with the open's own error (the open refuses links) and is returned as an error with the stage id in the context; nothing outside the work directory is touched.
   - Copy the entry loop of `host_verify/store_fs.rs::remove_job_dir` into a private `fn remove_claims_dir(parent: &OwnedFd, name: &str) -> Result<()>` (the original is `pub(super)` to `host_verify`; widening it would cross a module boundary for one caller, so copy the 15 lines and keep the same refusal of a nested directory, `NoRemoveDir` for entries and `RemoveDir` for the directory, `ENOENT` ignored). Imports: `nix::errno::Errno`, `nix::unistd::{unlinkat, UnlinkatFlags}`, `crate::fs::safe_read::{is_not_found, list_dir_no_follow, EntryKind}`, `crate::fs::safe_fs`.
3. Calls, one beside each of the three `results::forget` calls in the tree (`rg -n "results::forget\(" loom/src`):
   - Reset: `reset` in `state.rs` calls `results::forget` after `reset_and_cancel` returns, where no test that takes a work directory reaches it. Move that call, with its context text, to the end of `reset_and_cancel` in `state/loop_recovery/mod.rs`, after the loop that cancels the observed host jobs, and add the claims call after it, before the final `Ok(())`: `crate::unit_claims::forget(work_dir, stage_id).context("cannot drop the unit claims of the stage")?;`. `reset` then ends with the `reset_and_cancel` call; remove the import it no longer uses. The order "cancel, then forget" stays: a job cancelled later could write a result again. An error of either call is returned, as the results call does today.
   - Retry: in the retry function of `skip_retry.rs`, after the `results::forget` call, with `?` on the first call and the same context form for the claims. An error is returned.
   - New worktree: in `resolve_worktree` (`spawn_setup.rs`), in the `Ok(wt) if !existed` arm, after `results::forget` succeeded. A failed `results::forget` keeps blocking the stage, as today: a stale gate result could complete it. A failed claims forget does not block (common.md C1: a claims fault never blocks a start): `if let Err(error) = crate::unit_claims::forget(&self.config.work_dir, stage_id) { eprintln!("Warning: could not forget the unit claims of stage '{stage_id}': {error:#}"); }`, and the arm returns the worktree. The record of the earlier attempt then stays until `loom stage units amend` or a reset replaces it. A resumed attempt reuses its worktree and keeps its claims.
   - `completion_note` returns `None` here: no record exists, so this is its true answer and no stub; its doc names stage `stage-start-claims`, which fills it. Two callers, both after the stage has completed and neither able to fail over it. In `commands/stage/complete_relay.rs`, `follow_application`: the `Application::Completed` arm adds the line after its own two (the arms' arrays become a `Vec<String>`); the rejected, refused and pending arms are untouched. In `commands/stage/complete.rs`, `complete`: after `complete_pipeline::complete_stage(..)` returned `Ok`, and only when `load_stage` then reads the status Completed, print the line to stdout through a private `fn print_held_units(stage_id: &str, work_dir: &Path)`; a load error prints nothing. At the end of `complete_relay.rs` declare `#[cfg(test)] #[path = "complete_held_tests.rs"] mod held_tests;` and create that file with one `//!` line: stage `stage-start-claims` writes its tests, and stage `contract-guard`, which runs beside that one, edits `relay` in the same file.
   - Both functions stand at the 50-line limit (read at d1f0d20c6: `retry_in` 50, `resolve_worktree` 48). Put the two retry calls in a private `fn forget_attempt_records(work_dir: &Path, stage_id: &str) -> Result<()>` of `skip_retry.rs` and the new-worktree calls in a private `fn forget_for_new_worktree(work_dir: &Path, stage_id: &str) -> Result<()>` of `spawn_setup.rs`. The text `unit_claims::forget(` stays in each file: the stage's wiring entries search for it.

### 3. Consumers bucket

Each edit adds an empty bucket named `consumers`, last, after `baseline`:

1. `plan_check/report.rs`: field `pub consumers: Vec<String>,` with the doc line `/// Unit consumer findings; empty until stage plan-claims fills it.`; `sections()` returns `[(&'static str, &[String]); 5]` with `("Consumers", self.consumers.as_slice())` last. `total()` needs no edit.
2. `plan_check/checks.rs`: add `consumers: Vec::new(),` after `baseline: Vec::new(),`.
3. `plan_server/wire/files.rs`: add `pub consumers: Vec<String>,` to `ValidationWarnings`. In `plan_server/wire/fixtures/files-doc-plan.json` add `"consumers": []` after `baseline` in the `warnings` object, and search the directory for another fixture with a `warnings` object: `rg -l '"baseline"' loom/src/plan_server/wire/fixtures`.
4. `plan_server/files/validate.rs`, `warnings()`: add `consumers: bucket(&report.warnings.consumers),`.
5. Rust literals of `ValidationWarnings`: `plan_server/files/tests/doc.rs` (the `cached` view) and `plan_server/wire/files_tests.rs` (the `SaveResult::Invalid` view) each gain `consumers` (`Vec::new()` and `vec![]` in the style of the neighbours). In `plan_server/files/tests/validate.rs` the helper `messages` lists the buckets: add `&warnings.consumers,`.
6. `web/src/plan/api/schema-files.ts`: add `consumers: z.array(z.string()),` after `baseline` in `validationWarningsSchema`. Add `"consumers": []` after `"baseline": []` (with the comma) in the four fixtures `files-validation.json`, `files-save-saved.json`, `files-save-invalid.json`, `files-doc-plan.json`, matching their indentation. In `validation-panel.test.tsx` (two literals) and `doc-heading-view.test.tsx` (two literals) add `consumers: []`. The strict schema rejects a payload without the key, so every producer of a warnings object in the web tree gets it: run `rg -n "baseline: \[" web/src` and `rg -n '"baseline"' web/src` and fix every hit that is a warnings object. The two components that list the buckets are yours too, so that no later stage touches the web bundle: in `web/src/plan/files/plan/validation-list.tsx` add `"consumers"` to `BUCKETS` (last), in `web/src/plan/editor/validation-panel.tsx` add `["consumers", "Consumers"]` (last). In `validation-panel.test.tsx` add one test that a validation with `consumers: ["Stage 's' unit 'u': src/a.py holds load_store; no unit owns it and no waive lists it"]` renders the group `Warnings: Consumers` and the message; in `doc-heading-view.test.tsx` give the literal that holds `structural: ["a"]` the value `consumers: ["e"]` in place of `[]` and raise that test's expected warning count by one.
7. `commands/plan/verify/tests.rs` is 401 lines. Adding the key costs one line in each of three JSON bodies (`INVALID_REPORT_JSON`, the empty `warnings` body of the `ran` report test, and `stopped_json`: the `"baseline": []` line becomes `"baseline": [],` and a `"consumers": []` line follows; in `INVALID_REPORT_JSON` the closing `]` of baseline becomes `],` and `"consumers": []` follows) and one line in the `report.warnings = VerifyWarnings { .. }` literal (`consumers: Vec::new(),`), plus the comment above `json()` that lists the warnings fields (extend its text on the same lines). That is four lines. Move the 11 line test `baseline_warnings_count_toward_strict` and its blank line out of `tests.rs` into the new file `commands/plan/verify/warnings_tests.rs`, with `use super::*;` and `use crate::plan_check::report::VerifyWarnings;`; declare it in `commands/plan/verify.rs` under the existing `mod tests;` as `#[cfg(test)] mod warnings_tests;` (copy the form the file uses for `tests`). Then `tests.rs` ends at about 394 lines. Remove the `VerifyWarnings` import from `tests.rs` only if nothing else there uses it (the literal near `INVALID_REPORT_JSON` still does). Check with `wc -l`.
8. `loom/tests/integration/plan_verify.rs`: in the test that asserts "warnings.{structural,knowledge,sandbox} are all arrays" add `assert!(val["warnings"]["consumers"].is_array());` and extend the comment to name `consumers`. Find the other places in this file that list the buckets with `rg -n "warnings" loom/tests/integration/plan_verify.rs`.
9. Search the rest of the tree for the bucket list once: `rg -n "knowledge.*sandbox.*baseline|\"baseline\"" loom/src loom/tests web/src --glob "!*.md" -g "!target"` and fix any further literal that builds `VerifyWarnings` or `ValidationWarnings` without `..Default::default()`. Report each extra file you touched.

### 4. Plan-aware preflight entry

Stage `single-stage` makes the per-stage warnings read the whole plan, but the one call that hands them a stage sits in `validation.rs`, which stage `units-verify` owns. You add the entry and switch the call so neither later stage edits the other's file.

1. `preflight_stage.rs`: directly below `push_stage_warnings` add `push_stage_warnings_in_plan` with the pinned signature. Body: `let _ = stages;` under the comment "stage single-stage reads the plan's stages here", then `push_stage_warnings(stage, root, warnings);`. Leave `push_stage_warnings` as it is.
2. `validation.rs`, `validate_structural_preflight`: in the loop replace `preflight_stage::push_stage_warnings(stage, &docs, &mut warnings);` with `preflight_stage::push_stage_warnings_in_plan(stage, stages, &docs, &mut warnings);`. Touch nothing else in the file.
3. Inline test module at the end of `preflight_stage.rs`: `#[cfg(test)] mod tests { use super::*; use crate::plan::schema::tests::make_stage; ... }` (the private `tests` module of `plan::schema` is reachable from its descendants; `make_stage` is `pub(crate)`). `DocsRoot::default()` gives the root.

## Tests

| File | Test | Asserts | Rejects |
| ---- | ---- | ------- | ------- |
| stage_service/ownership_tests.rs | `a_contract_writer_session_matches` | a `Stage::new("s".into(), None)` with `session = Some("impl-1")` and `unit_record.contract_session = Some("writer-1")`: `matches_any_attempt(&stage, "writer-1")` is true | an implementation that reads only `session` |
| same | `the_implementation_session_matches_both_ways` | `matches_any_attempt(&stage, "impl-1")` true, and `matches_attempt(&stage, "writer-1")` stays false | widening `matches_attempt` itself |
| same | `another_stage_writer_does_not_match` | the same stage: `"other-writer"` false, `""` false; a stage with neither field set: every id false, including `""` | matching an empty id against a `None` field |
| unit_claims/tests.rs | `forget_removes_the_stage_directory` | in a `tempfile::TempDir`, create `unit-claims/s1/a.json` and `unit-claims/s1/b.json` and `unit-claims/s2/c.json`; `forget(dir, "s1")` is Ok, `unit-claims/s1` is gone, `unit-claims/s2/c.json` stays | deleting the whole `unit-claims` directory |
| same | `completion_note_is_none_without_a_record` | `None` for a work directory with no `unit-claims` directory | a completion that prints a line for a plan without units |
| same | `forget_is_quiet_when_nothing_exists` | Ok with no `unit-claims` directory, and Ok with `unit-claims` present and no `s1` | an `unwrap` on a missing path |
| same | `a_stage_id_that_climbs_out_is_refused` | `forget(dir, "../outside")`, `"a/b"`, `""` and `".."` are Err; a sibling directory `outside` with a file stays | joining the id without validation |
| same | `a_symlinked_stage_directory_is_not_followed` | `unit-claims/s1` is a symlink to a directory `target` holding `keep.txt`; `forget(dir, "s1")` returns Err and `target/keep.txt` exists; a symlink entry inside a real `unit-claims/s3` pointing at `target` is unlinked and `target/keep.txt` still exists | `remove_dir_all`, which would delete through the link |
| commands/stage/state_host_job_tests.rs | `reset_forgets_the_unit_claims` | reuse the fixture of the neighbouring `reset_and_cancel` tests with `NoAgents`: create `unit-claims/alpha/x.json` under the work directory, reset, the directory is gone | a call missing from the reset path, or left in `reset` behind the current-directory lookup |
| commands/plan/verify/warnings_tests.rs | `consumers_is_the_last_bucket_and_counts_toward_total` | `VerifyWarnings { consumers: vec!["c".into()], ..Default::default() }`: `total() == 1`, `sections()[4].0 == "Consumers"`, `sections().len() == 5`; `sections()[3].0` is still "Baseline" | a new bucket placed before baseline, or left out of `sections()` |
| plan_server/files/tests/validate.rs | `consumers_pass_through_the_view` | build a `VerifyReport` with `warnings.consumers = vec!["c".into()]` and pass it through the view builder the file's other tests use (open the file for the helper; `warnings()` is private to `validate.rs`, so the test goes through its caller); the view's `warnings.consumers` equals `["c"]` | a field left at `Vec::new()` in `warnings()` |
| plan/schema/validation/preflight_stage.rs (inline) | `the_plan_aware_entry_matches_the_old_one_for_two_stages` | two stages built with `make_stage` (a depends on b; give `a` a full suite acceptance command such as `cargo test`, `pytest` and `go test ./...` in a loop so a warning is produced): the warnings from `push_stage_warnings_in_plan(stage, &stages, &DocsRoot::default(), ..)` equal those from `push_stage_warnings(stage, &DocsRoot::default(), ..)` for each stage, and the list is not empty for `a` | an entry that drops or adds a warning, or a test whose stage draws no warning |
| web/src/plan/api/schema-files.test.ts | add one case | `validationWarningsSchema.parse` of an object with `consumers: []` succeeds; one without it fails | a schema that makes the key optional |

Existing tests that change: `INVALID_REPORT_JSON`, the empty report JSON and `stopped_json` in `commands/plan/verify/tests.rs`, the `ValidationWarnings` literals named above, the four web fixtures and four web test literals, and the bucket lines of `tests/integration/plan_verify.rs`. No other existing assertion changes. The human output has no test change: `print_warnings` skips an empty bucket.

Fixtures that read a project: none of these tests read a project, so no second flavour is needed; the claims and the plan text are strings.

## Checks to run

Format only your Rust files with `rustfmt --edition 2021 <file>` and your web files with `cd web && node_modules/.bin/oxfmt <file>`.

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
cargo test --manifest-path loom/Cargo.toml --lib stage_service::ownership
cargo test --manifest-path loom/Cargo.toml --lib unit_claims
cargo test --manifest-path loom/Cargo.toml --lib commands::stage::complete
cargo test --manifest-path loom/Cargo.toml --lib commands::stage::state::host_job_tests
cargo test --manifest-path loom/Cargo.toml --lib commands::plan::verify
cargo test --manifest-path loom/Cargo.toml --lib plan_server::files
cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire
cargo test --manifest-path loom/Cargo.toml --lib plan::schema::validation::preflight_stage
cargo test --manifest-path loom/Cargo.toml --test integration plan_verify
cargo test --manifest-path loom/Cargo.toml --test maintainability
cd web && bunx vitest run src/plan/api/schema-files src/plan/editor/validation-panel src/plan/files/doc-heading-view
```

Do not run the whole suite.

## Traps

- `tests.rs` of `commands/plan/verify` is 401 lines (read at d1f0d20c6). `loom/tests/maintainability` counts a file named `tests` as test code, which has no file-length cap; step 3.7 still moves the test. Source: `is_test_path` in `loom/tests/maintainability/scanner.rs`.
- The JSON goldens compare bytes: the key order is declaration order, so `consumers` after `baseline` and an empty array prints `[]` on one line. Source: `json_bytes_of_an_invalid_report` and the comment above `json()`.
- Both wire structs use `deny_unknown_fields` or `z.strictObject`: a Rust or web producer that misses the key fails at parse time, not at compile time for the web. Source: `ValidationWarnings` in `wire/files.rs`, `validationWarningsSchema`.
- Do not switch any caller to `matches_any_attempt`, and do not touch `matches_attempt`: a contract writer must stay unable to complete a stage through the old test until the freeze stage lands. Source: stage description of `compiled-skeleton`.
- `remove_job_dir` is private to `host_verify`; do not change its visibility. Source: `store_fs.rs`.
- `forget` must never use `remove_dir_all`, which follows a link planted inside the directory. Source: the tree's own no follow store helpers.
- `resolve_worktree` also runs for a resumed attempt that reuses its worktree: forget only when the worktree did not exist. Source: `get_or_create_worktree` returns the existing path.
- Do not edit `loom/tests/compiled_skeleton_contracts.rs` (frozen).
- `push_stage_warnings` stays: the new entry calls it. Do not move logic into the new function; stage `single-stage` fills its body. Source: stage description of `compiled-skeleton`.
- Edit `validation.rs` in the one loop line only; stage `units-verify` edits the rest of that file after this stage merges.

## Report back

Files changed (with `preflight_stage.rs` and `validation.rs` named); that the reset's `results::forget` moved into `reset_and_cancel`; every extra file you touched in step 3.9; that `web/src/plan/api/schema-files.ts`, `validation-panel.tsx` and `validation-list.tsx` changed, so the main agent rebuilds the web bundle; any name that moved; anything unresolved.
