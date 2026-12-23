Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `dispatch/skeleton-surface.md` (all in that directory) first.

# dispatch / w3-attempt-files

Lane: codex sol, effort high; common.md rule 13 binds you, about 30 minutes. Wave 1: starts in one message with w1-decide-lifecycle, w2-decide-checks, w7-session-hold and w10-check-streams.

Statements about the tree were read at 62beb743c. Names that plan 3 of the program builds (`crate::models::stage::units::{UnitSpec, UnitFacts, RiskClass, Lane}`, `Stage.unit_record.units` (the stage record carries its units in a flattened `UnitRecord`)) are merged: they live in `loom/src/models/stage/units.rs`, and `Stage` has no `units` field of its own (write `stage.unit_record.units`). Read every range again at the stage base before editing, and anchor edits by symbol name or a sentinel phrase (`rg -F`), never by line number.

## Goal

Items DP6 and DP7, and the files the scheduler keeps beside the queue: the attempt brief with its byte bounds, the evidence of each finished attempt, the record of a running check (its job ids survive a daemon restart there), the briefs of fix and review entries, the stray paths, and the report tails. Also the fake of the tick's ports, which workers w4, w5 and w8 test against. The contract file `tick_contract_tests.rs` has its own; do not read or change it.

## Files you own

- `loom/src/units/attempt.rs`, `loom/src/units/attempt_tests.rs`
- `loom/src/units/attempt/brief.rs` (new: `mod brief;` in `attempt.rs` with `pub use brief::{start_brief, write_attempt_brief, write_fix_brief, write_review_brief};`; the four brief writers and their helpers live there, so neither file passes 400 lines)
- `loom/src/orchestrator/core/unit_dispatch/fake_ports.rs` (test-only; declared `#[cfg(test)] mod fake_ports;` by the skeleton)

## Read first (read-only)

- `skeleton-surface.md` sections 1 (`ports.rs`: the trait you fake) and 3 (this file's types and signatures; `stray_path` and `load_stray` are real already).
- `loom/src/units/queue.rs`: `stage_dir(work_dir, stage_id)` (validates the stage id), `is_unit_id`, `QueueEntry`, `UnitKind`, `AttemptRecord`, `AttemptEnd`, `Worker`.
- `loom/src/fs/safe_fs.rs`: `safe_create_dir_all(work_dir, rel, mode)`, `safe_locked_write(work_dir, rel, bytes)`, `open_read_no_follow(path)`; `loom/src/fs/safe_read.rs`: `read_bounded(root, relative, max)` (every component opened without following a symlink) and `is_not_found`.
- `loom/src/native_worker/store.rs`: `invocation_dir`, `read_report(dir, max)`; `native_worker::model::{MAX_BRIEF_BYTES, MAX_RECORD_BYTES}` (262,144 and 4,194,304).
- `loom/src/agent_state/progress.rs`: `AgentProgress::default()`, `observe(&Value)`, `handback_report()` (the text of a worker's terminal handback). `agent_state::transcript_tail::read_tail_entries` is `pub(super)`: do not change its visibility; read the tail yourself.
- The trait and types the fake implements: `units::bind::{BindReport, Binding, UnboundStart}`, `units::throttle::{ClaudeRead, ThrottleSignal}`, `units::place::{PlaceView, Placement, ProviderView}`, `units::admission::{AdmissionState, ProviderAdmission, Ceilings, TickFacts}`, `units::waits::WaitReason`, plan 2's `host_verify::test_jobs::{TestRequest, TestResult}`, `ports::SubmitAnswer` (read them at the stage base), `ports::NativeStart`, `native_worker::admission::AdmissionOutcome`, `quota::QuotaSnapshot` (derives `Default`).

## The change

### attempt.rs

Every path lies under `<work_dir>/units/<stage-id>/` (from `queue::stage_dir`, made relative to `work_dir` for the safe helpers). A unit or review id is checked with `queue::is_unit_id` before it enters a path, and refused with an error naming it otherwise. Directories are created with mode `0o700`. Writes go through `safe_locked_write`; reads through `read_bounded(work_dir, rel, max)`, where an absent file is `Ok(None)`. JSON records are bounded by `MAX_RECORD_BYTES` of this module. Layout:

| File | Path under the stage's queue directory |
| --- | --- |
| check run | `checks/<unit>-<attempt>.json` |
| evidence | `evidence/<unit>-<attempt>.json` |
| attempt brief | `attempts/<unit>-<attempt>.md` |
| fix brief | `attempts/<unit>-fix.md` |
| review brief | `attempts/<review-id>-review.md` |
| stray paths | `stray.json` |

Returned absolute paths join `work_dir.canonicalize()?`: a native start refuses a relative shown path, and a Claude worker reads the path its prompt head names.

- `tail(text, max)`: the last `max` bytes, moved forward to a char boundary; the whole text when shorter.
- `check_run_path`, `load_check_run`, `save_check_run`, `save_evidence` (returns the path relative to `work_dir`, which `AttemptRecord.evidence` keeps), `load_evidence`, `save_stray` (a JSON array of strings at `stray_path`).
- `write_fix_brief(work_dir, stage_id, unit_id, bytes)`: writes the bytes as they are; returns the absolute path.
- `write_review_brief(work_dir, stage_id, brief)`: Markdown, in this order: a heading `# Review <review_id> of stage <stage_id>`; for a scoped review the line `Review the files of unit <unit_id>:` and one list line per scope path; for the unscoped review `Review the stage's whole change.`; when `description` is Some, `The stage's purpose:` and its text; when `acceptance` is not empty, `Acceptance:` and one list line per command; when `open_findings` is not empty, `Open findings (list each id under resolved or unresolved in your loom-review block):` and one list line each; when `family` is Some, its text as given (`native_worker::index::family_record` writes it: how many children ran, what each was asked, the unit's changed files, and whether the provider reported them incompletely); when `stray` is not empty, `Changed paths no unit of the stage owns (review and report each):` and one list line per path. Returns the absolute path.
- `write_attempt_brief(work_dir, worktree, stage_id, entry)` (DP7), for `entry.attempt` of 2 or more:
  1. The base is the file `entry.plan_brief` names. A relative path is a plan unit's brief: `read_bounded(worktree, .., MAX_BRIEF_BYTES)`. An absolute path is a file this module wrote (a fix entry's brief, and the brief of a lead entry a fix entry became): strip the canonical `work_dir` prefix and read it with `read_bounded(work_dir, .., MAX_BRIEF_BYTES)`; an absolute path outside the work directory is an error naming it. `read_bounded` refuses an absolute path. Not UTF-8 is an error. The tick never calls this for a review entry.
  2. A preface: a blank line, `# Earlier attempts of unit <id>`, a blank line, `The tree holds what these attempts wrote. Continue from it: nothing was reset.`
  3. One section per record of `entry.attempts`, oldest first: `## Attempt <n> on <lane>: <how>`, where how is `passed`, `own failure`, `ended by a throttle` or `lost`, followed by `: <summary>` from its evidence when one was kept. Then `Report:` and `Failing output:`, each followed by its excerpt from the evidence in a fenced block of language `text` whose backtick fence is one longer than the longest backtick run in the excerpt (at least three), or the word `none`. A record whose evidence file is missing gets `none` for both.
  4. Bounds: each excerpt is first cut to its last `MAX_EXCERPT_BYTES` with `tail`. While the whole text is above `MAX_BRIEF_BYTES`, the oldest remaining excerpt is replaced by `(cut to keep the brief under 256 KiB)`. If it is still above, the base is cut at a char boundary to fit and ends with the line `(brief cut at 256 KiB)`. The result is never above `MAX_BRIEF_BYTES`.
  5. Written to `attempts/<unit>-<attempt>.md`, replacing a file of that name; returns the absolute path.
- `start_brief(work_dir, worktree, entry)`: the bytes and shown path of a native start. When `entry.brief` is relative (attempt one of a plan unit): `read_bounded(worktree, brief, MAX_BRIEF_BYTES)` and `worktree.canonicalize()?.join(brief)`. Otherwise it is an absolute path this module wrote: strip the canonical `work_dir` prefix (a path outside it is an error naming it) and read it with `read_bounded(work_dir, rel, MAX_BRIEF_BYTES)`.
- `native_report_tail(work_dir, stage_id, invocation_id)`: `store::read_report(&store::invocation_dir(..), native MAX_RECORD_BYTES as usize)`, then `tail(.., MAX_EXCERPT_BYTES)`; None on absence or error.
- `claude_report_tail(transcript)`: the caller has proven the path. Open it with `open_read_no_follow`; read at most its last 512 KiB (seek to `len - 512 KiB` when larger, then drop everything up to the first newline); parse each line as JSON, skipping lines that do not parse; feed each to `AgentProgress::observe`; `handback_report()` then `tail(.., MAX_EXCERPT_BYTES)`. None on any error.

### fake_ports.rs

A `pub(super) struct FakePorts` implementing `super::ports::UnitPorts`, with `Default`, whose fields tests set and read (`RefCell` where the trait takes `&self` and the fake records a call). Every field is `pub(super)`:

| Field | Type | Used by |
| --- | --- | --- |
| `held` | `RefCell<HashSet<String>>` | `held_units` |
| `units` | `RefCell<Option<Vec<UnitSpec>>>` | `effective_units` answers it when set, else the units of the stage record |
| `bind` | `RefCell<BindReport>` | `bind_starts` returns it and leaves `Default` in its place |
| `given_back` | `RefCell<Vec<String>>` | `give_back` records the id, returns true |
| `claimed` | `RefCell<HashMap<String, DateTime<Utc>>>` by unit id | `claimed_at` |
| `workers` | `RefCell<HashMap<String, ClaudeWorker>>` by agent id | `claude_worker` |
| `rows` | `RefCell<HashMap<String, Vec<ThrottleSignal>>>` by agent id | `claude_rows` returns them once, with `offset + 1` |
| `native` | `RefCell<HashMap<String, (NativeUnitState, Option<CancelRequest>)>>` by invocation id | `native_unit` |
| `reports` | `RefCell<HashMap<String, String>>` by unit id | `report_tail` |
| `submitted` | `RefCell<Vec<(String, TestRequest)>>` | `submit_test` records the job id and the request, then answers the next of `answers`, else `SubmitAnswer::Queued`; a test reads the id it stores a result under from here |
| `streams` | `RefCell<HashMap<String, (String, String)>>` by job id | `test_streams` |
| `started` | `RefCell<HashMap<String, (String, DateTime<Utc>)>>` by unit id | `native_since` answers the invocation id when its time is at or after `since` |
| `answers` | `RefCell<VecDeque<SubmitAnswer>>` | `submit_test` |
| `results` | `RefCell<HashMap<String, TestResult>>` by job id | `load_test` |
| `logs` | `RefCell<HashMap<String, String>>` by job id | `test_log_tail` (the tail of the text) |
| `due`, `changed` | `RefCell<Vec<String>>` | `due_files`, `changed_paths` |
| `families` | `RefCell<HashMap<String, String>>` by unit id | `family_record`, by the entry's id |
| `admitted` | `RefCell<Vec<NativeStart>>` | `admit_unit` records, then answers `Err(refusal)` when `refusal` is set, else `Admitted` with `inv-<unit>-<n>` |
| `refusal` | `RefCell<Option<String>>` | `admit_unit` |
| `writer_out` | `Cell<bool>`, default false | `contract_writer_out` |
| `lanes` | `Cell<(bool, bool)>`, default `(true, true)` | `lanes_available` |
| `forced` | `RefCell<HashMap<String, Placement>>` by entry id | `place` answers it when set |
| `ticks` | `RefCell<Vec<TickFacts>>` | `apply_tick` records the facts and returns the state unchanged |
| `calls` | `RefCell<Vec<&'static str>>` | `apply_tick`, `place`, `submit_test` and `admit_unit` each push their name, so a test can read their order |

The fake's admission rule, marked in a doc comment as a fake of stage admission's rule that is enough for the tick's tests:

- `provider_view`: `ProviderView { lane_available, count, ceiling: state.ceiling, limit: state.limit, under_pressure: false, used_percent: None }`.
- `place`: `forced` first. Else `p = entry.lane.provider()` and `v = view.of(p)`: not `lane_available` gives `Wait(None)`; `v.ceiling` of `Some(c)` with `v.count >= c` gives `Wait(Some(WaitReason::Ceiling))`; `v.limit` of `Some(l)` with `count >= l` gives `Wait(Some(WaitReason::WorkingLimit))`; else `Admit { lane: entry.lane, shift: None }`. It calls no stub of stage admission (`has_room`, `blocked_by` and `from_entry` are stubs in this worktree).
- `fresh_admission(ceilings)` and `apply_ceilings`: each provider's `ceiling` is `ceilings.of(p)` with `Some(0)` read as None; the other fields kept (fresh: None).
- `quota`: `QuotaSnapshot::default()`.

Two helpers for tests: `pub(super) fn ended_result(state, exit_code: Option<i32>, started: DateTime<Utc>, finished: DateTime<Utc>) -> TestResult` (plan 2's `TestResult`; take its state type and fields from the stage base) and `pub(super) fn native_state(unit_id: &str, invocation_id: &str) -> NativeUnitState` (a `Running` state built with `crate::native_worker::index::fold(manifest, &events)`, which is public, from a manifest and an `Admitted` and a start event; the tests assign `phase`, `outcome`, `ownership` and `throttle` afterwards. Never write a `NativeUnitState { .. }` literal and never name `after`: stage `native-lane` deletes that field beside this stage).

## Tests to write (attempt_tests.rs)

- `the_attempt_brief_holds_the_brief_then_each_attempt`: a plan brief in a temp worktree and two records with evidence: base text first, the preface, two sections in order with lane, end, report and output.
- `the_attempt_brief_never_passes_256_kib`: a 250 KiB base and three attempts with 16 KiB excerpts: the file is at most `MAX_BRIEF_BYTES`, the base is whole, and the oldest excerpts are the ones cut. A 260 KiB base cannot be read (`read_bounded` refuses it): an error. Rejects a writer that passes the native lane's brief limit.
- `an_excerpt_is_its_last_16_kib`, with a multi-byte character at the cut.
- `a_fence_is_longer_than_any_backtick_run_in_the_excerpt`.
- `a_fix_entrys_brief_starts_from_its_fix_brief`: `plan_brief` is the absolute path `write_fix_brief` returned; the same with `kind: Lead` (a fix entry that failed at the top rung). Rejects a base chosen by the entry's kind, which reads an absolute path beneath the worktree and errs. An absolute `plan_brief` outside the work directory is an error.
- `check_runs_and_evidence_survive_a_reload`: save then load gives equal values.
- `an_unsafe_unit_id_or_a_symlink_is_refused`: unit id `../x`; `attempts` replaced by a symlink to another temp dir: the write fails and nothing is written there.
- `the_review_brief_names_scope_family_and_stray_paths`, and `the_review_brief_carries_purpose_acceptance_and_open_findings`.
- `the_start_brief_of_attempt_one_is_the_plan_brief` and `the_start_brief_of_a_later_attempt_is_its_attempt_brief`; a `brief` outside the work dir is an error.
- `the_claude_report_is_the_terminal_handback`: a transcript with a `SubagentHandback` row (copy one from the tests of `agent_state/handback.rs`) gives its message.
- `stray_paths_round_trip`: `save_stray` then `load_stray`.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib units::attempt
cargo build --manifest-path loom/Cargo.toml --lib --tests
rustfmt --edition 2021 --check loom/src/units/attempt.rs loom/src/units/attempt/brief.rs loom/src/units/attempt_tests.rs loom/src/orchestrator/core/unit_dispatch/fake_ports.rs
wc -l loom/src/units/attempt.rs loom/src/units/attempt/brief.rs
```

The build compiles the fake against the pinned trait.

## Traps

- `crate::units` imports no `crate::commands` and no `crate::orchestrator`.
- Never follow a symlink under the work directory; never read a brief outside the stage worktree or the work directory.
- The excerpts are the only thing cut before the base; the base is cut only when it alone is too large.

## Report

Files changed with line counts; the commands and their results; plan 2's `TestResult` fields as you found them; lines added and deleted outside tests.
