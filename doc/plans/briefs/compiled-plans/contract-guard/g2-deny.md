Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# g2-deny: the stage session's sandbox denies writes to contract and harness paths

Stage `contract-guard`, worker `g2-deny`, lane opus (why: sandbox confinement of a session process; a wrong path form opens or closes the wrong tree). Builds D14, the sandbox half. The stage depends on `compiled-skeleton` alone and runs beside `contract-freeze` and `contract-beside`: use no name those stages build. The deny holds for the whole stage and is correct under today's serial order too: a stage session never has a reason to write a contract or harness file (the contract writer, a Contract session, does).

## What the deny covers (state this in the module doc of your new file and in your report)

| Writer | Covered | How |
| --- | --- | --- |
| Claude stage session, file tools (Write, Edit) | contract files, and harness paths that are a literal directory or a literal file | `permissions.deny` `Edit(...)` rules of the capsule; bind whether or not the file exists yet |
| Claude stage session, Bash and anything it runs | the same literal paths | `sandbox.filesystem.denyWrite` entries (absolute paths). The runtime's treatment of a path that does not exist yet is not verified here: report what `session_denies.rs` comments say about it |
| Claude subagents of the stage session | the same | they run inside the session's capsule; the capsule's settings bind the process tree |
| Codex unit, agy unit (native boundary) | NOT by the capsule, and not by `protected` | `native_worker/boundary/mounts.rs` binds `protected` entries read-only, and `linux_home.rs` (`plain_name`) accepts a plain worktree entry name only: one directory name, no separator. A contract file path such as `tests/test_a.py` is not one. Leave `mounts.rs` and `linux_home.rs` unedited |
| Any writer through a glob harness entry with a wildcard before its last segment (`tests/**/fixtures/*.json`), or any contract or harness file created after the spawn that the glob would match | NOT covered | the capsule names literal paths only (`literal` in `session_denies.rs` refuses a glob character) |
| Native units, agy units, glob harness paths, and every writer that evades a sandbox | only the commit guard (stage `contract-guard`, worker `g1-commit`) catches it, at `loom stage commit`, by path before the freeze and by hash after; `frozen_files_gate` catches a frozen file at completion | |

The design said the native boundary's `protected` list gets the same paths. At 3d7d3271f that list takes plain names, so the design cannot hold. Settled here: no edit of the boundary; the commit guard covers native and agy units. If at the stage base `protected` or the boundary's mounts take nested paths, stop and report instead of using them.

## Files you own

- `loom/src/sandbox/control_surfaces/session_denies_contracts.rs` (new)
- `loom/src/sandbox/control_surfaces/tests_contract_denies.rs` (new)
- `loom/src/sandbox/control_surfaces/session_denies.rs` (a `mod` line and, if needed, a re-export; 285 lines at 3d7d3271f)
- `loom/src/sandbox/control_surfaces.rs` (the `mod` declarations for the two new files, beside the existing ones)
- `loom/src/orchestrator/terminal/launch/session_settings.rs` (`capsule_denies` and the `CapsuleRequest` field below) and `loom/src/orchestrator/terminal/launch/tests_session_settings.rs` (the construction sites of `CapsuleRequest`)
- `loom/src/orchestrator/terminal/launch/prepare/host.rs` (the file that builds `CapsuleRequest` for a spawn at 62beb743c; confirm with `loom map --impact CapsuleRequest` and report another site) and `loom/src/orchestrator/terminal/launch/tests_capsule_routes.rs` (its construction sites in tests)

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

1. `session_denies_contracts.rs`: `deny_contract_paths`. For each contract file: `normalize` it, join under `worktree` and `working_dir`, then `denies.absolute(&path, false)` (a file, so `Edit(path)` and a `deny_write` entry). A path that `literal` refuses (glob character, non-UTF-8) refuses the spawn with the error `literal` gives: a contract file name is never a glob. For each harness entry: split the glob at its first wildcard segment. An entry with no wildcard is a literal file: `absolute(.., false)`. An entry of the form `<literal directory>/**` is a directory: `absolute(.., true)`. Any other entry (wildcard before the last segment, `*.json` suffix forms) adds nothing and does not fail; it stays uncovered, as the table says; do not expand it against files on disk (files created after the spawn escape the expansion and a partial list reads as full coverage).
2. A path from the plan is untrusted text (common.md rule 12): reject a path that is absolute or holds `..` (`crate::verify::contracts::store::validate_relative`); the error names the path with control characters stripped.
3. `CapsuleRequest`: add one field `pub contract_paths: ContractPaths<'a>` (a manual `Default`: empty slices and `working_dir` `"."`). It is empty for every kind but Stage. Add it to every construction site `loom map --impact CapsuleRequest` lists.
4. `capsule_denies`: when `request.kind == SessionType::Stage` and the worktree is `Some`, call `deny_contract_paths`. A Contract session gets no contract denies: it writes those files. The Merge session of a stage is not a Stage session: no denies (its resolver commit is guarded by the commit guard and `frozen_files_gate`).
5. At the spawn site, fill the field from the stage record: `stage.contracts[*].file`, `stage.harness`, `stage.working_dir`. A stage with neither contracts nor harness gets an empty list and an unchanged capsule.
6. Keep `session_denies.rs` under 400 lines (285 at 3d7d3271f).

## Tests (`tests_contract_denies.rs`)

- `stage_session_denies_contract_paths`: stage kind, contract files `tests/test_orders.py` (pytest) and `tests/orders_contract.rs` (cargo); the `SessionDenies` holds `Edit(//<worktree>/tests/test_orders.py)` and the absolute `deny_write` entry for each. Rejects: no deny.
- `a_harness_directory_glob_is_denied_as_a_directory`: harness `tests/fixtures/**` gives `Edit(//<worktree>/tests/fixtures/**)` and a `deny_write` entry for the directory. Rejects: treating the glob as a file name.
- `a_harness_glob_with_an_inner_wildcard_is_left_out_and_the_spawn_succeeds`: harness `tests/**/fixtures/*.json` adds no entry and does not fail the spawn. Rejects: a refusal of the spawn and a partial expansion.
- `a_working_dir_prefixes_the_denied_path`: `working_dir` `pkg`, contract file `tests/test_a.py`, entry under `<worktree>/pkg/tests/test_a.py`. Rejects: denying the root-relative path.
- `contract_session_may_write_them`: the Contract kind through `capsule_denies` carries no contract entry. Rejects: denying the writer.
- `merge_session_gets_no_contract_denies`.
- `a_contract_path_leaving_the_worktree_refuses_the_spawn`: `../x` and an absolute path.
- `a_stage_without_contracts_has_an_unchanged_capsule`.

## Checks to run

```bash
cd loom && cargo test --lib sandbox::control_surfaces
cd loom && cargo test --lib orchestrator::terminal::launch::tests_session_settings
cd loom && cargo fmt -- --check
```

## Traps

- `session_denies` carries a comment that Linux skips `denyWrite` globs (`sandbox/control_surfaces/session_denies.rs`, the `<tmp>/claude-<uid>` comment): every `deny_write` entry is a literal absolute path.
- A deny written for the whole stage binds a session that never needs those files; do not lift it at the freeze. After the freeze the files change only by an accepted contract dispute the daemon writes.
- The denies are fixed at spawn from the stage record. A contract file or harness path the plan names later does not exist for a session already running; the commit guard catches it.
- `CapsuleRequest` and `DenyInputs` have test construction sites. The field goes on `CapsuleRequest`, not `DenyInputs`, which has more sites (`tests_session_denies.rs`, `tests_admin_dir_denies.rs`, `tests_ref_store_denies.rs`, `tests_home_surfaces.rs`).
- Plan text is untrusted: contract paths and harness globs come from the plan (rule 12).

## Report back

Files changed; a name that moved; what the runtime does with a `denyWrite` path that does not exist (read the comments of `session_denies.rs`; say if unverified); the exact coverage table as built; anything for plan 5; anything unresolved.
