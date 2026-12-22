# t1-core: the test job's host API, its refusals, its store and retention

Read `doc/plans/briefs/verification-core/common.md` in full first (D2.2 is yours). Every statement here about the tree was read at commit 3d7d3271f; read each named range again at the stage base (`loom map --outline <file>`, then the range) before editing, and anchor by symbol. A name this brief says the skeleton stage pins and that you do not find: stop and report the name you found.

Tier: opus (why: the refusals are the daemon's trust decision on a command an agent chose: confinement, full runs, the working directory and the per-stage cap)

## Files you own

- `loom/src/host_verify/test_jobs.rs`
- `loom/src/host_verify/test_jobs/wire.rs`
- `loom/src/host_verify/test_jobs/dir.rs`
- `loom/src/host_verify/test_jobs/queue.rs`
- `loom/src/plan/schema/mod.rs` (one re-export line)
- `loom/src/host_verify/store.rs` (one re-export line)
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
pub(crate) struct Claim<'a> { pub(crate) request_id: &'a str, pub(crate) job_id: &'a str } // in test_jobs.rs; a claimed directory request and the job id its claim file holds
pub(crate) fn queue_test_job(work_dir: &Path, request: &TestRequest, claim: Option<&Claim<'_>>) -> Result<TestSubmission>; // with a claim: that job id, and a record that already exists is answered Queued and left as it is
// t1-core, host_verify/test_jobs/refusals.rs (pub(crate) mod refusals)
pub(crate) fn unconfined(stage: &Stage, work_dir: &Path) -> bool; // the effective command confinement is inherit; read by admission and by the job child
#[cfg(test)] pub(crate) fn allow_unconfined() -> UnconfinedGuard;  // thread-local, until the guard drops: `unconfined` answers false on this thread, for tests that run a command where no nested sandbox starts
pub fn read_log_tail(work_dir: &Path, stage_id: &str, job_id: &str, max_bytes: usize) -> Result<String>; // in test_jobs.rs
pub(crate) fn live(work_dir: &Path, stage_id: &str) -> Result<bool>;                        // in test_jobs.rs; a test job of the stage is Queued or Running
pub(crate) fn cancel_live(work_dir: &Path, stage_id: &str, reason: &str) -> Result<usize>; // in test_jobs.rs; ends each of them, returns how many
// t2-drain, host_verify/test_jobs/drain.rs
pub(crate) struct DrainReport { pub(crate) claimed: usize, pub(crate) refused: usize, pub(crate) removed: usize }
pub(crate) fn drain_request_dirs(work_dir: &Path, repo_root: &Path, stage_ids: &[String], session_alive: &dyn Fn(&Session) -> anyhow::Result<bool>) -> DrainReport;
// t3-child-publish, host_verify/test_jobs/publish.rs
pub(crate) fn answer(dir: &OwnedFd, work_dir: &Path, stage_id: &str, request_id: &str, result: &TestResult, log: Option<&[u8]>) -> Result<()>;
pub(crate) fn publish_ended(work_dir: &Path, repo_root: &Path, stage_ids: &[String]) -> usize;
pub(crate) fn publish_claim(dir: &OwnedFd, request_id: &str, note: &ClaimNote) -> Result<()>;
// t4-cli-dir, commands/test/wait.rs (the contracts build these values)
pub(crate) enum Answer { Ended { id: String, result: TestResult, requested_at: Option<DateTime<Utc>>, log: Option<String> }, Pending { id: String, note: Option<String> } }
// requested_at: Some only when an earlier call requested the job; log: the finished line, `Full log: <path>` or `Log: .loom-test/<id>.log`
pub(crate) fn await_answer(root: &Path, id: &str, budget: Duration) -> Answer;   // requested_at is None; `run` fills it on a resume
// t4-cli-dir, commands/test/report.rs
pub(crate) fn render(answer: &Answer) -> (String, i32);
```

## What you build

Replace the stubs `submit` and `load_result` and add the stage-internal surface marked t1-core above. Before anything else the main agent has written into `test_jobs.rs` the lines `pub(crate) mod drain;` and `pub(crate) mod publish;` with empty files (owned by t2 and t3); keep them. Declare your own modules `pub(crate) mod wire; pub(crate) mod dir; mod queue; pub(crate) mod refusals; mod retention;` and `#[cfg(test)] mod tests;` plainly (no `#[path]`: the contract file `test_jobs/contract_tests.rs` must resolve through plain `mod` items; the contract writer adds its `#[cfg(test)] mod contract_tests;` line and you keep it). `test_jobs.rs` holds types and the public functions; keep each file under 400 lines and each function under 50.

### queue (`queue.rs`) and submit

`submit(work_dir, request)` is `queue_test_job(work_dir, request, None)`. `queue_test_job` (the name is unique on purpose: the stage's `reachable` checks match a symbol by its bare name, and `queue` and `drain_requests` already name other functions in the crate):

1. Load the stage (`fs::stage_store::load_stage`). Missing or unreadable: `Refused(Permanent)`. A `StageType::Knowledge` stage: `Refused(Permanent, "a knowledge stage runs in the repository root, which every checkout session can write")` (its tree is the repository root, `host_verify/child.rs` `JobTree::resolve`). `Refused(NotLive)` when the status is not `Executing` or `WaitingForInput`, and when the stage has on record no agent that could use the answer: `stage.session` names no session whose record (`fs::session_files::load_session_exact`) is `Running`, and `native_worker::index::stage_disposition` is `NativeDisposition::None`. An unreadable session record or `Unverified` is unknown and refuses nothing. No process is probed here: a session whose record is `Running` and whose process died is found by the drain, which cancels the job on its next tick, and the caller submits again (`Cancelled` is no verdict on the command).
2. `refusals::check(work_dir, &stage, request) -> Result<(), TestRefusal>`, each `Permanent`:
   - confinement: `refusals::unconfined(&stage, work_dir)`, which is `resolve_confinement(stage.sandbox.command_confinement, plan_confinement(work_dir)) == CommandConfinement::Inherit` (`verify/criteria/confine_levels.rs`, `resolve_confinement`) and, under `cfg(test)` alone, false while a guard of `allow_unconfined()` lives on this thread. The job child (t3) asks the same function again before it runs anything, because the setting can change while a job is queued. Reason "this stage's commands run unconfined (command_confinement: inherit); loom test runs only confined commands". Under inherit the command would run on the host with the daemon's environment.
   - full run, standard stages only (`StageType::Standard`): `crate::plan::schema::full_suite_runner(&request.command, &working_dir)` returns the adapter; reason "`<command>` runs the whole <adapter name> suite; the full suite runs in integration-verify. Name the tests or the package to run, for example `<adapter.single_test_command("<file>", "<test>", working_dir)>`". This is a budget rule: a wrapper script or `sh -c` evades it, and evading it gains one check slot for as long as the command runs, nothing more.
   - working directory: `request.dir` relative, no `..`, no root or prefix component, no NUL (use the component check `fs::safe_fs` applies to relpaths); `worktree.join(dir)` canonicalised must start with the canonical worktree (`git::worktree::stage_worktree_path`) and be a directory.
   - timeout: `1..=3600` (the plan schema's bound: make `TIMEOUT_SECS` in `plan/schema/validation/acceptance_command.rs` `pub(crate)` and the module `pub(crate)` in `plan/schema/validation.rs`; never copy the number).
   - command: non-empty, at most `MAX_REQUEST_BYTES`.
3. Under `lock_tests`: count non-terminal test records of the stage; at `MAX_LIVE_TEST_JOBS` or more: `Refused(Capacity, "12 test jobs of this stage are queued or running; run it again when one ends")`. Else `retention::prune(work_dir, stage_id)`, the claim's job id, or a new one (`host_verify::new_job_id`) without a claim, `save_request`, then `save_record` (state `Queued`, `queued_at` now, `requests` = `[claim.request_id]` or empty). Before the count, with a claim: when `load_record` finds that job id, return `Queued { job_id }` and write nothing (the drain asks again after a restart). `tag` is stored in `request.json` and never read. Return `Queued { job_id }`.

Make `plan/schema/validation_suite.rs` expose `pub(crate) fn full_suite_runner(command: &str, cwd: &Path) -> Option<&'static dyn TestRunnerAdapter>` built on its private `classify` with the cwd passed through (keep `is_full_suite_run` for its tests with `"."`). `mod validation_suite;` is private in `plan/schema/mod.rs`: add `pub(crate) use validation_suite::full_suite_runner;` there. One rule for acceptance lint and `loom test`; no second copy.

### load_result and read_log_tail

The settled record decides and the child's `test-result.json` only adds detail: the child writes that file before the runner settles the job, and the job can still pass its deadline, be cancelled or be interrupted by a restart after it. `load_result` loads the record first (none: `None`). `Queued`/`Running`: that state, whatever file exists. `Cancelled`/`Interrupted`: `Cancelled` with the detail as `reason`, never the file. `Failed` with a detail starting "deadline of": `TimedOut` with `duration_ms` = `finished_at - started_at` (the report prints it). `Passed`: the file (bounded, through the routed store read) when it says `Exited` with code 0. `Failed` without a detail: the file unless it says `Exited` with code 0. Everything else (no file, a file that disagrees with the record, `Failed` with another detail): `Cancelled` with the detail, or "the job ended without a readable result". `waited_ms` = `started_at - queued_at` plus `slot_wait::load_slot_wait(work_dir, JobKind::Test, ..)`'s `waited_ms` (check-concurrency writes `slot-wait.json`). `read_log_tail` returns at most `max_bytes` from the end of `output.log`, cut on a char boundary, through a bounded no-follow read; `Ok(String::new())` when there is none.

### live and cancel_live (`test_jobs.rs`)

Both read the records of `job_ids(work_dir, stage_id)`. `live` is true when one is `Queued` or `Running`; an unreadable record is an error, never "none". `cancel_live` ends each such record: state `Cancelled`, `detail` the reason, `finished_at` now. It finds the live ones first and returns 0 without creating a directory when there is none; then it takes `store::lock_stage`, loads each record again and saves those still live; a record it cannot read stops none of the others and is returned as the error after them. The lock is the stage lock because the runner's `compare_and_set` holds that one when it moves a record: under `lock_tests` a job starting at that moment would overwrite the cancellation. The runner's held-job check retires a cancelled job's child on its next pass, as it does for a gate job. Callers (t2): the drain, for a stage with no live session; the takedown of a stage's agents; the automatic gate, which only asks `live`.

### wire.rs, dir.rs

The names `wire.rs` builds are the names `git::worktree::is_test_request_name` (t4) accepts; t4's test holds the two together.

`check_request`: 1..=`MAX_ARGV_WORDS` words, each non-empty for the first, at most `MAX_WORD_BYTES`, no NUL; `dir` as above; `timeout_secs` in range when present. `open_request_dir`: `fs::safe_fs::safe_open_dirfd(repo_root)` then `open_safely(<worktree relative to repo_root>/.loom-test, O_DIRECTORY|O_RDONLY|O_NONBLOCK)`, so a symlink at any component (the worktree, `.loom-test`) fails it; `Ok(None)` on ENOENT. The directory name comes from `git::worktree::TEST_REQUEST_DIR` (t4 defines it in `git/worktree/settings.rs` and re-exports it; until t4 returns use the literal behind that name and report). `record_refusal` appends one JSON line `{at, request_id, reason}` to `verification/<stage>/tests/refusals.jsonl` through `fs::jsonl_spool::append` with a record limit of 4 KiB (its fourth argument; the reason is cut to fit); the function refuses past its own whole-file cap of 1 MiB, and a refused append is dropped with a `tracing::warn!`. Escape control characters in reasons (the refusal text quotes an agent's command).

### retention.rs

Keep every non-terminal test job and the 20 newest ended ones per stage; remove an ended one only when it is not awaiting retirement (make `store/retention.rs`'s `awaiting_retire` `pub(in crate::host_verify)`, add `pub(in crate::host_verify) use retention::awaiting_retire;` beside the other `retention` re-export of `store.rs`, whose `mod retention;` is private, and reuse it), its `published` marker exists or its `requests` is empty, and it is older than 30 minutes. Remove through `store_fs::remove_job_dir` on a handle of `tests/`. Prune claims (`tests/claims/<id>`, t2) older than 24 hours in the same pass.

## Tests (`tests.rs`, `queue_tests.rs`)

Use `crate::host_verify::tests_complete_support::Fixture`.

- `a_queued_test_job_lives_under_tests_and_nowhere_else`: after `submit`, `store::load_current` is None, `store::job_ids` lists nothing, `test_jobs::job_ids` lists the job.
- `inherit_is_refused_as_permanent`, `a_knowledge_stage_is_refused`, `a_dir_outside_the_worktree_is_refused` (`..`, absolute, a symlinked directory pointing out), `a_timeout_out_of_range_is_refused`.
- `a_full_run_is_refused_in_a_standard_stage_and_names_a_scoped_form` (`cargo test`, `go test ./...`, `pytest`), `a_scoped_run_is_queued` (`go test ./orders/... -run TestPrice`), `a_full_run_is_queued_in_integration_verify`, `an_unrecognised_command_is_queued`.
- `the_thirteenth_live_job_is_refused_as_capacity`.
- `live_sees_a_queued_and_a_running_test_job_and_no_ended_one`, `cancel_live_ends_every_live_test_job_of_one_stage_and_no_other` (an ended job of the stage, a live one of another stage and the stage's `current.json` are unchanged).
- `a_claimed_job_id_is_queued_once` (the same `Claim` twice: one record, both answers `Queued` with that id), `a_stage_with_no_agent_on_record_is_not_live` (the session record `Crashed` and no native unit: `NotLive`; `Running`: `Queued`).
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
