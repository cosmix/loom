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
- `loom/src/orchestrator/core/gate_autorun.rs`
- `loom/src/orchestrator/core/gate_autorun_tests.rs`
- `loom/src/orchestrator/core/event_handler/takedown_jobs.rs`
- `loom/src/orchestrator/core/event_handler/host_job_cancel_tests.rs`
- `loom/src/commands/hook/idle_stop_tests.rs`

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

`drain.rs` (declared by the main agent in `test_jobs.rs` before you start; declare `pub(super) mod listing;` and `#[cfg(test)] #[path = "drain_tests.rs"] mod tests;` yourself) and the orchestrator glue.

### Per tick, per stage id (from the graph sync, as `drain_stage_spools` gets them)

1. **Admission of the stage**, before any read of its directory:
   - the stage loads; it is not `StageType::Knowledge`;
   - it is live: `stage.session` names a session whose record (`fs::session_files::load_session_exact`) is `Running` and `session_alive(&session)` is `Ok(true)` (any session type, the contract writer's included; the predicate is `Orchestrator.liveness.is_alive`, `orchestrator/liveness.rs`), or `native_worker::index::stage_disposition(work_dir, stage_id)` is `Active`. `Unverified` is not live;
   - no other live stage resolves to the same worktree (`git::worktree::stage_worktree_path` over every live stage this tick).
   A stage that fails admission is not read at all. Cancel its non-terminal test jobs only on a definite no: the stage loaded, and it is a Knowledge stage or has no live agent, which means `stage_disposition` is `NativeDisposition::None` and the session is absent, not `Running` or `Ok(false)`. Then call `test_jobs::cancel_live(work_dir, stage_id, "the stage has no live session")`, so the runner retires each child on its next pass. An answer that is unknown (the predicate returns `Err`, which `orchestrator/liveness.rs` documents as unknown and the monitor skips; `Unverified`; a stage or session file that does not read) skips the stage for this tick and cancels nothing: one failed probe must not kill a worker's running test.
2. `dir::open_request_dir(repo_root, &worktree)`; `None`: nothing to do. **The project's own directory:** once the listing of step 3 holds an entry to act on, and before anything is claimed or removed, ask `git::worktree::tracks_test_request_dir(repo_root, &worktree)` (t4): when git tracks a path under `.loom-test/`, or cannot say, act on nothing in that directory this tick, no request and no aged name, and record the refusal "the project tracks .loom-test/; loom test cannot use it" once per stage per daemon run. An error (a symlink in place of the directory or the worktree, ENOTDIR): `record_refusal` once per stage per daemon run and skip.
3. **Capped listing** (`listing.rs`): iterate the open directory handle (`nix::dir::Dir` from a dup of the handle, as `fs::safe_read::list_dir_no_follow` does, which collects everything and so is not used here), read at most 4096 names and act on at most 256 of them per tick (a request claimed or refused). Before anything else in the listing remove every published or CLI name (`git::worktree::is_test_request_name` holds and it is no request) whose `st_mtime` is older than 30 minutes (`unlinkat`, no follow), on every tick, except the names of a live job: a test command may run for 3,600 s and wait for a slot before that, so while a directory request's job is not terminal, or is terminal and not yet published, its `.claimed.json` stays, and while the stage has any such job every `.pending` stays (the callers of those jobs find them again through these names): such names count toward no limit, so a directory full of them never hides a request, and it drains when no job ever ends. Expose both, with `Entry`, as `pub(in crate::host_verify::test_jobs) fn scan(dir: &OwnedFd) -> Result<Vec<Entry>>` and `pub(in crate::host_verify::test_jobs) fn prune_aged(dir: &OwnedFd, entries: &mut Vec<Entry>, live: &HashSet<String>, now: SystemTime)` (`live`: the request ids of the stage's jobs that are not terminal or not published, from one function `live_request_ids(work_dir, stage_id) -> Result<HashSet<String>>` in the same file; an error prunes nothing this tick); t3 calls them before it publishes. Entry kinds without following links (`entry_kind` logic: `d_type`, else `fstatat(AT_SYMLINK_NOFOLLOW)`).
4. **Each entry, by name**:
   - `request_id_of(name)` is Some: a request (below). At most 12 claimed per stage per tick; the rest wait.
   - a name t3 publishes (`claimed`, `result`, `log`) or a CLI name (`.pending`, a dot-temp `.<id>.tmp`): leave; `prune_aged` removes the old ones.
   - anything else, of any kind: leave it. It may be a project's own file, and loom deletes nothing it did not name. It counts toward the 4096 names read and nothing else; when a listing stops at that cap, record one refusal per stage per daemon run ("more than 4096 names in the request directory"). A worker that fills its own directory with foreign names stops its own `loom test` and no other stage's.
5. **One request**, opened relative to the same handle: `openat(dirfd, name, O_RDONLY|O_NOFOLLOW|O_NONBLOCK|O_CLOEXEC)`; refuse (answer `Refused` and remove the name) when it is not a regular file (`fs::safe_read::single_link_regular_file` also refuses `nlink != 1`), when `st_uid != fs::safe_read::effective_uid()`, when its `fstat` size exceeds `MAX_REQUEST_BYTES` (`fs::safe_read::read_open_bounded` reads it and refuses growth), when its `st_mtime` is earlier than `stage.attempt_started_at` ("left by an earlier attempt of the stage"), when its `st_mtime` is more than 10 minutes old and no job of its claim exists ("no daemon took it within 10 minutes; run the command again": a request left while no session was live must not start hours later because a new session appeared), when it is not UTF-8 JSON of `RequestFile` or `check_request` fails. A FIFO never blocks: `O_NONBLOCK` and the regular-file check come before any read.
6. **Claim once, and lose nothing at a restart.** The order of the writes is the rule: claim, job, note, and the request's name goes last, so at every point a file on disk leads the next drain to the same job.
   1. Choose a job id (`new_job_id`) and publish `verification/<stage>/tests/claims/<id>` holding it, whole and exclusively (`fs::safe_replace::create_new::publish_new_in_dir` on a handle of `claims/`). `Ok(false)`: a claim exists; read its job id (bounded, no follow) and go on with that id. A claim older than 10 minutes whose job has no record is spent: answer `Refused` as an aged request.
   2. Queue the job under that id (`Claim { request_id, job_id }`): an existing record is answered `Queued` and nothing is written, so a second pass over one request starts no second job.
   3. Publish the claim note, or the refusal. `Ok(false)`, the name is there, is no error here.
   4. `unlinkat` the request name through the handle. A failure is logged once and retried on the next tick, where steps 1 to 3 change nothing.
   A request that comes back under an id whose note is already published is a duplicate: remove the name, record a refusal, publish nothing. For step 2 build `TestRequest { stage_id, command: command_line(&argv), dir, timeout_secs: unwrap_or(DEFAULT_TIMEOUT_SECS), tag: None, exclusive: false }` and call `queue_test_job(work_dir, &request, Some(&claim))`. `Queued`: `publish::publish_claim(dirfd, id, &ClaimNote { stage_id, job_id })`. `Refused`: `publish::answer` with `dir::refused(TestState::Refused, reason)` and `record_refusal`.
7. No error from one request or one stage leaves this function: each is logged, recorded as a refusal and answered when it has an id. `drain_request_dirs` returns counts only.

Attribution is the worktree the directory is in; nothing in the request names a stage or a session. A session in the main checkout could still write a stage's directory (known limit of the worktree spool pattern); it gains one confined command in that worktree. Under the read-only bind of stage `gate-boundary` a command running under the gate's confinement cannot write the directory at all, so a request cannot chain itself; the 12-job cap and the 12-claims-per-tick cap bound every other writer.

### Orchestrator glue

- `orchestrator/core/test_requests.rs`, declared in `spool_drain.rs` as `#[path = "test_requests.rs"] mod test_requests;` (the precedent of `#[path]` declarations under `orchestrator/core`): `impl Orchestrator { pub(in crate::orchestrator::core) fn drain_test_requests(&mut self, stage_ids: &[String]); pub(in crate::orchestrator::core) fn publish_test_results(&mut self, stage_ids: &[String]) }`. The visibility is written out because the module sits inside `spool_drain`: `pub(super)` would end there, and the caller, `run.rs`, is a sibling of `spool_drain`. The first calls `drain_request_dirs` with `&|session| self.liveness.is_alive(session)` and, once per daemon run, `git::worktree::add_settings_local_to_worktree_gitignore(&repo_root)` so a worktree created before this change gets the exclude patterns of the request names (the patterns live in the common git dir). The second calls `publish::publish_ended`. Log counts only when non-zero.
- `run.rs` `run_tick`: `self.drain_test_requests(&synced);` right after `self.drain_session_inboxes();` and before `self.tick_host_jobs();`, so a queued job starts in the same tick (`HostJobRunner::tick` starts queued jobs, `runner.rs` `start_queued`); `self.publish_test_results(&synced);` right after `self.tick_host_jobs();`, so a job the runner ended is answered in the same tick.

### The three places that ask whether a stage's host job is live

Read at 1d0bfb57d. Plan 1 built them on `current.json`, which never names a test job.

- **The automatic gate waits** (`gate_autorun.rs` `autorun_stage`). Before the `AutorunAction::Evaluate => evaluate(..)` arm add `AutorunAction::Evaluate if test_jobs::live(work_dir, stage_id)? => Ok(AutorunOutcome::Idle),`. No marker is saved, so the next tick decides again and the check starts once the last test job has ended. A test command can still write build output into the worktree and holds a check slot; the digest a check submitted now would carry could be stale before the check starts. `Wait` and `CancelOwn` are untouched: the daemon's own check that already runs is not cancelled for a test job. `submit_if_idle` is untouched, so a check a session asks for still starts beside a test job (contract `a-test-job-stays-out-of-the-gate`). Add the rule to the module's list of invariants.
- **A takedown ends the stage's test jobs** (`takedown_jobs.rs` `cancel_host_job`). First statement, in both `HostJobs` modes and so before the return that keeps a verdict completion: `test_jobs::cancel_live(work_dir, stage_id, "stage agents taken down")`; a failure is logged as the existing one is and the takedown goes on. Every handoff, stall requeue, park, retirement and contract hand-off comes through here. The drain alone cannot do it: after a handoff the successor session is live by the next tick. Update the doc comments of `HostJobs` and `cancel_host_job`: both modes end test jobs.
- **The idle-stop hook keeps its answer** (`commands/hook/idle_stop.rs`, no edit). `host_job_live` lets a session stop without a notice because the end of that job wakes it; for that reason it already leaves out a check only the daemon asked for. The end of a test job wakes nobody: `loom test` waits at most 100 seconds a call, and what wakes a session is its own background command, which the hook counts in `background_tasks`, or its worker, which it reads in `children_quiet`. If a live test job counted, a session that read `Test job: pending` and ended its turn would stop with no notice and stay idle until the stall recovery. Pin it with the test below.

## Tests (`drain_tests.rs`, `test_requests_tests.rs`, and one or more in each of the three existing test files)

Fixture: `tests_complete_support::Fixture` (stage owned by `SESSION`, a worktree); the predicate stands in for liveness.

- `a_request_is_claimed_once_across_two_drains`, `a_claimed_duplicate_id_is_refused`.
- `a_restart_at_any_write_of_a_claim_runs_the_request_once`: one case per point (the claim alone beside the request; plus `request.json`; plus the queued record; plus the note), each built on disk and then drained: one test record, with the claim's job id, the note published and the request name gone; a second drain changes nothing.
- `an_unclaimed_request_expires` (mtime 11 minutes back: answered `Refused`, no job), `a_live_jobs_receipts_outlive_thirty_minutes` (`prune_aged` with `now` 31 minutes on: the note and the marker of a running job stay; the job ended and published: both go).
- `foreign_and_tracked_files_are_never_touched` (an untracked `notes.txt` beside a request: the request runs, the file keeps its bytes; the same directory with one tracked file, itself shaped like a request: nothing is claimed or removed, one refusal is recorded).
- `a_symlinked_request_is_refused_and_its_target_untouched`, `a_hard_linked_request_is_refused`, `a_fifo_request_does_not_block`, `an_oversized_request_is_refused`, `a_request_owned_by_another_uid_is_refused` (skip when not root-capable), `a_stale_request_is_refused`, `a_malformed_request_is_answered_refused`.
- `a_symlinked_request_directory_is_not_read`.
- `a_stage_without_a_live_session_is_not_read`, `an_active_native_unit_makes_the_stage_live`, `a_knowledge_stage_is_not_read`, `two_live_stages_on_one_worktree_are_not_read`.
- `the_listing_is_capped` (4097 foreign names: the drain returns, removes none of them and records one refusal).
- `a_directory_full_of_published_names_still_yields_its_request` (1000 fresh `<id>.log` files and one request: one drain claims it; the logs aged past 30 minutes are gone after the next drain, with no job ended).
- `an_unknown_liveness_answer_cancels_nothing` (a running test job; the predicate returns `Err`, then the disposition is `Unverified`: the job stays `Running`; `Ok(false)` with no native unit: `Cancelled`).
- `at_most_twelve_requests_are_claimed_per_tick`.
- `a_stage_that_loses_its_session_has_its_test_jobs_cancelled`.
- `drain_test_requests_skips_a_stage_whose_session_is_dead` (in `test_requests_tests.rs`, with the orchestrator's test liveness `LivenessService::fixed_for_tests(false)`).

- `gate_autorun_tests.rs`: `a_live_test_job_defers_the_automatic_check` (a stage whose next decision submits; with a test job `Queued`, then `Running`: `Idle`, no `current.json`, no marker; after the job ended: `Submitted`).
- `host_job_cancel_tests.rs`: `a_takedown_cancels_the_stages_test_jobs` (one queued and one running test job and a queued check: all three `Cancelled` with "stage agents taken down"; a second case through `cancel_host_job(.., HostJobs::KeepVerdictCompletion)` with a live verdict completion: the test jobs are cancelled, the completion is not).
- `idle_stop_tests.rs`: `a_live_test_job_does_not_let_the_session_stop` (beside `a_check_the_daemon_started_by_itself_does_not_let_the_session_stop`: a `Running` test job of the stage and no other host job, the block stays).

Build the test jobs of these three with `test_jobs::save_record`. Remove no existing assertion.

## Compile and test

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib host_verify::test_jobs::drain
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::spool_drain
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::host_jobs::gate_autorun
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::event_handler::host_job_cancel_tests
cargo test --manifest-path loom/Cargo.toml --lib commands::hook::idle_stop
rustfmt --edition 2021 <each .rs file you edited>
```

Run your tests once you are confident; never the whole suite.

The `TestRequest` you build from a request file always has `exclusive: false` and `tag: None`: the request file has no field for either (`RequestFile` denies unknown fields), so a worker cannot ask for every check slot.

## Report

Files changed, lines added and deleted (production and test apart), every assumption, every name you found different from this brief, any sentence of doctrine your change makes false (file and an `rg -F` sentinel), and anything unresolved.
