# Brief: w5-freeze-give-up

Stage `retry-bounds` of plan `PLAN-loom-priority-fixes`, Design item 9. Wave A, codex astra, algorithmically hard (effort xhigh, hard deadline 1500 seconds). No dependency inside the stage.

## Worker rules (codex)

- Edit only the files under "Files you own". No git command, nothing under `.loom/`.
- Run only the commands under "Check commands". Never the whole test suite, never a fixture-backed test (the tick-driven tests of this unit belong to a later row).
- Finish inside 1500 seconds. If a piece does not fit, stop and report what remains.
- Production files stay under 400 lines, functions under 50 lines. No stubs, no TODO. Reuse what exists. A `///` line you add must be valid rustdoc.
- You open no skill and no CLAUDE.md; every rule you need is in this brief.

## INVARIANTS (quoted from the stage; hold them in every line you write)

A freeze give-up writes its marker after at most 5 failed refusal writes and its note says whether a refusal was filed. (Other clauses of the stage INVARIANTS belong to other rows.)

## Files you own

- loom/src/host_verify/apply_retry.rs
- loom/src/host_verify/freeze.rs, loom/src/host_verify/freeze_refuse.rs
- loom/src/commands/stage/contracts/freeze_follow.rs

## Read-only

- loom/src/host_verify/apply.rs (owned by a Wave B row; `describe` there will use `freeze::refused_note`, and `apply_freeze` will use `freeze::WRITER_GONE`; do not edit it; until then the old literals there compile)
- loom/src/verify/contracts/refusal.rs (`record_job_refusal` returns `Ok(false)` when a newer job's refusal is on record), loom/src/host_verify/verdict_complete.rs (`give_up`)
- Frozen contract file loom/src/host_verify/apply_retry_contract_tests.rs (scenarios `freeze-give-up-reports-filed-refusal`, `freeze-give-up-bounded`); never edit it. It is declared from apply_retry.rs by the contract session; keep that declaration if present.
- The tick-driven tests loom/src/orchestrator/core/host_jobs_tests.rs and freeze_follow_tests.rs belong to a later row. Do not edit them.

## Interfaces pinned

```rust
// host_verify/freeze.rs
pub const FREEZE_REFUSED_NOTE: &str = "refused the contract run";
pub(super) const ALREADY_FROZEN: &str = "already frozen";            // the text apply_freeze_result already returns
pub(super) const WRITER_GONE: &str = "contract writer no longer owns the stage"; // the text apply.rs apply_freeze already returns
pub(super) fn refused_note(detail: &str) -> String;                   // format!("{FREEZE_REFUSED_NOTE}: {detail}")
// host_verify/freeze_refuse.rs
pub(super) const NEWER_REFUSAL: &str = "a newer freeze refusal is recorded"; // the text already used at its line 173
// host_verify/apply_retry.rs
enum FreezeGiveUp { Filed(String), Superseded, NotOwner, NotRunning, AlreadyFrozen } // Filed carries the infrastructure detail
fn record_freeze_failure(..) -> Result<FreezeGiveUp>;   // stays pub(super); apply_waiting_tests.rs calls it and ignores the value
const MAX_GIVE_UP_ATTEMPTS: u32 = 5;
const GIVE_UP_ATTEMPTS_FILE: &str = "give-up-attempts";
```

## Steps

1. Add the constants and `refused_note` in freeze.rs and freeze_refuse.rs and use them at their current sites (`freeze.rs` `Ignored("already frozen")`, `freeze_refuse.rs` `Ignored("a newer freeze refusal is recorded")`). Existing freeze tests (`tests_freeze.rs` line 283 expects `Ignored("already frozen")`) pass unchanged.
2. `record_freeze_failure` returns which case it hit: not the owning Contract session gives `NotOwner`; stage not `Executing`/`WaitingForInput` gives `NotRunning`; a freeze already on record gives `AlreadyFrozen`; `record_job_refusal` `Ok(true)` gives `Filed(detail)`, `Ok(false)` gives `Superseded`. Put on `FreezeGiveUp` a doc comment with what decides the stage in each skip case: `NotOwner`: the `ContractSessionEnded` handler, `orchestrator/core/event_handler/contract_phase.rs` `charge_contract_respawn` (fresh writer) or `request_contract_review` (parks at `MAX_CONTRACT_RESPAWNS`); `NotRunning`: the status the stage moved to, decided by an operator through `loom stage human-review` or by the daemon's requeue; `AlreadyFrozen`: the freeze on record, and `orchestrator/core/stage_spawn.rs` `load_freeze` spawns the implementer.
3. `give_up` for a Freeze job writes the marker text: `Filed(detail)` as `freeze::refused_note(&detail)` (which reads `refused the contract run: infrastructure: the contract run could not be applied: <line>`), `Superseded` as `NEWER_REFUSAL`, `NotOwner` as `WRITER_GONE`, `NotRunning` as `the stage is no longer executing`, `AlreadyFrozen` as `ALREADY_FROZEN`; bounded with `bounded_detail`, written with `store::save_job_file` under `APPLIED_MARKER`. Other kinds keep `apply failed: <reason>`.
4. When `record_freeze_failure` returns `Err`: read `give-up-attempts` with `store::load_job_file`, add one, and write it with `store::save_job_file` BEFORE returning. Below `MAX_GIVE_UP_ATTEMPTS` return the error (no marker; the next tick retries). At 5 write the marker `apply failed: <reason>; the refusal could not be recorded: <first line of the error>` and return `Ok`. Frozen contract `freeze-give-up-bounded`: four runs write no marker, the fifth writes one, a sixth changes nothing.
5. VerdictComplete: unchanged per-tick retry. Add a doc comment on `give_up`: its hand-back (`verdict_complete::give_up`, `hand_back_held_stage`) has no other owner, so dropping the job would leave a held stage; revisit if the held-stage hand-back gets an owner of its own.
6. `freeze_follow.rs`: delete its private `REFUSED` constant and use `crate::host_verify::freeze::FREEZE_REFUSED_NOTE` at its line 74 (the same text). `report` is otherwise unchanged.

## Traps

- The attempts file must be written before returning the error, or the bound never advances.
- `give_up` stays idempotent: once a marker exists the job is not re-applied (`apply_record` reads the marker first; confirm and say so in the report).
- Do not change `MAX_APPLY_ATTEMPTS` (10).
- `apply.rs` still has the literals until a later row edits it; do not edit it and do not rely on it.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib -- host_verify::tests_freeze host_verify::apply_waiting_tests
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed with line counts; the marker text for each case as written; any behaviour you could not check without a fixture; anything unresolved.
