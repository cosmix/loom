# t3-child-publish: the job child and the answer in the request directory

Read `doc/plans/briefs/verification-core/common.md` in full first (D2.2 is yours). Every statement here about the tree was read at commit 3d7d3271f; read each named range again at the stage base (`loom map --outline <file>`, then the range) before editing, and anchor by symbol. A name this brief says the skeleton stage pins and that you do not find: stop and report the name you found.

Tier: opus (why: the child runs an agent-chosen command under the gate's confinement and environment, and the daemon writes into a directory every worker of the stage can write)

## Files you own

- `loom/src/host_verify/child_test.rs`
- `loom/src/host_verify/child_test_tests.rs`
- `loom/src/host_verify/test_jobs/publish.rs`
- `loom/src/host_verify/test_jobs/publish_tests.rs`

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

## Part 1: `child_test::run(work_dir, record) -> JobResult`

Replace the skeleton stub. `child::run_job` calls it inside its `match record.kind`, after `load_running`, the watchdog and `record_groups` (so every command it spawns lands in the job's `groups` file and the runner can retire it), and stage check-concurrency enters the check-slot pool once per job process before the kind is dispatched: you call no slot function.

1. `load_request`; `load_stage`; `super::child_policy::ensure_bound_stage(&stage, work_dir)`, as `child.rs` `check` calls it; `test_jobs::refusals::unconfined(&stage, work_dir)`: when true, write `TestResult { state: Refused, reason: Some("this stage's commands run unconfined (command_confinement: inherit); loom test runs only confined commands") }` and return `passed: false`, before the setup or any other command starts; `child::JobTree::resolve(&stage, work_dir)` (gives the worktree root and the acceptance directory; it fails "the tree of stage '<id>' is missing" when the worktree is gone). Any failure here: write `TestResult { state: Cancelled, reason: Some(<error, first line, 512 bytes>) }` and return a `JobResult` with `passed: false` and `error` set.
2. Working directory: `worktree_root.join(request.dir)`, canonicalised and checked under the canonical worktree again (the record was checked at queue time; the tree may have changed since). Fails: `Cancelled` as in 1.
3. Level and environment, exactly as a criterion gets them: `confinement = resolve_confinement(stage.sandbox.command_confinement, plan_confinement(work_dir))`; `network = stage_network(&stage, plan_local_binding(work_dir))`; `cache = confined_stage_cache(work_dir, &stage.id, confinement)`; `context = CriteriaContext::with_stage_id(<acceptance dir>, &stage.id)`; `setup = expanded_setup(&stage, &context)`; the command is `request.command` as written for a directory request (`record.requests` is not empty) and `context.expand(&request.command)` for a host-side caller, whose command is criterion text. A worker's words are arguments: they were quoted one by one at the drain, `expand` replaces `${STAGE_ID}` inside quotes too, and a replacement that holds a quote would break the quoting. The setup is always expanded. The command is prefixed `"<setup> && "` when a setup exists (as `verify/criteria/runner.rs` `prepare_criterion` builds it). Run `run_spec_in_stage_network(&CommandSpec::shell(full), Some(&worktree_root), Some(&working_dir), Duration::from_secs(request.timeout_secs), confinement, network, cache.as_ref())`. No memory journals are granted (a knowledge-distill worktree's test job runs without them; report it as a known limit). Tests that run a command do it under `inherit`, because no nested sandbox starts inside a gate, and hold a guard of `test_jobs::refusals::allow_unconfined()` on the thread that calls `run_job`; without the guard step 1 refuses.
4. Output: the full log is stdout then stderr with the headers `verify/criteria/output.rs` uses, written through `store::save_criterion_log`'s cap (4 MiB, `[truncated at 4 MiB]`) to `output.log`; read the store function at the stage base and write the test job's log through the routed store (label `output` gives `output.log`). `TestResult.output`: `format_criterion_result(0, &result_as_failed, &setup_words)` with its first line dropped, cut to `child::SUMMARY_MAX_BYTES` by `truncate_to_byte_limit`, where `result_as_failed` is the result with `success = false` so a passing run also shows its exit code and output tails. One line is taken out again: when the output shows a sandbox denial, `environment_note` (`verify/criteria/output.rs`) adds a line that starts `    the criterion still fails;` and tells the reader to run `loom stage dispute-criteria <stage> --criterion-index 0`; a test job is no criterion, and index 0 names an unrelated one. Keep the line above it, which names the denial. `Progress::acceptance_with_rerun` in `child_progress.rs` builds an acceptance outcome's summary as `format_criterion_result(index, result, setup)` cut by `truncate_to_byte_limit(.., SUMMARY_MAX_BYTES)`; call the same two functions in that order (read it again at the stage base); the contract compares the two.
5. State: `timed_out` gives `TimedOut` (exit code `None`); else `Exited` with `exit_code`. `started_at` from the record, `finished_at` now, `duration_ms` from the result, `waited_ms` from `load_slot_wait` plus queue wait, `log` the absolute path of `output.log`. `save_result`. Return `JobResult { passed: state == Exited && exit_code == Some(0), criteria: vec![CriterionOutcome { label: "test".into(), passed, summary: output, log: Some("output.log".into()), duration_ms, origin: Some(RunOrigin::Ran) }], error: None, policy_hash: None, head: String::new(), job_id }` (the runner reads `result.json`'s `passed` to set the record `Passed`/`Failed`).

## Part 2: `publish.rs`

The daemon publishes into `<worktree>/.loom-test/`, a directory any worker of the stage writes. Every write goes through the directory handle `dir::open_request_dir` returns, never a path.

- `publish_claim`: `fs::safe_replace::create_new::publish_new_in_dir(dir, claimed_name(id), json, 0o600)`.
- `answer`: publish `result_name(id)` (the `TestResult` as JSON, at most 64 KiB) and, when `log` is given, `log_name(id)`: the log cut to 1 MiB by `host_verify::excerpt::head_and_tail(text, 64 * 1024, 960 * 1024)`. Each with `publish_new_in_dir`: it creates a temporary file `O_EXCL|O_NOFOLLOW` and `linkat`s it, which never replaces an entry and never follows a planted link. `Ok(false)` (the name exists: planted or a peer's) is recorded with `record_refusal` ("result name <name> already exists in the request directory; not overwritten") and counts as answered.
- `publish_ended(work_dir, repo_root, stage_ids)`: for each stage, each test job whose record is terminal, whose `requests[0]` is a request id, and which has no `published` job file: open the directory (absent: write `published` = "no request directory" and move on), `load_result` (which reads the settled record first, so a job cancelled or timed out after its child saved an exit code is published as what it became), read the log (bounded), `answer`, then save the `published` job file. Never returns an error; counts published jobs.
- Caps per stage directory, checked before publishing from one capped listing: call t2's `drain::listing::{scan, prune_aged, live_request_ids}` (the drain prunes on every tick too; t2 declares `pub(super) mod listing;`), then, when the directory still holds more than 96 published-name files or 16 MiB of them, publish the result file alone (no log copy) and record a refusal "request directory over its cap; log copy withheld".

## Tests

`child_test_tests.rs` (Fixture with `command_confinement` `Inherit` through `update_stage`, a test record written with `save_record`/`save_request` in state `Running`, then `child::run_job` under a guard of `refusals::allow_unconfined()`; read the child's own file with `test_jobs::load_job_file(.., RESULT_FILE)`, because `load_result` answers `Running` until the record is settled):
- `a_failing_command_is_exited_with_its_code_and_output` (`sh -c 'echo out; echo err >&2; exit 3'`).
- `a_timed_out_command_is_timed_out` (`sleep 5`, timeout 1).
- `the_stage_setup_prefix_runs_first`, `a_host_callers_context_variables_are_expanded`, `a_directory_requests_words_stay_literal` (`requests` = `[id]`, words `${STAGE_ID}` and `${WORKTREE}`).
- `a_job_whose_stage_became_unconfined_runs_nothing` (no guard: state `Refused`, no marker of the setup or of the command).
- `a_missing_worktree_is_cancelled_with_its_reason`.
- `a_working_directory_that_became_a_link_out_is_cancelled`.
- `the_log_is_capped_at_four_mib`.
- `a_sandbox_denial_is_named_without_a_dispute_command` (a command that prints a denial `run_denial` recognises and exits 1: the output holds `environment failure` and no `dispute-criteria`).
`publish_tests.rs`:
- `an_ended_job_is_published_once`, `a_planted_result_symlink_is_not_followed_and_is_recorded`, `a_planted_regular_file_is_not_overwritten`, `a_job_from_a_host_caller_is_never_published`, `old_published_files_are_pruned`, `over_the_cap_only_the_result_is_published`, `a_symlinked_request_directory_is_not_written`.

## Compile and test

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib host_verify::child_test
cargo test --manifest-path loom/Cargo.toml --lib host_verify::test_jobs::publish
rustfmt --edition 2021 <each .rs file you edited>
```

Run your tests once you are confident; never the whole suite.

## Report

Files changed, lines added and deleted (production and test apart), every assumption, every name you found different from this brief, any sentence of doctrine your change makes false (file and an `rg -F` sentinel), and anything unresolved.
