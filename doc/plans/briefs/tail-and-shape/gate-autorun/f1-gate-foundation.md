Read doc/plans/briefs/tail-and-shape/common.md first.

# gate-autorun / f1-gate-foundation

Lane: codex terra (gpt-6.1-terra), effort high, about 20 minutes. Wave 1: the main agent starts this unit first; f2-timing-refusals queues behind it with `--after codex:f1-gate-foundation`, and f3, f4, f5 and f6 start when it returns. Before this unit starts the main agent has written the module declarations and two empty files described under Files you own. You write no git and nothing under `.loom/`. The frozen contracts reach your items as `submit::recorded::...` and `submit::quiet::...`.

## Problem

Decisions C1 and C2 need three facts the daemon cannot read at the stage base: whether a writing worker of the stage is out (the predicate lives in `commands/verify_timing.rs`, which no module outside `commands` may import, `loom/tests/layering_contracts.rs::only_cli_and_commands_import_commands`), what the daemon last decided for a stage, and the last ended result of each gate selection with the outside-the-tree inputs it ran under. You build those two modules: data, pure decisions and their files. Nobody calls them yet except the frozen contract tests; f2, f3, f4, f5 and f6 wire them.

## Files you own

- loom/src/host_verify/submit_quiet.rs (new; declared by the main agent as module `crate::host_verify::submit::quiet`)
- loom/src/host_verify/submit_quiet_tests.rs (new)
- loom/src/host_verify/submit_recorded.rs (new; module `crate::host_verify::submit::recorded`)
- loom/src/host_verify/submit_recorded_tests.rs (new)

You do not edit loom/src/host_verify/mod.rs (stage gate-results owns it) or submit.rs (f3 owns it). Before you start, the main agent wrote into submit.rs, beside its existing `#[path = "submit_coverage.rs"] mod coverage;`, the lines `#[path = "submit_quiet.rs"] pub(crate) mod quiet;` and `#[path = "submit_recorded.rs"] pub(crate) mod recorded;`, and created both files empty. The frozen contract files are declared in submit.rs too. Module paths in this brief written `submit_quiet` or `submit_recorded` are those two modules, `crate::host_verify::submit::quiet` and `::recorded`; `super` inside them is `crate::host_verify::submit`, so reach the other host_verify modules as `crate::host_verify::{store, store_fs, ...}`.

Read-only and never edited: loom/src/host_verify/submit/recorded_contract_tests.rs and loom/src/host_verify/submit/autorun_contract_tests.rs (frozen by the contract session; their `#[cfg(test)] mod ...;` lines in submit.rs are derived scaffold: keep both lines exactly).

## Read-only context

- `loom/src/commands/verify_timing.rs`: `workers_out` and `lifecycle_records` (near the end of the file). You copy both into submit_quiet.rs unchanged in behaviour; f2 deletes the originals and calls yours.
- `loom/src/subagent_lifecycle/claude_running.rs`: `pub(crate) struct StartedWorker { agent_type, agent_id, parent_session_id, started: DateTime<Utc>, transcript }`, `started_workers(work_dir, stage_id, loom_session_id) -> Vec<StartedWorker>`, `stopped_since(records, stage_id, loom_session_id, worker) -> bool`, `worker_handed_back(worker) -> bool`.
- `loom/src/native_worker/index.rs`: `stage_disposition(work_dir, stage_id) -> NativeDisposition` with `blocker(&self, stage_id) -> Option<String>`; `stage_units(work_dir, stage_id) -> Vec<Result<NativeUnitState, StoreError>>`, each `NativeUnitState` with `manifest.unit_id` and `manifest.invocation_id`. After the sibling agy plan these cover Codex and agy units alike; use them as they stand.
- `loom/src/verify/review/gate.rs::REVIEWER_AGENT_TYPE` (`"loom-code-reviewer"`).
- `loom/src/host_verify/submit.rs`: `submit(work_dir, &SubmitRequest, now) -> Result<Submission>`, `SubmitRequest { stage_id, session_id, request_id, kind, head, tree_digest, cache, criteria }`, `Submission { Queued, Joined, Waiting, Superseded, Refused }`, and `pub(super) fn end(record: &mut JobRecord, detail: &str, now)` (visible to every descendant of host_verify; from the quiet module it is `super::end`).
- `loom/src/host_verify/store.rs`: `VERIFICATION_DIR`, `lock_stage`, `load_current`, `load_pending`, `save_current`, `load_result`, `save_result(work_dir, stage_id, &JobResult)`, `save_job_file(work_dir, stage_id, job_id, name, bytes)`, `load_job_file(work_dir, stage_id, job_id, name)`.
- `loom/src/host_verify/store_fs.rs`: `open_root`, `create_dirs`, `replace_file`, `read_json` (all `pub(super)`, so visible from the descendants of host_verify as `crate::host_verify::store_fs::...`).
- `loom/src/handoff/completion/policy.rs::effective_policy_hash(stage, work_dir) -> Result<String>`: the stage definition, config.toml, the plan source, the freeze record and the amendment count.
- `loom/src/host_verify/mod.rs`: `JobRecord`, `JobResult`, `JobKind`, `JobState`, `new_job_id`.
- `loom/src/host_verify/store.rs`: `load_job_record(work_dir, stage_id, job_id)` (a job's own `record.json`, which `save_current` rewrites with every state change) and `save_criterion_log(work_dir, stage_id, job_id, label, bytes) -> Result<String>` (writes `<label>.log`; labels are `[a-z0-9:_-]+`, which `save_job_file` would refuse for a `contract:<id>` label).
- The gate's inputs outside the worktree that are not in the policy hash: the target branch (`crate::fs::resolve_target_branch_from_config(work_dir, repo_root)`, read by the completion's knowledge, unwired, duplicate and v2 checks, `verify/completion/mod.rs::run_checks_with`; the precedent of reading it from the daemon is `host_verify/kept.rs::change_set`, which takes the repository root from `crate::fs::work_dir::WorkDir::new(work_dir)?.repo_root()`), resolved to a commit with `crate::git::merge::rev_parse(repo_root, rev)`; and the memory journals (`crate::fs::memory::memory_file_path(work_dir, stage_id)`, `<work_dir>/memory/<stage>.md`, which `verify/completion/mod.rs::memory_covers_unwired` reads; a knowledge-distill stage's criteria read every journal, `crate::verify::criteria::memory_journals_grant(stage, work_dir)` is `Some` for it and `crate::fs::memory::list_journals(work_dir)` names them).

## What to build

Visibility: both modules are `pub(crate) mod` of submit.rs; every item below is `pub(crate)` unless marked private. Functions stay under 50 lines; each file under 400 (aim for 300).

### 1. submit_quiet.rs

```rust
pub(crate) const READ_ONLY_AGENT_TYPES: [&str; 4] =
    [REVIEWER_AGENT_TYPE, "loom-logic-prober", "Explore", "loom-advisor"];
pub(crate) const AUTORUN_REQUEST_PREFIX: &str = "autorun-";
const MARKER_FILE: &str = "autorun.json";
const MARKER_MAX_BYTES: usize = 4096;

/// The session's subagents that write the stage's tree, and its native units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TreeWriters {
    pub(crate) out: Vec<(String, String)>,
    pub(crate) native: Option<String>,
    pub(crate) started: bool,
    pub(crate) quiet_key: String,
}
impl TreeWriters { pub(crate) fn writing(&self) -> bool }

pub(crate) fn tree_writers(work_dir: &Path, stage_id: &str, session_id: &str) -> TreeWriters;
pub(crate) fn workers_out(work_dir: &Path, stage_id: &str, session_id: &str,
    done: impl Fn(&StartedWorker) -> bool) -> Vec<(String, String)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AutorunKind { Standard, IntegrationVerify }

/// What the daemon decided for a quiet point; `job_id` is the check it submitted (`None`
/// when the tree was already checked).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AutorunMarker {
    pub(crate) session_id: String,
    pub(crate) quiet_key: String,
    pub(crate) job_id: Option<String>,
}

pub(crate) const QUIET_PERIOD_SECS: i64 = 90;
const QUIET_FILE: &str = "autorun-quiet.json";

/// When the daemon first saw this session's writers quiet under this key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct QuietSeen {
    pub(crate) session_id: String,
    pub(crate) quiet_key: String,
    pub(crate) since: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct AutorunView<'a> {
    pub(crate) kind: AutorunKind,
    pub(crate) session_id: &'a str,
    pub(crate) writing: bool,
    pub(crate) started: bool,
    pub(crate) settled: bool,
    pub(crate) quiet_key: &'a str,
    pub(crate) marker: Option<&'a AutorunMarker>,
    pub(crate) live: Option<&'a JobRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AutorunAction { Wait, CancelOwn, Evaluate }

pub(crate) fn decide_autorun(view: &AutorunView<'_>) -> AutorunAction;
pub(crate) fn requested_only_by_autorun(job: &JobRecord) -> bool;
pub(crate) fn is_own_autorun(job: &JobRecord) -> bool;
pub(crate) fn settled_quiet(work_dir: &Path, stage_id: &str, session_id: &str,
    writers: &TreeWriters, now: DateTime<Utc>) -> Result<bool>;
pub(crate) fn marker_holds(work_dir: &Path, stage_id: &str, marker: &AutorunMarker) -> Result<bool>;
pub(crate) fn live_job(work_dir: &Path, stage_id: &str) -> Result<Option<JobRecord>>;
pub(crate) fn submit_if_idle(work_dir: &Path, request: &SubmitRequest<'_>, now: DateTime<Utc>)
    -> Result<Option<JobRecord>>;
pub(crate) fn cancel_own_autorun(work_dir: &Path, stage_id: &str, reason: &str)
    -> Result<Option<JobRecord>>;
pub(crate) fn load_autorun_marker(work_dir: &Path, stage_id: &str) -> Result<Option<AutorunMarker>>;
pub(crate) fn save_autorun_marker(work_dir: &Path, stage_id: &str, marker: &AutorunMarker) -> Result<()>;
```

Rules, exactly:

1. `workers_out` and a private `lifecycle_records`: copy the two functions from verify_timing.rs, same body, same doc meaning.
2. `tree_writers`: `out` = `workers_out(work_dir, stage_id, session_id, worker_handed_back)` keeping only entries whose agent type is not in `READ_ONLY_AGENT_TYPES` (an empty agent type is a writer). `native` = `stage_disposition(work_dir, stage_id).blocker(stage_id)`. `started` = the session has at least one writer start (`started_workers` filtered the same way) or `stage_units` returns at least one `Ok` unit. `quiet_key` = `crate::utils::sha256_hex` of the text built from, first, each writer start in `started_workers` order as `"claude\t<parent_session_id>\t<agent_id>\t<started as rfc3339>\n"`, then each `Ok` native unit, sorted by (unit id, invocation id), as `"native\t<unit_id>\t<invocation_id>\n"`. `writing()` is `!out.is_empty() || native.is_some()`.
3. `requested_only_by_autorun(job)`: `job.kind == JobKind::Check`, `job.requests` is not empty, and every request id starts with `AUTORUN_REQUEST_PREFIX`, whatever the state (the failed-run charge reads it for an ended job). `is_own_autorun(job)`: `requested_only_by_autorun(job)` and the job is not terminal.
4. `decide_autorun(view)`, in this order:
   - `view.writing`: `CancelOwn` when `view.live` is a job for which `is_own_autorun` holds, else `Wait`.
   - `view.live.is_some()`: `Wait`.
   - `fresh` = no marker, or the marker's `session_id` differs from `view.session_id`, or its `quiet_key` differs from `view.quiet_key`.
   - `Standard`: `Evaluate` when `view.started && view.settled && fresh`, else `Wait`. `IntegrationVerify`: `Evaluate` when `view.settled && fresh`, else `Wait` (a new integration-verify session is fresh before any worker runs: that is C1's "when the stage session starts", one quiet period after it).
5. `live_job`: the current record when it is not terminal, else the waiting record (`store::load_pending`) when it is not terminal, else `None`.
6. `submit_if_idle`: return `Ok(None)` when `live_job` finds a job. Otherwise call `super::submit(work_dir, request, now)` and map `Queued(job)` and `Joined(job)` to `Ok(Some(job))`, `Refused(reason)` to `Ok(None)` with a `tracing::info!` naming the stage and reason, and `Waiting` or `Superseded` to an `anyhow::bail!` that says a job became live between the idle check and the submission. Doc comment, stated as the reason the two steps are not under one lock: the daemon's tick thread submits every Check (session requests reach `submit` through the inbox drain on that same thread), so no Check becomes live between the two steps; a completion, freeze or verdict completion that does is never cancelled, because `submit` refuses a Check behind such a job.
7. `cancel_own_autorun`: under `store::lock_stage`, load the current record; when `is_own_autorun` holds, `super::end(&mut record, reason, Utc::now())`, `store::save_current`, return `Some(record)`; else `None`. It never touches the waiting slot: a check a session queued behind the daemon's job is the session's own.
8. Marker files: `<state root>/verification/<stage>/autorun.json`, and the quiet record `<state root>/verification/<stage>/autorun-quiet.json` (same helpers, same 4 KiB read limit). Validate the stage id with `crate::validation::validate_id`, build the path from `store::VERIFICATION_DIR`, write with `open_root`, `create_dirs` for the stage directory, `replace_file`; read with `read_json(work_dir, &rel, MARKER_MAX_BYTES)` (an absent file is `None`).

9. `settled_quiet` (decision C1's quiet period: the daemon submits only when no writer has been out for `QUIET_PERIOD_SECS` and none started in that time): when `writers.writing()`, return `Ok(false)` and write nothing. Otherwise load the quiet record; when it is absent or its `session_id` or `quiet_key` differs from `session_id` and `writers.quiet_key`, save `QuietSeen { session_id, quiet_key, since: now }` and return `Ok(false)`; else return `Ok(now - since >= chrono::Duration::seconds(QUIET_PERIOD_SECS))`. The record is written only when the key changes, never on every tick. Every writer start changes `quiet_key` (rule 2), so a writer that starts and returns inside the period restarts it; the period is measured from the first tick that saw the stage quiet, so it needs no stop timestamp from any provider. Doc comment: why 90 seconds (a gap between two waves of workers, and the main agent's own edits between them, would otherwise start a full check that compiles beside the next wave and can fail on a half-written tree); revisit when a stage's waves routinely start more than 90 seconds apart.
10. `marker_holds(work_dir, stage_id, marker)`: `Ok(true)` when `marker.job_id` is `None`. Otherwise read the job: the current record when its id is `job_id`, else `store::load_job_record`. A job no longer on disk holds (`Ok(true)`: it was applied and pruned). The marker stops holding (`Ok(false)`) when that job ended `JobState::Interrupted` (a daemon restart during the run, `host_verify/signals.rs::interrupt`), or ended `JobState::Cancelled` while `requested_only_by_autorun` holds for it (cancelled before any session joined it): the quiet point never got its check, so the daemon decides it again. A Cancelled job a session joined holds: the session asked for that run and its cancellation is the session's.

Declare the test module at the end: `#[cfg(test)] #[path = "submit_quiet_tests.rs"] mod tests;`. The path attribute resolves beside this file, in loom/src/host_verify/.

### 2. submit_recorded.rs

```rust
pub(crate) const RECORDED_FROM_FILE: &str = "recorded-from";
pub(crate) const INPUTS_FILE: &str = "gate-inputs";
const INPUTS_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RecordedRun { pub(crate) record: JobRecord, pub(crate) result: JobResult, pub(crate) inputs: String }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RecordedFrom { pub(crate) job_id: String, pub(crate) finished_at: Option<DateTime<Utc>> }

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RecordedAnswer { pub(crate) record: JobRecord, pub(crate) result: JobResult, pub(crate) from: RecordedFrom }

pub(crate) fn recorded_key(kind: JobKind, criteria: Option<&[usize]>) -> Option<String>;
pub(crate) fn gate_inputs(stage: &Stage, work_dir: &Path) -> Result<String>;
pub(crate) fn note_gate_inputs(work_dir: &Path, record: &JobRecord);
pub(crate) fn remember_run(work_dir: &Path, record: &JobRecord) -> Result<()>;
pub(crate) fn load_recorded(work_dir: &Path, stage_id: &str, key: &str) -> Result<Option<RecordedRun>>;
pub(crate) fn last_full_check(work_dir: &Path, stage_id: &str) -> Result<Option<RecordedRun>>;
pub(crate) fn recorded_answer(work_dir: &Path, request: &SubmitRequest<'_>, now: DateTime<Utc>)
    -> Option<RecordedAnswer>;
pub(crate) fn persist_recorded_answer(work_dir: &Path, answer: &RecordedAnswer) -> Result<()>;
pub(crate) fn recorded_line(work_dir: &Path, record: &JobRecord) -> Result<Option<String>>;
```

Rules, exactly:

1. `recorded_key`: `Check` with `None` is `"check-all"`; `Check` with a non-empty selection is `"check-"` plus the first 16 hex characters of `sha256_hex` of the sorted, deduplicated indices joined by `","`; `Complete` (any criteria) is `"complete"`; every other kind, and an empty selection, is `None`. A record is recordable when its key is `Some` and it is neither `contracts` nor `at_base`.
2. `gate_inputs`: `sha256_hex` of the JSON of a private `#[derive(Serialize)] struct GateInputs<'a> { version: u32, policy: &'a str, integrity: Option<String>, impact: Option<String>, target_tip: Option<String>, memory: Option<String> }` with `version = INPUTS_VERSION`, `policy = effective_policy_hash(stage, work_dir)?`, and:
   - `integrity`, `impact`: the `sha256_hex` of the bytes of `<work_dir>/reviews/<stage id>/integrity.json` and `.../impact.json` (`None` when absent; any other read error is an error). Those two files hold the accepted test-integrity events (owner `verify/integrity/mod.rs::ACCEPTED_FILE`) and accepted impact-test failures (owner `verify/impact_tests/accepted.rs::load_accepted`); a verdict that accepts either changes a gate result without changing the tree.
   - `target_tip`: the commit the stage's target branch names. `None` when `WorkDir::new(work_dir)` fails or has no `repo_root()` (a bare state root in a unit test); otherwise `resolve_target_branch_from_config(work_dir, repo_root)?` (a malformed config is an error) and `crate::git::merge::rev_parse(repo_root, &format!("refs/heads/{target}")).ok()` (`None` when the branch does not exist). A sibling stage merging into the target changes the completion's knowledge, unwired, duplicate and v2 checks without changing this worktree.
   - `memory`: `None` when no journal below exists; else the `sha256_hex` of, for each existing journal in order, its file name, a newline and its bytes. The journals are the stage's own (`memory_file_path(work_dir, &stage.id)`) and, when `memory_journals_grant(stage, work_dir)?` is `Some` (a knowledge-distill stage, whose criteria read every journal), every journal `list_journals(work_dir)?` names, sorted by name, each once. A `loom memory note` or `resolve` changes the completion's unwired-files check (`memory_covers_unwired`) and a knowledge-distill stage's criteria without changing the tree.
   Doc comment: each field is an input that changes a gate result without changing the tree, so a change to it must change this digest (decision C2).
3. `note_gate_inputs`: for a recordable record only, compute `gate_inputs` from `load_stage(&record.stage_id, work_dir)` and write it with `store::save_job_file(.., INPUTS_FILE, inputs.as_bytes())`. Any error is logged with `tracing::debug!` and swallowed: a job whose inputs were not noted is never recorded, which only costs a run later.
4. `remember_run(work_dir, record)`, returning `Ok(())` without writing in every case that does not qualify: the record is not recordable; its state is not `Passed` or `Failed`; it has a `RECORDED_FROM_FILE` job file (an answer is never recorded again); its result is absent, has `error` set, or names another job id or head; its `INPUTS_FILE` job file is absent; `gate_inputs` now differs from that file's text. Otherwise, under `store::lock_stage`, read the stored entry for the key and write `RecordedRun { record, result, inputs }` to `<state root>/verification/<stage>/recorded-<key>.json` unless the stored entry has a larger `submission_order`. Write and read through the same `store_fs` helpers as the marker; the read limit is `crate::fs::safe_fs::MAX_LOG_BYTES`.
5. `last_full_check` = `load_recorded(work_dir, stage_id, "check-all")`.
6. `recorded_answer(work_dir, request, now)` returns `None`, logging a lookup error with `tracing::warn!`, unless all of these hold: `request.cache == CachePolicy::Use`; the key of `(request.kind, request.criteria)` is `Some`; a stored run exists for it; its record's `head`, `tree_digest` and `kind` equal the request's, and its selection equals the request's after sorting and deduplication; `gate_inputs` of the stage loaded now equals the run's `inputs`. Then it builds, with `id = new_job_id()`: `JobRecord { id, submission_order: run.record.submission_order, stage_id, session_id: request.session_id, kind: request.kind, head, tree_digest, cache: run.record.cache, criteria: run.record.criteria, contracts: false, at_base: false, state: run.record.state, requests: vec![request.request_id], queued_at: now, started_at: Some(now), finished_at: Some(now), pid: None, detail: None }`, the result `JobResult { job_id: id, ..run.result }` and `RecordedFrom { job_id: run.record.id, finished_at: run.record.finished_at }`. The record keeps the source's `submission_order` on purpose: `RetryBounds::is_replay` (models/stage/retry_bounds.rs) treats an order already applied as a replay, so an answer to a source that was charged charges and clears nothing, and reading a result twice never spends the budget twice. The one source that was applied without recording its order is a daemon check no session joined (f4 leaves it uncharged, decision C1): its first answer is charged as that session's check, and every later answer is a replay. Say so in a comment.
7. `persist_recorded_answer`: `store::save_job_file(.., &answer.record.id, RECORDED_FROM_FILE, json of answer.from)`; then the logs the report prints: the session's report finds each outcome's `log` in the job directory of the record it prints (`wait_report.rs::finished_text` joins it to `job_dir(.., &record.id)`), and the answer's directory is new. For each outcome of a clone of `answer.result` with `log: Some(name)`, read `store::load_job_file(work_dir, stage, &answer.from.job_id, name)`; when it is `Ok(Some(bytes))` and `name` ends in `.log`, write it with `store::save_criterion_log(work_dir, stage, &answer.record.id, <name without .log>, &bytes)` and keep the returned name; in every other case (the source directory was pruned, the read failed) set that outcome's `log` to `None`, so the report prints the summary alone and never names a file that does not exist. Then `store::save_result(work_dir, &answer.record.stage_id, &<that result>)`. It never writes the current slot; the caller does (f3). The copy runs under the stage lock `submit` holds; logs are capped at 4 MiB each (`MAX_LOG_BYTES`), so it is bounded.
8. `recorded_line(work_dir, record)`: `None` without a `RECORDED_FROM_FILE` job file. With one: `"Recorded: nothing ran. Job <source> ran this selection on this tree<ended>; this is its result. <command> runs it again."` where `<ended>` is `" and ended at <rfc3339, whole seconds, Z>"` when `finished_at` is set, and `<command>` is `loom check <stage> --rerun` for a check and `loom stage complete <stage> --no-cache` for a completion.

Declare `#[cfg(test)] #[path = "submit_recorded_tests.rs"] mod tests;` at the end.

## Tests to write

submit_quiet_tests.rs (copy the starts.jsonl and lifecycle row helpers `start_at`, `stop_row` and `stop_at` of loom/src/commands/verify_timing_tests.rs into this file; `crate::native_worker::gate::tests::seed_active_worker` seeds a native unit):

- `read_only_agents_out_are_not_writing`: reviewer, prober, Explore and advisor starts with no stop: `writing()` false, `started` false.
- `an_engineer_out_is_writing_and_named`.
- `a_stop_after_the_latest_start_returns_the_writer`: `writing()` false, `started` true.
- `the_quiet_key_changes_when_a_writer_starts_again`: same agent id, later start: a different key; adding a reviewer start leaves it unchanged.
- `an_active_native_unit_is_writing`.
- `decide_autorun_follows_its_rules`: one assertion per rule of item 4 (table-driven is fine), including `settled: false` giving `Wait` for both kinds where `settled: true` gives `Evaluate`.
- `the_quiet_period_starts_at_the_first_quiet_observation`: a returned engineer; `settled_quiet` at t0 is false and writes the record; at t0 + 89 s false; at t0 + 90 s true; a call while a writer is out is false and leaves the record unchanged.
- `a_new_writer_start_restarts_the_quiet_period`: quiet seen at t0; a second engineer starts and stops at t0 + 60 s; `settled_quiet` at t0 + 100 s is false (new key, new `since`) and at t0 + 150 s true.
- `a_marker_of_an_interrupted_or_unjoined_cancelled_job_no_longer_holds`: a marker whose job (saved with `store::save_current`) is `Interrupted` does not hold; `Cancelled` with requests `[autorun-1]` does not hold; `Cancelled` with `[autorun-1, r1]` holds; `Passed` holds; `job_id: None` holds; a job id with no record holds.
- `cancel_own_autorun_cancels_only_a_daemon_check`: a current check with only `autorun-` requests is cancelled; one also holding `"r1"` is not; a queued completion is not.
- `submit_if_idle_queues_only_on_an_idle_stage` (the submit tests in loom/src/host_verify/tests_submit.rs show the temp state root and request literals).
- `the_marker_round_trips_and_is_none_when_absent`.

submit_recorded_tests.rs (a stage record from `crate::fs::stage_store::save_stage` of `Stage { id, name, ..Default::default() }`, created once per test; a finished job made with `submit`, then `store::save_current` with the state set and `store::save_result`). Until f3 wires `note_gate_inputs` into `submit::new_record`, `submit` writes no `gate-inputs` file and `remember_run` records nothing: every test here that expects a run to be remembered calls `note_gate_inputs(&work_dir, &record)` itself right after `submit` (the call is idempotent once f3 wires it, and the main agent runs these tests before f3 exists). Tests that need a target branch or a memory journal use `crate::host_verify::tests_complete_support::Fixture::new(StageType::Standard, 2)` (a git repository whose config names `main`; `fx.repo` is checked out on it):

- `keys_name_kind_and_selection`.
- `the_recorded_from_file_name_is_a_seam`: `RECORDED_FROM_FILE` equals the literal `recorded-from`. Comment: stage gate-results' `host_verify/history.rs` reads the same job file through its own private constant to tell an answered job from a run, so renaming this file changes the statistics; both stages pin the literal.
- `a_finished_full_check_is_remembered`, and `an_error_result_is_not_remembered`, `a_job_without_noted_inputs_is_not_remembered`, `inputs_that_moved_during_the_run_are_not_remembered` (write integrity.json between `note_gate_inputs` and `remember_run`), `an_older_submission_does_not_replace_a_newer_one`.
- `the_answer_needs_the_same_head_tree_selection_and_inputs`: one case per condition of item 6, each giving `None`, and a `Refresh` request giving `None`.
- `the_answer_is_terminal_and_keeps_the_source_order`: state, `submission_order`, `requests`, result criteria, `from.job_id`.
- `the_recorded_line_names_the_source_and_the_command`: check and completion forms.
- `gate_inputs_change_with_a_memory_note_and_a_target_move` (Fixture): the digest changes after a line is appended to `<work_dir>/memory/<STAGE>.md`, and again after an empty commit on `main` in `fx.repo`; it does not change after a file is written into `fx.worktree` (the tree is keyed separately).
- `gate_inputs_of_a_bare_state_root_have_no_target_tip`: a temp state root with no repository gives `Ok` (the tip is `None`, not an error).
- `the_answer_carries_the_source_logs`: the source result names `acceptance-0.log` and `contract:a.log`, both written with `store::save_criterion_log` under the source job; after `persist_recorded_answer` both load under the answer's job id with the source's bytes and the saved result names them.
- `a_missing_source_log_is_dropped_from_the_answer`: the source result names `acceptance-0.log`, which was never written; the saved answer's outcome has `log: None` and its summary unchanged.

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --edition 2021 --check loom/src/host_verify/submit_quiet.rs loom/src/host_verify/submit_quiet_tests.rs loom/src/host_verify/submit_recorded.rs loom/src/host_verify/submit_recorded_tests.rs
wc -l loom/src/host_verify/submit_quiet.rs loom/src/host_verify/submit_recorded.rs
```

You cannot run the tests; the main agent runs `cargo test --manifest-path loom/Cargo.toml --lib host_verify::submit::quiet` and `... --lib host_verify::submit::recorded` after you return. The frozen contract modules compile against your items: a compile error there names a signature above that you changed. Match the signature; never edit the contract file.

## Traps

- Literal braces inside `format!` are doubled. A rustdoc link to a private item fails `cargo doc`; use code spans.
- `cargo fmt` can push a file past 400 lines: keep a 10% margin.
- `save_stage` is create-only (mistakes/stage-throughput.md, "A Contract Fixture Called the Create-Only save_stage on an Existing Stage"): call it once per fixture.
- `lock_stage` takes an `flock`; a second `lock_stage` of the same stage in the same process blocks. Never call `submit`, which locks, while you hold it.
- The tree digest is relative to HEAD: a clean tree hashes the empty input at every commit, so a key without `head` would return one commit's result for another. Compare both, as `submit_coverage::covers` does.
- No compatibility code: no reader for an older file shape, no default for a missing field.
- A codex navigation lookup answers from the base layer; read submit.rs and store.rs on disk.

## Report

Files written with line counts; each command above and its result; any signature you could not match and why; anything left undone.
