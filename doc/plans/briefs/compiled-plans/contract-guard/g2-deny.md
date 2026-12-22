Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# g2-deny: the stage session's sandbox denies writes to contract and harness paths

Stage `contract-guard`, worker `g2-deny`, lane opus (why: sandbox confinement of a session process; a wrong path form opens or closes the wrong tree). Builds D14, the sandbox half. The stage depends on `compiled-skeleton` alone and runs beside `contract-freeze` and `contract-beside`: use no name those stages build. The deny holds for the whole stage and is correct under today's serial order too: a stage session never has a reason to write a contract or harness file (the contract writer, a Contract session, does).

## What the deny covers (state this in the module doc of your new file and in your report)

| Writer | Covered | How |
| --- | --- | --- |
| Claude stage session, file tools (Write, Edit) | contract files, and harness paths that are a literal directory or a literal file | `permissions.deny` `Edit(...)` rules of the capsule; bind whether or not the file exists yet |
| Claude stage session, Bash and anything it runs | those of the same literal paths that exist when the session is spawned | `sandbox.filesystem.denyWrite` entries (absolute paths) |
| the same, for a literal path that does not exist at the spawn | NOT covered: the `Edit` rule holds the file tools, the commit guard the rest | a deny on a missing path makes the Linux runtime mount over it: bubblewrap creates an empty file, mode 0444, at the path in the shared worktree while any sandboxed command runs, so the contract writer's own write fails with "Permission denied"; when a parent directory is missing, an empty read-only directory covers the first missing component, so the stage session cannot `mkdir` the package its implementers are to fill (`doc/loom/knowledge/architecture/execution-containment.md`, "A Denied Missing Path Shows Up in the Session's `git status`") |
| Claude subagents of the stage session | the same | they run inside the session's capsule; the capsule's settings bind the process tree |
| Codex unit, agy unit (native boundary) | NOT by the capsule, and not by `protected` | `native_worker/boundary/mounts.rs` binds `protected` entries read-only, and `linux_home.rs` (`plain_name`) accepts a plain worktree entry name only: one directory name, no separator. A contract file path such as `tests/test_a.py` is not one. Leave `mounts.rs` and `linux_home.rs` unedited |
| Any writer through a glob harness entry with a wildcard before its last segment (`tests/**/fixtures/*.json`), or any contract or harness file created after the spawn that the glob would match | NOT covered | the capsule names literal paths only (`literal` in `session_denies.rs` refuses a glob character) |
| Native units, agy units, glob harness paths, and every writer that evades a sandbox | only the commit guard (stage `contract-guard`, worker `g1-commit`) catches it, at `loom stage commit`, by path before the freeze and by hash after; `frozen_files_gate` catches a frozen file at completion | |

The design said the native boundary's `protected` list gets the same paths. At 3d7d3271f that list takes plain names, so the design cannot hold. Settled here: no edit of the boundary; the commit guard covers native and agy units. If at the stage base `protected` or the boundary's mounts take nested paths, stop and report instead of using them.

## Files you own

- `loom/src/sandbox/control_surfaces/session_denies_contracts.rs` (new)
- `loom/src/sandbox/control_surfaces/tests_contract_denies.rs` (new)
- `loom/src/sandbox/control_surfaces/session_denies.rs` (a `mod` line and, if needed, a re-export; 284 lines at d1f0d20c6)
- `loom/src/sandbox/control_surfaces.rs` (the `mod` declarations for the two new files, beside the existing ones)
- `loom/src/orchestrator/terminal/launch/session_settings.rs` (`capsule_denies` and the `CapsuleRequest` field below) and `loom/src/orchestrator/terminal/launch/tests_session_settings.rs` (the construction sites of `CapsuleRequest`)
- `loom/src/orchestrator/terminal/launch/prepare/host.rs` (the file that builds `CapsuleRequest` for a spawn at 62beb743c; confirm with `loom map --impact CapsuleRequest` and report another site) and `loom/src/orchestrator/terminal/launch/tests_capsule_routes.rs` (its construction sites in tests)
- `loom/src/orchestrator/terminal/launch/prepare/host/roots.rs` (new: step 0)

## Files you read only

`loom/src/native_worker/boundary/mounts.rs` and `linux_home.rs` (what `protected` accepts), `loom/src/verify/contracts/mod.rs` (`normalize`, `harness_matches`), `loom/src/models/stage/types.rs` (`Stage.contracts`, `Stage.harness`, `Stage.working_dir`), `loom/src/sandbox/control_surfaces/tests_session_denies.rs`.

## Code map (read at 3d7d3271f)

| File | Symbol | Today |
| --- | --- | --- |
| `sandbox/control_surfaces/session_denies.rs` | `session_denies(&DenyInputs) -> Result<SessionDenies>` | builds `SessionDenies { deny_write, edit }`: `.loom`, home surfaces, git controls, executable dirs, the worktree's `.loom` and `.claude`. Takes no session kind and no stage |
| same | `SessionDenies::absolute(&mut self, path, dir)`, `relative`, private; `literal(&Path)` refuses a glob character or non-UTF-8; `edit_rule(path, dir)` gives `Edit(path)` or `Edit(path/**)`; `push_unique` | the forms a deny takes in both layers (`//` for an absolute permission rule) |
| `sandbox/control_surfaces.rs` | `GLOB_CHARS` | the glob characters `literal` rejects |
| `orchestrator/terminal/launch/session_settings.rs` | `CapsuleRequest { kind: SessionType, session_id, sandbox, cwd, work_dir, repo_root, hooks_dir, loom_bin, scratch_dir, surfaces, writable_roots, python3, python_hooks, .. }` | one request per session spawn; `kind` is `SessionType` (Stage, Contract, Knowledge, Merge, Adjudication) |
| same | `capsule_denies(request, hooks_dir, repo_root, state_root, worktree) -> Result<SessionDenies>` (about line 185) | builds `DenyInputs` and calls `session_denies`; the one caller of it outside tests |
| `native_worker/boundary/mounts.rs` | `worktree_with(command, w, protected: &[String], ..)` | each `protected` name read-only; `require_dir` |

At d1f0d20c6 `orchestrator/terminal/launch/prepare/host.rs` is exactly 400 lines, the size limit, and `CapsuleRequest` is built inside it. Step 0 makes room before the field is added.

Read the map again at the stage base before the first edit, anchor every edit by symbol, and report a name that moved. Run `loom map --impact CapsuleRequest` for its construction sites.

## Pinned signature

```rust
// loom/src/sandbox/control_surfaces/session_denies_contracts.rs
/// Add the write denies of a stage's contract files and harness paths to `denies`.
pub(crate) fn deny_contract_paths(
    denies: &mut SessionDenies,
    worktree: &Path,
    paths: &ContractPaths,
) -> Result<()>;

/// What a stage's session may not write: relative to the stage's working directory.
pub(crate) struct ContractPaths<'a> {
    pub working_dir: &'a str,        // "." when the stage declares none
    pub contract_files: &'a [String],// ContractSpec.file of each contract
    pub harness: &'a [String],       // Stage.harness globs
}
```

## Steps

0. Make room in `prepare/host.rs` (400 lines) before any other edit: move the three functions at its end, `resolve_stage_cache`, `writable_roots` and `hook_path_entries` (67 lines with their docs), into the new child module `prepare/host/roots.rs`, bodies unchanged. In `host.rs` add `mod roots;`, `use roots::{resolve_stage_cache, writable_roots};` (`tests_host.rs` reaches them through `super::*`) and `pub(super) use roots::hook_path_entries;` (`tests_launch_capsule.rs` imports it from `super::host`). In `roots.rs` the first two are `pub(super)` and `hook_path_entries` is `pub(in super::super)`. Move the imports only they use. `prepare.rs` and the test files need no edit for the move. `host.rs` ends near 335 lines.
1. `session_denies_contracts.rs`: `deny_contract_paths`. For each contract file: `normalize` it, join under `worktree` and `working_dir`, a file, so its rule is `Edit(path)`. A path that `literal` refuses (glob character, non-UTF-8) refuses the spawn with the error `literal` gives: a contract file name is never a glob. For each harness entry: split the glob at its first wildcard segment. An entry with no wildcard is a literal file. An entry of the form `<literal directory>/**` is a directory. Any other entry (wildcard before the last segment, `*.json` suffix forms) adds nothing and does not fail; it stays uncovered, as the table says; do not expand it against files on disk (files created after the spawn escape the expansion and a partial list reads as full coverage).
   Both layers: every literal path gets its `Edit` rule, present or not. It gets a `deny_write` entry only when `symlink_metadata` finds it at the spawn, and only when no directory this function has already denied holds it: bubblewrap cannot create a mount point beneath a read-only bind, and the sandbox then starts no command at all (`doc/loom/knowledge/mistakes/sandbox-and-settings.md`, "A Deny Beneath a Denied Directory Aborts Bubblewrap"). So handle the harness directories first, the files after them. `SessionDenies::absolute` writes both layers; add a sibling method that writes the `Edit` rule alone.
2. A path from the plan is untrusted text (common.md rule 12): reject a path that is absolute or holds `..` (`crate::verify::contracts::store::validate_relative`); the error names the path with control characters stripped.
3. `CapsuleRequest`: add one field `pub contract_paths: ContractPaths<'a>` (a manual `Default`: empty slices and `working_dir` `"."`). It is empty for every kind but Stage. Add it to every construction site `loom map --impact CapsuleRequest` lists.
4. `capsule_denies`: when `request.kind == SessionType::Stage` and the worktree is `Some`, call `deny_contract_paths`. A Contract session gets no contract denies: it writes those files. The Merge session of a stage is not a Stage session: no denies (`frozen_files_gate` reads its result).
5. At the spawn site, fill the field from the stage record: `stage.contracts[*].file`, `stage.harness`, `stage.working_dir`. A stage with neither contracts nor harness gets an empty list and an unchanged capsule.
6. Keep `session_denies.rs` under 400 lines (284 at d1f0d20c6).

## Tests (`tests_contract_denies.rs`)

The tests of this list call `deny_contract_paths` on a temporary worktree.

- `stage_session_denies_contract_paths`: contract files `tests/test_orders.py` (pytest) and `tests/orders_contract.rs` (cargo), both on disk; the `SessionDenies` holds `Edit(//<worktree>/tests/test_orders.py)` and the absolute `deny_write` entry for each. Rejects: no deny.
- `a_missing_contract_path_gets_an_edit_rule_and_no_deny_write`: the same two paths absent from disk, and a harness `tests/fixtures/**` whose directory is absent: each has its `Edit` rule, and `deny_write` stays empty. Rejects a mount over a path the contract writer is about to create.
- `a_contract_file_beneath_a_denied_harness_directory_gets_no_second_deny_write`: harness `tests/contracts/**` and contract file `tests/contracts/test_orders.py`, both on disk: one `deny_write` entry, the directory. Rejects a nested deny.
- `a_harness_directory_glob_is_denied_as_a_directory`: harness `tests/fixtures/**`, on disk, gives `Edit(//<worktree>/tests/fixtures/**)` and a `deny_write` entry for the directory. Rejects: treating the glob as a file name.
- `a_harness_glob_with_an_inner_wildcard_is_left_out_and_the_spawn_succeeds`: harness `tests/**/fixtures/*.json` adds no entry and does not fail the spawn. Rejects: a refusal of the spawn and a partial expansion.
- `a_working_dir_prefixes_the_denied_path`: `working_dir` `pkg`, contract file `tests/test_a.py`, entry under `<worktree>/pkg/tests/test_a.py`. Rejects: denying the root-relative path.
- `a_contract_path_leaving_the_worktree_refuses_the_spawn`: `../x` and an absolute path.

In `tests_session_settings.rs`, through `write_session_capsule` (private to `terminal::launch`, so a test under `sandbox` cannot reach it), each over a request whose `contract_paths` name a contract file on disk:

- `a_stage_capsule_carries_the_contract_denies`: the Stage kind: the settings file holds the `Edit` rule and the `denyWrite` entry. Rejects a request field nobody reads.
- `contract_session_may_write_them`: the Contract kind holds neither. Rejects: denying the writer.
- `merge_session_gets_no_contract_denies`: the Merge kind in the stage's worktree holds neither.
- `a_stage_without_contracts_has_an_unchanged_capsule`: a Stage request with empty `contract_paths` gives the same settings as before the field, for the paths in question.

## Checks to run

```bash
cd loom && cargo test --lib sandbox::control_surfaces
cd loom && cargo test --lib orchestrator::terminal::launch::tests_session_settings
cd loom && cargo test --lib orchestrator::terminal::launch::session_settings::tests_capsule_denies
cd loom && cargo fmt -- --check
```

## Traps

- `session_denies` carries a comment that Linux skips `denyWrite` globs (`sandbox/control_surfaces/session_denies.rs`, the `<tmp>/claude-<uid>` comment): every `deny_write` entry is a literal absolute path.
- A deny written for the whole stage binds a session that never needs those files; do not lift it at the freeze. After the freeze the files change only by an accepted contract dispute the daemon writes, and `loom stage contracts restore` cannot write them from a denied session: the commit guard puts a drifted file back (worker g1-commit).
- The denies are read from disk at the spawn, so a session spawned after the freeze denies every contract file, and the first session of a stage few of them. State that in the module doc.
- The denies are fixed at spawn from the stage record. A contract file or harness path the plan names later does not exist for a session already running; the commit guard catches it.
- `CapsuleRequest` and `DenyInputs` have test construction sites. The field goes on `CapsuleRequest`, not `DenyInputs`, which has more sites (`tests_session_denies.rs`, `tests_admin_dir_denies.rs`, `tests_ref_store_denies.rs`, `tests_home_surfaces.rs`).
- Plan text is untrusted: contract paths and harness globs come from the plan (rule 12).

## Report back

Files changed; a name that moved; the exact coverage table as built; anything for plan 5; anything unresolved.
