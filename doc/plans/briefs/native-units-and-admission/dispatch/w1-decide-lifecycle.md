Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `dispatch/skeleton-surface.md` (all in that directory) first.

# dispatch / w1-decide-lifecycle

Lane: codex terra, effort high; common.md rule 13 binds you, about 28 minutes. Wave 1: starts in one message with w2-decide-checks and w3-attempt-files.

Statements about the tree were read at 62beb743c. Names that plan 3 of the program builds (`crate::models::stage::units::{UnitSpec, UnitFacts, RiskClass, Lane}`, `Stage.unit_record.units` (the stage record carries its units in a flattened `UnitRecord`)) do not exist at 62beb743c: read them at the stage base. Read every range again at the stage base before editing, and anchor edits by symbol name or a sentinel phrase (`rg -F`), never by line number.

## Goal

Items DP1, DP3, DP5 and DP9 of `common.md` as pure functions: the queue entries a stage's units become, which entries are ready, how a worker's end is sorted, and where an own failure leads. They read values and return values or change a `QueueEntry` in memory. No file, no clock, no other stage's function: the tick (workers w4 and w5) calls them.

## Files you own

- `loom/src/units/decide/fill.rs`, `loom/src/units/decide/fill_tests.rs`
- `loom/src/units/decide/ready.rs`, `loom/src/units/decide/ready_tests.rs`
- `loom/src/units/decide/ends.rs`, `loom/src/units/decide/ends_tests.rs`

The skeleton created the three production files with the signatures of `skeleton-surface.md` section 2 and stub bodies; the stage's main agent added each test module line and the empty test files. Replace the stubs; keep every signature as pinned.

## Read first (read-only)

- `loom/src/units/queue.rs` (skeleton): `QueueEntry`, `UnitKind`, `UnitState`, `Verdict`, `AttemptEnd`, `AttemptRecord`, `Worker` (three variants: `Claude`, `Native`, `Unbound`), `UnitQueue`, `is_writer`, `is_pending`.
- `loom/src/units/lane.rs` (skeleton, real): `spec(lane)` (its `starts` is `Starts::Agent { agent_type, model }` or `Starts::Model { id }`), `rung_up`, `effort(lane, mechanical)`, `ladder(provider)`.
- Plan 3's `loom/src/models/stage/units.rs` at the stage base: `UnitSpec { id, owns, creates, changes, brief, after, lane, facts: UnitFacts { settled, mechanical, risk }, check, why }`, `RiskClass::OpenDesign`, `Lane`. Note the type of `brief` and of the path lists (String or PathBuf); convert a path with `to_string_lossy().into_owned()`.
- `loom/src/units/bind.rs` (skeleton): `ClaudeEnd { Returned, Failed(String), Cancelled(String), Lost }`.
- `loom/src/native_worker/model.rs`: `NativeUnitState` (`phase`, `outcome`, `outcome_reason`, `ownership`, and the skeleton's `throttle: Option<(DateTime<Utc>, bool)>`), `Phase::Terminal`, `Outcome` (with `label()`), `Ownership::Held`, `CancelRequest { reason, requested_at, by }`. The daemon's stop writes a cancel request with `by: "daemon"` and `reason: "daemon stopped"` (`native_worker/runner.rs::cancel_all`); a supervisor lost settles the record with `Outcome::Unknown` (`runner_recover.rs::lost_terminal`, `supervisor/mod.rs`).
- `agents/loom-lead-engineer.md` and `agents/loom-senior-software-engineer.md` frontmatter: model `opus`, effort `medium`.

## The change

Every function stays under 50 lines and every file under 400. Doc comments name the item of `common.md` each function builds.

### fill.rs (DP1)

- `set_lane(entry, lane)`: `entry.lane = lane`; from `lane::spec(lane).starts`: `Agent { agent_type, model }` sets `agent_type = Some(agent_type)`, `model = Some(model)`; `Model { id }` sets `agent_type = None`, `model = Some(id)`; `effort = Some(lane::effort(lane, entry.mechanical))`. It is for implement and fix entries only; callers never pass a lead or review entry.
- `entry_for(unit)`: `id` from the unit; `brief` and `plan_brief` both the unit's brief; `after` the unit's; `owns`: the unit's `owns`, as given (plan 3's `creates` and `changes` are symbol names, never paths: they enter no `owns`, no stray-path match and no review scope; say so in the doc comment); `check` the unit's; `scope: None`; `mechanical: facts.mechanical`; `open_design: facts.risk == RiskClass::OpenDesign`; `attempt: 1`; `same_rung_requeues: 0`; `state: Waiting`; `held: false`; every optional field `None`; `attempts` empty.
  - Open design: `kind: Lead`, `lane: Lane::Opus`, `agent_type: Some(LEAD_AGENT)`, `model: Some("opus")`, `effort: Some(lane::spec(Lane::Opus).effort)` (medium).
  - Otherwise `kind: Implement` and `set_lane` with the unit's lane, except that `Lane::CodexLuna` on a unit whose `mechanical` is false becomes `Lane::CodexTerra` (SK2: luna only for a mechanical unit). `Lane::CodexAstra` named by the plan stays: the plan naming it is the explicit request D4.6 allows.
- `fill_entries(units)`: `units.iter().map(entry_for).collect()`. Plan 3's verify refuses a lane whose provider the stage does not license, so no licence check runs here.

### ready.rs

- `apply_held`: for each entry of kind `Implement` or `Lead`, `held = held_ids.contains(&entry.id)`. Fix and review entries are never held.
- `ready_waiting`: indices, in queue order, of entries with `state == Waiting`, `!held`, and every id of `after` naming an entry of the queue whose `verdict == Some(Verdict::Passed)`. An `after` id that names no entry keeps the entry waiting (plan 3's verify refuses it; nothing here guesses).
- `exhausted_writer`: any writer entry with `verdict == Some(Exhausted)` or `Some(Undecided)` (both wait for the session's decision; an undecided entry is also pending and holds the gate, an exhausted one is not).
- `is_drained`: every writer entry has `verdict == Some(Passed)`, and no review entry is in `Waiting`, `Admitted` or `Started`.
- `note_drained`: drained and `drained_at` None: set `Some(now)`; not drained: `None`; else unchanged.

### ends.rs (DP3, DP5, DP9)

- `native_end(state, cancel, started_at)`: `None` unless `state.phase == Phase::Terminal` and `state.ownership != Ownership::Held` (an ended unit that still holds processes is not ended for the queue: the next attempt's admission would be refused). Then by `state.outcome`:
  - `Succeeded`: `Succeeded`.
  - `Failed` or `TimedOut`: when `state.throttle` is `Some((at, false))` and `started_at.map_or(true, |s| at >= s)`: `Requeue(AttemptEnd::Throttled, "ended by a throttle: <reason>")`; else `OwnFailure("<outcome label>: <reason>")`.
  - `Cancelled`: when `cancel` is `Some` with `by == "daemon"` and `reason == "daemon stopped"`: `Requeue(AttemptEnd::Lost, "cancelled by a daemon stop")`; else `OwnFailure("cancelled: <cancel reason, else outcome reason>")` (a session or the operator cancelled it).
  - `Unknown` or none: `Requeue(AttemptEnd::Lost, "supervisor lost: <reason>")`.
  `<reason>` is `outcome_reason` or `"no reason recorded"`. Put the two daemon-stop literals in private constants with a comment naming `runner.rs::cancel_all`.
- `claude_end(end, throttled)`: `Returned` → `Succeeded`; `Failed(t)` or `Cancelled(t)` with `throttled` → `Requeue(Throttled, "ended by a throttle: <t>")`, without → `OwnFailure(<t>)`; `Lost` → `Requeue(Lost, "lost: the session that started it no longer holds the stage")`.
- `returned(end)`: true for `Succeeded`, `OwnFailure` and `Requeue(Throttled, _)`; false for `Requeue(Lost, _)` (AD1: a lost attempt and a daemon stop are no clean end).
- A private `record(entry, end: AttemptEnd, evidence, now) -> AttemptRecord`: `{ attempt: entry.attempt, lane: entry.lane.as_str().into(), started_at: entry.started_at, ended_at: now, end, evidence }`. A private `requeue_fields(entry)`: `attempt += 1`, `state = Waiting`, `worker = None`, `started_at = None`, `verdict = None`, `ready_since = None`.
- `settle(entry, end, evidence, now)`:
  - `Succeeded`: review entry: `state = Ended`, `verdict = Passed`, push `record(Passed)`, return `Passed`. Writer with a non-empty `check`: `state = Ended`, `verdict = Checking`, no record, `ToCheck`. Writer without one: `Ended`, `Passed`, push `record(Passed)`, `Passed`.
  - `Requeue(kind, why)`: when `same_rung_requeues < 2`: push `record(kind)`, `same_rung_requeues += 1`, `requeue_fields`, `Requeued`. Otherwise `state = Ended` and `OwnFailure(format!("{why}; a third such end on one rung counts as an own failure"))`. Name the 2 in a constant `MAX_SAME_RUNG_REQUEUES`.
  - `OwnFailure(t)`: `state = Ended`, return `OwnFailure(t)`.
- `escalation(entry, conflict)`: kind `Lead` or `Review` → `Exhausted`; `conflict` Some → `Conflict { other, other_owns }`; `lane::rung_up(entry.lane)` Some → `RungUp`; else `Exception`. A fix entry climbs the Claude ladder like any other (DP5).
- `escalate(entry, escalation, evidence, now)`: push `record(AttemptEnd::OwnFailure)`, then:
  - `Exhausted`: `state = Ended`, `verdict = Some(Exhausted)`.
  - `RungUp(lane)`: `set_lane`, `same_rung_requeues = 0`, `requeue_fields`.
  - `Exception`: `kind = Lead`, `lane = Opus`, `agent_type = EXCEPTION_AGENT`, `model = "opus"`, `effort = EXCEPTION_EFFORT`, `same_rung_requeues = 0`, `requeue_fields`.
  - `Conflict`: as `Exception` but `agent_type = LEAD_AGENT`, `effort = lane::spec(Lane::Opus).effort`, and `other_owns` appended to `owns` without duplicates.
  The failure text is no field of the entry: the caller writes it into the attempt's evidence before calling `escalate`.

## Tests to write

`fill_tests.rs`: a helper `unit(id, lane, mechanical, risk)` building a plan 3 `UnitSpec`.

- `each_unit_becomes_a_waiting_entry_on_its_lane`: twelve units with no `after`, one per lane of all three ladders plus two: twelve entries, each `Waiting`, attempt 1, its lane, agent type, model and effort from `lane::spec`. Rejects a fill that drops or merges units.
- `an_open_design_unit_becomes_a_lead_entry`: kind `Lead`, agent `loom-lead-engineer`, model `opus`, effort `medium`.
- `codex_luna_only_for_a_mechanical_unit`: luna mechanical stays luna with effort `medium`; luna not mechanical becomes terra with effort `high`. Rejects a fill that copies the lane blindly.
- `a_mechanical_floor_unit_runs_at_medium`: haiku, terra and helium with `mechanical` give `medium`.
- `owns_are_the_units_owns_only`: owns `[a, b]` and creates `[sym_c]` give `[a, b]`. Rejects a fill that mixes symbol names into paths.

`ready_tests.rs`:

- `twelve_independent_entries_are_all_ready`: twelve waiting entries with no `after`: twelve indices. Rejects a cap or a batch.
- `an_entry_waits_for_its_after_to_pass`: b after a; a `Started`: b not ready; a `Ended` with `Checking`: not ready; a `Passed`: ready.
- `a_held_entry_is_not_ready_until_released`: `apply_held` with `{a}` then with `{}`.
- `an_exhausted_after_keeps_its_dependants_waiting`.
- `a_fix_entry_is_never_held`.
- `drained_needs_every_writer_passed_and_no_review_out` and `drained_at_is_set_once_and_cleared`.

`ends_tests.rs` (build `NativeUnitState` with a helper; copy the shape of a literal from `native_worker/index_tests.rs`):

- `an_own_failure_climbs_one_rung_on_each_ladder`: for every lane with a rung above (haiku, sonnet, luna, terra, sol, helium, neon): `escalation` is `RungUp(next)` on the same provider, and after `escalate` the entry is `Waiting`, attempt 2, its agent type, model and effort those of the next rung, one `OwnFailure` record with the evidence path. Rejects an escalation that changes provider or skips a rung.
- `a_top_rung_failure_becomes_the_exception`: opus, astra, carbon: `Exception`; after `escalate`: kind `Lead`, agent `loom-senior-software-engineer`, effort `high`, lane `opus`.
- `a_conflict_becomes_a_lead_entry_naming_both_units`: owns grow by the other unit's; agent `loom-lead-engineer`.
- `a_failed_lead_is_exhausted` and `a_failed_fix_on_sonnet_climbs_to_opus`.
- `a_throttled_attempt_is_queued_on_the_same_rung_twice`: native `Failed` with `throttle: Some((t, false))`, t after the start: `Requeued` on the same lane, attempt 2, `same_rung_requeues` 1, record `Throttled`; again: 2; the third: `OwnFailure`. Rejects an escalation on a throttle and an endless requeue.
- `a_retried_throttle_or_an_old_mark_is_an_own_failure`: `(t, true)`, and `(t, false)` with t before the start.
- `a_daemon_stop_and_a_lost_supervisor_requeue_and_do_not_count_as_returned`; `a_session_cancel_is_an_own_failure` (cancel by `"session-lead"`).
- `a_held_or_running_invocation_has_not_ended`: phase `Running`; phase `Terminal` with `Ownership::Held`: `None`.
- `a_claude_failure_after_a_throttle_row_is_requeued` and `a_lost_claude_worker_is_requeued`.
- `a_success_goes_to_the_check_or_passes`: with a check `ToCheck` and no record; without, `Passed` and one record; a review entry `Passed`.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib units::decide::fill
cargo test --manifest-path loom/Cargo.toml --lib units::decide::ready
cargo test --manifest-path loom/Cargo.toml --lib units::decide::ends
rustfmt --edition 2021 --check loom/src/units/decide/fill.rs loom/src/units/decide/ready.rs loom/src/units/decide/ends.rs loom/src/units/decide/fill_tests.rs loom/src/units/decide/ready_tests.rs loom/src/units/decide/ends_tests.rs
wc -l loom/src/units/decide/fill.rs loom/src/units/decide/ready.rs loom/src/units/decide/ends.rs
```

Run them in the foreground. They need no other worker's body.

## Traps

- `crate::units` imports no `crate::commands` and no `crate::orchestrator` (`loom/tests/layering_contracts.rs`).
- Do not read a clock: every time comes in as `now`.
- `same_rung_requeues` restarts at 0 on every rung change; `attempt` never restarts.
- Nothing here holds a unit back: the only waits are `after` and `held` (the operator's rule).

## Report

Files changed with line counts; each command above and its result; the type of plan 3's `brief` and path fields as you found them; any signature you could not keep, with the reason (change none yourself); sentences of doctrine your change makes false (expected: none); lines added and deleted outside tests.
