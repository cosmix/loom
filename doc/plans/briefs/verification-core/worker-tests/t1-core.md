# t1-core: the test job's host API, its refusals, its store and retention

Read `doc/plans/briefs/verification-core/common.md` in full first (D2.2 is yours). Every statement here about the tree was read at commit 3d7d3271f; read each named range again at the stage base (`loom map --outline <file>`, then the range) before editing, and anchor by symbol. A name this brief says the skeleton stage pins and that you do not find: stop and report the name you found.

Tier: opus (why: the refusals are the daemon's trust decision on a command an agent chose: confinement, full runs, the working directory and the per-stage cap)

## Files you own

- `loom/src/host_verify/test_jobs.rs`
- `loom/src/host_verify/test_jobs/wire.rs`
- `loom/src/host_verify/test_jobs/dir.rs`
- `loom/src/host_verify/test_jobs/queue.rs`
- `loom/src/host_verify/test_jobs/refusals.rs`
- `loom/src/host_verify/test_jobs/retention.rs`
- `loom/src/host_verify/test_jobs/tests.rs`
- `loom/src/host_verify/test_jobs/queue_tests.rs`
- `loom/src/host_verify/store/retention.rs`
- `loom/src/plan/schema/validation_suite.rs`
- `loom/src/plan/schema/validation.rs`
- `loom/src/plan/schema/validation/acceptance_command.rs`

No other file. Never edit a frozen contract file of this stage (the stage signal lists them).

## Pinned surface (skeleton stage, `verification-skeleton`; real at your stage base unless marked stub)

In `loom/src/host_verify/test_jobs.rs` (module `crate::host_verify::test_jobs`, declared `pub mod test_jobs;` in `host_verify/mod.rs`):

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
    pub output: String,          // the rendering of a failed criterion, first line dropped, <= 8 KiB
    pub log: Option<PathBuf>,    // the full log under the state root
    pub reason: Option<String>,  // why it was refused, cancelled or interrupted
}
pub const TESTS_DIR: &str = "tests";            // verification/<stage>/tests/<job>/
pub const REQUEST_FILE: &str = "request.json";   // TestRequest
pub const RESULT_FILE: &str = "test-result.json";// TestResult (result.json stays the JobResult the runner reads)
pub const LOG_FILE: &str = "output.log";
pub fn job_dir(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<PathBuf>;
pub fn save_record(work_dir: &Path, record: &JobRecord) -> Result<()>;
pub fn load_record(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<JobRecord>>;
pub fn save_request(work_dir: &Path, stage_id: &str, job_id: &str, request: &TestRequest) -> Result<()>;
pub fn load_request(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<TestRequest>>;
pub fn save_result(work_dir: &Path, stage_id: &str, job_id: &str, result: &TestResult) -> Result<()>;
pub(crate) fn job_ids(work_dir: &Path, stage_id: &str) -> Result<Vec<String>>;
pub(crate) fn queued(work_dir: &Path) -> Result<Vec<JobRecord>>;   // read by the runner's queued step
pub(crate) fn running(work_dir: &Path) -> Result<Vec<JobRecord>>;
pub(crate) fn lock_tests(work_dir: &Path, stage_id: &str) -> Result<StageLock>; // verification/<stage>/tests/.lock
pub fn submit(work_dir: &Path, request: &TestRequest) -> Result<TestSubmission>;               // stub
pub fn load_result(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<TestResult>>; // stub
pub(crate) fn deadline_secs(work_dir: &Path, record: &JobRecord) -> Result<u64>; // request timeout + 120
```

A test job's record is a `JobRecord` with `kind: JobKind::Test`, `head` and `tree_digest` empty, `session_id` empty, `cache` default, `criteria: None`, and `requests` holding the request id of a directory request (empty for a host-side caller). `store.rs`'s job-directory functions resolve a job whose `verification/<stage>/tests/<job>/` directory exists to that directory, so the child's `groups`, `child.log`, `result.json` and every job file of a test job land there and nothing of it lands in a 32-hex directory beside the gate's jobs. `store::live_record(work_dir, stage_id, job_id)` gives the stage's current record when it is that job, else the test record; the child, its watchdog, the runner's held-job check, `compare_and_set`, `fail_unheld_running` and restart recovery go through it, and restart recovery ends a running test job `Interrupted` ("daemon restarted during the run"), never restarting it. `apply_finished` answers a test job `Applied::Ignored`. `history::is_gate_run` is false for `Test`. `verify::criteria::expanded_setup(stage, &context) -> Option<String>` is `pub(crate)` and re-exported. `host_verify::child_test::run(work_dir: &Path, record: &JobRecord) -> JobResult` is a stub the `Test` arm of `child::run_job` calls. `commands::test::run(timeout_secs: Option<u64>, command: &[String]) -> anyhow::Result<()>` is a stub behind `Commands::Test`.

Stage-internal surface (pinned here, built by this stage's workers; compile against it from your first step):

```rust
// t1-core, host_verify/test_jobs/wire.rs (pub(crate) mod wire)
pub(crate) struct RequestFile { pub(crate) argv: Vec<String>, pub(crate) dir: String, pub(crate) timeout_secs: Option<u64> } // serde, deny_unknown_fields
pub(crate) struct ClaimNote { pub(crate) stage_id: String, pub(crate) job_id: String }                                   // serde
pub(crate) const MAX_REQUEST_BYTES: usize = 64 * 1024;
pub(crate) const MAX_ARGV_WORDS: usize = 256;
pub(crate) const MAX_WORD_BYTES: usize = 8 * 1024;
pub(crate) const DEFAULT_TIMEOUT_SECS: u64 = 300;  // = verify::criteria::DEFAULT_COMMAND_TIMEOUT
pub(crate) const MAX_LIVE_TEST_JOBS: usize = 12;
pub(crate) fn request_name(id: &str) -> String;    // "<id>.request.json"
pub(crate) fn claimed_name(id: &str) -> String;    // "<id>.claimed.json"
pub(crate) fn result_name(id: &str) -> String;     // "<id>.result.json"  (TestResult)
pub(crate) fn log_name(id: &str) -> String;        // "<id>.log"
pub(crate) fn pending_name(digest: &str) -> String;// "<digest>.pending" (32 hex)
pub(crate) fn request_id_of(name: &str) -> Option<&str>; // Some(id) only for "<32 lowercase hex>.request.json"
pub(crate) fn command_line(argv: &[String]) -> String;   // testrun::command::shell_words
pub(crate) fn command_digest(file: &RequestFile) -> String; // sha256 of dir, NUL, each word, NUL, timeout; first 32 hex
pub(crate) fn check_request(file: &RequestFile) -> Result<(), String>;
// t1-core, host_verify/test_jobs/dir.rs (pub(crate) mod dir)
pub(crate) fn open_request_dir(repo_root: &Path, worktree: &Path) -> Result<Option<OwnedFd>>; // no link followed at any component; None when absent
pub(crate) fn record_refusal(work_dir: &Path, stage_id: &str, request_id: Option<&str>, reason: &str); // never fails, logs
pub(crate) fn refused(state: TestState, reason: &str) -> TestResult;
// t1-core, host_verify/test_jobs/queue.rs
pub(crate) fn queue(work_dir: &Path, request: &TestRequest, request_id: Option<&str>) -> Result<TestSubmission>;
pub fn read_log_tail(work_dir: &Path, stage_id: &str, job_id: &str, max_bytes: usize) -> Result<String>; // in test_jobs.rs
// t2-drain, host_verify/test_jobs/drain.rs
pub(crate) struct DrainReport { pub(crate) claimed: usize, pub(crate) refused: usize, pub(crate) removed: usize }
pub(crate) fn drain_requests(work_dir: &Path, repo_root: &Path, stage_ids: &[String], session_alive: &dyn Fn(&Session) -> anyhow::Result<bool>) -> DrainReport;
// t3-child-publish, host_verify/test_jobs/publish.rs
pub(crate) fn answer(dir: &OwnedFd, work_dir: &Path, stage_id: &str, request_id: &str, result: &TestResult, log: Option<&[u8]>) -> Result<()>;
pub(crate) fn publish_ended(work_dir: &Path, repo_root: &Path, stage_ids: &[String]) -> usize;
pub(crate) fn publish_claim(dir: &OwnedFd, request_id: &str, note: &ClaimNote) -> Result<()>;
```

## What you build

Replace the stubs `submit` and `load_result` and add the stage-internal surface marked t1-core above. Before anything else the main agent has written into `test_jobs.rs` the lines `pub(crate) mod drain;` and `pub(crate) mod publish;` with empty files (owned by t2 and t3); keep them. Declare your own modules `pub(crate) mod wire; pub(crate) mod dir; mod queue; mod refusals; mod retention;` and `#[cfg(test)] mod tests;` plainly (no `#[path]`: the contract file `test_jobs/contract_tests.rs` must resolve through plain `mod` items; the contract writer adds its `#[cfg(test)] mod contract_tests;` line and you keep it). `test_jobs.rs` holds types and the public functions; keep each file under 400 lines and each function under 50.

### queue (`queue.rs`) and submit

`submit(work_dir, request)` is `queue(work_dir, request, None)`. `queue`:

1. Load the stage (`fs::stage_store::load_stage`). Missing or unreadable: `Refused(Permanent)`. A `StageType::Knowledge` stage: `Refused(Permanent, "a knowledge stage runs in the repository root, which every checkout session can write")` (its tree is the repository root, `host_verify/child.rs` `JobTree::resolve`). Status not `Executing` or `WaitingForInput`: `Refused(NotLive)`.
2. `refusals::check(work_dir, &stage, request) -> Result<(), TestRefusal>`, each `Permanent`:
   - confinement: `resolve_confinement(stage.sandbox.command_confinement, plan_confinement(work_dir)) == CommandConfinement::Inherit` (`verify/criteria/confine_levels.rs`, `resolve_confinement`): reason "this stage's commands run unconfined (command_confinement: inherit); loom test runs only confined commands". Under inherit the command would run on the host with the daemon's environment.
   - full run, standard stages only (`StageType::Standard`): `plan::schema::validation_suite::full_suite_runner(&request.command, &working_dir)` returns the adapter; reason "`<command>` runs the whole <adapter name> suite; the full suite runs in integration-verify. Name the tests or the package to run, for example `<adapter.single_test_command("<file>", "<test>", working_dir)>`". This is a budget rule: a wrapper script or `sh -c` evades it, and evading it gains one check slot for as long as the command runs, nothing more.
   - working directory: `request.dir` relative, no `..`, no root or prefix component, no NUL (use the component check `fs::safe_fs` applies to relpaths); `worktree.join(dir)` canonicalised must start with the canonical worktree (`git::worktree::stage_worktree_path`) and be a directory.
   - timeout: `1..=3600` (the plan schema's bound: make `TIMEOUT_SECS` in `plan/schema/validation/acceptance_command.rs` `pub(crate)` and the module `pub(crate)` in `plan/schema/validation.rs`; never copy the number).
   - command: non-empty, at most `MAX_REQUEST_BYTES`.
3. Under `lock_tests`: count non-terminal test records of the stage; at `MAX_LIVE_TEST_JOBS` or more: `Refused(Capacity, "12 test jobs of this stage are queued or running; run it again when one ends")`. Else `retention::prune(work_dir, stage_id)`, new id (`host_verify::new_job_id`), `save_request`, then `save_record` (state `Queued`, `queued_at` now, `requests` = `[request_id]` or empty). `tag` is stored in `request.json` and never read. Return `Queued { job_id }`.

Make `plan/schema/validation_suite.rs` expose `pub(crate) fn full_suite_runner(command: &str, cwd: &Path) -> Option<&'static dyn TestRunnerAdapter>` built on its private `classify` with the cwd passed through (keep `is_full_suite_run` for its tests with `"."`). One rule for acceptance lint and `loom test`; no second copy.

### load_result and read_log_tail

`load_result` reads `test-result.json` (bounded, through the routed store read). When absent it derives one from the record: `Queued`/`Running` state as is; `Failed` with a detail starting "deadline of" gives `TimedOut`; `Cancelled`/`Interrupted` give `Cancelled` with the detail as `reason`; any other ended state without a result gives `Cancelled` with the detail. `waited_ms` = `started_at - queued_at` plus `slot_wait::load_slot_wait(work_dir, JobKind::Test, ..)`'s `waited_ms` (check-concurrency writes `slot-wait.json`). `read_log_tail` returns at most `max_bytes` from the end of `output.log`, cut on a char boundary, through a bounded no-follow read; `Ok(String::new())` when there is none.

### wire.rs, dir.rs

`check_request`: 1..=`MAX_ARGV_WORDS` words, each non-empty for the first, at most `MAX_WORD_BYTES`, no NUL; `dir` as above; `timeout_secs` in range when present. `open_request_dir`: `fs::safe_fs::safe_open_dirfd(repo_root)` then `open_safely(<worktree relative to repo_root>/.loom-test, O_DIRECTORY|O_RDONLY|O_NONBLOCK)`, so a symlink at any component (the worktree, `.loom-test`) fails it; `Ok(None)` on ENOENT. The directory name comes from `git::worktree::TEST_REQUEST_DIR` (t4 defines it in `git/worktree/settings.rs`; until it lands use the literal behind that name and report). `record_refusal` appends one JSON line `{at, request_id, reason}` to `verification/<stage>/tests/refusals.jsonl` through `fs::jsonl_spool::append` with a whole-file cap of 256 KiB; a full file drops the line with a `tracing::warn!`. Escape control characters in reasons (the refusal text quotes an agent's command).

### retention.rs

Keep every non-terminal test job and the 20 newest ended ones per stage; remove an ended one only when it is not awaiting retirement (make `store/retention.rs`'s `awaiting_retire` `pub(in crate::host_verify)` and reuse it), its `published` marker exists or its `requests` is empty, and it is older than 30 minutes. Remove through `store_fs::remove_job_dir` on a handle of `tests/`. Prune claims (`tests/claims/<id>`, t2) older than 24 hours in the same pass.

## Tests (`tests.rs`, `queue_tests.rs`)

Use `crate::host_verify::tests_complete_support::Fixture`.

- `a_queued_test_job_lives_under_tests_and_nowhere_else`: after `submit`, `store::load_current` is None, `store::job_ids` lists nothing, `test_jobs::job_ids` lists the job.
- `inherit_is_refused_as_permanent`, `a_knowledge_stage_is_refused`, `a_dir_outside_the_worktree_is_refused` (`..`, absolute, a symlinked directory pointing out), `a_timeout_out_of_range_is_refused`.
- `a_full_run_is_refused_in_a_standard_stage_and_names_a_scoped_form` (`cargo test`, `go test ./...`, `pytest`), `a_scoped_run_is_queued` (`go test ./orders/... -run TestPrice`), `a_full_run_is_queued_in_integration_verify`, `an_unrecognised_command_is_queued`.
- `the_thirteenth_live_job_is_refused_as_capacity`.
- `load_result_derives_a_timeout_from_the_deadline_detail`, `load_result_of_an_interrupted_job_is_cancelled_with_its_reason`.
- `read_log_tail_is_bounded_and_ends_on_a_char_boundary`.
- `retention_keeps_twenty_ended_jobs_and_every_live_one`.
- `check_request_refuses_nul_empty_and_oversized_words`.

## Compile and test

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib host_verify::test_jobs
cargo test --manifest-path loom/Cargo.toml --lib plan::schema
rustfmt --edition 2021 <each .rs file you edited>
```

Run your tests once you are confident; never the whole suite.

## Report

Files changed, lines added and deleted (production and test apart), every assumption, every name you found different from this brief, any sentence of doctrine your change makes false (file and an `rg -F` sentinel), and anything unresolved.
