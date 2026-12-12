# Brief: idle-stop-writer

Stage `dead-hooks-removal` of `doc/plans/PLAN-loom-priority-fixes.md`. Read `doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/stage.md` Design item 5 and the INVARIANTS line first. `commit-guard.sh` (deleted by another row) printed a stderr reminder when a contract writer stopped before freezing; nobody saw it. You move that check into `loom hook idle-stop` as a JSON block. Codex sol: one concern, four files, pinned signatures and texts.

## Rules you must follow (quoted; you open no other instruction file)

- Never run git. Never touch `.loom/`. Edit only the files you own.
- No placeholders, stubs, TODO markers, `#[allow(...)]`, commented-out code, or attribution to any tool. Production files under 400 lines (`idle_stop.rs` is 292 now: new logic goes in `idle_stop_writer.rs`), functions under 50 lines, impl blocks under 300.
- `rg` for search, never `grep`. Doc comments (`///`, `//!`) must build under `RUSTDOCFLAGS="-D warnings"`: no unresolved intra-doc links.
- Time limit 1500 s. Compile with `cargo check --manifest-path loom/Cargo.toml --lib`; test with `cargo test --manifest-path loom/Cargo.toml --lib -- commands::hook::idle_stop` only when the lib compiles (other rows are mid-edit; if it does not compile for reasons outside your files, report them and stop).

## Files you own (write)

`loom/src/commands/hook/idle_stop.rs`, `loom/src/commands/hook/idle_stop_writer.rs` (new), `loom/src/commands/hook/idle_stop_tests.rs`, `loom/src/verify/contracts/refusal.rs` (doc comment only).

## Read-only

- `loom/src/commands/hook/idle_stop_contract_tests.rs`: frozen. `StopFacts`, `decide`, `MAX_IDLE_STOP_BLOCKS` (3) keep their signatures and behaviour.
- `loom/src/commands/hook/mod.rs` (no row of this stage edits it; do not add a module line there: mount your new file from `idle_stop.rs` with `#[path = "idle_stop_writer.rs"] mod writer;`).
- Frozen contract `loom/tests/idle_stop_writer_contracts.rs`: read it for the exact JSON shape and reason phrases; never edit it.
- `loom/src/verify/contracts/store.rs` (`load_freeze(work_dir, stage_id) -> Result<Option<FreezeRecord>>`), `loom/src/verify/contracts/refusal.rs` (`local_refusal`, `REFUSAL_FILE`), `loom/src/commands/hook/relay.rs` (`session_dir`, `validate_session_dir`: a scratch directory named exactly the session id, owned, mode 0700).

## Interfaces pinned

```rust
pub(crate) struct WriterStopFacts {
    pub frozen: bool,
    pub refused: bool,
    pub children_quiet: Option<bool>,
    pub host_job_live: bool,
    pub worked_since_last_block: bool,
    pub blocks_so_far: u32,
    pub background_tasks: u32,
}
pub(crate) fn decide_writer(stage_id: &str, facts: &WriterStopFacts) -> Option<String>
```

`decide_writer` returns `None` when `frozen`, when `children_quiet != Some(true)`, when `host_job_live`, when `!worked_since_last_block`, when `blocks_so_far >= MAX_IDLE_STOP_BLOCKS`, or when `background_tasks > 0`; otherwise `Some(reason)`.

In `idle_stop.rs` replace `stage_work_session(..) -> Option<()>` by `fn stop_role(work_dir: &Path, stage_id: &str, session_id: &str) -> Option<StopRole>` with private `enum StopRole { StageWork, ContractWriter }`: the stage loads, is `Executing`, names this session; the session file (`load_session_exact`) has type `Stage` or `Knowledge` (StageWork) or `Contract` (ContractWriter); anything else `None`. `block_line` computes the facts shared by both roles once (children, host job, heartbeat progress, marker count) and calls `decide` for StageWork exactly as before, `decide_writer` for ContractWriter. ContractWriter facts: `frozen = !matches!(crate::verify::contracts::store::load_freeze(work_dir, stage_id), Ok(None))` (an existing record or an unreadable one both count as frozen: never block on unreadable evidence); `refused = matches!(crate::verify::contracts::refusal::local_refusal(<parent of scratch>, session_id), Ok(Some(_)))` (confirm the exact argument against the signature in `refusal.rs`). A writer block increments the same `.idle-stop` marker under the same lock as a stage block; there is no second marker.

Reason texts (exact; `{id}` is the stage id):

- Not refused: `Stage {id} is in its contract phase, no freeze is recorded, and this session runs unattended: nobody reads a final message. Finish with `loom stage contracts freeze {id}`; it waits for its host job, and once it prints `froze the contracts` you stop. Do not commit and do not complete the stage. Something only a person can give: `loom stage block {id} "<what is needed and why>"`.`
- Refused: `Stage {id} is in its contract phase and the latest `loom stage contracts freeze {id}` was refused. Fix what it named and run it again with the same flags. Do not commit and do not complete the stage. Something only a person can give: `loom stage block {id} "<what is needed and why>"`.`

`refusal.rs`: the doc comment on `REFUSAL_FILE` that names `commit-guard.sh` names `loom hook idle-stop` instead.

## Steps

1. Read `idle_stop.rs` whole and `idle_stop_tests.rs` `StopFixture` (line ~164). Precondition already checked: the contract writer is `stage.session` of an `Executing` stage (`status/attention_model.rs` `is_contract_phase`; `stage_service/contracts.rs` `admit`), so `stop_role` needs no new stage-status case.
2. Write `idle_stop_writer.rs` (facts, `decide_writer`, the two texts, the freeze/refusal reads as `pub(super)` helpers), then rewire `idle_stop.rs`.
3. Tests in `idle_stop_tests.rs`: flip `only_stage_work_and_knowledge_session_records_can_block` so `Contract` blocks and the other non-stage types do not (update its doc). Add `ContractFixture` (or a `StopFixture` variant) whose scratch directory is `<work>/<SESSION_ID>` created with mode 0700 (the refusal read needs it). Cases: blocks before freeze; refused text when `contract-freeze-refused.txt` is in the session scratch directory; `None` when `contracts/<stage>/freeze.json` holds a valid record (write one through the store's public writer, or build it by serializing `FreezeRecord`); `None` when that file holds invalid JSON; `None` with a live child, with `background_tasks > 0`, with no new heartbeat since the last block, and after three blocks; a Stage-type session still gets the stage reason.
4. `cargo check`, then the scoped test command.

## Traps

- Do not change `StopFacts`, `decide`, the marker file format or `MAX_IDLE_STOP_BLOCKS`.
- An unreadable or malformed freeze record must not block (a writer that already froze would be trapped).
- The scratch directory check is strict (name equals session id, mode 0700): a fixture that does not satisfy it makes `local_refusal` return an error, which must mean "not refused", not a block failure.

## Report

Files changed; the check and test results; any `refusal.rs` signature mismatch you resolved.
