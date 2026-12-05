# codex-lane / cli-and-watch: `--after`, the command guard, the watch and the views

Read `doc/plans/briefs/stage-throughput/common.md` first (decision D7). Paths below are relative
to `loom/`. Line numbers are advisory: locate each symbol with `loom map --outline <file>`
before editing.

## Goal

The lead names predecessors with `loom subagents start --provider codex ... --after
codex:<unit>` (repeatable). The command guard lets that spelling through. The watch treats a
queued unit as active with no stall clock and prints that it is queued. `status` shows the
queued phase and the predecessors; `result` explains a unit that ended without a report; the
TUI job row reads `queued`. The daemon side (admission, queue, cancel) belongs to the `chain`
worker; the hand-off report to the `handoff` worker.

## Shared surface (pinned; added by the `chain` worker in its first step)

```rust
// src/native_worker/ids.rs
pub const MAX_QUEUED_PER_STAGE: usize = 32;
pub const MAX_PREDECESSORS: usize = 8;

// src/native_worker/model.rs
pub enum Phase { Queued, Admitted, Starting, Running, Finalizing, Terminal } // serializes "queued"
pub struct Predecessor { pub unit_id: String, pub invocation_id: String }
// NativeEvent: Queued { after: Vec<Predecessor> }, Dequeued
// NativeUnitState gains:
pub after: Vec<Predecessor>,        // empty for an unchained unit
pub startable_since: DateTime<Utc>, // manifest.created_at, or the Dequeued record's time

// src/native_worker/store.rs
pub fn create_queued_invocation(work_dir: &Path, manifest: &NativeManifest, brief: &[u8],
    after: &[Predecessor]) -> Result<PathBuf, StoreError>;

// src/relay/payload.rs: WorkerControlPayload::Start gains
#[serde(default, skip_serializing_if = "Vec::is_empty")]
after: Vec<String>, // unit ids without the `codex:` prefix
```

Do not add these yourself. Write code and tests first; run `cargo build` once
`rg -n 'Queued' src/native_worker/model.rs` finds the variant. A cancelled-by-predecessor unit
is `Terminal` with outcome `Cancelled` and a reason starting `predecessor codex:`.

## Files owned

Changed:
- `src/commands/subagents/native_args.rs`, `src/commands/subagents/native_start.rs`
- `src/commands/subagents/native_cli_parse_tests.rs`, `src/commands/subagents/native_cli_tests.rs`
- `src/commands/subagents/native_view.rs`, `src/commands/subagents/native_cli_view_tests.rs`
- `src/commands/subagents/wait/native.rs`, `src/commands/subagents/wait/mod.rs`,
  `src/commands/subagents/wait/output.rs`, `src/commands/subagents/wait/native_tests.rs`
- `src/commands/subagents/wait/native_contract_tests.rs` (only the two new fields in its
  `NativeUnitState` literal: `after: Vec::new(), startable_since: last_progress_at`)
- `src/hooks/guard/relay/control_subagents/grammar.rs`, `src/hooks/guard/relay/control_subagents/tests.rs`
- `src/commands/status/ui/tui/ledger/tokens_jobs.rs`, `src/commands/status/ui/tui/ledger/tokens_jobs_tests.rs`

Read-only: `src/native_worker/**`, `src/relay/payload.rs`, `src/orchestrator/**`,
`tests/subagent_owned_wait/**` (an existing target whose `support.rs` the contract below includes),
`src/commands/subagents/render_native.rs` (a queued unit already renders as waiting).

Frozen, read-only (written by the contract session; `doc/plans/briefs/stage-throughput/codex-lane/contracts.md` item 9 lists what it
asserts): `tests/queued_native_wait_contracts.rs`, test `watch_waits_through_a_queued_unit`. It runs `loom subagents watch --worker
codex:unit-a --timeout 3` on a queued record with a one-second stall budget and expects exit 2 and the stdout line
`codex:unit-a queued after codex:unit-p`; the `queued_line` text and the queued arm of `outcome_for` below must produce exactly that.

## Changes

### 1. `--after` on `start` (`native_args.rs:5-17`, `native_start.rs:74-107`)

```rust
// StartArgs
/// Start only after this worker succeeds, `codex:<unit-id>`; repeat for each predecessor.
/// The unit waits queued, holding no slot of the six-worker cap.
#[arg(long = "after", value_name = "codex:<unit-id>")]
pub after: Vec<String>,
```

`start_payload` validates before any ticket exists (refusals exit 3 through `refuse`):
each value through `parse_worker` (message `--after must be codex:<unit-id>, got '<v>'`), at
most `MAX_PREDECESSORS` (`at most 8 --after predecessors may be named`), no duplicate
(`--after codex:<u> is given twice`), none equal to `--unit-id` (`--after codex:<u> names the
unit being started`). The payload carries the bare unit ids in the order given.

Pattern: `message_payload`'s `parse_worker(&args.worker)`. Do not copy: `--worker` is single;
`--after` keeps every value.

Check: `cargo test --lib commands::subagents::native_cli_tests`.

### 2. Command guard (`src/hooks/guard/relay/control_subagents/grammar.rs:9-97`, `:161-176`)

The guard pins the exact spelling of `loom subagents start|message|cancel` and refuses any flag
not in `START_FLAGS` and any flag given twice, so today it blocks `--after`. Change:

- add `--after` to the start flags and treat it as repeatable: `parse_flags` collects its
  values in order instead of inserting them into the single-valued map (keep "flag X given
  twice" for every other flag);
- `validate_start` accepts zero to `MAX_PREDECESSORS` `--after` values, each unquoted
  `codex:<identifier>` (`is_identifier(unit, b"_-")`), no value twice; messages:
  `--after must be codex:<unit-id>`, `flag --after names <value> twice`,
  `at most 8 --after flags may be given`.

`pin` still returns the body unchanged. The grammar is 196 lines; stay under 400.

Check: `cargo test --lib hooks::guard::relay::control_subagents`.

### 3. Watch (`wait/native.rs:29-69`, `:111-150`; `wait/mod.rs:240-269`; `wait/output.rs:63-70`)

- `outcome_for`: after the `Unverified` check, `if state.phase == Phase::Queued { return
  WorkerOutcome::Active; }` before the stall arm. A queued unit's `last_progress_at` is its
  admission time, so the stall arm would call it hung after the budget.
- `ActiveProgress` gains `queued_after: Vec<String>` (`codex:<unit>` per predecessor, empty
  unless the phase is `Queued`); `active_progress` fills it.
- `wait/mod.rs` progress emission: a worker whose `queued_after` is non-empty gets
  `output::queued_line(&name, &progress.queued_after)` instead of `progress_line`.
- `output.rs`: `pub fn queued_line(worker: &str, after: &[String]) -> String` returning
  `{worker} queued after {after joined with ", "}`.
- Terminal mapping is unchanged: `Cancelled` maps to `WorkerOutcome::Cancelled` and exit 3, so
  a unit cancelled by its predecessor exits 3 like any cancelled worker, and its reason (the
  `predecessor codex:...` text) reaches the terminal line.

Pattern: the existing `Terminal` + `Held` arm returning `Active`. Do not copy: that arm runs
after the stall check would have fired for a non-terminal state; the queued arm must run before
it.

Check: `cargo test --lib commands::subagents::wait`.

### 4. Views (`native_view.rs:111-156`, `:201-244`)

- `status_json` adds `"after": state.after` and `"startable_since": state.startable_since`.
- `status_text` adds a line `after: codex:a (inv-...), codex:b (inv-...)` when `after` is
  non-empty (no line otherwise); `phase: queued` already follows from `enum_text`.
- `result_in`, no report stored: keep the existing first sentence and, when `state.outcome` is
  set, append `; outcome {outcome}: {reason}` so a unit cancelled by its predecessor names the
  predecessor. A queued unit prints `... phase queued)` and exits 1, as any unit without a
  report. A timed-out unit with a hand-off report prints the report and exits 0 (no change
  needed: `read_report` finds it).

Check: `cargo test --lib commands::subagents::native_cli_tests` (the view and parse tests are
submodules of `native_cli_tests`).

### 5. TUI job row (`tokens_jobs.rs:82-100`)

`state_text`: a job with no outcome and `phase == Phase::Queued` reads `queued` (dim colour),
checked before the `overdue` arm. `NativeJob::started_at` becomes the unit's
`startable_since` in the `chain` worker, so a queued job's duration is time spent queued.

Check: `cargo test --lib tokens_jobs`.

## INVARIANTS

- `--after` refusals the CLI can decide locally exit 3 before a ticket is written; refusals
  that need the records (unknown unit, other owner, ended predecessor, full queue) come from
  the daemon.
- A start without `--after` produces a payload byte-identical to today's.
- The guard accepts exactly the spelling the CLI accepts: repeated `--after codex:<unit>`, at
  most eight, no duplicate; every other flag stays single.
- The watch never reports a queued unit as stalled or unknown; it reports it active.
- A unit cancelled because a predecessor did not succeed maps to exit 3 with its reason.

## Tests to add

| Test (file) | Setup | Assertion | Wrong implementation it fails on |
| --- | --- | --- | --- |
| `start_parses_repeated_after` (`native_cli_parse_tests.rs`) | clap parse with two `--after` | both values, in order | single-valued flag |
| `start_after_refusals_exit_3` (`native_cli_tests.rs`) | bad prefix, nine values, duplicate, self | exit 3, the pinned texts, no ticket in the sink | ticket emitted before validation |
| `start_payload_carries_after_unit_ids` (`native_cli_tests.rs`) | `--after codex:a` | `Start { after: ["a"], .. }` | prefix kept in the payload |
| `guard_allows_repeated_after` (`control_subagents/tests.rs`) | `loom subagents start ... --after codex:a --after codex:b` | allowed, command pinned unchanged | `--after` unknown or "given twice" |
| `guard_refuses_bad_after` | quoted value, `claude:x`, duplicate, nine flags, `--model` twice | blocked with the reason | repeatable rule leaking to other flags |
| `queued_unit_is_active_without_a_stall_clock` (`wait/native_tests.rs`) | `Phase::Queued`, `last_progress_at` an hour ago, budget 600 s | `WorkerOutcome::Active` | stall arm applied to queued units |
| `predecessor_cancel_maps_to_cancelled` | `Terminal`, `Cancelled`, `Released`, reason `predecessor codex:a (...) ended timed_out: deadline expired` | `WorkerOutcome::Cancelled(reason)`; `exit_code` of the event outcome is 3 | mapping it to `Unknown` or `Failed` |
| `queued_progress_line_names_predecessors` (`wait/native_tests.rs` or `output` tests) | queued state with two predecessors | `codex:b queued after codex:a, codex:c` | generic `no progress yet` line |
| `status_shows_queued_phase_and_predecessors` (`native_cli_view_tests.rs`) | queued record from `create_queued_invocation` | text has `phase: queued` and the `after:` line; JSON has `after` | missing predecessors |
| `result_of_cancelled_unit_names_the_predecessor` | terminal cancelled record, no report | stderr ends with `; outcome cancelled: predecessor codex:a ...`, exit 1 | bare "no report" text |
| `queued_job_reads_queued` (`tokens_jobs_tests.rs`) | job phase `Queued`, `started_at` long ago | word `queued`, never `overdue` | queued time read as overdue |

Existing tests that change: the `NativeUnitState` literal in `wait/native_contract_tests.rs`
(two fields, nothing else); any `StartArgs` literal in `native_cli_tests.rs` gains
`after: Vec::new()`.

## Traps

- Add nothing to `src/native_worker/**`; ask the orchestrator if a pinned type is missing.
- `parse_flags` returns on the first refused flag; keep the existing error texts for the other
  verbs unchanged (`tests.rs` pins them).
- `outcome_for` is also reached through `active_progress`; both must agree that a queued unit
  is active.
- `native_start.rs` is edited again by the later `doctrine` stage (a refusal after a review
  round); keep `start_payload` small and its order of checks unchanged apart from the new
  `--after` checks, placed after the unit id check.
- Files stay under 400 lines and functions under 50.

## Test filters

```bash
cargo test --lib -- commands::subagents hooks::guard::relay::control_subagents tokens_jobs
cargo test --test subagent_owned_wait
cargo test --test queued_native_wait_contracts
```
