Read `doc/plans/briefs/native-units-and-admission/common.md` and `dispatch/skeleton-surface.md` (both in that directory) first.

# dispatch / w10-check-streams

Lane: codex terra, effort high; common.md rule 13 binds you, about 15 minutes. Wave 1: starts in one message with w1-decide-lifecycle, w2-decide-checks, w3-attempt-files and w7-session-hold. It needs no other worker's code.

Statements about the tree were read at 39d8f92d8. Read every range again at the stage base before editing, and anchor edits by symbol name or a sentinel phrase (`rg -F`), never by line number.

## Goal

Two things the scheduler needs of the test-job lane an earlier plan built (`loom/src/host_verify/test_jobs.rs`):

1. The two output streams of a finished job, apart and whole. `output.log` holds both under the headings `    stdout:` and `    stderr:`, and its reader returns an end of it. A unit check in map form asserts on stdout and on an empty stderr: over one mixed text, `stdout_contains: ["ok"]` would hold for a command that prints `ok` to stderr only, `stderr_empty: true` would always hold, and a forbidden early line could fall out of the end that is read.
2. A submission under a job id the caller chose. The scheduler stores the id before it submits; when the daemon dies between the two, the same id submits the same job, or finds it.

## Files you own

- `loom/src/host_verify/child_test.rs` (222 lines), `loom/src/host_verify/child_test_tests.rs`
- `loom/src/host_verify/test_jobs.rs` (334 lines: one module line, one re-export, one function, one field's type)
- `loom/src/host_verify/test_jobs/streams.rs` (new)
- `loom/src/host_verify/test_jobs/queue.rs`, `loom/src/host_verify/test_jobs/queue_tests.rs`
- `loom/src/host_verify/test_jobs/drain/request.rs` (one literal)

## The change

### test_jobs/streams.rs and child_test.rs

```rust
/// What a job's command printed, each stream whole.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TestStreams {
    pub stdout: String,
    pub stderr: String,
}

/// Saves both streams beside the job's log. Saves nothing when the output was
/// not read to its end or a stream passes `MAX_LOG_BYTES`.
pub(crate) fn save_streams(work_dir: &Path, stage_id: &str, job_id: &str, ran: &CriterionResult) -> Result<()>;
/// The streams of a finished job; None when none were saved.
pub fn load_streams(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<TestStreams>>;
```

- The files are `stdout.log` and `stderr.log` in the job's directory, written with `save_job_file` and read with `load_job_file`, both files always (an empty stream is an empty file). `load_streams` is None unless both exist. Bytes that are no UTF-8 are read lossily.
- `child_test.rs::execute` calls `save_streams` right after `run_command` returned, before the log and the result are saved, and only for a job of a host-side caller (`record.requests.is_empty()`): a worker's own `loom test` needs no second copy of its output. An error is the job's error, as an error saving the log is.
- `test_jobs.rs`: `mod streams;` in name order and `pub use streams::{load_streams, TestStreams};`. The retention pass removes a job's directory whole, so it needs no change; confirm that in `store_fs::remove_job_dir` and report it.

### queue.rs: a chosen job id

- `Claim.request_id` becomes `Option<&'a str>`: None for a host-side caller. `queued_record` puts it into `requests` when it is Some, so a host caller's job keeps an empty `requests`: that is what makes `run_command` expand the variables of a criterion's text, and what makes the retention pass wait for no publication. The two literals (`drain/request.rs`, `queue_tests.rs::a_claimed_job_id_is_queued_once`) wrap their value in `Some`.
- In `test_jobs.rs`, below `submit`:

```rust
/// Queue the command of a host-side caller under `job_id`, which the caller
/// made with `new_job_id` and stored first. A job that has that id already is
/// answered `Queued` and left as it is.
pub fn submit_as(work_dir: &Path, request: &TestRequest, job_id: &str) -> Result<TestSubmission>;
```

  Its body validates the id with `store::validate_job_id` and calls `queue_test_job` with the claim `{ request_id: None, job_id }`. `submit` stays as it is.

## Tests to write

`child_test_tests.rs` (its `inherit_fixture`, `request` and `run_request` helpers):

- `the_streams_of_a_host_job_are_kept_apart`: a command that prints `ok` to stderr only: `load_streams` gives an empty stdout and a stderr that holds `ok`. Rejects a reader that mixes the two.
- `an_early_line_is_kept`: a command that prints `forbidden` and then 200,000 further lines: the stored stdout still starts with `forbidden`. Rejects an end of the output.
- `a_workers_own_job_keeps_no_streams`: a record whose `requests` is not empty: None.

`queue_tests.rs`:

- `a_chosen_job_id_is_queued_once_for_a_host_caller`: `submit_as` twice with one id: `Queued` with that id both times, one job in the store, `requests` empty.
- `a_chosen_id_is_validated`: `../x` is an error and nothing is written.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib host_verify::child_test
cargo test --manifest-path loom/Cargo.toml --lib host_verify::test_jobs
rustfmt --edition 2021 --check loom/src/host_verify/child_test.rs loom/src/host_verify/child_test_tests.rs loom/src/host_verify/test_jobs.rs loom/src/host_verify/test_jobs/streams.rs loom/src/host_verify/test_jobs/queue.rs loom/src/host_verify/test_jobs/queue_tests.rs loom/src/host_verify/test_jobs/drain/request.rs
wc -l loom/src/host_verify/child_test.rs loom/src/host_verify/test_jobs.rs
```

## Traps

- `loom/src/host_verify/test_jobs/contract_tests.rs` is a frozen contract file: do not edit it. If it holds a literal of `Claim`, stop and report.
- `TestResult` and `TestRequest` keep their fields: both refuse unknown fields, and other readers parse them.

## Report

Files changed with line counts; the commands and their results; lines added and deleted outside tests.
