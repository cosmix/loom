# t4-cli-dir: `loom test` and the request directory as worktree scaffold

Read `doc/plans/briefs/verification-core/common.md` in full first (D2.2 is yours). Every statement here about the tree was read at commit 3d7d3271f; read each named range again at the stage base (`loom map --outline <file>`, then the range) before editing, and anchor by symbol. A name this brief says the skeleton stage pins and that you do not find: stop and report the name you found.

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you.

## Files you own

- `loom/src/commands/test.rs`
- `loom/src/commands/test/request.rs`
- `loom/src/commands/test/wait.rs`
- `loom/src/commands/test/report.rs`
- `loom/src/commands/test/tests.rs`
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

## Part 1: the request directory is scaffold

- `git/worktree/settings.rs`: `pub const TEST_REQUEST_DIR: &str = ".loom-test";` (re-export it from `git::worktree` beside `is_worktree_scaffold_path` in `git/worktree/mod.rs` only if that file needs no other edit; else reach it as `git::worktree::settings::TEST_REQUEST_DIR` and report). `is_worktree_scaffold_path` is true for `.loom-test` and every path under `.loom-test/`; `.loom-test/` joins `WORKTREE_EXCLUDE_PATTERNS`, so `add_worktree_exclude_patterns` writes it to the common `info/exclude` (git then ignores it: no commit, no `git status` entry, no tree digest change).
- `handoff/completion/content.rs` `completion_scaffold`: true for a path under `.loom-test/` (completion lists untracked files without `info/exclude`, `generated.rs`; the tree digest filters with the same function, `host_verify/digest.rs`). The review fingerprint drops scaffold through `is_worktree_scaffold_path` (`git/changes.rs`).
- `git/cleanup/worktree.rs` `remove_worktree_scaffold_known`: when `.loom-test` is a real directory (not a symlink) and git tracks nothing under it, remove it with `fs::safe_fs::write::tree::safe_remove_tree_in_workdir` on a handle of the worktree (no link followed). `git/cleanup/worktree_failure.rs` `SCAFFOLD_DIRS` gains `.loom-test`.
- Nothing creates the directory at scaffold time: `loom test` creates it on first use, which also covers a worktree made before this change.
The frozen contract `a-request-file-moves-neither-the-tree-digest-nor-the-review-fingerprint` computes the tree digest, the review fingerprint and `git status --porcelain` before and after a request, a claim, a result and a log land in the directory; all three lists of this part must hold for it to pass. `the-request-directory-is-one-the-gate-binds-read-only` reads your constant: do not rename the directory.
Tests: extend `test_is_worktree_scaffold_path` (`tests_settings.rs`) with `.loom-test` and `.loom-test/<id>.request.json`; a `content_tests.rs` case that `completion_scaffold(".loom-test/x.result.json", root)` holds; `tests_spool.rs`: `removal_takes_the_request_directory_and_never_follows_its_link`.

## Part 2: the command

`commands/test.rs` replaces the stub `run(timeout_secs, command)` and declares `mod request; mod wait; mod report;` and `#[cfg(test)] mod tests;` plainly (keep the contract writer's `#[cfg(test)] mod contract_tests;`). `commands::test` reads no environment variable: a native unit has no `LOOM_*` identity.

- **Worktree root** (`request::worktree_root(cwd) -> Result<PathBuf>`): canonicalise the cwd; walk up to the first ancestor `A` whose parent's file name is `.worktrees` and where `A/.git` is a regular file (a linked worktree). None: refuse locally, "loom test runs inside a stage worktree (.worktrees/<stage>/)". The working directory sent is the cwd relative to `A` (empty at the root).
- **Request**: `RequestFile { argv: command.to_vec(), dir, timeout_secs }`, checked with `wire::check_request` before writing (a local refusal exits 125 and writes nothing). Words are passed as given; the daemon quotes each into one shell string (`wire::command_line`), so shell syntax needs `loom test -- sh -c '<script>'`.
- **Write** (`request::write_request(root, &file) -> Result<String>`): create `<root>/.loom-test` (mode 0700) if absent through a no-follow create in the worktree (`fs::safe_fs::safe_create_dir_all` on the worktree root); refuse when it exists as a symlink. Id `relay::new_request_id()`. Write `.<id>.tmp` with `O_CREAT|O_EXCL|O_NOFOLLOW` through `fs::safe_fs`, fsync, `renameat` to `request_name(id)` in the same directory: the daemon never sees half a file. Then write `pending_name(command_digest(&file))` the same way (content: the id).
- **Resume**: before writing, read `pending_name(digest)` (bounded, no follow). It names an id with a request file, a `claimed_name` or a `result_name` present: wait on that id instead of writing a new request. Absent or naming an id with none of the three: write a new request. After a final answer is printed: remove the pending marker, the result and the claim note (keep the log copy; the daemon prunes it). A finished job is never reused: its marker is gone once its answer was read.
- **Wait** (`wait::await_answer(root, id, budget) -> Answer`): poll once a second. `result_name(id)` readable (bounded 64 KiB, no follow, regular, one link): parse `TestResult`; when the claim note names a stage and job and `<root>/.loom/work/verification/<stage>/tests/<job>/test-result.json` is readable, prefer that copy (the authoritative one, which a Claude lane can read and a native unit cannot; validate the stage id with `validation::validate_id` and the job id as 32 hex before building the path). No claim note and no result 20 seconds after writing: `Pending` with "no daemon claimed the request within 20 s; is loom run active?". Budget: 100 seconds per call (below the 120-second default of a Claude Bash call; a native unit's shell has none), then `Pending`.
- **Report** (`report::render(&Answer) -> (String, i32)`). First line, exactly:
  - `Test job: exited <code>` (exit `<code>`);
  - `Test job: timed out after <secs> s` (exit 124);
  - `Test job: refused: <reason>` (exit 125);
  - `Test job: cancelled: <reason>` (exit 125);
  - `Test job: pending (<id>)` then `Run the same command again to keep waiting for this job.` (exit 75).
  Then `Waited <n> s for a check slot.` when `waited_ms >= 1000`; then `TestResult.output`; then `Full log: <path>` when the state-root log is readable, else `Log: .loom-test/<id>.log` when the copy exists. Exit 0 only for `exited 0`. `run` prints and ends the process with `std::process::exit(code)`.

## Tests (`commands/test/tests.rs`)

- `the_worktree_root_is_found_from_a_subdirectory`, `outside_a_worktree_the_command_is_refused_locally`.
- `a_request_is_written_whole_under_its_final_name` (no temp left, mode 0600, parses as `RequestFile`).
- `a_symlinked_request_directory_is_refused`.
- `the_same_command_resumes_its_pending_job`, `a_finished_job_is_not_reused`.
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
