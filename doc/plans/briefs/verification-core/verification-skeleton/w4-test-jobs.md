# w4-test-jobs: the test-job types and store, slot_wait, the child_test stub

Read `doc/plans/briefs/verification-core/common.md` in full first. Stage `verification-skeleton` of plan `verification-core`: it merges the shared types, registrations and stubs that four later stages touch, so they run side by side. A stub is `todo!("replaced by stage <id>")` behind an entry point nothing reaches before that stage merges. You settle no design question: where this brief is silent or the tree contradicts it, stop and report.

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you.

Statements about the repository were read at commit 62beb743c; the files named here are identical at 3d7d3271f. Plan 1 rewrites `loom/src/host_verify/{mod,child,child_complete,store,history}.rs` and `loom/src/plan_stats/{record,gates}.rs` before this stage runs: read every file again at the stage base (`loom map --outline <file>`, then the range) and anchor by symbol, never by line number. A listed name that is missing at the stage base: stop and report the name you found.

Rules: production files at most 400 lines, functions at most 50 (`wc -l` each file you grow; over the limit, report instead of editing past it). Compile with `cargo check --manifest-path loom/Cargo.toml --lib --profile test`; format only your own files with `rustfmt --edition 2021 <files>`. Never run clippy, the whole suite or a formatter over the project. Never run git commit or loom stage commands. Edit only the files under "Files you own". No fetch, no install.

## Files you own

- `loom/src/host_verify/test_jobs.rs`
- `loom/src/host_verify/test_jobs/store_tests.rs`
- `loom/src/host_verify/slot_wait.rs`
- `loom/src/host_verify/child_test.rs`

## Setup the main agent has done before you start

`host_verify/mod.rs` already holds `pub mod test_jobs;`, `mod child_test;`, `pub mod slot_wait;` and the three files exist with one doc-comment line each; worker `w5-job-routing` adds `JobKind::Test`, `live_record` and the routing of the store in parallel with you. Until it reports, your compile shows errors that name `JobKind::Test` or `store::` functions of w5: write your code against the signatures below; if the compile fails on them, finish your edits, then report the first error and the commands still to run; the orchestrator runs them. Report an error of any other kind. Stage `worker-tests` replaces your stubs and adds submodules to `test_jobs.rs`: keep the file a plain root file (types, constants, public functions) and declare only `#[cfg(test)] mod store_tests;` yourself (file `host_verify/test_jobs/store_tests.rs`; the name `tests` is taken by that later stage).

## Task

The test-job vocabulary and its store, real, plus three stubs. A test job is a `JobRecord` of kind `JobKind::Test` stored under `<state root>/verification/<stage>/tests/<job>/`, never named by `current.json` or `pending.json`; its `request.json`, `test-result.json` and `output.log` sit in that directory beside the `record.json`, `result.json` (the `JobResult` the runner settles on), `groups` and `child.log` the existing store writes there once it routes (w5). Model every function on `host_verify/store.rs` and `store_fs.rs`: validated ids, no link followed, bounded reads, atomic replace. `store_fs` items are `pub(super)`, visible to `test_jobs`.

### Types and constants (`test_jobs.rs`; derive `Debug, Clone, PartialEq, Eq, Serialize, Deserialize`; `#[serde(deny_unknown_fields)]` on the structs; `#[serde(rename_all = "snake_case")]` on the enums; all `pub`)

```rust
pub struct TestRequest { pub stage_id: String, pub command: String, pub dir: PathBuf, pub timeout_secs: u64, pub tag: Option<String>, #[serde(default)] pub exclusive: bool } // exclusive: the job takes every check slot; set only by a host-side caller, never by `loom test`
pub struct TestRefusal { pub kind: RefusalKind, pub reason: String }
pub enum RefusalKind { Capacity, NotLive, Permanent }
pub enum TestSubmission { Queued { job_id: String }, Refused(TestRefusal) }
pub enum TestState { Queued, Running, Exited, TimedOut, Refused, Cancelled }
pub struct TestResult {
    pub state: TestState, pub exit_code: Option<i32>,
    pub started_at: Option<DateTime<Utc>>, pub finished_at: Option<DateTime<Utc>>,
    pub duration_ms: Option<u64>, pub waited_ms: u64,
    pub output: String,           // the failed-criterion rendering, at most 8 KiB
    pub log: Option<PathBuf>,     // the full log under the state root
    pub reason: Option<String>,   // why it was refused, cancelled or interrupted
}
pub const TESTS_DIR: &str = "tests";
pub const REQUEST_FILE: &str = "request.json";
pub const RESULT_FILE: &str = "test-result.json";
pub const LOG_FILE: &str = "output.log";
const RECORD_MAX_BYTES: usize = 1024 * 1024;   // as store.rs
const DEADLINE_MARGIN_SECS: u64 = 120;
```

### Store functions (real; `pub` unless marked)

```rust
pub fn job_dir(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<PathBuf>;           // work_dir/verification/<stage>/tests/<job>; ids validated with validation::validate_id and store::validate_job_id
pub fn save_record(work_dir: &Path, record: &JobRecord) -> Result<()>;                      // creates the directory, writes record.json atomically, kind must be Test
pub fn load_record(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<JobRecord>>;
pub fn save_request(work_dir: &Path, stage_id: &str, job_id: &str, request: &TestRequest) -> Result<()>;
pub fn load_request(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<TestRequest>>;
pub fn save_result(work_dir: &Path, stage_id: &str, job_id: &str, result: &TestResult) -> Result<()>;   // test-result.json
pub fn save_job_file(work_dir: &Path, stage_id: &str, job_id: &str, name: &str, bytes: &[u8]) -> Result<()>;   // same name rule and cap as store::save_job_file
pub fn load_job_file(work_dir: &Path, stage_id: &str, job_id: &str, name: &str) -> Result<Option<Vec<u8>>>;
pub(crate) fn job_ids(work_dir: &Path, stage_id: &str) -> Result<Vec<String>>;               // directories of tests/ with a valid job id; empty when tests/ is absent
pub(crate) fn queued(work_dir: &Path) -> Result<Vec<JobRecord>>;                              // every stage's records in state Queued, any order
pub(crate) fn running(work_dir: &Path) -> Result<Vec<JobRecord>>;                             // state Running
pub(crate) fn lock_tests(work_dir: &Path, stage_id: &str) -> Result<store::StageLock>;        // flock on verification/<stage>/tests/.lock, created with its directory
pub(crate) fn deadline_secs(work_dir: &Path, record: &JobRecord) -> Result<u64>;              // request timeout_secs + 120; an absent request is an error
```

`queued` and `running` walk `store::stage_ids(work_dir)`; a stage whose `tests/` directory cannot be listed is logged with `tracing::warn!` and skipped, a record that does not parse is logged and skipped, so one bad directory never hides the others. `store::StageLock` needs a `pub(crate)` constructor from the lock helper you write: read how `store::lock_stage` opens and flocks (`safe_fs::open_safely`, `safe_fs::flock_exclusive`) and do the same for the `tests/.lock` path; its field is private to `store.rs`, so build it with `store::StageLock::from_fd(fd)`, which w5 adds beside you (`pub(super) fn from_fd(fd: OwnedFd) -> StageLock`); do not edit `store.rs` and add no lock type of your own.

`lock_tests` has no caller before stage `worker-tests`: mark it `#[allow(dead_code)] // taken by the admission code of stage worker-tests, which removes this allow`.

### Stubs (`pub fn`, body exactly `todo!("replaced by stage worker-tests")`; names and signatures are the contract of stage `worker-tests`; prefix every parameter of a stub with `_`, in `child_test.rs` too, because the compiler reports an unused parameter of a `todo!` body and the stage's lint denies warnings)

```rust
pub fn submit(work_dir: &Path, request: &TestRequest) -> Result<TestSubmission>;
pub fn load_result(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<TestResult>>;
pub fn read_log_tail(work_dir: &Path, stage_id: &str, job_id: &str, max_bytes: usize) -> Result<String>;
```

`child_test.rs`: `pub(crate) fn run(work_dir: &Path, record: &JobRecord) -> JobResult { todo!("replaced by stage worker-tests") }` (the `Test` arm of `child::run_job` calls it; no existing test reaches it because no test job exists).

### `slot_wait.rs` (real; `pub mod slot_wait;`; the items are `pub` so the unused-code lint stays quiet until stage `check-concurrency` calls them)

```rust
pub const SLOT_WAIT_FILE: &str = "slot-wait.json";
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotWait { pub waited_ms: u64, pub waiting_since: Option<DateTime<Utc>> }
pub fn save_slot_wait(work_dir: &Path, kind: JobKind, stage_id: &str, job_id: &str, wait: &SlotWait) -> Result<()>;
pub fn load_slot_wait(work_dir: &Path, kind: JobKind, stage_id: &str, job_id: &str) -> Result<Option<SlotWait>>;
```

For `Check`, `Complete`, `VerdictComplete` and `Freeze` use `store::save_job_file` and `store::load_job_file`; for `Test` use `test_jobs::save_job_file` and `load_job_file`. `load` is `Ok(None)` when the file is absent and an error when it does not parse.

### Tests (`test_jobs/store_tests.rs`; `slot_wait.rs` has an inline `#[cfg(test)] mod tests`; use a `tempfile` state root; a stage id like `stage-a`, job ids from `host_verify::new_job_id()`)

- `a_test_record_round_trips_under_the_tests_directory`: after `save_record`, `load_record` equals it, the file is `verification/stage-a/tests/<job>/record.json`, and `store::job_ids` lists nothing.
- `queued_lists_only_queued_test_jobs_and_leaves_the_slots_alone`: two queued and one running test record; `queued` returns the two; neither `current.json` nor `pending.json` exists and `store::load_current` is `None`.
- `running_lists_running_test_jobs`; `a_corrupt_record_is_skipped_not_fatal`; `an_unsafe_stage_id_or_job_id_is_refused`; `a_symlinked_job_directory_is_refused`; `request_and_result_round_trip`; `deadline_adds_the_margin_to_the_request_timeout`; `deadline_without_a_request_is_an_error`.
- slot_wait: `a_gate_job_round_trips_its_slot_wait`, `a_test_job_round_trips_its_slot_wait`, `an_absent_file_is_none`, `a_file_that_does_not_parse_is_an_error`, `an_unknown_field_is_refused`.

## Commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --profile test
cargo test --manifest-path loom/Cargo.toml --lib host_verify::test_jobs
cargo test --manifest-path loom/Cargo.toml --lib host_verify::slot_wait
rustfmt --edition 2021 --check loom/src/host_verify/test_jobs.rs loom/src/host_verify/test_jobs/store_tests.rs loom/src/host_verify/slot_wait.rs loom/src/host_verify/child_test.rs
```

## Report

Files changed; the commands you ran with their results; anything the tree contradicted; assumptions; any file outside your list that needed an edit (name it, do not edit it).
