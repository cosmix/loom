# t2-drain: the daemon reads the request directory

Read `doc/plans/briefs/verification-core/common.md` in full first (D2.2 is yours). Every statement here about the tree was read at commit 3d7d3271f; read each named range again at the stage base (`loom map --outline <file>`, then the range) before editing, and anchor by symbol. A name this brief says the skeleton stage pins and that you do not find: stop and report the name you found.

Tier: opus (why: the daemon, outside every sandbox, reads files any worker of the stage can plant: links, FIFOs, floods, stale requests, names that are not ids)

## Files you own

- `loom/src/host_verify/test_jobs/drain.rs`
- `loom/src/host_verify/test_jobs/drain/listing.rs`
- `loom/src/host_verify/test_jobs/drain_tests.rs`
- `loom/src/orchestrator/core/test_requests.rs`
- `loom/src/orchestrator/core/test_requests_tests.rs`
- `loom/src/orchestrator/core/spool_drain.rs`
- `loom/src/orchestrator/core/run.rs`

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

`drain.rs` (declared by the main agent in `test_jobs.rs` before you start; declare `mod listing;` and `#[cfg(test)] #[path = "drain_tests.rs"] mod tests;` yourself) and the orchestrator glue.

### Per tick, per stage id (from the graph sync, as `drain_stage_spools` gets them)

1. **Admission of the stage**, before any read of its directory:
   - the stage loads; it is not `StageType::Knowledge`;
   - it is live: `stage.session` names a session whose record (`fs::session_files::load_session_exact`) is `Running` and `session_alive(&session)` is `Ok(true)` (any session type, the contract writer's included; the predicate is `Orchestrator.liveness.is_alive`, `orchestrator/liveness.rs`), or `native_worker::index::stage_disposition(work_dir, stage_id)` is `Active`. `Unverified` is not live;
   - no other live stage resolves to the same worktree (`git::worktree::stage_worktree_path` over every live stage this tick).
   A stage that fails admission is not read at all; if it has non-terminal test jobs, cancel each (`runner_records`-style compare-and-set through `test_jobs`'s record under `lock_tests`: `Queued`/`Running` to `Cancelled`, detail "the stage has no live session"), so the runner retires its child on its next pass.
2. `dir::open_request_dir(repo_root, &worktree)`; `None`: nothing to do. An error (a symlink in place of the directory or the worktree, ENOTDIR): `record_refusal` once per stage per daemon run and skip.
3. **Capped listing** (`listing.rs`): iterate the open directory handle (`nix::dir::Dir` from a dup of the handle, as `fs::safe_read::list_dir_no_follow` does, which collects everything and so is not used here) and stop after 256 entries. Entry kinds without following links (`entry_kind` logic: `d_type`, else `fstatat(AT_SYMLINK_NOFOLLOW)`).
4. **Each entry, by name**:
   - `request_id_of(name)` is Some: a request (below). At most 12 claimed per stage per tick; the rest wait.
   - a name t3 publishes (`claimed`, `result`, `log`) or a CLI name (`.pending`, a dot-temp `.<id>.tmp`): leave; t3 prunes them by age.
   - anything else that is not a directory: `unlinkat(dirfd, name, 0)` (removes a symlink itself, never its target) and count it; a directory: leave and record one refusal per tick. This keeps junk from holding the 256-entry window.
5. **One request**, opened relative to the same handle: `openat(dirfd, name, O_RDONLY|O_NOFOLLOW|O_NONBLOCK|O_CLOEXEC)`; refuse (answer `Refused` and remove the name) when it is not a regular file (`fs::safe_read::single_link_regular_file` also refuses `nlink != 1`), when `st_uid != fs::safe_read::effective_uid()`, when its `fstat` size exceeds `MAX_REQUEST_BYTES` (`fs::safe_read::read_open_bounded` reads it and refuses growth), when its `st_mtime` is earlier than `stage.attempt_started_at` ("left by an earlier attempt of the stage"), when it is not UTF-8 JSON of `RequestFile` or `check_request` fails. A FIFO never blocks: `O_NONBLOCK` and the regular-file check come before any read.
6. **Claim exactly once**: create `verification/<stage>/tests/claims/<id>` exclusively through the state root's no-follow writer (`fs::safe_fs::safe_create_new`); EEXIST means a duplicate: remove the name, record a refusal, publish nothing (the first claim's answer stands). Then `unlinkat` the request name through the handle. Only then build `TestRequest { stage_id, command: command_line(&argv), dir, timeout_secs: unwrap_or(DEFAULT_TIMEOUT_SECS), tag: None }` and call `queue(work_dir, &request, Some(id))`. `Queued`: `publish::publish_claim(dirfd, id, &ClaimNote { stage_id, job_id })`. `Refused`: `publish::answer` with `dir::refused(TestState::Refused, reason)` and `record_refusal`.
7. No error from one request or one stage leaves this function: each is logged, recorded as a refusal and answered when it has an id. `drain_requests` returns counts only.

Attribution is the worktree the directory is in; nothing in the request names a stage or a session. A session in the main checkout could still write a stage's directory (known limit of the worktree spool pattern); it gains one confined command in that worktree. Under the read-only bind of worker t6 a command running under the gate's confinement cannot write the directory at all, so a request cannot chain itself; the 12-job cap and the 12-claims-per-tick cap bound every other writer.

### Orchestrator glue

- `orchestrator/core/test_requests.rs`, declared in `spool_drain.rs` as `#[path = "test_requests.rs"] mod test_requests;` (the precedent of `#[path]` declarations under `orchestrator/core`): `impl Orchestrator { pub(super) fn drain_test_requests(&mut self, stage_ids: &[String]); pub(super) fn publish_test_results(&mut self, stage_ids: &[String]) }`. The first calls `drain_requests` with `&|session| self.liveness.is_alive(session)` and, once per daemon run, `git::worktree::add_settings_local_to_worktree_gitignore(&repo_root)` so a worktree created before this change gets the `.loom-test/` exclude (the patterns live in the common git dir). The second calls `publish::publish_ended`. Log counts only when non-zero.
- `run.rs` `run_tick`: `self.drain_test_requests(&synced);` right after `self.drain_session_inboxes();` and before `self.tick_host_jobs();`, so a queued job starts in the same tick (`HostJobRunner::tick` starts queued jobs, `runner.rs` `start_queued`); `self.publish_test_results(&synced);` right after `self.tick_host_jobs();`, so a job the runner ended is answered in the same tick.

## Tests (`drain_tests.rs`, `test_requests_tests.rs`)

Fixture: `tests_complete_support::Fixture` (stage owned by `SESSION`, a worktree); the predicate stands in for liveness.

- `a_request_is_claimed_once_across_two_drains`, `a_claimed_duplicate_id_is_refused`.
- `a_symlinked_request_is_refused_and_its_target_untouched`, `a_hard_linked_request_is_refused`, `a_fifo_request_does_not_block`, `an_oversized_request_is_refused`, `a_request_owned_by_another_uid_is_refused` (skip when not root-capable), `a_stale_request_is_refused`, `a_malformed_request_is_answered_refused`.
- `a_symlinked_request_directory_is_not_read`.
- `a_stage_without_a_live_session_is_not_read`, `an_active_native_unit_makes_the_stage_live`, `a_knowledge_stage_is_not_read`, `two_live_stages_on_one_worktree_are_not_read`.
- `junk_names_are_removed_and_the_listing_is_capped` (1000 junk files: one drain reads at most 256 entries; four drains clear them).
- `at_most_twelve_requests_are_claimed_per_tick`.
- `a_stage_that_loses_its_session_has_its_test_jobs_cancelled`.
- `drain_test_requests_skips_a_stage_whose_session_is_dead` (in `test_requests_tests.rs`, with the orchestrator's test liveness `LivenessService::fixed_for_tests(false)`).

## Compile and test

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib host_verify::test_jobs::drain
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::spool_drain
rustfmt --edition 2021 <each .rs file you edited>
```

Run your tests once you are confident; never the whole suite.

The `TestRequest` you build from a request file always has `exclusive: false` and `tag: None`: the request file has no field for either (`RequestFile` denies unknown fields), so a worker cannot ask for every check slot.

## Report

Files changed, lines added and deleted (production and test apart), every assumption, every name you found different from this brief, any sentence of doctrine your change makes false (file and an `rg -F` sentinel), and anything unresolved.
