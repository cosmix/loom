# queue-skeleton / k1-queue

Lane: opus (agent loom-senior-software-engineer).

Read `doc/plans/briefs/native-units-and-admission/common.md` (rule 10, SK1 to SK8), `queue-skeleton/shared-types.md` and `queue-skeleton/merge-list.md` first. The merge list's settlements S1 to S9 bind you. Statements about the tree were read at 62beb743c: read each file again at your stage base and anchor every edit by symbol name or a sentinel for `rg -F`, never by line number. A declaration that does not compile against the base is reported, never bent.

## Goal

SK3 and SK8 (the real part of `units::queue`): the queue file's types, its no-follow file access under a per-stage lock, the unit id rule, the pending-writer list, the stage list and the discard used at reset and retry. Every body here is real and tested; nothing in this file is a stub.

## Files you own

- `loom/src/units/mod.rs` (the main agent wrote the module list there before you started, as the merge list gives it; it declares the four contract files under `units/` that you own; keep those lines and the contract writer's `mod skeleton_contract_tests;`; edit it only when it does not compile, and report the edit)
- `loom/src/units/queue.rs` (the main agent created it empty)
- `loom/src/units/queue_tests.rs` (new)
- `loom/src/host_verify/mod.rs` (one line)
- `loom/src/host_verify/store_fs.rs` (visibility only)
- `loom/src/units/bind.rs` (the main agent created it empty; types and two stubs)
- `loom/src/units/{bind,request,throttle,watch}_contract_tests.rs` (the main agent created them with their one doc line; leave their contents alone)
- `loom/src/units/queue_fs.rs` (new, only under the split rule of "What to build")
- `loom/src/sandbox/settings.rs`, `loom/src/sandbox/settings/tests.rs` (the read grant)
- `loom/src/commands/verify.rs`, `loom/src/commands/verify_timing.rs` (one module line, one visibility)

## Read first

- `queue-skeleton/shared-types.md`, section `loom/src/units/queue.rs`: every type, constant and signature you write, and the rules of file access.
- `dispatch/skeleton-surface.md` section 4: `discard`.
- `claude-units/skeleton-surface.md` section 3: `bind.rs`, which names nothing but `super::queue::UnitQueue`. It is yours so that the tick worker k5, whose ports name `BindReport`, need not wait for worker k4.
- `loom/src/host_verify/store_fs.rs` (whole, 144 lines at 92a48901c): `open_root`, `refuse_unsafe`, `create_dirs`, `replace_file`, `read_in`, `read_json`, `remove_job_dir`. The store you copy the pattern from is `loom/src/host_verify/store.rs` (how it builds a relative path and locks).
- `loom/src/fs/safe_fs.rs`: `open_safely`, `flock_exclusive` (re-exported at the top of the file), `safe_open_dirfd`. `loom/src/fs/safe_read.rs`: `read_bounded` (read what it does with a file above `max_bytes`), `list_dir_no_follow`, `EntryKind`, `is_not_found`.
- `loom/src/validation.rs`: `validate_stage_id`.
- Plan 3's `crate::models::stage::units::Lane` and `crate::models::stage::AcceptanceCriterion` (merge-list "Conditions").

## What to build

1. `host_verify/mod.rs`: `mod store_fs;` becomes `pub(crate) mod store_fs;`. In `store_fs.rs` the seven functions named above become `pub(crate)`; nothing else changes. Report each one you raised.
2. `queue.rs`: the module doc `//! The stage's unit queue file (common.md SK3): one file per stage, written by the daemon only.` Then the declarations of shared-types, with the conventions there and S4: `UnitKind`, `UnitState`, `Verdict`, `AttemptEnd` derive `Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize` and `#[serde(rename_all = "kebab-case")]`; `StartRefusal` derives `Debug, Clone, PartialEq, Eq, Serialize, Deserialize` with `#[serde(deny_unknown_fields)]`; `QueueEntry` carries `refused: Option<StartRefusal>` and the module holds `pub const REFUSED_GRACE_SECS: i64 = 60;`, both as shared-types gives them; `Worker` derives `Debug, Clone, PartialEq, Eq, Serialize, Deserialize`, `#[serde(rename_all = "kebab-case", deny_unknown_fields)]`; `AttemptRecord`, `QueueEntry` and `UnitQueue` derive `Debug, Clone, PartialEq, Serialize, Deserialize` with `#[serde(deny_unknown_fields)]`; every `Option` field carries `#[serde(default, skip_serializing_if = "Option::is_none")]`. Write the declarations first and run the check: workers k3, k4 and k5 compile against them.
3. `pub fn is_unit_id(value: &str) -> bool`: true when the value is 1 to 64 bytes, its first byte is `a-z` or `0-9` and every byte is `a-z`, `0-9` or `-`. S1: when plan 3 exposes a unit id predicate at the base, call it and keep the 64-byte bound. A private `fn unit_id(value: &str) -> Result<&str>` turns false into `unit id '<value>' must match ^[a-z0-9][a-z0-9-]*$ and be at most 64 bytes`; every path built from a unit id in this file goes through it.
4. `Verdict` has five variants: `Checking`, `Unconfirmed`, `Passed`, `Exhausted`, `Undecided` (a check whose rerun another writer overlapped three times; the stage session decides). `impl QueueEntry`: `is_writer` (kind is not `Review`), `is_pending` (state `Waiting`, `Admitted` or `Started`, or `Ended` with verdict `Checking`, `Unconfirmed` or `Undecided`: an undecided entry holds the gate until a fix request takes it over; an `Exhausted` one does not), `holds_slot` (`Admitted` or `Started`).
5. A lock helper the other files of the module share (workers k2 and k4 call it; declare it with the types in step 2):

```rust
/// Runs `f` with a descriptor on the state root while an exclusive flock is
/// held on `lock_rel` (relative to the work directory; its parent
/// directories are created with `store_fs::create_dirs`, the file with mode 0o600).
pub(super) fn with_lock<T>(
    work_dir: &Path,
    lock_rel: &Path,
    f: impl FnOnce(&std::os::fd::OwnedFd) -> Result<T>,
) -> Result<T>
```

   Paths: `units_dir(work_dir) = work_dir/units`; `stage_dir(work_dir, stage_id)` calls `crate::validation::validate_stage_id` first and returns `work_dir/units/<stage-id>`. Private helpers give the relative paths `units/<stage-id>/queue.json` and `units/<stage-id>/queue.lock`.
6. `load(work_dir, stage_id)`: validates the stage id, reads `queue.json` through `store_fs::read_in` with a bound of `MAX_QUEUE_BYTES`; absent is `Ok(None)`. A symlink at any component, a file that is not regular, a file above the bound (when `read_bounded` truncates instead of refusing, read one byte more than the bound and refuse a longer result), JSON that does not parse, a `v` other than `QUEUE_VERSION` and a `stage_id` field other than the one asked are each an `Err` that names the path.
7. `update(work_dir, stage_id, f)`: validates the stage id; inside `with_lock(work_dir, "units/<stage-id>/queue.lock", ..)` (which opens the lock with `safe_fs::open_safely(root, rel, libc::O_RDWR | libc::O_CREAT, 0o600)` and holds `flock_exclusive` for the whole call): loads (absent gives `UnitQueue { v: QUEUE_VERSION, stage_id, unscoped_review_queued: false, drained_at: None, units: vec![] }`); runs `f`; on `Err` returns it and writes nothing; serialises with `serde_json::to_vec_pretty` plus a trailing newline; refuses (writes nothing) when the bytes pass `MAX_QUEUE_BYTES`; else `store_fs::replace_file`. Returns `f`'s value.
8. `pending_writers(work_dir, stage_id) -> Vec<String>`: `load`; `Ok(None)` gives empty; `Err` gives `vec!["<unreadable queue>".to_owned()]` (an unreadable queue holds the gate); else the ids of entries with `is_writer() && is_pending()`, in queue order.
9. `stages(work_dir) -> Vec<String>`: lists `units/` with `list_dir_no_follow`; keeps each directory entry whose name passes `validate_stage_id` and that holds a regular `queue.json` (`refuse_unsafe` gives Ok and the file exists); sorted; any error gives an empty list.
10. `discard(work_dir, stage_id) -> Result<()>` with the doc comment of the dispatch surface: under the queue lock, removes `queue.json` and `stray.json` with `unlinkat(.., UnlinkatFlags::NoRemoveDir)` on a no-follow descriptor of the stage directory, and the directories `admitted`, `claimed`, `attempts`, `checks`, `evidence` with `store_fs::remove_job_dir`. An absent stage directory or entry is `Ok`. `queue.lock` stays.
11. At the end: `#[cfg(test)] #[path = "queue_tests.rs"] mod tests;`.
12. `bind.rs`: section 3 of the claude-units surface as written; `bind_starts` and `apply_report` with `todo!("replaced by stage claude-units")`. It is the one file of yours that holds stubs.
13. `sandbox/settings.rs`: `STATE_READ_DIRS` gains `"units"` as its last entry and its length becomes 9. A Claude worker reads its attempt, fix or review brief under `.loom/work/units/`, and without the rule that read has no permission. In `sandbox/settings/tests.rs` the `dirs` string gains `units/**` after `unit-claims/**`, both `assert_eq!(allow.len(), 10..)` become 11, and the comments that name the directories or count 9 state permissions follow.
14. `loom/src/commands/verify_timing.rs`: `fn worker_refusal` becomes `pub(super) fn worker_refusal`, nothing else. `loom/src/commands/verify.rs`: add `#[cfg(test)] mod units_contract_tests;` and create `loom/src/commands/verify/units_contract_tests.rs` holding the one doc line `//! Contracts of stage dispatch; written by its contract writer.`. A contract of stage `dispatch` calls `super::timing::worker_refusal` from there.

Functions stay under 50 lines and the file under 400; when it passes 300, move the path and lock helpers into a private child `#[path = "queue_fs.rs"] mod fs;` and add that file to your report.

## Tests to write (`queue_tests.rs`)

Build entries with a helper `entry(id, kind, state, verdict)` using plan 3's `Lane::Haiku`. Each test uses its own `tempfile::TempDir` as the work directory.

- `a_queue_round_trips_through_update_and_load`: update writes two entries with every optional field set, load returns an equal value. Rejects a writer that drops a field.
- `an_absent_queue_loads_as_none_and_updates_from_empty`.
- `a_queue_naming_an_unknown_field_is_refused`: write the JSON of a valid queue with an extra key `"x": 1` in one entry; `load` errs. Rejects a reader without `deny_unknown_fields`.
- `a_symlinked_queue_file_is_refused` and `a_symlinked_units_directory_is_refused`: `load` and `update` err and `pending_writers` returns `["<unreadable queue>"]`; the symlink target is unchanged. Rejects a reader that follows links.
- `a_queue_file_above_the_bound_is_refused` and `an_update_past_the_bound_writes_nothing`.
- `a_queue_of_another_version_or_stage_is_refused`.
- `a_failed_update_leaves_the_file_unchanged`: the closure returns `Err`; the bytes on disk are the old ones.
- `unit_ids_follow_one_rule`: accepts `w1`, `0x`, `a-b-c`, a 64-byte id; refuses empty, `-a`, `A1`, `a_b`, `a/b`, `..`, `a.b`, a 65-byte id.
- `a_stage_id_that_is_no_id_never_enters_a_path`: `stage_dir`, `load`, `update` and `discard` with `../x` err, and nothing is created outside the work directory.
- `pending_writers_lists_pending_writer_entries_only`: a waiting implement, an ended fix with verdict `Checking`, an ended implement with verdict `Passed`, a started review, an ended implement with verdict `Undecided` and one with `Exhausted`: returns the first two ids and the undecided one.
- `stages_lists_the_stage_directories_holding_a_queue`.
- `discard_removes_the_queue_and_its_records`: create `queue.json`, `stray.json`, a file in each of the five directories and an unrelated stage's queue; after `discard` only the unrelated queue remains. A second `discard` is `Ok`.

Contract files (merge list, "Contract files the skeleton declares"): besides the file of step 14, you declare and create, with one doc line and its `#[cfg(test)] mod` line in the parent the table names, `loom/src/host_verify/submit_quiet_units_contract_tests.rs`. The parent files of those lines are yours for that line. The lines of the four contract files under `units/` are in `units/mod.rs` already.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib units::queue
cargo test --manifest-path loom/Cargo.toml --lib host_verify::store
cargo test --manifest-path loom/Cargo.toml --lib sandbox::settings
cargo clippy --manifest-path loom/Cargo.toml --lib --tests -- -D warnings
```

The lint run covers the crate: while workers k2 to k6 are still writing, a failure in their files is theirs; report it and do not touch their files.

## Traps

- `load` is called by processes other than the daemon (`pending_writers` runs in the gate's predicate). It never creates a file or a directory. Only `update` and `discard` create or remove.
- Holding the lock across `f` is the point: two ticks of one daemon never interleave a read and a write.
- Rule 6: no reader for another `v`.

## Report

Files changed; the store helpers you raised; whether `read_bounded` refuses or truncates above its bound; whether plan 3 exposes a unit id predicate and what `is_unit_id` calls; lines added and deleted outside tests.
