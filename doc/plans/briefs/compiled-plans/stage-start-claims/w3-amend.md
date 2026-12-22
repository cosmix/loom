Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# w3-amend: the daemon side of `loom stage units amend`

Stage `stage-start-claims`, worker `w3-amend`, lane opus (why: security: session-supplied claims are validated daemon-side), wave 2: you start after w2-check returns, because you call its `check_units` and `read_claim_texts`. Builds decision C3 (the amend) and the validation rule D7. Estimated 30 minutes.

## Files you own

- `loom/src/orchestrator/core/inbox_drain/unit_amend.rs` (stage `compiled-skeleton` declared `mod unit_amend;` in `loom/src/orchestrator/core/inbox_drain.rs` with a one-line file; this stage's main agent put `AmendRequest` and a stub `apply_amend` into it; you replace the stub; nobody in this stage edits `inbox_drain.rs`)
- `loom/src/orchestrator/core/inbox_drain/unit_amend_tests.rs` (new; declare it at the end of `unit_amend.rs` with `#[cfg(test)] #[path = "unit_amend_tests.rs"] mod tests;`)
- `loom/src/orchestrator/core/inbox_drain/worker_control.rs`
- `loom/src/relay/payload.rs` and `loom/src/relay/payload_tests.rs` (one test added, nothing else) (the serde attributes of the `AmendUnit` variant only)

Read only: `loom/src/orchestrator/core/unit_claims_check.rs` (w2's result), `loom/src/unit_claims/mod.rs` and `store.rs`, `loom/src/models/stage/units.rs` (`UnitSpec`), `loom/src/commands/stage/dispute_kinds.rs` (`stage_worktree_root`), `loom/src/orchestrator/core/inbox_drain/worker_control_tests.rs` (how a test builds a stage and a session), `loom/src/utils/text.rs`.

## Code map (read at 62beb743c; stage `compiled-skeleton` names are conditions at your stage base)

| File | Symbols | Today |
| --- | --- | --- |
| `inbox_drain/worker_control.rs` | `apply_worker_control(host, stage_id, record, payload) -> Settle`, `checked_stage`, `settle`, `apply_start`, `apply_running` | takes `lock_for_daemon(work_dir, stage_id)` once, reloads the stage under it through `checked_stage` (which also requires Executing for a `Start`), then `settle(match payload { Start{..} => apply_start(..), other => apply_running(..) })`. `apply_running` matches Message, Cancel and Start; its Start arm is `unreachable!("starts are handled by apply_start")`. `settle(Ok(note))` is `Settle::Applied(Some(note))`, `Err(reason)` is `Settle::Refused(reason)`; the note or reason is what `loom request status <id>` prints. |
| `relay/payload.rs` | `WorkerControlPayload` (`#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]`) | Start, Message, Cancel; the main agent added `AmendUnit { stage_id, unit_id, owns, creates, changes }`. |
| `orchestrator/core/unit_claims_check.rs` | `check_units`, `CheckFns`, `CheckFns::REAL`, `read_claim_texts` (w2) | the claim check; `check_units` neither reads nor writes the disk. |
| `unit_claims/` | `UnitClaims`, `UnitClaim`, `ClaimState`, `AmendedClaims`, `load`, `save` | the record (w1). |
| `commands/stage/dispute_kinds.rs` | `stage_worktree_root(work_dir, stage_id) -> Result<PathBuf>` | `pub(crate)` inside the private `mod dispute_kinds` of `commands::stage`, so unreachable from `orchestrator/` (step 4 gives the other helper). |
| `plan/claims` | `GitTree::at_head(root)`, `TreeView`, `StageUnits` | the tree the check reads (compiled-skeleton). |

Read this map again at the stage base before the first edit, anchor by symbol and never by line number, and report any name that moved.

## Pinned signatures

```rust
// loom/src/orchestrator/core/inbox_drain/unit_amend.rs
pub(crate) struct AmendRequest<'a> { pub unit_id: &'a str, pub owns: &'a [String], pub creates: &'a [String], pub changes: &'a [String] }
pub(crate) fn apply_amend(work_dir: &Path, stage: &Stage, payload: AmendRequest<'_>) -> Result<String, String>; // Ok = settle note
// pinned too: the seam the tests and the contract file use
pub(crate) fn apply_amend_with(work_dir: &Path, stage: &Stage, request: AmendRequest<'_>,
    tree: &dyn TreeView, worktree: &Path, check: CheckFns) -> Result<String, String>;
// from w2
pub(crate) fn read_plan_context(work_dir: &Path) -> Result<PlanContext>;
pub(crate) fn read_claim_texts(work_dir: &Path, worktree: &Path, units: &[UnitSpec]) -> Result<Vec<ClaimText>>;
pub(crate) fn check_units(tree: &dyn TreeView, plan: &PlanContext, stage: &Stage, units: &[UnitSpec], texts: &[ClaimText], check: CheckFns) -> UnitClaims;
// payload.rs (foundation wrote the variant)
WorkerControlPayload::AmendUnit { stage_id: String, unit_id: String, owns: Vec<String>, creates: Vec<String>, changes: Vec<String> }
```

## Steps

1. `payload.rs`: on `AmendUnit` add `#[serde(default)]` to `owns`, `creates` and `changes` and nothing else; keep `deny_unknown_fields` of the enum.
2. `worker_control.rs`, `checked_stage`: the `matches!(payload, WorkerControlPayload::Start { .. })` test becomes `Start { .. } | AmendUnit { .. }`: both need an Executing stage. Update the refusal wording only if it names starts: `a native worker starts only while its stage runs` stays for Start; for AmendUnit use `unit claims are amended only while the stage runs` (pick by `matches!`).
3. `worker_control.rs`, `apply_worker_control`: the arm the main agent added before `other =>` calls `unit_amend::apply_amend(work_dir, &stage, AmendRequest { unit_id: &unit_id, owns: &owns, creates: &creates, changes: &changes })` after checking `stage_id == stage.id` (the payload's `stage_id` is the session's own stage: a different one is `Err("the amend names another stage")`). Keep it inside the existing `settle(match payload { .. })`, so the admission lock taken above is held. `apply_running`: its Start arm becomes `Start { .. } | AmendUnit { .. } => unreachable!("handled by apply_worker_control")` (the compiler needs it; the `unreachable!` must stay unreachable because the arm of step 3 comes first).
4. `unit_amend.rs`, `apply_amend`: `let worktree = amend_worktree(work_dir, stage)?;`, a private `fn amend_worktree(work_dir: &Path, stage: &Stage) -> Result<PathBuf, String>` that returns the first path of `crate::verify::contracts::site::stage_site(work_dir, stage)` and maps its error to `cannot find the worktree of stage '<id>': <error>`. `stage_site` resolves the repository root through `WorkDir::repo_root` (two levels above `<repo>/.loom/work`, never one) and honours `stage.worktree`, whose id may differ from the stage id; write no path arithmetic of your own (`stage_worktree_root` sits in the private `dispute_kinds` module and `orchestrator/` does not import `commands`), `let tree = GitTree::at_head(&worktree).map_err(|error| format!("cannot read the tree of stage '{}': {error:#}", stage.id))?;`, then `apply_amend_with(work_dir, stage, payload, &tree, &worktree, CheckFns::REAL)`.
5. `apply_amend_with`, in this order, each failure `Err(text)` (the text is control-stripped, so it is safe to print):
   - `let mut record = unit_claims::load(work_dir, &stage.id)` : `Err` is `Err("cannot read the unit claims of stage '<id>': <error>")`; `Ok(None)` is `Err("stage '<id>' has no unit claims record; the claim check has not run")`.
   - the unit exists: `stage.unit_record.units.iter().find(|unit| unit.id == request.unit_id)`, else `Err("unit '<id>' is not a unit of stage '<stage>'")`. Unit ids in the message go through `clean`.
   - bounds, through one `fn clean_list(label: &str, values: &[String]) -> Result<Vec<String>, String>`: at most 64 entries (`MAX_ENTRIES`); each entry through `crate::utils::text::single_line` (control characters and format characters become spaces or vanish); a list whose only entry is empty after cleaning clears the claim (`--changes ""`: the symbol an earlier stage removed is no longer claimed) and is the one case that sets a field to an empty list; an empty entry beside others is `Err("--<label> holds an empty entry")`; more than 512 bytes after cleaning (`MAX_ENTRY_BYTES`) is `Err("--<label> entry is longer than 512 bytes")`. Duplicates are dropped, order kept.
   - at least one of the three lists is non-empty, else `Err("amend names no claim: pass --owns, --creates or --changes")`.
   - owns inside the stage: each cleaned owns entry is normalized (strip one leading `./`; refuse an absolute path, a `..` component or a backslash) and must equal a `stage.files` entry or match one as a `glob::Pattern`; else `Err("owns '<path>' is outside the files of stage '<stage>'")`. Copy the small matching logic of `matches_declared_files` in `plan/schema/structural_checks/worker_table.rs` into a private function here (it is private there; do not edit that file) and say so in a comment.
   - owns collision: against the effective owns (`unit_claims::effective_units`) of every other unit the amended one is not ordered with, where two units are ordered when one waits for the other through `after`, directly or through other units (the ownership rule of common.md: the later one takes the path over): an entry collides when it equals one of them or one matches the other as a glob pattern, in either direction. `Err("owns '<path>' is already owned by unit '<other>'")`.
   - effective units: `let mut units = unit_claims::effective_units(work_dir, stage)` (w1-store; an `Err` is reported as the record's load error is), then apply this request: a list with entries replaces that field of the amended unit, a cleared one (one empty entry) empties it, and an absent flag (an empty list) keeps the current effective value.
   - re-check: `let plan = read_plan_context(work_dir)`, `let texts = read_claim_texts(work_dir, worktree, &units)` (an `Err` of either is `Err("cannot check the claims again: <error>")`, before any write), `let fresh = check_units(tree, &plan, stage, &units, &texts, check);`. The result for this unit is `fresh.units.get(unit_id)`. When it is not `Unchecked`, the `state` and `failures` of every other unit of the record are taken from `fresh` too, because the amend moved ownership: a path this unit gave up may leave another unit's caller without an owner, and a path it took may release another. Their `amended` and `brief` stay. An `Unchecked` result says nothing about the others and changes this entry alone.
   - write: the entry becomes `UnitClaim { state: fresh_entry.state, failures: fresh_entry.failures, amended: Some(AmendedClaims { owns, creates, changes }), brief: <the brief of the entry already stored> }` (an amend never changes `brief`) holding the effective values of the unit after step 5. `unit_claims::save(work_dir, &record)`; a save error is `Err("cannot record the amended claims of unit '<id>': <error>")`. Never write the plan file or the stage file.
   - note: `Resolved` is `Ok(format!("unit {id} released"))`; `Held` is `Ok(format!("unit {id} still held: {failures}"))` with the failures joined by `; `; `Unchecked` is `Ok(format!("unit {id} unchecked: {failures}"))`. When the check changed another unit, the note goes on with `; now held: <id>: <first failure>` for each unit that became held and `; also released: <id>` for each that became resolved. Every part goes through `clean` and the whole note is cut to 1024 bytes on a char boundary.
6. Keep functions under 50 lines: `apply_amend_with` calls small helpers (`clean_list`, `check_owns_inside`, `check_owns_collide`, `amended_units`, `merge_fresh`, `settle_note`). The file stays under 400 lines.
7. Do not edit `unit_claims_check.rs`. If `read_claim_texts` or `CheckFns` is not `pub(crate)` at your base, report it and stop.

## Tests

`unit_amend_tests.rs`. Injected `CheckFns` are plain `fn` items; the tree is a `FakeTree` (copy w2's; do not import it from its test module). Build the work dir as `worker_control_tests.rs` builds one (a `tempfile::TempDir`, a stage saved with units). Two fixtures in every test that reads a project: a Rust stage (unit `u-rust` owning `src/store/load.rs`, changing `load_store`, stage files `src/store/**`) and a Python stage (unit `u-py` owning `src/store/load.py`, changing `parse_args`, stage files `src/store/**`), each with a record saved holding the unit `Held`.

| Test | Asserts | Rejects |
| --- | --- | --- |
| `amend_with_resolving_claims_releases_the_unit` | amend `u-py` with `--owns src/store/args.py`, `resolve` returns no failure: note `unit u-py released`; record has `u-py` `Resolved` with `amended` set to the new owns; the stage file bytes and the plan file bytes are identical before and after; `u-rust` entry unchanged | writing the plan; releasing without the re-check; touching other units |
| `amend_that_still_fails_stays_held` | `resolve` returns a failure for `u-py` reason `symbol parse_args not found`: note `unit u-py still held: symbol parse_args not found`; state `Held`; `amended` is set | releasing on any amend |
| `amend_refuses_owns_outside_the_stage_files` | `--owns docs/readme.md` is `Err` containing `outside the files`; the record bytes on disk are unchanged | owns outside `stage.files` |
| `amend_refuses_owns_of_another_unit` | `u-py` amended with `--owns src/store/load.rs` (owned by `u-rust`) is `Err` containing `already owned by unit 'u-rust'`; the same with an owns glob `src/store/*.rs`; with `after: [u-rust]` on `u-py` both are accepted | collisions by equality only; a handover the plan's own rule allows refused |
| `an_amend_that_uncovers_a_caller_holds_the_other_unit` | `u-rust` changes `load_store`, `u-py` owns the caller `src/store/use.rs` and gives it up in an amend; the injected `consumers` returns one warning per caller no `owns` entry of the slice it is given names: `u-rust` becomes `Held` naming the caller, the note holds `now held: u-rust`; an amend that takes the caller back makes it `Resolved` and the note holds `also released: u-rust` | a re-check whose result for the other units is dropped |
| `an_amend_keeps_the_claims_amended_before` | `u-rust` was amended earlier; an amend of `u-py` leaves `u-rust`'s `amended` and `brief` as they were, and the injected `resolve` sees `u-rust` with its amended claims | an override lost to the next amend |
| `the_amended_worktree_is_found_under_the_repository_root` | a temporary repository with `.loom/work` as the work directory, `stage.worktree` set to an id other than the stage id and that worktree under `.worktrees/`: `amend_worktree` returns its canonical path; with the directory missing `Err` holds `cannot find the worktree` | a repository root taken one level above the work directory |
| `amend_strips_control_characters` | a `--changes` entry holding an ESC byte, a newline and a bidi override: the recorded `amended.changes` entry holds none; an entry of 600 bytes is `Err` containing `longer than 512`; 65 entries is `Err` | raw plan text in the record; unbounded input |
| `amend_without_a_record_is_refused` | no `state.json`: `Err` containing `no unit claims record`; an unknown unit id is `Err` containing `is not a unit of stage`; no file is created | writing a record from an amend |
| `amend_with_no_claims_is_refused` | three empty lists: `Err` containing `names no claim` | an empty amend releasing a unit |
| `an_empty_value_clears_a_claim_list` | `u-py` held for `parse_args`; `changes` is one empty string: the injected `resolve` sees a unit with no `changes` and returns no failure, the unit is released and `amended.changes` is empty; `["", "x"]` is `Err` containing `empty entry` | a held unit whose obsolete claim can only be swapped for another symbol |
| `an_amend_payload_round_trips` (in `payload_tests.rs`: you may add this one test there, nothing else) | `WorkerControlPayload::AmendUnit` serialises with `"op":"amend_unit"` and parses back; a JSON without `creates` parses with an empty list; an unknown field is rejected | losing the variant on the wire |

## Checks to run

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/orchestrator/core/inbox_drain/unit_amend.rs loom/src/orchestrator/core/inbox_drain/unit_amend_tests.rs loom/src/orchestrator/core/inbox_drain/worker_control.rs loom/src/relay/payload.rs
cargo test --manifest-path loom/Cargo.toml --lib unit_amend
cargo test --manifest-path loom/Cargo.toml --lib worker_control
cargo test --manifest-path loom/Cargo.toml --lib payload
```

## Traps

- `apply_worker_control` stands at 50 lines, the limit: the main agent moved its Start arm into `apply_start_payload`; keep every arm of the match to one call.
- The admission lock is already held by `apply_worker_control`: `apply_amend` never takes it again and never calls `lock_for_daemon`. Source: `worker_control.rs`, decision D4.
- `apply_running` has an `unreachable!` for Start: the new variant must be handled before it or the daemon panics on an amend. Source: `worker_control.rs`.
- The session supplies every string of the payload: nothing is trusted, nothing reaches the record or a note unstripped, and a refused amend leaves the record byte for byte as it was (validate everything before the first write). Source: common.md rule 12, decision D7.
- A refused or released note is read through `loom request status`; the text of both is asserted by the contract session (`unit <id> released`).
- `check_units` takes the units list by slice: pass the effective units (with amended claims applied), never mutate `stage.unit_record.units` or save the stage. Source: decision D7.
- `worker_control_tests.rs` and `payload_tests.rs` hold tests that stay untouched; `payload_tests.rs` gains only the one test above.

## Report back

Files changed; any name that moved; that `apply_amend_with` is the seam the contract test `amend_releases_and_leaves_the_plan_untouched` needs for injected `CheckFns` (the pinned `apply_amend` reads the real tree); the keep-when-empty rule for absent flags; anything unresolved. Left for the doctrine stage: none. For plan 5: none.
