# owners-verdict: one verdict amends every owner stage it names

Read `common.md` beside this file first. `owners-model` has finished: `DisputeKind::owners()` and `more_owners` exist.

**Owns:** `loom/src/orchestrator/adjudication/mod.rs`, `loom/src/orchestrator/adjudication/prompt.rs`, `loom/src/orchestrator/adjudication/prompt/criterion_owners.rs` (new), `loom/src/orchestrator/adjudication/prompt/criterion_entry.rs`, `loom/src/orchestrator/adjudication/prompt/criterion_reachable.rs`, `loom/src/orchestrator/adjudication/prompt/tests_owner.rs`, `loom/src/orchestrator/adjudication/verdict.rs`, `loom/src/orchestrator/adjudication/verdict_owners.rs` (new), `loom/src/orchestrator/adjudication/plan_patch.rs`, `loom/src/orchestrator/adjudication/apply.rs`, `loom/src/orchestrator/adjudication/apply_accept.rs`, `loom/src/orchestrator/adjudication/apply_kinds.rs`, `loom/src/orchestrator/adjudication/tests_owner_wiring.rs`.

**Why this is above the floor.** The verdict crosses recording, replay after a crash and the amendment log. The existing guards must hold for every part.

**Verdict format** when a dispute has two or more owners: `{"field":"wiring","stages":[{"stage":"a","patches":[...]},{"stage":"b","patches":[...]}],"reason":"..."}`. A dispute with one owner keeps today's format and code path exactly.

1. **Prompt.** `prompt.rs` routes a dispute with several owners to `criterion_owners.rs`, which prints each owner's disputed entries with the existing per-owner helpers (make them `pub(super)`), says one cause may explain them all, and shows the format above.
2. **Verdict check** (`verdict_owners.rs`, called from one small branch of `checked_outcome`; `verdict.rs` is 391 lines). Split `stages` into one ordinary single-stage patch per owner and run each through the existing normalising and unfiled-patch checks. Refuse a stage the dispute did not name, a stage listed twice, an empty `stages` list, and a `stage` key inside a patch (today it would be dropped in silence). A subset of the owners is allowed; the feedback names the owners left out.
3. **Apply.** Build the amendment requests per owner with `build_amendment_requests(owner, part, dispute_id)`, concatenate them and pass them to the existing amend call once. `loom/src/plan/amendment/**` already matches a replay by stage and dispute and charges the filing stage once; do not change it.
4. The review reason and the feedback name every amended stage.

**Traps.** `dispute_count` is also the guard against a stale verdict (`apply_persist.rs`): never touch it here. When the second owner's amendment fails, the first stays applied, and the retry must apply only what is missing.

**Tests**, extending `tests_owner_wiring.rs` with a second owner: one accept amends both lists and counts once; applying the same verdict twice changes nothing; an unnamed stage is refused; a subset is applied and the rest reported; a one-owner verdict still parses as before.

**Contract file (never write):** `loom/src/orchestrator/adjudication/owners_contract_tests.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::adjudication::` passes.
