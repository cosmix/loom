# Test Jobs

> loom test host jobs

## loom test: One Test Command as a Host Job

`loom test [--timeout-secs <n>] -- <command>...` (`commands/test.rs`) runs a command in a stage worktree with the confinement, network, build caches and `setup` prefix of a criterion of that stage. It is how a subagent or native worker runs its own tests.

- **Channel.** The command writes `<worktree>/.loom-test/<id>.request.json`; the daemon reads the directory each tick through one no-follow handle (`host_verify/test_jobs/drain.rs`), claims the request under the state root, queues a `JobKind::Test` job and publishes the result and a log copy back. No relay kind is involved. The directory is worktree scaffold: it moves no tree digest or review fingerprint. A project that tracks `.loom-test/` cannot use `loom test`.
- **Admission** (`test_jobs/queue.rs`, `refusals.rs`): the stage is `Executing` or `WaitingForInput`, has a running session or native worker, and is not a knowledge stage. Refused: `inherit` command confinement (the command would run unconfined on the host), and in a `standard` stage a command an adapter reads as the full suite (a budget rule that a wrapper script evades). At most 12 live test jobs per stage.
- **Store.** `verification/<stage>/tests/<job>/`, apart from the gate's slots. `store::job_rel` picks that path only while the directory exists, so writers of a test job never recreate it (`save_record_file`, `save_record_result`). Retention keeps 20 ended jobs and anything younger than 30 minutes. The daemon's own waiting check of a stage holds its test jobs queued.
- **Report and exit codes** (`commands/test/report.rs`): `exited <code>`, `timed out`, `refused`, `cancelled` or `pending`; the slot wait; the failure output as a failed criterion prints it; the log path. Exit is the command's code, 124 on timeout, 125 refused or cancelled, 75 pending, 1 when the command ended without a code, and never 0 unless the command exited 0. One call waits about 100 s; the same command run again resumes a pending job.
- **Takedown** cancels a stage's test jobs ([Cancellation](verification-v2-gates.md#cancellation-and-restart)).
- **Host-side API** (`host_verify::test_jobs`): `submit`, `load_result`, `read_log_tail`, `TestRequest { stage_id, command, dir, timeout_secs, tag, exclusive }`. `dir` is relative to the worktree root. A job's exit code is raw, so a caller that runs a narrowed command judges the output too.

## Known Limits

- A request written just before a handoff and not yet drained survives the takedown and can be queued for the successor session until its 10 minute expiry.
- When the log copy is published and the result write then fails, later ticks record a "name already exists" refusal that reads as a planted file (`test_jobs/publish.rs`).
- A tracked `.gitignore` that re-includes files by negation (`*` then `!*.json`) makes request files show in `git status`; this holds for every loom scaffold exclude pattern.
- The no-follow, 4 KiB `package.json` read of `testrun/recognize.rs` also serves plan lint and the gate, so a symlinked `package.json` loses package-script expansion there.
- The listing cap refusal says 4096 names also when the 65,536-name stop was hit.
- No test covers completion's settle step killing a live test child before the merge (`orchestrator/core/completion_retire_tests.rs`).
- A damaged `tests/<id>` entry makes `live_record` return the read error and block that stage's gate jobs (`host_verify/store.rs`).
- `child_test.rs` and `refusals.rs` hold two copies of the working-directory containment check.
