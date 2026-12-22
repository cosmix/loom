# t4-cli-dir: `loom test` and the request directory as worktree scaffold

Read `doc/plans/briefs/verification-core/common.md` in full first (D2.2 is yours). Every statement here about the tree was read at commit 3d7d3271f; read each named range again at the stage base (`loom map --outline <file>`, then the range) before editing, and anchor by symbol. A name this brief says the skeleton stage pins and that you do not find: stop and report the name you found.

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you.

## Files you own

- `loom/src/commands/test.rs`
- `loom/src/commands/test/request.rs`
- `loom/src/commands/test/wait.rs`
- `loom/src/commands/test/report.rs`
- `loom/src/commands/test/tests.rs`
- `loom/src/git/worktree/mod.rs` (one re-export)
- `loom/src/git/worktree/settings.rs`
- `loom/src/git/worktree/tests_settings.rs`
- `loom/src/handoff/completion/content.rs`
- `loom/src/handoff/completion/content_tests.rs`
- `loom/src/git/cleanup/worktree.rs`
- `loom/src/git/cleanup/worktree_failure.rs`
- `loom/src/git/cleanup/tests_spool.rs`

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

## Part 1: the request directory is scaffold

- `git/worktree/settings.rs`: `pub const TEST_REQUEST_DIR: &str = ".loom-test";` (add it to the `pub use settings::{..}` list of `git/worktree/mod.rs`, which you own for that line: `mod settings;` is private, so `git::worktree::TEST_REQUEST_DIR` is the only path other modules can name). Loom owns the names it gives and nothing else in that directory, so one predicate decides everywhere: `pub fn is_test_request_name(name: &str) -> bool`, true for 32 lowercase hex characters followed by `.request.json`, `.claimed.json`, `.result.json`, `.log` or `.pending`, and for a temporary name (starts with `.`, ends with `.tmp`). `is_worktree_scaffold_path` is true for `.loom-test` and for `.loom-test/<name>` where the predicate holds. `add_worktree_exclude_patterns` also writes, to the common `info/exclude`, `/.loom-test/.*.tmp` and one pattern per suffix, `/.loom-test/` then `[0-9a-f]` 32 times then the suffix (build it with `repeat`; the leading slash anchors it at the top of a worktree, so a nested `.loom-test` of a project stays visible). Git then ignores loom's names (no commit, no `git status` entry, no tree digest change) and still shows a project's own file in that directory. Add `pub(crate) fn tracks_test_request_dir(repo_root: &Path, worktree: &Path) -> Result<bool>`: `WorktreeGit::pinned(repo_root, worktree)?.run_checked(&["ls-files", "-z", "--", TEST_REQUEST_DIR])` is not empty. Re-export the three names.
- `handoff/completion/content.rs` `completion_scaffold`: true for `.loom-test/<name>` where `is_test_request_name(name)` holds (completion lists untracked files without `info/exclude`, `generated.rs`; the tree digest filters with the same function, `host_verify/digest.rs`). The review fingerprint drops scaffold through `is_worktree_scaffold_path` (`git/changes.rs`).
- `git/cleanup/worktree.rs` `remove_worktree_scaffold_known`: `tracked_scaffold_paths` lists `.loom-test` too; when `.loom-test` is a real directory (not a symlink) and `tracks_path` finds nothing under it, remove the entries whose name `is_test_request_name` accepts and that are no directory, by `unlinkat` on a handle opened without following a link, then the directory when that left it empty. Any other file stays with its bytes; git does not ignore it, so the non-forced `git worktree remove` refuses and names it, which is the diagnostic. `git/cleanup/worktree_failure.rs` `SCAFFOLD_DIRS` gains `.loom-test`.
- Nothing creates the directory at scaffold time: `loom test` creates it on first use, which also covers a worktree made before this change.
The frozen contract `a-request-file-moves-neither-the-tree-digest-nor-the-review-fingerprint` computes the tree digest, the review fingerprint and `git status --porcelain` before and after a request, a claim, a result and a log land in the directory; all three lists of this part must hold for it to pass. `the-request-directory-is-one-the-gate-binds-read-only` reads your constant: do not rename the directory.
Tests: extend `test_is_worktree_scaffold_path` (`tests_settings.rs`) with `.loom-test`, `.loom-test/<id>.request.json` and, as false, `.loom-test/notes.txt` and `sub/.loom-test/<id>.log`; `every_name_the_wire_builds_is_a_request_name` (the five functions of `test_jobs::wire`); a `content_tests.rs` case that `completion_scaffold(".loom-test/<id>.result.json", root)` holds and `.loom-test/notes.txt` does not; `tests_spool.rs`: `removal_takes_the_request_names_and_never_follows_a_link` and `removal_keeps_a_projects_file_in_the_request_directory` (tracked, and untracked).

## Part 2: the command

`commands/test.rs` replaces the stub `run(timeout_secs, command)` and declares `pub(crate) mod request; pub(crate) mod wait; pub(crate) mod report;` (the contracts in `host_verify/test_jobs/` call `request::write_request`) and `#[cfg(test)] mod tests;` plainly (keep the contract writer's `#[cfg(test)] mod contract_tests;`). `commands::test` reads no environment variable: a native unit has no `LOOM_*` identity.

- **Worktree root** (`request::worktree_root(cwd) -> Result<PathBuf>`): canonicalise the cwd; walk up to the first ancestor `A` whose parent's file name is `.worktrees` and where `A/.git` is a regular file (a linked worktree). None: refuse locally, "loom test runs inside a stage worktree (.worktrees/<stage>/)". The working directory sent is the cwd relative to `A` (empty at the root).
- **Request**: `RequestFile { argv: command.to_vec(), dir, timeout_secs }`, checked with `wire::check_request` before writing (a local refusal exits 125 and writes nothing). Words are passed as given; the daemon quotes each into one shell string (`wire::command_line`), so shell syntax needs `loom test -- sh -c '<script>'`.
- **Write** (`request::write_request(root, &file) -> Result<String>`): create `<root>/.loom-test` (mode 0700) if absent through a no-follow create in the worktree (`fs::safe_fs::safe_create_dir_all` on the worktree root); refuse when it exists as a symlink, and when `git ls-files` run in the worktree (`WorktreeGit::discovered(root)`) lists a path under it: "this project tracks .loom-test/, which loom test needs; it cannot run here" (git that cannot answer refuses nothing here, the daemon checks again). Id `relay::new_request_id()`. Write `.<id>.tmp` with `O_CREAT|O_EXCL|O_NOFOLLOW` through `fs::safe_fs`, fsync, `renameat` to `request_name(id)` in the same directory: the daemon never sees half a file. It writes no marker.
- **Resume**: a marker says "a call ended pending and its caller will run the same command again", and nothing else. Several workers of one stage run the same command in one worktree, and a caller can be killed while it waits; neither may hand a later caller a result from before its own edits. So: `run` writes `pending_name(command_digest(&file))` (content: JSON `{id, requested_at}`, written to a temporary name and renamed) only when it is about to print `Pending`, and only when no marker of a later `requested_at` stands there. A call first takes the marker: `renameat` it to `.<new id>.tmp`, so exactly one caller gets it, read it (bounded, no follow), unlink it. It waits on that id when a request file, a `claimed_name` or a `result_name` of the id is present, and passes the marker's `requested_at` on to the answer; otherwise, and when there is no marker, it writes a new request. The marker has no age limit of its own: the drain keeps the names of a live job for as long as it lives and removes the others after 30 minutes, so a command that runs for 50 minutes is found again and never started twice. After a final answer is printed: remove the result and the claim note of that id (keep the log copy; the daemon prunes it). A finished job is never reused.
- **Wait** (`wait::await_answer(root, id, budget) -> Answer`): poll once a second. `result_name(id)` readable (bounded 64 KiB, no follow, regular, one link): parse `TestResult`; when the claim note names a stage and job and the state root is readable through `<root>/.loom/work`, take `test_jobs::load_result(<root>/.loom/work, stage, job)` in its place (a Claude lane can read it and a native unit cannot; validate the stage id with `validation::validate_id` and the job id as 32 hex first). It answers from the settled record. `Queued` or `Running` there means the job has not ended, whatever a file in the request directory says: keep waiting. Never read the child's `test-result.json` directly. No claim note and no result 20 seconds after this call started waiting (measured from the start of each call, so a resumed request that is still unclaimed waits again and does not return at once): `Pending` with "no daemon claimed the request within 20 s; is loom run active?". Budget: 100 seconds per call (below the 120-second default of a Claude Bash call; a native unit's shell has none), then `Pending`.
- **Report** (`report::render(&Answer) -> (String, i32)`). First line, exactly:
  - `Test job: exited <code>` (exit `<code>`);
  - `Test job: timed out after <secs> s` (exit 124);
  - `Test job: refused: <reason>` (exit 125);
  - `Test job: cancelled: <reason>` (exit 125);
  - `Test job: pending (<id>)` then `Run the same command again to keep waiting for this job.` (exit 75).
  `<secs>` is `TestResult.duration_ms` in whole seconds, at least 1. Then, when `requested_at` is `Some`, `Requested at <HH:MM:SS> UTC by an earlier call; a file changed since then is not in this result.`; then `Waited <n> s for a check slot.` when `waited_ms >= 1000`; then `TestResult.output`; then `Full log: <path>` when the state-root log is readable, else `Log: .loom-test/<id>.log` when the copy exists. Exit 0 only for `exited 0`. `run` prints and ends the process with `std::process::exit(code)`.

## Tests (`commands/test/tests.rs`)

- `the_worktree_root_is_found_from_a_subdirectory`, `outside_a_worktree_the_command_is_refused_locally`.
- `a_request_is_written_whole_under_its_final_name` (no temp left, mode 0600, parses as `RequestFile`).
- `a_symlinked_request_directory_is_refused`.
- `the_same_command_resumes_its_pending_job`, `a_finished_job_is_not_reused`.
- `two_callers_of_one_command_get_a_job_each`: a request of the first caller is unanswered and no call has returned pending: the second call writes its own request.
- `one_marker_is_taken_by_one_caller`: two calls after one pending call: one waits on the marked id, the other writes a new request.
- `a_killed_caller_leaves_nothing_to_resume`: a request, a claim and a result of an id without a marker: the same command writes a new request.
- `a_marker_whose_job_left_no_name_is_ignored`, `a_marker_of_a_running_job_is_followed_after_31_minutes`, `a_published_result_of_a_job_still_running_is_not_an_answer`, `a_project_that_tracks_the_directory_is_refused_locally`, `a_resumed_answer_says_when_it_was_requested`, `a_resumed_unclaimed_request_waits_its_grace_again`.
- `render_prints_each_first_line_and_exit_code` (all five), `render_never_exits_zero_for_a_non_zero_command`.
- `an_unclaimed_request_is_pending_after_the_grace` (budget parameter shortened in the test only).

## Compile and test

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib commands::test
cargo test --manifest-path loom/Cargo.toml --lib git::worktree
cargo test --manifest-path loom/Cargo.toml --lib handoff::completion::content
cargo test --manifest-path loom/Cargo.toml --lib git::cleanup
rustfmt --edition 2021 <each .rs file you edited>
```

Run your tests once you are confident; never the whole suite.

## Report

Files changed, lines added and deleted (production and test apart), every assumption, every name you found different from this brief, any sentence of doctrine your change makes false (file and an `rg -F` sentinel), and anything unresolved.
