# Plan: Compiled Plans

Implements: none

## Overview

Third plan of the execution rebuild (`doc/plans/execution-rebuild/index.md`, section "3. Compiled plans"). It makes a plan data that code checks, and it stops the contract writer from making the implementers wait.

- The contract writer of a stage starts with the stage, as a companion session beside the stage session. Its contracts are proved red at the stage's base, in a checkout of the base, so a contract must build against what the stage's dependencies merged and fail there. Each stage with contracts pays for that checkout once, beside its implementers: a dependency install where dependencies live in the checkout, a module or package download where the host has no seed for it, and a compile of the dependencies where build output lives in the checkout. A commit guard and a write-deny keep the stage session off contract and harness paths.
- Each standard stage carries typed units in YAML: id, owned paths, the symbols it creates and changes, brief, what it waits for, lane, facts, an optional check. The worker table and its reader are deleted.
- `loom plan verify` resolves every path a plan and its briefs name and every symbol a unit claims, and warns when a changed symbol's name stands in a tracked file no unit owns. The same checks run again when a stage starts; a unit whose claims do not resolve is held for the stage session to repair while the others start.
- A plan declares regenerated paths with their command. No stage owns them, and a merge that conflicts only on them is regenerated with no resolver session.
- A plan with one implementation stage needs no integration-verify stage.
- The doctrine stage rewrites the plan-writer skill, the orchestration skill, the contract signal and the README to all of it.

Depth 4 among implementation stages: `compiled-skeleton`, then eight stages side by side, then `contract-liveness` behind `contract-beside`, then `doctrine`. `loom run -p 8` runs the widest level at once. The default of four runs it in two batches, and `contract-liveness` fits the second. The choice is the operator's.

## Goals

- No implementer waits for the contract session (median 8 of a standard stage's 57 minutes on the measured installation, 32 minutes in one stage), and no contract freezes on a build failure in a stage whose dependencies merged a base it could build against (16 of 19 contracts froze that way in the stage studied).
- A wrong claim about code, an unowned caller and a path that does not exist fail at `loom plan verify` and again at stage start, in any language: the checks are lexical, read the tracked tree and need no build, no adapter and no source graph.
- A generated or registry path forces no dependency edge and no resolver session.
- A plan with one implementation stage spends no stage on integration-verify (39 of 110 plans on the measured installation; integration-verify ran a median 99 minutes).
- The plan deletes the mechanisms it replaces: the worker table parser (`worker_table.rs`, `worker_table_tests.rs`) and plan 1's Tier-cell parser (`worker_table/tier.rs`, `tier_tests.rs`), proved by a search in stage `units-verify` that prints nothing; the serial handover of the contract phase (`hand_off_frozen_contract_phases` and the spawn of the stage session at the freeze), proved by the contracts of stage `contract-beside`; `build_failed` as a red outcome for a stage with a base, proved by the contracts of stage `contract-freeze`; the foundation-worker and worker-table doctrine, proved by the retired-phrase searches of stage `doctrine`. It reports lines added and deleted outside tests, per stage, and no size bar binds it (operator's decision of 2026-12-20). Estimated at 3d7d3271f: about 4,900 lines added against about 1,800 deleted; `integration-verify` measures the real numbers.
- A plan written with worker tables is refused by `loom plan verify` and told how to convert: the first error for a standard stage without units names the plan-writer skill, its reference `references/converting-worker-tables.md` and `loom install-assets` (operator's decision of 2026-12-20, V6). The conversion is a text a session follows, with no command and no reader of worker tables in the binary; it takes an order between units only from what the plan states and asks the author where the text is silent.
- Not in this plan: daemon-launched units, admission and the ladder in code (plan 4); concurrent checks, `loom test` and review per file (plan 2); the skeleton or the contract tests written at plan time (dropped on 2026-12-20); a worktree per unit; recorded mistakes turned into checks (plan 5).

Estimated lines outside tests, per stage, at 3d7d3271f:

| Stage | Added | Deleted |
| --- | --- | --- |
| `compiled-skeleton` | 650 | 20 |
| `contract-beside` | 470 | 190 |
| `contract-freeze` | 640 | 230 |
| `contract-guard` | 260 | 20 |
| `units-verify` | 350 | 620 |
| `plan-claims` | 520 | 40 |
| `regenerated-merge` | 660 | 5 |
| `single-stage` | 90 | 5 |
| `stage-start-claims` | 640 | 0 |
| `contract-liveness` | 430 | 110 |
| `doctrine` | 680 | 700 |

## Before this plan runs

1. `PLAN-agy-support`, plan 1 (`DONE-PLAN-tail-and-shape.md`) and plan 2 (`DONE-PLAN-verification-core.md`) are merged, and the installed binary is built from that tree: at d1f0d20c6 `loom --version` names the commit. If the daemon was running at the install, restart it. A stage session and the gate run the installed loom, hooks and skills, never the worktree's.
2. Every dependency deeper than two carries its reason under the stage's `dependency_why:`; no line of this file carries the marker of an earlier plan.
3. Each brief's code map names the commit it was read at. The rows a stage depends on were read again at d1f0d20c6; a row that still names 3d7d3271f or 62beb743c predates the three earlier plans. Every brief tells its worker to read its map again at the stage base and to anchor by symbol. When commits other than this plan's reach the main branch before the run, read the maps of the files they touch again.
4. Write the unit blocks of the fixture: `doc/plans/briefs/compiled-plans/units-verify/later-plan-unit-blocks.md` holds them as the authors of plans 4 and 5 sent them on 2026-12-20, and at d1f0d20c6 they still match those plans; if those plans change the form of their units before the run, update the file.
5. Run `loom plan verify --strict` on this file with the installed binary, then `loom plan verify --strict --dry-run` from a host shell. Expected in the dry run: the checks of a stage's own new files and names fail at the base (`after_stage` entries, test names not yet written); an environment failure or a timeout is a defect of the plan, and so is a search criterion that ends with exit code 2 (`expected exit code 1, got 2`), which the dry run lists among the expected notes. A dry run at d1f0d20c6 over an earlier form of the criteria showed no environment failure and no timeout, the whole suite included; criteria were added and changed since, so run it on this text.
6. Commit the plan and `doc/plans/briefs/compiled-plans/`. `loom run` refuses a plan that is not committed.
7. After this plan merges, the operator installs the result. Plans 4 and 5 then have their unit marker removed (the text `#after-plan-3# ` at the start of each unit line), are verified with the installed binary and committed. Before that verification their text needs these changes, because this plan builds something else than they expect:
   - Plan 4, `doc/plans/briefs/native-units-and-admission/dispatch/w6-executor-request-quiet.md`: it inserts `fill_queue` "after `first_agent_kind` returned `Some`", and stage `contract-beside` deletes that function. The anchor becomes: after the pre-spawn gates and the `load_freeze` check of `start_worktree_stage`, before the first `spawn_stage_agent(.., AgentKind::Implementation)`.
   - Plan 4, `doctrine/w1-orchestration-skill.md` step 7: the units section of the stage signal has no sentence "one worker per unit" and no owned-paths column; its columns are Unit, Lane, Waits for, Brief, Checks, and its heading paragraph says that the daemon refuses to start a held unit. Rewrite that paragraph and drop `start it` from the phrases the section may not hold.
   - Plan 4, `common.md` row N3.5, and plan 5, `common.md`, the row on `compiled-skeleton` and `units-verify`: overlapping `owns` are an error for two units of one stage unless one waits for the other through `after`, and for units of two stages unless one stage depends on the other.
   - Plan 4, `dispatch/w2-decide-checks.md`, `owned(owns, path)`: an `owns` entry may be a glob and is relative to the stage's `working_dir`. An entry with `*`, `?` or `[` matches as a glob, and every entry goes through `crate::plan::regenerated::from_root` first; `crate::plan::claims::paths::owned_by` holds the rule and is `pub(super)`: plan 4 re-exports it from `crate::plan::claims` as `pub(crate)` and writes no second matcher.
   - BLOCKING for plan 4, stage `dispatch`, before it is verified: its queue copies a unit's `owns` once from the plan and keeps them, while `loom stage units amend` changes them in the claims record. (1) `dispatch/w5-tick-place.md`, `fill_queue`: fill from `crate::unit_claims::effective_units(work_dir, stage)` in place of `stage.units`. (2) `dispatch/w4-tick-stage.md` step 2 and the port `held_units` of `dispatch/skeleton-surface.md`: the tick also reads the effective units and, where it applies the holds, sets the `owns` of each implement or lead entry that has not ended to the unit's effective `owns` (what a conflict added to a lead entry stays), so a release and a restart both refresh an existing queue. (3) `dispatch/w2-decide-checks.md`, `conflicting_unit`: of several entries that own the path a failure names, the owner is the last one in the order of `after`, never the first in queue order. (4) `scoped_review` and `stray_paths` read the refreshed `owns`. Tests to add there: a glob handed from one unit to a later one, a failure of a third unit that names that path, and the scoped review of a unit released by an amend.
   - BLOCKING for plan 4, stage `dispatch`, `dispatch/w2-decide-checks.md`, `run_verdict` rule 2 and its test `the_run_verdict_follows_its_five_rules`: a run whose every command was `Refused` has executed nothing and is not `Passed`. It gives the verdict `Undecided`, with the refusal reasons in the evidence, and the session decides; `Passed` needs at least one executed command and no failed one. `dispatch/w4-tick-stage.md` step 6 follows. This plan's lint warns about a whole-suite unit check in every standard stage, but a warning can be waved through and `loom test` refuses other commands too.
   - Plan 4, `claude-units/b-guard-shell.md` and its row in the plan: this plan raises no hook count in `loom/src/assets/tests/hooks.rs`, which compares with `LOOM_HOOKS.len()`; delete the clause that lowers it.
   - Plan 4, three shortened paths that the path claims refuse: `codex/limits_contract_tests.rs` and `web/node_modules` in the plan file (write `loom/src/codex/limits_contract_tests.rs` and `<worktree>/web/node_modules`), and `commands/status.rs` in `native-subagents/skeleton-surface.md` (write `loom/src/commands/status.rs`).
   - Plans 4 and 5: no contract of a stage behind a skeleton may name a symbol only its own stage creates (decision F3 refuses it at the freeze); check each contract against its skeleton.

## Decisions

The settled decisions of every stage are in `doc/plans/briefs/compiled-plans/common.md`: the unit schema, the stage map, what the plan needs from the earlier plans by name, and what it leaves for the later ones. Every brief starts from it.

Decisions taken by the authors beyond the program's index, each marked (M) there or here, which the operator may strike:

- The red proof runs in a checkout of the stage's base, one per stage, never shared (F1; the second checkout itself is the operator's decision of 2026-12-20).
- The contract writer is a companion session with `Stage.unit_record.contract_session`, never a subagent (K2, K3).
- Every unit is a worker, one-unit stages included (the unit schema). A one-unit stage costs one spawn on top of its session and lets the unit run on its own lane.
- Two units of one stage may own the same path when one waits for the other through `after`; the later unit is the path's owner (the unit schema, V1). Without it a handover inside a stage would need a second stage.
- `check` is a list of acceptance criteria; `facts` has defaults; a lane's provider must be licensed by the stage (the unit schema, V1).
- What a path claim is, measured on 35 briefs (P1); how a symbol is matched, the note for a name too common to scan, the 50-file summary (P5); a contract file and a harness path need no unit owner (P2).
- Regeneration runs in a temporary checkout with the provision snapshot, and its result is stored by the exact merge it resolves (R2, R4); the regenerated entries travel as an init snapshot and are not copied onto the stage record.
- The unit-claims record, the amend command and the two refusals for a held unit (C2 to C4).
- Acceptance 12 of the index (this plan's own text verified with every worker a unit) is replaced by a fixture contract over real unit blocks of plans 4 and 5 (V5): gates read the live plan file with the installed binary, so a stage cannot rewrite its own plan into a schema that binary does not know.
- A regenerated path may stand in a stage's `files:` and never in a unit's `owns:` (V1). The index's schema comment forbids both, while its acceptance 7 asks that two stages sharing only a regenerated path raise no overlap: with `files:` forbidden that case cannot be written, and the skip of V4 would never run.
- A symbol claim never counts a hit in the plan file, in its briefs, or under a contract, harness or regenerated path; a `changes` symbol another unit of the plan creates resolves at verify; a `waive` also clears a `creates` hit (P3, P4). Without these a committed plan refutes every symbol it creates and vouches for every symbol it misspells, and every plan with a skeleton stage is refused.
- The stage-start check reads the units and waives of every stage of the plan, not of the starting stage alone (C1), each with the claims amended in its own record applied; an amend checks every unit of its stage again, because it moves ownership (C3).
- A completion prints its held units through a function the skeleton declares and calls (C4): the printing code sits in a file that `contract-guard` edits beside `stage-start-claims`.
- In a one-stage plan the exemption from the whole-suite warning covers the stage's acceptance alone; a unit check that runs the suite still warns, and a suite criterion without `exclusive: true` warns (S2, S6).
- `owns` is relative to the stage's `working_dir`, as `files:` is; one function maps an entry to the repository root (the unit schema).
- Every edit under `web/` is made in `compiled-skeleton`, ahead of the data the later stages send, so the committed bundle is rebuilt once.
- `contract-beside` is four stages behind the skeleton, where the index proposed one at the first level: it shares the stage record with the skeleton, and the work does not fit one stage of workers of 30 minutes.

Decision of the operator on 2026-12-20 for plans written before units, in their words: "loom plan verify should reject them, but we should offer a 'migration' utility, if possible." They then asked for it as a skill. It is built as decision V6 of `common.md`:

- Verify keeps no reader of worker tables and prints, once per report, where the conversion is (stage `units-verify`, contract `old-form-plan-names-the-conversion`).
- The conversion is the reference `skills/loom-plan-writer/references/converting-worker-tables.md`, named in the skill's reference table (stage `doctrine`, contracts `conversion-reference-states-its-rules` and `verify-names-an-existing-reference`). It is a reference of the plan-writer skill and no skill of its own: a session that converts a plan needs that skill's unit rules, a reference costs one file and one table row, and a skill of its own costs a row in two mirrored catalog tables and a second load.
- It takes `id`, `owns`, `brief`, `lane` and `why` from a row, `after` only from an order the plan states, and `facts`, `check`, `creates` and `changes` only from what the text says. Where the text is silent it asks the author, and with nobody to ask it leaves the stage without units.
- It reaches any session that can read a file: `loom install-assets` installs loom's skills, which are embedded in the binary, and a person can follow the same file by hand.
- Revisit, for the operator: delete the reference, its row in the skill, the sentence in verify's error, the three contracts and the fixture `loom/tests/fixtures/old-form-plan/` when no plan with a worker table is left that anyone means to run (`rg -l 'Files owned' <plans directory>` in each project), at the earliest after plan 5 merges. loom cannot see the plan files of other installations, so no condition in code exists.

Limits the operator should know, each stated again where a reader meets it:

- The conversion of an old plan is a session following a text. Two conversions of one plan may differ, a passing verify does not show that an `after` is right, and this plan proves the text by a contract on its words and by one followed run on one fixture in `integration-verify`. The author's reading of the diff is the check on order.

- The contract writer has no reliable local build: it works in a worktree the implementers are editing, so its own compile loop is best effort and the freeze job at the base is its truth. The serial contract session also used to build in the stage worktree before the implementers started; now they pay the first build of the worktree themselves, beside the base checkout's build (stage `contract-freeze`, and the doctrine text for the writer).
- The write-deny on contract and harness paths covers literal paths for a Claude stage session and its subagents: the file tools for every one, Bash for those that exist when the session is spawned, because a deny on a missing path puts an empty read-only file at it in the worktree the contract writer works in. A path that appears later, a harness glob with a wildcard before its last segment, and Codex and agy units are held by the commit guard, which also puts a changed frozen file back, and by the freeze voiding itself when a bound file moved (decision F4, stage `contract-guard`).
- Two stages estimate more than 90 minutes on their critical path: `contract-freeze` about 120 and `units-verify` about 105. Each says why in its section.
- Sharing one base checkout between stages that start from one commit did not survive grounding: two stages behind one skeleton can add the same file, and one stage's test code can write ignored output another stage's red proof would read. It is one checkout per stage with contracts.

Each stage's section lists its planned edits of existing tests with the file, the edit and the owning worker, and the stage's INTEGRITY paragraph repeats them for the reviewers; the plan keeps no single table of them. A test that pins a stub of the skeleton is deleted by the stage that fills the stub, and its name is in no later stage's expected output.

This plan's own contracts are frozen by the installed binary, under the rule of the stage base: a build failure is red. Several of them name symbols that only their own stage's foundation step creates (the claims record types in `stage-start-claims`, the companion functions in `contract-beside`, the commit guard in `contract-guard`), so they would be refused under decision F3, which this plan builds for the plans after it. The rule F3 puts on an author is in the doctrine text: every symbol a contract of a stage behind a skeleton names exists in the skeleton, whole or as a stub.

YAML is authoritative where the prose and the YAML differ. This plan's own stages carry worker tables: the binary that runs it predates units.

## Execution Diagram

```mermaid
graph LR
    SK[compiled-skeleton] --> CB[contract-beside]
    SK --> CF[contract-freeze]
    SK --> CG[contract-guard]
    SK --> UV[units-verify]
    SK --> PC[plan-claims]
    SK --> RM[regenerated-merge]
    SK --> SS[single-stage]
    SK --> SC[stage-start-claims]
    CB --> CL[contract-liveness]
    CB --> DOC[doctrine]
    CF --> DOC
    CG --> DOC
    UV --> DOC
    PC --> DOC
    RM --> DOC
    SS --> DOC
    SC --> DOC
    CL --> DOC
    DOC --> IV[integration-verify]
    IV --> KD[knowledge-distill]
```

`compiled-skeleton`, then `contract-beside` & `contract-freeze` & `contract-guard` & `units-verify` & `plan-claims` & `regenerated-merge` & `single-stage` & `stage-start-claims` concurrently, `contract-liveness` after `contract-beside`, then `doctrine`, then `integration-verify`, then `knowledge-distill`.

## Environment inventory

| Need | Stages | State |
| --- | --- | --- |
| crates.io for `cargo` builds | every code stage, `integration-verify` | allowed (`sandbox.network.allowed_domains`) |
| `web/node_modules` for the web tests, the web bundle and `markdownlint-cli2` | `compiled-skeleton`, `integration-verify`, `knowledge-distill` | provisioned (`loom.provision`, `bun install --frozen-lockfile --ignore-scripts`) |
| The repository's commit hook (the format check, the maintainability test, the documentation build) | every stage | each stage's acceptance runs them (rule 9 of the settled decisions) |
| `bash` and `jq` for the hook test scripts | `stage-start-claims`, `contract-liveness` | host tools the hooks already need |
| A second checkout per stage for the red proof | stages of plans run after this one | built here, used by later plans; this plan's own stages freeze under the installed binary |
| Unix sockets, credentials, host daemons | none | not needed |

## Stages

### Stage: compiled-skeleton (unit types, regenerated paths, claim signatures, registrations)

The stage also gives every version 2 test fixture that a test validates one unit (workers w6-fixtures-src and w7-fixtures-tests, decision U7 of the settled decisions): stage `units-verify` makes a unit mandatory for a standard stage, and twenty-three fixture files hold such a stage with none (counted at d1f0d20c6). Seven workers stand in this stage, one more than the usual six: the two fixture workers touch only test fixtures, start beside the others and add nothing to the critical path.

Implements (stage:compiled-skeleton): decisions U1 to U6 of doc/plans/briefs/compiled-plans/common.md.

Purpose. The stage adds every name and every shared line that later stages of this plan would otherwise both edit. A plan gains three optional keys: `units` and `waive` on a stage, `regenerated` under `loom:`. The unit types (`UnitSpec`, `UnitFacts`, `RiskClass`, `WaivedPath`) and the ten lane words (`Lane`, with `as_str`, `provider`, `is_floor`) land in `loom/src/models/stage/units.rs`. The stage record carries a stage's units, waived paths and contract writer session id in one flattened sub-struct. `loom init` snapshots the regenerated entries, and a matcher answers whether a path is regenerated. The claim checks get their trait, types and signatures, with bodies that return an error holding `replaced by stage plan-claims`. Two `BusyOp` variants, their web enum entries and one state read directory (`unit-claims`) are registered once. Every edit this plan makes under `web/` is made here, the consumers bucket in two components and the optional stage key `contract_writer` that stage `contract-liveness` sends included, so the committed bundle `web/dist` is rebuilt once and no two stages conflict on it.

A plan without the new keys parses, serialises and runs as before. No code outside the stage's own tests calls the stubs, the matcher or the new variants yet.

Why this is its own stage. Stage Necessity Test: Q1 yes. `units-verify`, `plan-claims`, `regenerated-merge`, `single-stage` and `stage-start-claims` all compile against these types and signatures and would merge-conflict on `plan/schema/types.rs`, `models/stage/shared_fields.rs`, `busy.rs`, `busy-schema.ts` and `sandbox/settings.rs` if each added its own lines. Q2: no other stage writes these files. Q4: the work is about 28 files and 1,300 lines with tests; folded into a consumer stage it would push that stage past its time target. It depends on nothing and every other implementation stage depends on it.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| ------ | ---- | ---- | ----------- | -------------- | ---------- |
| w1-types | Unit types, Lane tables, the stage record, the two plan keys, the copy macro line, round-trip fixture (about 20 min) | codex sol (why: operator's lane choice) | loom/src/models/stage/units.rs, loom/src/models/stage/units_tests.rs, loom/src/models/stage/mod.rs, loom/src/models/stage/types.rs, loom/src/models/stage/defaults.rs, loom/src/models/stage/shared_fields.rs, loom/src/plan/schema/types.rs, loom/src/plan/schema/mod.rs, loom/src/plan/schema/tests/mod.rs, loom/src/plan/schema/tests/unit_keys_tests.rs, loom/src/fs/tests_stage_loading_round_trip.rs | pinned signatures of UnitSpec, UnitFacts, RiskClass, Lane, WaivedPath, UnitRecord; foundation lines of the main agent; written first | doc/plans/briefs/compiled-plans/compiled-skeleton/w1-types.md |
| w2-regenerated | Regenerated-path matching, the init snapshot writer and reader, the init call (about 15 min) | agy neon (why: operator's lane choice) | loom/src/plan/regenerated.rs, loom/src/plan/regenerated/tests.rs, loom/src/plan/schema/types_v2.rs, loom/src/plan/schema/types_v2_tests.rs, loom/src/commands/init/plan_setup.rs, loom/src/commands/init/tests.rs | pinned is_regenerated, matching, write_snapshot, read_snapshot; RegeneratedPath declared by the main agent | doc/plans/briefs/compiled-plans/compiled-skeleton/w2-regenerated.md |
| w3-claims | Claim-check trait, types and entry points with stub bodies that fail loudly (about 18 min) | agy neon (why: operator's lane choice) | loom/src/plan/claims/mod.rs, loom/src/plan/claims/tests.rs, loom/src/plan/mod.rs | pinned TreeView, GitTree, StageUnits, ClaimFailure, ClaimWarning, resolve_claims, unowned_consumers; starts after w1-types returns | doc/plans/briefs/compiled-plans/compiled-skeleton/w3-claims.md |
| w4-registrations | Two BusyOp variants, the web enum, the web side of the contract-writer flag, the unit-claims state read directory (about 20 min) | agy neon (why: operator's lane choice) | loom/src/orchestrator/busy.rs, loom/src/orchestrator/busy_tests.rs, loom/src/commands/status/web/schema_parity.rs, web/src/api/busy-schema.ts, web/src/lib/daemon-line-busy.test.ts, web/src/api/schema.ts, web/src/lib/format-activity.ts, web/src/lib/format-activity.test.ts, loom/src/sandbox/settings.rs, loom/src/sandbox/settings/tests.rs | pinned names Regeneration, UnitClaims, REGENERATION_CEILING_SECS, UNIT_CLAIMS_CEILING_SECS, directory unit-claims | doc/plans/briefs/compiled-plans/compiled-skeleton/w4-registrations.md |
| w5-seams | Contract writer session match, the unit-claims forget and its three calls, the held-units line of a completion and its two calls, the Consumers warnings bucket on every consumer, the plan-aware preflight entry and its call (about 25 min) | codex sol (why: operator's lane choice) | loom/src/stage_service/ownership.rs, loom/src/stage_service/ownership_tests.rs, loom/src/unit_claims/mod.rs, loom/src/unit_claims/tests.rs, loom/src/lib.rs, loom/src/commands/stage/state/loop_recovery/mod.rs, loom/src/commands/stage/state.rs, loom/src/commands/stage/skip_retry.rs, loom/src/commands/stage/state_host_job_tests.rs, loom/src/orchestrator/core/spawn_setup.rs, loom/src/commands/stage/complete_relay.rs, loom/src/commands/stage/complete.rs, loom/src/commands/stage/complete_held_tests.rs, loom/src/plan_check/report.rs, loom/src/plan_check/checks.rs, loom/src/plan_server/files/validate.rs, loom/src/plan_server/wire/files.rs, loom/src/plan_server/wire/files_tests.rs, loom/src/plan_server/files/tests/validate.rs, loom/src/plan_server/files/tests/doc.rs, loom/src/commands/plan/verify.rs, loom/src/commands/plan/verify/tests.rs, loom/src/commands/plan/verify/warnings_tests.rs, loom/tests/integration/plan_verify.rs, loom/src/plan/schema/validation/preflight_stage.rs, loom/src/plan/schema/validation.rs, web/src/plan/api/schema-files.ts, web/src/plan/api/schema-files.test.ts, web/src/plan/api/fixtures/files-validation.json, web/src/plan/api/fixtures/files-save-saved.json, web/src/plan/api/fixtures/files-save-invalid.json, web/src/plan/api/fixtures/files-doc-plan.json, web/src/plan/editor/validation-panel.test.tsx, web/src/plan/files/doc-heading-view.test.tsx, web/src/plan/editor/validation-panel.tsx, web/src/plan/files/plan/validation-list.tsx, loom/src/plan_server/wire/fixtures/files-doc-plan.json | pinned matches_any_attempt, forget, the five bucket sections(), push_stage_warnings_in_plan; starts after w1-types returns | doc/plans/briefs/compiled-plans/compiled-skeleton/w5-seams.md |
| w6-fixtures-src | One unit for every version 2 fixture stage under loom/src that a test validates, with the brief file where the fixture has a repository (about 25 min) | codex sol (why: operator's lane choice; each fixture builds its plan and repository differently, and no assertion may change meaning) | loom/src/commands/stage/complete_verification_v2_tests.rs, loom/src/orchestrator/adjudication/apply_contract_tests.rs, loom/src/orchestrator/adjudication/apply_freeze_refusal_tests.rs, loom/src/orchestrator/adjudication/verdict_freeze_refusal_tests.rs, loom/src/plan/schema/tests/v2_contract_lint_tests.rs, loom/src/plan/schema/tests/v2_lint_tests.rs, loom/src/plan/schema/tests/v2_oversized_stage_contract_tests.rs, loom/src/plan/schema/tests/v2_tests.rs, loom/src/plan/schema/validation/v2_lints/contracts_tests.rs, loom/src/plan/schema/validation/v2_lints/oversized_stage_tests.rs, loom/src/plan/tests/amendment_reachable.rs | the unit form and fixture_unit from w1-types; decision U7 | doc/plans/briefs/compiled-plans/compiled-skeleton/w6-fixtures-src.md |
| w7-fixtures-tests | The same for the fixtures under loom/tests (about 25 min) | codex sol (why: operator's lane choice; each fixture builds its plan and repository differently, and no assertion may change meaning) | loom/tests/adjudication_e2e/kinds.rs, loom/tests/doctrine_guard_contracts.rs, loom/tests/fixtures/plans/v2-environment-lints.md, loom/tests/fixtures/plans/v2-valid.md, loom/tests/fixtures/signal_replay/plan.md, loom/tests/foreground_timeout_contracts.rs, loom/tests/gate_dedup_contracts/support.rs, loom/tests/plan_environment_contracts.rs, loom/tests/plan_handoff_operator/common.rs, loom/tests/pressure_pipeline_contracts/support.rs, loom/tests/criteria_authoring_contracts/plans.rs, loom/tests/refusal_adjudication_contracts.rs | the unit form from w1-types; decision U7 | doc/plans/briefs/compiled-plans/compiled-skeleton/w7-fixtures-tests.md |

Order of work. The main agent writes the foundation (the `RegeneratedPath` type and its export, `LoomConfig.regenerated`, two module lines, two one-line files), then spawns w1-types, w2-regenerated and w4-registrations in one message. w3-claims and w5-seams start when w1-types returns, in wave 2 beside each other: w3 compiles against `UnitSpec` and `WaivedPath`, w5 reads `UnitRecord.contract_session`; w5-seams runs beside w2 and w4 if they have not returned; it also adds `push_stage_warnings_in_plan` in `preflight_stage.rs` and switches its one call in `validation.rs`, so stages single-stage and units-verify each edit only their own file. The main agent rebuilds `web/dist` after w4-registrations and w5-seams have both returned (both edit files the bundle is built from) and again after any later fix under `web/`. Longest chain: w1-types, then w3-claims. The first four rows are native units (w1-types on codex sol, the other three on agy neon): each brief pins signatures, steps, tests and check commands, so no decision is left open.

Risk-checklist walk (references/v2-contracts.md Section 2):

- Untrusted input: unit ids, lane words, keys and regenerated commands are plan text. This stage stores and matches them and prints none, so the control-character rule belongs to the stages that print. Unknown lanes, facts, risk words and keys fail with their name (contracts `an-unknown-lane-fails-naming-it`, `an-unknown-fact-or-key-fails-naming-it`). The snapshot writes a command holding quotes, a backslash and a newline through TOML serialisation (test `a_command_with_quotes_and_a_newline_round_trips`).
- Filesystem paths and symlinks: the matcher reads strings only, from the repository root, with a literal separator and a dropped leading `./` (`a_glob_matches_from_the_repository_root`, `a_leading_dot_slash_is_dropped`); the snapshot goes through `update_config` into the work directory. No other path is opened.
- Process I/O volume and scale: not touched. `GitTree` stores a root and runs nothing; plan-claims owns the git calls.
- Configuration propagation: `loom init` must call the snapshot writer. The init test reads the snapshot back for a plan with entries and for one without (`init_snapshots_the_regenerated_entries`), and contract `registrations-are-readable` covers the writer and reader.
- Lifecycle and concurrency: a second write replaces the first, an empty list removes the section, the provision section stays (`a_second_write_replaces_the_first`, `no_entries_removes_the_section`, `the_snapshot_leaves_the_provision_section_alone`). `contract_session` is runtime state: the round trip keeps it and the definition projection never carries it (`a_stage_record_round_trips_its_units`).
- Reachability from the entry point: `reachable` binds `write_snapshot` from `persist_run_records`; `wiring` names the macro line in `shared_fields.rs`, the init call, the sandbox directory string and the web enum string. The claim checks and the two busy operations have no caller until later stages, which `consumer_deferred` states. Contract `claim-stubs-fail-loudly` makes sure the stubs cannot pass for a real check meanwhile.
- External data correctness: the ten lane words are copied from `Lane::as_str` and from common.md; the lane-words contract and test `lane_strings_are_exactly_the_ten` hold the full list. Fixtures are Python, TypeScript and Rust flavoured, which proves no type reads an extension (`the_keys_parse_for_a_python_and_a_typescript_stage`).
- Check-then-use and rule scope: the Rust enum, the parity list and the web enum for `BusyOp` change together (`busy_op_wire_values_are_in_web_schema`, the new wire-name test). Both flatten directions of the copy macro are tested (`units_and_waive_survive_the_stage_file_round_trip`).

Expected critical path: contract session about 8 minutes, w1-types about 20, w3-claims about 18, then the gate and one review round about 15: about 60 minutes. w2-regenerated and w4-registrations finish inside w1's window.

Files of earlier plans this stage touches. Read at 62beb743c; read again at the stage base. `loom/src/fs/tests_stage_loading_round_trip.rs`: plan 1, stage `plan-shape`, adds a `dependency_why` line to `build_full_stage_definition`; w1-types adds its fields after that line and after `StageDefinition.dependency_why` in `plan/schema/types.rs`. `plan/schema/types.rs` sat at 354 lines; the new fields must keep it at or under 400. `orchestrator/busy.rs` and `sandbox/settings.rs` carry the agy plan's `AGY_LANE_PROBE_CEILING_SECS` and the 7-entry state read list at that commit. The four test files with literal counts (`busy_tests.rs`, `schema_parity.rs`, `sandbox/settings/tests.rs`, `tests_stage_loading_round_trip.rs`) change by listed edits only.

Left for the doctrine stage: none expected; no sentence a skill, template or signal states becomes false here, because nothing consumes the new keys yet.

Left for plan 5: nothing.

Left for stage plan-claims: delete the two loud stub tests in `plan/claims/tests.rs` and contract `claim_stubs_fail_loudly` when it fills the bodies.

Size estimate: about 98 files and the rebuilt web bundle, of which 23 are test fixtures that gain one unit each, the eight one-line module and predicate files of the foundation, and about 15 new files; about 1,900 lines including tests; four codex sol units and three agy neon units, two of the seven (codex sol) for the fixtures; six contracts in one file.

### Stage: contract-beside (contract writer beside the stage session)

Implements (stage:contract-beside): decisions K1 to K5 of doc/plans/briefs/compiled-plans/common.md.

Purpose. A version 2 standard stage with contracts and no freeze record starts two sessions in its worktree: the stage session first, then the contract writer. Today the writer runs alone and the stage session starts only after the freeze (`first_agent_kind` in `stage_spawn.rs`, the handover in `contract_phase.rs`, read at 62beb743c). The writer stays a `SessionType::Contract` session. It is tracked in a second map, `Orchestrator.contract_sessions`, beside `active_sessions`, and the stage record names it in `Stage.unit_record.contract_session` (declared by stage `compiled-skeleton`). The freeze retires the writer and spawns nothing. A writer that ends unfrozen is replaced under the existing budget of three, while the stage session is untouched. The writer owns its stage for the freeze relay and block through a kind-aware rule in `stage_service/ownership.rs`, which the relay inbox (`inbox_drain/apply.rs::require_owner`) uses too.

Why this is its own stage. Stage Necessity Test: Q1 yes. Stage `contract-liveness` calls `companion.rs` and reads the companion map, so this stage merges first. Q2: no other stage of this plan writes these files; `contract-freeze` edits `stage_service/contracts.rs` and `contract-guard` edits `verify/contracts/completion*.rs`, and both run beside this stage. Q4: adoption, coherence, exit and hang routing, the heartbeat file, the quiet predicate and phases are a second body of about the same size and go to `contract-liveness`.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| ------ | ---- | ---- | ----------- | -------------- | ---------- |
| b1-dual-spawn | Companion map and dual start, launch order, a writer launch that fails without blocking the stage, the tick that restores a missing writer, the three AgentKind call updates (about 30 min) | opus (why: two sessions of one stage under one admission lock; a launch failure of either must leave the other consistent) | loom/src/orchestrator/core/companion.rs, loom/src/orchestrator/core/orchestrator.rs, loom/src/orchestrator/core/stage_executor.rs, loom/src/orchestrator/core/stage_spawn.rs, loom/src/orchestrator/core/stage_spawn_signal.rs, loom/src/orchestrator/core/stage_preflight.rs, loom/src/orchestrator/core/spawn_publication_tests.rs, loom/src/orchestrator/core/spawn_publication_contract_tests.rs | pinned signatures of companion.rs; foundation stubs and field; calls spawn_on_stage_worktree and escalate_contract_phase of contract_phase.rs; names respawn_missing_writers for b2 | doc/plans/briefs/compiled-plans/contract-beside/b1-dual-spawn.md |
| b2-handover | Freeze retires the writer alone, writer replacement under budget, the writer's question, the manual tick, the reset (about 30 min) | codex sol (why: operator's lane choice; iteration over the nine serial-order tests) | loom/src/orchestrator/core/event_handler/contract_phase.rs, loom/src/orchestrator/core/contract_budget.rs, loom/src/orchestrator/core/event_handler/contract_phase_tests.rs, loom/src/orchestrator/core/event_handler/contract_phase_wait_tests.rs, loom/src/orchestrator/core/run.rs, loom/src/orchestrator/core/event_handler/stage_takedown.rs (one visibility change), loom/src/commands/stage/state.rs, loom/src/commands/stage/state_waiting_tests.rs, loom/src/verify/contracts/refusal.rs, loom/src/verify/contracts/refusal_tests.rs, loom/src/verify/contracts/refusal/writer_wait.rs (new) | companion.rs signatures compiled against the foundation stubs; b1's respawn_missing_writers wired into run.rs | doc/plans/briefs/compiled-plans/contract-beside/b2-handover.md |
| b3-insert-gate | Session tracking routes a contract session beside a live stage session; release and retry clear the writer's id (about 25 min) | agy neon (why: operator's lane choice; the stranded-block path and the dead-entry replacement rule break easily) | loom/src/orchestrator/core/session_lifecycle.rs, loom/src/orchestrator/core/stage_executor_tests.rs, loom/src/orchestrator/core/session_adoption_tests.rs, loom/src/models/stage/methods.rs, loom/src/models/stage/methods_tests.rs, loom/src/commands/stage/skip_retry.rs, loom/src/commands/stage/skip_retry_tests.rs | track_contract_session and live_contract_session signatures | doc/plans/briefs/compiled-plans/contract-beside/b3-insert-gate.md |
| b4-ownership | Writer ownership for the relay inbox, block and the filing of a refused freeze (about 25 min) | opus (why: security, the freeze admission and stale-session guards decide who may act on a stage) | loom/src/stage_service/ownership.rs, loom/src/stage_service/ownership_tests.rs, loom/src/stage_service/control_block.rs, loom/src/orchestrator/core/inbox_drain/apply.rs, loom/src/orchestrator/core/inbox_drain/tests_matrix.rs, loom/src/stage_service/control_block_agent_tests.rs, loom/src/daemon/server/self_service_tests.rs, loom/src/orchestrator/core/event_handler/freeze_refusal.rs, loom/src/orchestrator/core/event_handler/freeze_refusal_tests.rs, loom/src/stage_service/dispute_admission.rs, loom/src/daemon/server/dispute_freeze_refusal_tests.rs | matches_any_attempt from stage compiled-skeleton; Stage.unit_record.contract_session | doc/plans/briefs/compiled-plans/contract-beside/b4-ownership.md |

Order of work. The contract session writes and freezes `loom/src/orchestrator/core/event_handler/companion_contract_tests.rs` (with its `mod` line in `event_handler.rs`) and `loom/tests/contract_beside_contracts.rs` (about 25 minutes). The main agent then writes the foundation: `companion.rs` with the four pinned signatures and stub bodies that fail with `replaced by stage contract-beside`, the `contract_sessions` field and its constructor line, and two functions of `contract_phase.rs` made visible in `orchestrator::core`; from there on the lib tests compile with the frozen file in them. Wave 1 spawns b1, b2, b3 and b4 in one message. b2 and b3 compile against the stub signatures and run their tests once b1's bodies exist; b1 reports the name `respawn_missing_writers` and b2 wires it into `run.rs`. The longest chain is b1, then b2's test iteration. b1 and b4 run on opus; b2 runs as a codex sol unit and b3 as an agy neon unit by the operator's lane choice, although each piece edits a shared state machine and the tests iterate against fixtures.

Risk-checklist walk (references/v2-contracts.md Section 2):

- Untrusted input: session and stage ids reach `session_owns_stage_as` from the wire; `validate_id` stays before any path use (b4 brief). Contract `writer-owns-freeze-only-as-companion` covers a record of another stage and a cleared pointer; test `the_relay_owns_a_companion_writer` drives the relay inbox, the way a sandboxed writer's requests arrive.
- Filesystem paths and symlinks: one new file, `contracts/<stage>/writer-waiting`, written atomically and read bounded without following a symlink (b2 brief, step 9). The stage session and the writer share one worktree and one stage id; per-stage files keyed by stage id (heartbeat, hung latch) are `contract-liveness`'s.
- Process I/O volume and scale: not touched.
- Configuration propagation: the start order reads `load_freeze` and `needs_contract_writer` on every start. Test `needs_writer_only_while_unfrozen` sets and clears the freeze, and sets plan version 1 and a non-standard type.
- Lifecycle and concurrency: restart, retry, partial failure and two actors on one resource are this stage. Contracts `stage-session-starts-with-writer`, `freeze-retires-writer-only`, `dead-unfrozen-writer-replaced`; tests `writer_launch_failure_keeps_stage_session`, `a_writer_that_never_starts_reaches_human_review`, `stage_launch_failure_launches_no_writer`, `a_live_writer_is_tracked_and_not_doubled`, `a_missing_writer_of_a_waiting_stage_keeps_the_wait`, `a_stage_that_left_executing_gets_no_writer`, `manual_tick_retires_a_frozen_writer`, `retire_contract_session_clears_both_handles`, `release_session_clears_the_writer_too`, `retry_clears_contract_session`, `a_held_admission_lock_defers_a_replacement_without_charging_it`, `a_second_live_contract_session_is_refused` and `a_writers_answer_does_not_end_the_stage_sessions_wait`.
- Reachability from the entry point: `reachable` binds `needs_contract_writer` from `start_worktree_stage`, `retire_contract_session` from `on_contract_phase_finished` and `respawn_missing_writers` from `run_tick`; `wiring` names the consumers. Contract `stage-session-starts-with-writer` drives the start.
- External data correctness: the session record shapes are the tree's; the contract session reads the existing fixtures of `contract_phase_tests.rs` and a Python and a TypeScript flavoured plan, so no step reads a toolchain.
- Check-then-use and rule scope: the ownership rule applies one term to a sibling case. `owns_stage_as` takes the Contract term through either pointer and every other kind through `stage.session`; `matches_attempt` stays for dispute and crash. Tests `stage_session_never_owns_as_contract`, `a_contract_record_on_either_pointer_owns_as_contract`, `a_contract_session_may_block_its_stage_but_not_dispute`.

Planned edits of existing tests (read at 62beb743c; each worker reads its file again at the base):

| Test | File | What changes | Worker |
| ---- | ---- | ------------ | ------ |
| contract_session_spawns_before_stage_session | loom/src/orchestrator/core/event_handler/contract_phase_tests.rs | renamed stage_session_starts_with_writer; both slots filled | b2-handover |
| contract_phase_finished_spawns_stage_session | same | renamed contract_phase_finished_retires_writer_only | b2-handover |
| manual_handover_without_writer_identity_starts_implementer | same | renamed manual_release_of_an_unlaunched_writer_keeps_the_stage_session | b2-handover |
| manual_tick_hands_a_frozen_contract_phase_to_the_implementer | same | renamed manual_tick_retires_a_frozen_writer; both slots filled, the frozen writer released | b2-handover |
| auto_mode_tick_leaves_the_handover_to_the_monitor | same | renamed auto_mode_leaves_the_retirement_to_the_monitor | b2-handover |
| contract_writer_ceiling_handoff_continues_as_contract_writer, contract_session_exit_without_freeze_respawns, a_held_admission_lock_defers_a_replacement_without_charging_it | same | assert the companion slot, stage session untouched | b2-handover |
| a_dead_contract_writer_of_a_waiting_stage_is_replaced | loom/src/orchestrator/core/event_handler/contract_phase_wait_tests.rs | the stage stays parked | b2-handover |
| a_refused_writer_waits_with_the_plain_reason, a_frozen_writer_is_left_executing_for_its_handover | loom/src/commands/stage/state_waiting_tests.rs | become a_refused_or_frozen_writer_leaves_the_stage_executing | b2-handover |
| only_a_frozen_contract_writer_stands_frozen, an_implementation_session_is_never_a_frozen_writer | loom/src/verify/contracts/refusal_tests.rs | deleted with the `Standing` rule they pin | b2-handover |
| insert_active_session_refuses_to_evict_a_live_entry | loom/src/orchestrator/core/stage_executor_tests.rs | stage-session case kept; two new tests | b3-insert-gate |
| a_live_contract_session_is_adopted_for_a_v2_standard_stage | loom/src/orchestrator/core/session_adoption_tests.rs | the last assertion reads the companion map | b3-insert-gate |
| a_contract_session_may_block_its_stage_but_not_dispute | loom/src/daemon/server/self_service_tests.rs | stage session separate from the writer | b4-ownership |
| three calls of mark_agent_executing | loom/src/orchestrator/core/spawn_publication_tests.rs, spawn_publication_contract_tests.rs | gain the AgentKind argument | b1-dual-spawn |

Contracts: `stage-session-starts-with-writer`, `freeze-retires-writer-only`, `dead-unfrozen-writer-replaced` and `writer-owns-freeze-only-as-companion` in `loom/src/orchestrator/core/event_handler/companion_contract_tests.rs`, inside the crate because the two session maps, the event handlers and the ownership rule are crate-private and no public entry raises a contract event for a companion before stage `contract-liveness`; `writer-question-parks-writer-only` in `loom/tests/contract_beside_contracts.rs`, because it runs the built `loom stage waiting` and `loom stage resume` as the question hooks do. One writer. Python and TypeScript flavoured plans are built in code. The completion wording for a stage whose writer is still out lives in `verify/contracts/completion.rs`, owned by stage `contract-guard`; this stage carries no contract on it.

Expected critical path: contracts 25, slowest worker b1 30, logic probe 10, review round with fixes 15, gate 10: 90 minutes.

What this stage leaves to the next: after a daemon restart nothing here judges a companion writer (`recover_current_sessions` reads `stage.session` alone, and the seven tests of `contract_budget_tests.rs` pin that path unchanged), and the monitor raises no contract event for a writer named by `contract_session` (`monitor/detection.rs`). Both are `contract-liveness`'s; no run uses the merged build between the two stages.

Files of earlier plans this stage touches. `ownership.rs` and `ownership_tests.rs` gain `matches_any_attempt` from stage `compiled-skeleton` (worker w5-seams); b4 uses it and never defines it. `verify/contracts/refusal.rs` (366 lines) loses its `Standing` rule and gains one module line (b2); `refusal/static_return.rs` beneath it is `contract-freeze`'s. `commands/stage/state/loop_recovery/mod.rs` and `skip_retry.rs` carry that stage's `unit_claims::forget` calls (`state.rs` lost its `results::forget` call to the first); b2 (`state.rs`) and b3 (`skip_retry.rs`, `methods.rs`) each clear `contract_session` beside `session`. `stage_spawn.rs` is 358 lines (d1f0d20c6): deleting `first_agent_kind` takes about 36 off and the kind routing adds about 35, so it ends near 360 and needs no split; `inbox_drain/apply.rs` is at 395 and takes one import and no added branch; `Orchestrator::new` stands at exactly 50 lines, so the foundation frees one before it adds the map; `spawn_stage_agent` and `mark_agent_executing` are close to 50 lines each, so b1 puts the kind branches in helpers. `event_handler/stage_takedown.rs` gains one visibility change (b2): the takedown of the writer must not cancel the stage session's host jobs and `loom test` jobs. `event_handler/freeze_refusal.rs` and `stage_service/dispute_admission.rs` name the writer through `stage.session` today (read at d1f0d20c6), so a refused freeze would never be filed once the writer is a companion; b4 changes both. Files read only, owned by sibling stages: `stage_service/contracts.rs` and `contracts_tests.rs` (contract-freeze), `verify/contracts/completion.rs` (contract-guard), `monitor/{detection,session_events}.rs` and `session_adoption.rs` (contract-liveness).

Left for the doctrine stage: five sentences this stage makes false. In `loom/src/orchestrator/signals/contract/rules.rs`: rule 3, `rg -F "Every contract test must fail now, before the implementation exists"`, and rule 4, `rg -F "implementation session after you"`. In `loom/src/orchestrator/signals/contract.rs`: `rg -F "The implementation session after you builds this"`. In `loom/src/orchestrator/signals/v2_section.rs`: `rg -F "A contract session wrote these tests and froze them before you started"` and `rg -F "which is before any implementation"`.

Left for plan 5: documentation that names `first_agent_kind`, `hand_off_frozen_contract_phases` or the `Standing` rule (all gone here); knowledge sections that describe the serial contract phase.

Size estimate: production +470 / -190 lines; tests +640 / -290 lines.

### Stage: contract-freeze (red proved at the stage's base)

Dependencies: compiled-skeleton. The code maps of w1, w3 and w5 were read at d1f0d20c6, those of w2 and w4 at 3d7d3271f and checked at d1f0d20c6; each worker reads its map again at the stage base.

**Purpose.** The freeze job proves each contract red in a kept checkout of the stage's merge base instead of the worktree the implementers write in (F1). It reads each contract and harness file once, hashes the bytes, lays those same bytes over the checkout together with loom's derived scaffold edits, runs the contracts there, checks that no run changed them, restores the checkout, and re-hashes the worktree files: a file that moved voids the freeze (F2). Edits elsewhere in the worktree neither refuse nor void it: the request carries the stage base and a digest of the writer's files on every route, so the writer's next call follows the running job, after a commit of the stage session too; the scaffold is judged in the checkout; and the format gate counts a failure only when it names a bound file. A contract whose run at the base is `build_failed` is refused when some dependency is a standard stage, and the refusal returns to the writer with a bounded, control-stripped output tail and counts with the static returns (F3).

The base checkout is one per stage, keyed by stage and base, with a cache of its own. It is never shared between stages: two stages behind one skeleton can add the same file, and one stage's test code can write ignored output another stage's red proof would read. It is never the checkout `loom check --at-base` keeps, and it never reads the stage's own cache, which the implementers write. It reuses the read-only host seeds the stage cache already offers. Cost, per class of ecosystem: a dependency install where dependencies live in the checkout, a module or package download where no host seed exists, a compile of the dependencies where the build output lives in the checkout. It is paid once per stage with contracts, beside the implementers, and is warm for a later freeze of the same stage at the same base. Lost: the serial contract session used to build in the stage worktree before the implementers started, so their first build was warm; now the implementers pay the first build of the worktree themselves, beside the base checkout's build.

**Why its own stage.** Its files are shared with no other stage of this plan: `host_verify/freeze*.rs`, `stage_cache/base_checkout.rs`, `stage_cache/cleanup.rs`, `verify/contracts/freeze*`, `stage_service/contracts*.rs`. Contract-guard (F4, F5) reads the freeze record and runs beside this stage. This stage holds the base run, the job's binding, the request's binding, the F3 rule and the extractions: five workers of 25 to 30 minutes, too much for one stage together with the guard. The freeze submission check uses `matches_any_attempt`, which stage compiled-skeleton builds.

**Workers.**

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| ------ | ---- | ---- | ----------- | -------------- | ---------- |
| w1-extract | Alone in the first wave: the contract-run loop out of host_verify/freeze.rs into freeze_run.rs, check_reports out of stage_service/contracts.rs into contracts_check.rs, gate_outcome split out of format_outcome, all three without a behaviour change; and the format gate blames only files it is told were written. It returns before the others start and hands the files it moved code between to the workers whose rows list them (about 25 min) | agy neon (why: operator's lane choice) | loom/src/host_verify/freeze_format.rs, loom/src/verify/contracts/format_gate.rs, loom/src/verify/contracts/format_gate_tests.rs, loom/tests/completion_gates_contracts.rs, loom/src/host_verify/mod.rs, loom/src/stage_service/mod.rs | the moved-to files declared by the foundation; the written parameter of format_problems, added there with every call | doc/plans/briefs/compiled-plans/contract-freeze/w1-extract.md |
| w2-base | The freeze base checkout: third parent directory, provisioning, overlay, scaffold edits, the check for files a run changed, restore, removal at stage cleanup, seatbelt deny (about 30 min) | opus (why: writer-authored code runs on the host in a kept checkout; the overlay must carry no implementer byte and the checkout must never be the one --at-base keeps) | loom/src/host_verify/freeze_base.rs, loom/src/host_verify/freeze_base_lay.rs, loom/src/host_verify/tests_freeze_base.rs, loom/src/host_verify/child_base.rs, loom/src/stage_cache/base_checkout.rs, loom/src/stage_cache/base_checkout_tests.rs, loom/src/stage_cache/cleanup.rs, loom/src/stage_cache/cleanup_tests.rs, loom/src/verify/criteria/confine_seatbelt.rs, loom/src/verify/criteria/confine_seatbelt_network_tests.rs | pinned FreezeCheckout, Overlay, read_overlays and ensure_freeze_dirs signatures (stubs in the foundation) | doc/plans/briefs/compiled-plans/contract-freeze/w2-base.md |
| w3-binding | The job half of F2 and the job flow of F1: one byte set read, run and bound; the contracts run in the base checkout with its own cache; the scaffold judged there; the format gate over the bound files (about 30 min) | opus (why: three byte sets must stay one set, the bytes read, run and bound, while implementers write in the same worktree) | loom/src/host_verify/freeze.rs, loom/src/host_verify/freeze_prepare.rs, loom/src/host_verify/freeze_run.rs, loom/src/host_verify/tests_freeze.rs, loom/src/host_verify/tests_freeze_static.rs | FreezeBinding and RunRules from the foundation; pinned FreezeCheckout, read_overlays, check_contract_files, bound_path_forms, has_base and freeze_digest signatures; the files w1 filled | doc/plans/briefs/compiled-plans/contract-freeze/w3-binding.md |
| w4-rule | F3: has_base from the dependencies, the new arm of judge_run, the second line of check_reports; which finished runs return to the writer and which are filed; the rewritten tests that pin build_failed as red (about 30 min) | codex sol (why: operator's lane choice; rewrites tests that pin today behaviour across four test files and iterates on them) | loom/src/verify/contracts/mod.rs, loom/src/verify/contracts/freeze.rs, loom/src/verify/contracts/freeze/prepared.rs, loom/src/verify/contracts/freeze_red_contract_tests.rs, loom/src/verify/contracts/freeze_environment_tests.rs, loom/src/stage_service/contracts_check.rs, loom/src/host_verify/freeze_refuse.rs, loom/src/host_verify/freeze_memo.rs, loom/src/host_verify/tests_freeze_memo.rs, loom/src/host_verify/tests_freeze_refusal.rs | pinned judge_run, RunRules and has_base; the mark constants; contracts_check.rs as w1 filled it; the job file shape of w3-binding | doc/plans/briefs/compiled-plans/contract-freeze/w4-rule.md |
| w5-request | The request half of F2: freeze_digest on every route a request takes, the wait that follows a request while implementers write, the narrow checks of the writer files, the submission check by matches_any_attempt, a freeze that leaves a stage session's wait alone (about 30 min) | codex sol (why: operator's lane choice; a wrong digest on one route fails every live freeze while unit tests pass, and three layers of tests change) | loom/src/host_verify/digest.rs, loom/src/host_verify/wait.rs, loom/src/host_verify/tests_wait_freeze.rs, loom/src/verify/contracts/freeze_site.rs, loom/src/verify/contracts/changes.rs, loom/src/verify/contracts/changes_tests.rs, loom/src/stage_service/contracts.rs, loom/src/daemon/server/contracts_tests.rs, loom/src/commands/stage/contracts/freeze.rs, loom/src/commands/stage/contracts/freeze_tests.rs, loom/src/commands/stage/contracts/freeze_choices_tests.rs, loom/src/commands/stage/contracts/freeze_follow_tests.rs, loom/tests/host_verification_e2e.rs | FreezeBinding from the foundation; pinned freeze_digest, check_contract_files and bound_path_forms; matches_any_attempt from stage compiled-skeleton | doc/plans/briefs/compiled-plans/contract-freeze/w5-request.md |

No path sits in two rows. w1-extract runs alone in the first wave: it moves code between files that the rows of w3-binding, w4-rule and w5-request list, and returns before the others start; its own row holds the files no later worker edits. The signatures whose callers and definitions sit in different rows are changed by the main agent with every call site in the foundation step; four test files hold nothing but such calls and are the main agent's: `loom/src/verify/contracts/freeze_unresolved_contract_tests.rs`, `loom/src/verify/contracts/freeze_unresolved_guard_tests.rs`, `loom/src/testrun/adapters/bun_test.rs`, `loom/src/commands/stage/contracts/freeze_run_dir_tests.rs`. The contract session is no worker row.

**Order of work.** Foundation by the main agent: module declarations with empty files, `FreezeBinding` with its digest, the mark constants and `RunRules` written whole, panicking stubs of `FreezeCheckout`, `Overlay`, `read_overlays`, `has_base`, `ensure_freeze_dirs`, `freeze_digest`, `check_contract_files` and `bound_path_forms`, and the new parameters with every call. Wave 1: w1-extract. Wave 2: w2-base, w3-binding, w4-rule, w5-request together; none can run the job tests before the stubs of the others are gone, so the main agent runs them when the wave is back. It then deletes `check_site_changes`, `check_changes`, `FreezeInputs`, `written_paths` and `declared_paths` from `verify/contracts/freeze.rs`, which no caller has left, and with them the field `ScaffoldCheck.paths` and `edit_paths` of `verify/contracts/collection/mod.rs`, whose last readers they were, and the field's two uses in `collection/tests.rs`. Then `loom check contract-freeze --static`, the logic probe, one review round, the gate.

**Planned edits of existing tests.**

| Test | File | What changes | Owner |
| ---- | ---- | ------------ | ----- |
| freeze_handler_refuses_changes_outside_contracts_and_harness | loom/src/daemon/server/contracts_tests.rs | becomes freeze_ignores_changes_outside_contracts_and_harness (Rust and Python files) | w5-request |
| freeze_handler_refuses_a_scaffold_edit_beyond_the_declaration | loom/src/daemon/server/contracts_tests.rs | becomes a_scaffold_file_an_implementer_edited_does_not_refuse_the_freeze | w5-request |
| freeze_handler_refuses_a_chain_the_diff_accepts_but_the_chain_check_refuses | loom/src/daemon/server/contracts_tests.rs | deleted; the job test a_harness_file_that_breaks_the_module_chain_refuses_the_run (w3-binding) takes its place | w5-request |
| freeze_handler_refuses_a_planted_fifo | loom/src/daemon/server/contracts_tests.rs | becomes freeze_handler_refuses_a_fifo_at_a_harness_path; a FIFO elsewhere no longer refuses | w5-request |
| freeze_handler_ignores_a_repointed_git_file | loom/src/daemon/server/contracts_tests.rs | the freeze is taken; the foreign filter still never runs | w5-request |
| freeze_handler_takes_a_waiting_stage_back_to_executing | loom/src/daemon/server/contracts_tests.rs | becomes a_freeze_leaves_a_waiting_stage_waiting | w5-request |
| freeze_rejects_non_contract_changes, a_chain_the_diff_accepts_but_the_chain_check_refuses_is_refused | loom/src/commands/stage/contracts/freeze_tests.rs | deleted | w5-request |
| a_function_in_the_created_module_root_is_refused, an_edit_beyond_the_declaration_is_refused | loom/src/commands/stage/contracts/freeze_tests.rs | become an_edit_beyond_the_declaration_is_accepted | w5-request |
| pending_request_id_names_the_state_a_call_would_follow, and the fixture of every freeze site | loom/src/host_verify/tests_wait_freeze.rs, loom/src/commands/stage/contracts/freeze_choices_tests.rs, loom/src/commands/stage/contracts/freeze_follow_tests.rs | the last step edits the contract file; the fixtures save a stage record | w5-request |
| a_contract_that_never_ends_is_stopped_by_the_job_deadline | loom/tests/host_verification_e2e.rs | its request takes freeze_digest | w5-request |
| a_tree_changed_before_the_run_is_an_error | loom/src/host_verify/tests_freeze.rs | becomes a_request_binding_that_differs_from_the_job_binding_is_refused | w3-binding |
| a_contract_that_edits_a_harness_file_while_it_runs_is_an_error | loom/src/host_verify/tests_freeze.rs | becomes a_contract_run_that_changes_a_bound_file_is_refused | w3-binding |
| every freeze request and job file built in a test | loom/src/host_verify/tests_freeze.rs, loom/src/host_verify/tests_freeze_static.rs | the request takes freeze_digest; the job file holds the binding | w3-binding |
| passed_job; a_commit_after_a_passing_run_records_a_refusal | loom/src/host_verify/tests_freeze_refusal.rs | the job file holds the binding; the second becomes a_commit_after_a_passing_run_is_still_frozen | w4-rule |
| a_compiler_rejection_is_an_accepted_red | loom/src/verify/contracts/freeze_red_contract_tests.rs | red without a base, refused with a base | w4-rule |
| a_build_failure_stays_an_accepted_red_even_with_a_marker_in_its_output | loom/src/verify/contracts/freeze_environment_tests.rs | the same two cases | w4-rule |
| a_compile_rejection_is_not_warned | loom/src/verify/contracts/freeze/prepared.rs | the same two cases | w4-rule |
| import of PreparedContract | loom/src/host_verify/tests_freeze_static.rs | one import line | w1-extract |
| problems_for; the format_problems call of a formatter test; freeze_refuses_a_contract_file_that_fails_the_formatter_check | loom/src/verify/contracts/format_gate_tests.rs, loom/tests/completion_gates_contracts.rs, loom/src/commands/stage/contracts/freeze_tests.rs | name the written file; no assertion changes | w1-extract |
| every call of judge_run, judge_prepared_result*, run_prepared and format_problems in tests | loom/src/verify/contracts, loom/src/commands/stage/contracts, loom/src/testrun/adapters/bun_test.rs | the new argument | main agent, in the foundation |
| sharing tests of tests_freeze_memo.rs | loom/src/host_verify/tests_freeze_memo.rs | unchanged | w4-rule |

A new struct field would give `JobRecord` about fifty literal construction sites outside every worker's list, so none is added: the request carries the binding as a digest in the existing `tree_digest` string. The relay route computes that string in `host_verify/wait.rs`, the socket route in `commands/stage/contracts/freeze.rs`: both call `freeze_digest` and name the stage base as the request's `head`, because the three places that match a request with a job compare `head` as well; the first contract takes its request from the relay route.

**Risk-checklist walk (v2-contracts section 2).**

1. Untrusted input: overlay paths with `..`, absolute paths, NUL; build output quoted back to the writer with control characters. Covered by `overlay_refuses_an_escaping_path` and `build_failed_refused_with_base` (output stripped).
2. Filesystem paths and symlinks: no-follow reads of the worktree, no-follow writes in the checkout, a link at a parent. Covered by `overlay_refuses_a_link` and `freeze_dirs_survive_an_at_base_run`.
3. Process I/O volume: the output tail is cut at 40 lines and 4000 bytes; a contract with large output is covered in `build_failed_refused_with_base`.
4. Configuration propagation: the provision snapshot, the stage's confinement and the checkout's own cache reach the base checkout run; `passes_on_worktree_fails_at_base_is_red` fails when the run ignores the checkout, `the_contracts_run_with_the_freeze_cache` when it takes the stage's cache. The operator's own git excludes reach neither side of the request digest (`harness_files_ignore_the_operators_global_excludes`).
5. Lifecycle and concurrency: a bound file edited during the run (`a_moved_bound_file_voids_the_freeze`), restore on every exit (`restore_leaves_a_clean_checkout`), a second freeze at the same base, a daemon restart (dirty checkout rebuilt cold, no new code), an implementer writing while the writer polls (`a_second_freeze_call_follows_the_request_after_an_edit_elsewhere`), a first build that outlasts the 300 s of one contract run (`a_timed_out_contract_run_is_returned_for_a_rerun`: the checkout keeps its build output).
6. Reachability: `freeze_binds_only_writer_files` takes its request from `wait_or_request`, the function a session's `loom stage contracts freeze` calls, and runs and applies the job; `reachable` and `wiring` entries name the job's calls.
7. External data correctness: build output shapes of cargo, pytest and go are taken from each adapter's own tests; fixtures come from real runner output.
8. Check-then-use: the bytes read are the bytes run and bound (`overlay_writes_the_bytes_read`, `the_bytes_run_are_the_bytes_bound`), and stay so between two contracts of one run (`a_contract_run_that_changes_a_bound_file_is_refused`); the rule scope of F3 is the standard-stage dependency, tested with and without (`build_failed_is_red_without_one`).

Fixtures that are not Rust sit beside the Rust ones: a pytest collection error and a go build error beside a cargo compile error, in the contracts and in the tests of w2, w3 and w4; w1 and w5 test Python paths beside Rust ones.

**Expected critical path.** Contracts 25, w1 25, w3 30 (w2, w4 and w5 beside it), logic probe 10, review with fixes 20, gate 10: about 120 minutes. That is 30 over 90. It cannot be cut: w3 starts after w1 because both edit `freeze.rs`; the request half is already a worker of its own (w5) and runs beside w3; and splitting w3 further would put the read, the run and the bind of one byte set in two sessions.

**Earlier-plan files touched.** `host_verify/**`, `verify/contracts/**` and `stage_service/contracts.rs` are changed by plans 1 and 2 and the agy plan; every worker reads its map again at the stage base. `matches_any_attempt` is built by compiled-skeleton; `session_owns_stage_as` is edited by contract-beside. If plan 2 changed `provision_kept_checkout` or `BaseCheckout::kept`, w2 calls them as they stand.

**Left for the doctrine stage.** Contract signal rule 3 (`A compile or collection failure counts as failing`, in `loom/src/orchestrator/signals/contract/rules.rs`), the plan-writer v2 contract reference: a contract that names a symbol only its own stage adds cannot freeze behind a standard stage, and a freeze-refusal dispute can only amend or drop it. The contract signal's rule 8 ("The freeze checks that you changed only contract files, harness files and the scaffold edits") is false after F2: the freeze reads the writer's files and nothing else. The doc comment on `build_failed` in `loom/src/stage_service/mod.rs` is code and is corrected in this stage, by the main agent once the workers have returned.

**Left for plan 5.** the whole-tree digest of a freeze has no caller left; `host_verify/digest.rs` stays, for checks, completions and trials.

**Size.** Production +640 / -230, tests +720 / -190.

### Stage: contract-guard (commit guard, write-deny and the unfrozen check)

Purpose. A stage session never has a reason to write a contract or harness file: the contract writer does. This stage makes that a refusal. The daemon refuses a stage-session `loom stage commit` that touches a contract file or a harness path before the stage's freeze record exists, and after the freeze refuses one that changes (or deletes) a frozen file, names the contract dispute route and puts the frozen copy back in the worktree. The stage session's settings deny it writes to the stage's contract files and literal harness paths for the whole stage: the file tools for every such path, Bash for the paths that exist when the session is spawned. A full check of a standard stage that lists contracts and has no freeze record fails with "contracts are not frozen", and the completion refusal tells the stage session that the writer is still working.

The deny is fixed per process, so it holds for the whole stage and is never lifted at the freeze. The Bash layer leaves out a path that does not exist at the spawn: the runtime would mount over it, which puts an empty read-only file at that path in the shared worktree and stops the contract writer from creating it, or covers a missing package directory the implementers are to fill. `loom stage contracts restore` runs inside the session's sandbox and cannot write a denied file, and a codex or agy unit, which no deny covers, can change one; so the commit guard, in the daemon, is also what repairs a drifted file. The deny covers literal paths only: a harness glob with a wildcard before its last segment is not covered, and the native boundary's protected list takes plain worktree entry names, so Codex and agy units are covered by the commit guard alone (read at 62beb743c, with `mounts.rs` and `linux_home.rs` left unedited). The freeze voids itself when a bound file moved (stage contract-freeze).

Why this is its own stage. It depends on `compiled-skeleton` alone and runs beside `contract-freeze` and `contract-beside`. It shares no file with them: its files are the inbox drain's commit preparation, the sandbox capsule's deny list and its session settings, and the completion and check call sites. Folded into contract-freeze it would add three more workers to a stage that already holds the base run, the binding rescope and the F3 rule.

Workers (g1 and g2 run on opus, and g3 is an agy neon unit by the operator's lane choice; each states a reason, and g3 edits three call sites that plans 1 and 2 rewrite). Every row owns at least two paths, so no four rows own one path each:

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| ------ | ---- | ---- | ----------- | -------------- | ---------- |
| g1-commit | Commit guard: refuse a stage-session commit that touches a contract or harness path before the freeze, or changes a frozen file after it, and then put the frozen copy back in the worktree; the message of loom stage contracts restore for a session that may not write (about 30 min) | opus (why: security boundary between the party that writes a test and the party that must pass it) | loom/src/orchestrator/core/inbox_drain/commit_guard.rs, loom/src/orchestrator/core/inbox_drain/commit_guard_tests.rs, loom/src/orchestrator/core/inbox_drain/commit.rs, loom/src/commands/stage/contracts/restore.rs, loom/src/commands/stage/contracts/restore_tests.rs | pinned guard_stage_commit signature (git handle, the parent and the tree to commit); load_freeze, FrozenFile, is_contract_or_harness, read_frozen and restore_no_follow at the stage base | doc/plans/briefs/compiled-plans/contract-guard/g1-commit.md |
| g2-deny | Stage-session deny of contract files and literal harness paths for the whole stage: the file tools for every such path, Bash for those on disk at the spawn (about 25 min) | opus (why: sandbox confinement of a session process; a wrong path form opens or closes the wrong tree) | loom/src/sandbox/control_surfaces/session_denies_contracts.rs, loom/src/sandbox/control_surfaces/tests_contract_denies.rs, loom/src/sandbox/control_surfaces/session_denies.rs, loom/src/sandbox/control_surfaces.rs, loom/src/orchestrator/terminal/launch/session_settings.rs, loom/src/orchestrator/terminal/launch/tests_session_settings.rs, loom/src/orchestrator/terminal/launch/prepare/host.rs, loom/src/orchestrator/terminal/launch/prepare/host/roots.rs (new), loom/src/orchestrator/terminal/launch/tests_capsule_routes.rs | pinned deny_contract_paths and ContractPaths; capsule_denies; CapsuleRequest construction sites; host.rs is at 400 lines and three helpers move to roots.rs first | doc/plans/briefs/compiled-plans/contract-guard/g2-deny.md |
| g3-unfrozen | A full check of a stage with contracts and no freeze record fails and says so; the completion refusal tells the stage session the writer is still working; a completion of an unfrozen stage is refused with that text before the worktree is tested for being clean, in the session and at the daemon, and queues no job (about 30 min) | agy neon (why: operator's lane choice; one decision stands at two call sites that plans 1 and 2 rewrite, so the change is written by symbol as a condition on what they leave) | loom/src/verify/contracts/completion_unfrozen.rs, loom/src/verify/contracts/completion_unfrozen_tests.rs, loom/src/verify/contracts/completion.rs, loom/src/verify/contracts/completion_tests.rs, loom/src/host_verify/child_contracts.rs, loom/src/host_verify/tests_child_contracts.rs, loom/src/commands/verify.rs, loom/src/orchestrator/core/inbox_drain/complete.rs, loom/src/orchestrator/core/inbox_drain/complete_tests.rs, loom/src/commands/stage/complete_relay.rs, loom/src/commands/stage/complete_relay_tests.rs | pinned unfrozen_check; runs_in_full_check and its two callers | doc/plans/briefs/compiled-plans/contract-guard/g3-unfrozen.md |

Order of work. The main agent declares the modules and creates the empty new files (foundation), then spawns g1, g2 and g3 in one wave; the file sets are disjoint. Contracts (three tests in `loom/tests/contract_guard_contracts.rs`) are written before the wave by the contract session. After the wave: `loom check contract-guard --static`, then review.

Risk-checklist walk (references/v2-contracts.md Section 2):

- Untrusted input: contract paths, harness globs and stage ids come from plan text. Refusal text and the unfrozen message strip control characters; the sandbox refuses an absolute path or `..` (`validate_relative`). Tests: `the_refusal_strips_control_characters_from_a_path`, `the_message_strips_control_characters_from_the_stage_id`, `a_contract_path_leaving_the_worktree_refuses_the_spawn`.
- Filesystem paths and symlinks: the guard compares git paths made relative to the stage's `working_dir` (`a_contract_path_under_a_working_dir_is_matched_relative_to_it`); the deny joins the same prefix (`a_working_dir_prefixes_the_denied_path`). A harness glob is never expanded on disk (`a_harness_glob_with_an_inner_wildcard_is_left_out_and_the_spawn_succeeds`).
- Process I/O volume and scale: one `git diff-tree --name-only -z` per guarded commit, and two object ids per changed path that is a frozen path; a refusal lists at most 20 paths.
- Configuration propagation: the capsule request carries the stage record's contracts, harness and working directory (wiring on `prepare/host.rs`); a stage without them gets an unchanged capsule (`a_stage_without_contracts_has_an_unchanged_capsule`).
- Lifecycle and concurrency: the session may change its index at any moment, so the guard judges the parent and the tree the payload names, the ones the commit takes (`the_guard_judges_the_ids_of_the_request`). The freeze record is read fresh on every commit, and again under the stage lock before a frozen copy is written, so an accepted dispute is seen and not undone. A completion asked while the writer's files are still untracked is told to wait before it is told to commit (`an_unfrozen_stage_is_told_to_wait_before_it_is_told_to_commit`).
- Reachability from the entry point: three `reachable` entries (`prepare_stage`, `capsule_denies`, `run_full`), the wiring entries, and the three contracts through the public commit and check surfaces.
- External data correctness: fixtures in the pytest shape (`tests/test_orders.py`) and the cargo shape (`tests/orders_contract.rs`) so the guard is not tied to one toolchain, and a CSV harness file under `text eol=crlf`, whose blob differs from its worktree bytes (`after_the_freeze_an_unchanged_file_under_an_eol_attribute_passes`).
- Check-then-use: the guard reads the tree to commit, never the index or a worktree file, so what it judges is what the commit writes; a failed read refuses. The deny list is read from disk once, at the spawn; what appears later is the commit guard's.
- Rule scope: the guard and the deny act on the Stage session only; Contract and Merge sessions are unchanged (`contract_session_may_write_them`, `merge_session_gets_no_contract_denies`); stages without contracts and not standard are unaffected (`a_stage_without_contracts_is_unaffected`, `a_stage_that_is_not_standard_is_unaffected`).

Planned edits of existing tests:

| Test | File | What changes | Owner |
| ---- | ---- | ------------ | ----- |
| `completion_fails_without_a_freeze` | loom/src/verify/contracts/completion_tests.rs | asserts the new refusal text (writer still working, run complete again after the freeze, the stage session never freezes or edits contracts) instead of the substring "never frozen" | g3-unfrozen |
| CapsuleRequest literals | loom/src/orchestrator/terminal/launch/tests_session_settings.rs, loom/src/orchestrator/terminal/launch/tests_capsule_routes.rs | one field line (`contract_paths`); no assertion changes | g2-deny |
| full-check tests of a stage with contracts and no record | found by searching `runs_in_full_check`, `run_full`, `full_check_contracts` at the stage base | gain a freeze record or drop the contracts; each is reported | g3-unfrozen |

Expected critical path: about 60 minutes (contracts 12, the wave about 30, static check 3, review with fixes 10, gate 5). Under the 90-minute target; no logic probe is planned.

Notes on files of earlier plans. `inbox_drain/commit.rs` (340 lines at 62beb743c) and `completion.rs` (351 lines at d1f0d20c6) stay under 400 by the new modules. `prepare/host.rs` is at 400: g2 first moves `resolve_stage_cache`, `writable_roots` and `hook_path_entries` (67 lines) to `prepare/host/roots.rs`, then adds the capsule field. g3 also refuses `loom stage complete` of an unfrozen stage, in `commands/stage/complete_relay.rs` (function `relay`; `follow_application` in the same file prints the held-units line stage compiled-skeleton added) and in `inbox_drain/complete.rs`: a `Complete` job supersedes any live job of the stage it does not cover, so without the refusal a stage session that completes early would cancel its writer's running freeze job and then fail as never frozen. `completion.rs` and `child_contracts.rs` are read again at the stage base: plan 2 rewrites contract runs of a check into a continued check job and plan 1 changes `host_verify/`; g3 applies the change at whatever symbol still decides "no record, skip" and reports a third site. `verify/contracts/mod.rs` belongs to contract-freeze and is not edited here.

Left for the doctrine stage: the contract signal rules that tell the stage session not to write contract files and what the write-deny and commit refusal mean (found by sentinel in `loom/src/orchestrator/signals/contract/rules.rs` and the stage signal), and the plan-writer's v2 contract reference. The stage signal's sentence that `loom stage contracts restore` copies the frozen content back (`append_frozen_contract_commands` in `signals/v2_section.rs`) gains the other route: when the command reports that the session may not write the file, stage the file and run `loom stage commit`; loom refuses the commit and puts the frozen copy back.

Left for plan 5: a deny for glob harness entries with a wildcard before the last segment and for Codex and agy units (the native boundary taking nested paths), if the commit guard alone proves too late for them.

Size estimate: production +260 lines, -20 lines; tests +380 lines, -10 lines.

### Stage: units-verify (unit rules in plan verify, worker table deleted)

Purpose. `loom plan verify` learns the units of a version 2 plan. A standard stage must carry units; unit ids, `after` edges, `brief` paths, `owns` against `files:`, lane provider against `implementers`, `waive` and `loom.regenerated` entries are checked (V1, errors). Lane facts bind the lane (V2, structural warnings that `--strict` fails): above the floor with a blank why, above the floor with settled true and risk none, codex luna without `mechanical: true`, codex astra without a why. A version 1 plan that uses `units`, `waive` or `regenerated` gets the "requires version 2" error.

The worker table has no reader afterwards (V3): the parser, the ownership warning, plan 1's Tier-cell rule and their tests are deleted, and the shape block's last line counts units by `Lane::is_floor`. A path under a `loom.regenerated` glob forces no dependency edge (V4): the overlap check and the shape's shared-file list skip it per entry. A fixture plan holding the unit blocks of the two later plans of the program, marker removed, verifies clean (V5). A plan written with worker tables is told where its conversion is (V6): the first error of a report for a standard stage without units ends with one sentence that names the plan-writer skill, its reference `references/converting-worker-tables.md` and `loom install-assets`. A fixture project in old form (a Python, a TypeScript and a Go stage) pins it, and the session of `integration-verify` converts a copy of that fixture by the reference the `doctrine` stage writes.

Stage Necessity Test: Q1 yes. Plans 4 and 5 and the stages after this one in this plan are verified by the binary this stage builds, and the doctrine stage quotes the unit rules it adds. Q2 no on files: it shares no file with the other stages of the plan except `loom/src/commands/init/plan_setup.rs`, a one-call edit made after `compiled-skeleton` has merged. Q4 yes: the rules, the deletion and the test rewrite together pass one session.

Differences between the briefs and the design, resolved to the briefs: w1 has no empty-implementers rule (the key defaults to Claude); w2 also owns `loom/src/plan/schema/mod.rs`, `loom/src/plan_check/checks.rs` and `loom/src/commands/init/plan_setup.rs`; w3 also owns the fixture `loom/tests/fixtures/plans/later-plan-units.md` and the old-form fixture directory `loom/tests/fixtures/old-form-plan/`, whose six files are given whole in `doc/plans/briefs/compiled-plans/units-verify/old-form-plan.md`.

Workers (every row starts on a floor lane; w2 is above it because its change threads one list through three callers and rewrites code of plan 1 that is read at the stage base):

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| ------ | ---- | ---- | ----------- | -------------- | ---------- |
| w1-units-rules | V1 and V2 unit rules, lane-fact warnings, version 1 uses errors, the conversion sentence of V6; about 30 minutes (about 30 min) | agy neon (why: operator's lane choice) | loom/src/plan/schema/validation/v2_units.rs, loom/src/plan/schema/validation/v2_units_tests.rs, loom/src/plan/schema/validation/v2_units_warn.rs, loom/src/plan/schema/validation/v2_fields.rs | pinned push_unit_problems and lane_fact_warnings signatures; glob_scope functions from w2 | doc/plans/briefs/compiled-plans/units-verify/w1-units-rules.md |
| w2-delete-table | V3 and V4 glob_scope move, deletions, regenerated threaded through overlap and shape, unit counts, shape print; about 30 minutes (about 30 min) | codex sol (why: operator's lane choice; threads one plan-level list through the structural preflight, soft checks and init, and rewrites plan 1 shape code whose names are read at the stage base) | loom/src/plan/schema/structural_checks.rs, loom/src/plan/schema/structural_checks/glob_scope.rs, loom/src/plan/schema/structural_checks/worker_table.rs, loom/src/plan/schema/structural_checks/worker_table_tests.rs, loom/src/plan/schema/structural_checks/worker_table/tier.rs, loom/src/plan/schema/structural_checks/worker_table/tier_tests.rs, loom/src/plan/schema/structural_checks/shape.rs, loom/src/plan/schema/structural_checks/shape_tests.rs, loom/src/plan/schema/validation.rs, loom/src/plan/schema/mod.rs, loom/src/plan_check/checks.rs, loom/src/commands/init/plan_setup.rs, loom/src/commands/plan/verify/shape_print.rs, loom/src/commands/plan/verify/shape_print_tests.rs | pinned glob_scope and validate_structural_preflight_with signatures; plan 1 shape names read at the base | doc/plans/briefs/compiled-plans/units-verify/w2-delete-table.md |
| w3-tier-tests | rewrite plan 1's tests that pin Tier cells, build the V5 fixture, write the old-form fixture of V6 from its brief; about 25 minutes (about 25 min) | agy neon (why: operator's lane choice) | loom/tests/plan_shape_contracts.rs, loom/tests/integration/plan_verify.rs, loom/tests/fixtures/plans/later-plan-units.md, loom/tests/fixtures/old-form-plan/** | message texts of w1; the counts rule of w2; later-plan-unit-blocks.md; old-form-plan.md | doc/plans/briefs/compiled-plans/units-verify/w3-tier-tests.md |

Order of work. The main agent adds the foundation (module declarations and stub bodies that fail with "replaced by stage units-verify"). w1 and w2 start together; w3 starts after w2 returns. Contract file `loom/tests/units_verify_contracts.rs` is written by the contract session, one file, one writer.

Risk-checklist walk (references/v2-contracts.md Section 2):

- Untrusted input: unit ids, paths, lane words and stage ids are plan text printed in messages; each goes through `strip_control`. Test `control_characters_are_stripped_from_messages`.
- Filesystem paths and symlinks: `owns` is compared with `files:` lexically by the old `matches_declared_files` rule; no disk read. Contracts `unit-owning-outside-files-fails`, test `owns_outside_files_is_an_error` (rejects a prefix-only comparison).
- Process I/O volume and scale: not touched; set arithmetic over plan text.
- Configuration propagation: the plan-level `loom.regenerated` list reaches the overlap check, the shape, `loom init` and the soft checks through `validate_structural_preflight_with`; wiring entries on `checks.rs` and `plan_setup.rs`; contract `regenerated-path-forces-no-edge`.
- Lifecycle and concurrency: not touched; pure computation.
- Reachability from the entry point: `reachable` for `push_unit_problems`, `lane_fact_warnings` and `unit_lane_counts` from `verify_text`; wiring on their call sites.
- External data correctness: unit blocks of the later plans, copied as they stand; contract `later-plan-unit-blocks-verify`. Fixtures are Python, TypeScript and Rust flavoured. The old-form fixture is a project that is not Rust, and its plan text was verified with the installed binary on 2026-12-20; contract `old-form-plan-names-the-conversion`.
- Check-then-use and rule scope: the units rule applies to standard stages only (`standard-stage-needs-units`); a floor lane draws no fact warning (`astra-needs-why`, `settled-above-floor-warns`, `luna-needs-mechanical`); regenerated entries are skipped per entry (`regenerated-path-forces-no-edge`); a regenerated path in a unit's `owns:` is an error and in `files:` is none (`regenerated-in-owns-fails`); a version 1 plan gets only the requires-version-2 errors (`v1-plan-units-error`); no table reader remains (`no-worker-table-reader`).

Planned edits of existing tests (all by decision D3.1 and V3: no reader of worker tables remains):

| Test | File | What changes | Owning worker |
| ---- | ---- | ------------ | ------------- |
| every test of worker_table_tests.rs | loom/src/plan/schema/structural_checks/worker_table_tests.rs | file deleted | w2-delete-table |
| every test of tier_tests.rs (plan 1) | loom/src/plan/schema/structural_checks/worker_table/tier_tests.rs | file deleted | w2-delete-table |
| default_parallel_and_workers_pass_through_unchanged and the worker-count test | loom/src/plan/schema/structural_checks/shape_tests.rs | rewritten over units, names kept | w2-delete-table |
| workers_are_absent_when_no_table_has_a_tier_column | loom/src/commands/plan/verify/shape_print_tests.rs | renamed workers_are_absent_when_no_unit_exists | w2-delete-table |
| five overlap tests | loom/src/plan/schema/structural_checks.rs | gain the argument &[] | w2-delete-table |
| tier_floor_forms_and_reasons | loom/tests/plan_shape_contracts.rs | deleted | w3-tier-tests |
| tier_check_needs_a_tier_column_and_a_sound_table | loom/tests/plan_shape_contracts.rs | deleted | w3-tier-tests |
| worker_counts_count_rows_once | loom/tests/plan_shape_contracts.rs | rewritten as unit_counts_count_units_once | w3-tier-tests |
| test_tier_above_the_floor_needs_a_reason | loom/tests/integration/plan_verify.rs | rewritten over units, name kept | w3-tier-tests |
| test_verify_prints_the_plan_shape | loom/tests/integration/plan_verify.rs | rewritten over units | w3-tier-tests |
| test_dependency_reason_is_required_past_depth_two | loom/tests/integration/plan_verify.rs | calls only | w3-tier-tests |

Expected critical path: about 105 minutes (contracts 20, w2 30, w3 25, review 12, fixes 10, gate 8). It passes the 90-minute target because w3 waits for w2's counts rule; w3 moves into w2 if the estimate holds at the stage start. The stage holds logic-risk files? No logic probe is planned.

Notes on files of earlier plans. At 62beb743c plan 1's `shape.rs`, `shape_print.rs`, `tier.rs`, `tier_tests.rs` and `plan_shape_contracts.rs` do not exist; names are conditions taken from plan 1, stage plan-shape. `loom/src/commands/init/plan_setup.rs` and the `is_regenerated` helper belong to compiled-skeleton. No file path appears in two worker rows. `later-plan-unit-blocks.md` is named by w3's brief and was not on disk when this stage was written. `old-form-plan.md` is named by w3's brief too. The sentence of V6 names a file that the `doctrine` stage writes two levels later; between the two merges verify names a reference that is not yet in the skill. The interval lies inside this plan's own run, where the installed binary is the earlier one and nobody runs the worktree's build on a plan of their own; a contract of `doctrine` binds the two.

Left for the doctrine stage: `skills/loom-plan-writer/SKILL.md` sentinel "Files owned" (verify no longer parses the cell) and plan 1's Tier-cell sentences ("Tier every row downward.", "Every row starts at haiku or codex terra and states what moved it up", "treats every remaining string as a path"); `skills/loom-plan-writer/references/authoring-detail.md` and `parallelization.md` table sentences; `README.md` sentinel "a claim outside the stage's declared".

Left for plan 5: knowledge `conventions/plan-yaml-and-hooks.md` (worker-table path rule), `mistakes/plan-authoring.md` entries on worker tables, `architecture/plan-lifecycle-and-fields.md` verify section.

Size estimate: production +350, -330 lines; tests +460, -480 lines; fixtures +170 lines.

### Stage: plan-claims (paths, briefs, symbols and consumers checked at HEAD)

Purpose. `loom plan verify` checks what a plan says about the tree. A backticked path in the plan file or a brief must exist at HEAD or be owned by a unit; a unit's brief must be a plan input; a `changes` symbol must have a whole-word hit in a tracked file; a `creates` symbol must have none outside the unit's `owns`. A changed symbol held by a file no unit owns and no `waive` lists is a warning in the Consumers bucket, which `--strict` fails. Rule P1 is measured: of 6,195 backticked spans in the 35 briefs of the program's first plan, 231 are claims, 170 exist, 60 are new files a worker owns, and one is a false failure (a path inside a test's temporary project, written with a placeholder root from now on). The tree is read through `git ls-tree` and `git grep` against HEAD only, in any language: the match is a whole word, and a qualified symbol needs both segments in one file.

This stage fills the stubs of stage compiled-skeleton. That stage built the Consumers bucket at every site that lists the buckets, the two web components included, so this stage fills the bucket and owns no bucket site and no file under `web/`. `claim_findings` takes the plan text as a parameter, because `validate()` checks proposed text not yet on disk. A unit's brief is checked as a plan input is today and never against HEAD.

Why its own stage. Q1 yes: stage stage-start-claims calls `resolve_claims` and `unowned_consumers` and needs the filled versions merged, and the doctrine stage quotes their messages. Q4 as well: the work spans git plumbing, an extractor, a symbol matcher and the verify wiring, and shares no file with compiled-skeleton beyond the pinned signatures it replaces.

Workers (floor lanes for w1 and w4; w2 and w3 state their reason):

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| ------ | ---- | ---- | ----------- | -------------- | ---------- |
| w1-git-tree | GitTree over git plumbing at HEAD (about 20 min) | agy neon (why: operator's lane choice) | loom/src/plan/claims/git_tree.rs, loom/src/plan/claims/git_tree_tests.rs | pinned GitTree fields, MAX_GIT_OUTPUT, TreeView | doc/plans/briefs/compiled-plans/plan-claims/w1-git-tree.md |
| w2-paths | Path claims (P1) and path and brief resolution (P2) (about 30 min) | codex sol (why: operator's lane choice; the measured token rule and its false-failure fixtures need test iteration) | loom/src/plan/claims/paths.rs, loom/src/plan/claims/paths_tests.rs | pinned paths.rs signatures; the rule of P1 | doc/plans/briefs/compiled-plans/plan-claims/w2-paths.md |
| w3-symbols | Symbol claims (P3), consumers (P5), the two entry points, deletion of the skeleton stubs (about 30 min) | codex sol (why: operator's lane choice; fills the two entry points stage-start-claims calls; test iteration over three fixture languages) | loom/src/plan/claims/symbols.rs, loom/src/plan/claims/consumers.rs, loom/src/plan/claims/mod.rs, loom/src/plan/claims/tests.rs, loom/tests/compiled_skeleton_contracts.rs | calls w2 owned_by and resolve_paths by pinned signature; runs its tests after w2 returns | doc/plans/briefs/compiled-plans/plan-claims/w3-symbols.md |
| w4-verify-wiring | claim_findings in plan_check and the call in validate() (about 25 min) | agy neon (why: operator's lane choice) | loom/src/plan_check/claims.rs, loom/src/plan_check/claims_tests.rs, loom/src/plan_check/mod.rs, loom/src/plan_check/report.rs | pinned claim_findings signature (with plan_text); the consumers bucket built by compiled-skeleton | doc/plans/briefs/compiled-plans/plan-claims/w4-verify-wiring.md |

No path is in two worker rows. The foundation step (main agent, before any spawn) adds the module lines and the stub files so the four workers compile beside each other. One wave; the contracts were frozen before it (rule 14 of the settled decisions); w3 and w4 run their tests after w1 and w2 return.

Planned edits of existing tests:

| Test | File | What changes | Worker |
| ---- | ---- | ------------ | ------ |
| both_entry_points_fail_loudly_until_plan_claims_fills_them | loom/src/plan/claims/tests.rs | deleted; it pins the stub | w3-symbols |
| the_git_tree_view_fails_loudly_too | loom/src/plan/claims/tests.rs | deleted; it pins the stub | w3-symbols |
| claim_stubs_fail_loudly | loom/tests/compiled_skeleton_contracts.rs | deleted; it pins the stub | w3-symbols |
| findings_carry_the_unit_the_stage_the_claim_and_the_reason, the_trait_is_object_safe_and_takes_a_fake | loom/src/plan/claims/tests.rs | built over the FakeTree of path and content pairs | w3-symbols |

Order of work: foundation, then w1, w2, w3, w4 in parallel, then the contracts run red-to-green against the finished code, then one review round.

Risk-checklist walk (references/v2-contracts.md Section 2):

- Untrusted input: claims, paths and reasons come from plan text; w4 strips control characters where a message is formatted (`claim_text_is_stripped_of_control_characters`), and a symbol with whitespace never reaches git (`an_unsafe_word_is_refused_before_git_runs`). A word passes git as one argv element after `-e` with `-F` (`a_dash_word_and_regex_chars_are_literal`).
- Filesystem paths and symlinks: `claims/` reads no file; the caller reads briefs from the checkout. Glob parsing covers `owns` entries only and a bad glob matches itself (`owned_by_matches_globs_directories_and_literals`).
- Process I/O volume: one `ls-tree` per verify, one `git grep` per unqualified symbol and two per qualified, output cut at 16 MiB; revisit when a plan passes 200 symbols. More than 50 consumers make one line (`over_fifty_consumers_make_one_line`).
- Configuration propagation: not touched; no new key.
- Lifecycle and concurrency: not touched; verify is pure reads.
- Reachability: `reachable` for `claim_findings`, `resolve_paths` and `resolve_symbols`; wiring on the call in `report.rs`; the seven binary contracts.
- External data correctness: fixtures are Python, Go and Rust beside each other; the extractor rule is measured on 35 briefs.
- Check-then-use: checks read HEAD, never the working tree (`checks_read_head_not_the_working_tree`, `tracked_files_lists_head_only`); no HEAD or no root is a note (`claims_skip_with_a_note_without_a_root`, `a_repository_without_a_commit_is_a_note`).
- Rule scope: ownership and waive read the whole plan while `only_stage` limits only the checked stages (`an_unowned_consumer_warns_and_owning_or_waiving_clears_it`, `only_stage_limits_the_check`); too common names make no claim (`too_common_name_notes_without_warning`).

Expected critical path: about 85 minutes (contracts 25, slowest worker 30, review and fixes 20, gate 10).

Files of earlier plans it touches: `loom/src/plan_check/report.rs` (the call in `validate()`, which is 48 lines at d1f0d20c6: w4 first moves its input-findings block into a helper, so it ends near 45; compiled-skeleton adds the bucket there), `loom/src/plan_check/mod.rs`, and the stage compiled-skeleton files `loom/src/plan/claims/mod.rs`, `loom/src/plan/claims/tests.rs` and `loom/tests/compiled_skeleton_contracts.rs`. Every brief tells its worker to read its code map again at the stage base and anchor by symbol.

Left for the doctrine stage: `skills/loom-plan-writer/SKILL.md` (path claims, placeholder roots such as `<project>/doc/x.md` for fixture paths, qualified symbols, waive; sentinel for `waive`: rg -F 'waive' skills/loom-plan-writer/SKILL.md).

Left for plan 5: nothing.

Size estimate: production +520 / -40 lines; tests +650 / -60 lines.

### Stage: regenerated-merge (merges of regenerated outputs without a resolver)

Implements (stage:regenerated-merge): decisions R1 to R5 of doc/plans/briefs/compiled-plans/common.md.

Purpose. A plan declares outputs that a command produces from other files (a web bundle, a generated API client, a lockfile). Two stage branches that both regenerate such an output conflict on it, and today a resolver session merges generated text and the full acceptance suite reruns afterwards. This stage resolves a merge whose every conflicted path falls under a declared glob (R1) by running the declared commands over the merged inputs. The daemon makes a temporary detached checkout of the conflict tree with each conflicted output set to the target's side, runs the plan's provision snapshot there, runs the matching entries' commands confined, with the network denied and the stage's command timeout (R2), and checks that only declared paths changed (R3). Its own git never reads the `.git` of that checkout, which the commands can write. It builds the result tree in the repository's object store and stores it under the work directory, keyed by the target tip, the branch tip and the conflict tree. The merge under the merge lock uses a stored tree for that exact key and runs no command (R4). Any failure, including an unconfined stage, leaves the conflict as found and the resolver starts as at the stage base; the knowledge index case is tried first (R5).

Limits, stated for any project (R1, R2). A merge without a textual conflict on a declared path runs no command, so an output can merge cleanly and be stale; the plan's integration-verify, or the one standard stage of a one-stage plan, runs each declared command and checks that it changes nothing. A `loom stage complete` without a daemon starts a resolver itself, and a plan with automatic merge off gets neither regeneration nor resolver. A command that reads git history fails in the checkout, and the resolver runs.

Cost, stated for any project. A regenerating merge pays a cold provision (the checkout is new and shares no cache with the stage) and the declared commands, once per attempt. The alternative is a resolver session followed by the full acceptance rerun on the resolved branch. A web bundle maps to one entry (paths of the build output, the bundler as command, the web directory as working_dir), a generated API client to one entry (paths of the generated sources, the generator as command, reading a spec that is in the tree), and a lockfile to one entry (the lockfile as path, the package manager's lock refresh as command). The network is denied, so a lockfile refresh succeeds only offline from the provisioned cache; otherwise the attempt fails and the resolver runs as before.

No check slot (intended). The provision and the commands run from the daemon's tick, outside a host job, so plan 2's check slots do not count them (`slots::hold_for_command` returns none for a thread outside a job, read at d1f0d20c6). A wait for a slot would stop the daemon's only tick thread for as long as gate jobs hold the slots, and an `integration-verify` or `exclusive` check holds all of them. The load is bounded without a slot: the daemon runs one regeneration at a time, so at most one command runs above `ceilings.check_commands`. It cannot disturb an `exclusive` check: it has no network, its own checkout and its own cache. It can slow one down. The 300 s command timeout therefore holds no waiting time.

Why this is its own stage. Stage Necessity Test: Q1 yes. The stage needs the types, the matcher, the snapshot and the busy operation of stage compiled-skeleton merged first, and nothing after it needs this stage's code. Q2: no other stage writes loom/src/git/merge/** or the merge handler's spawn files. Q4: the stage holds a store, a checkout runner that crosses git and a confinement boundary, and a daemon seam under three locks; about 1,300 lines with tests, which stays under one session when the three code workers run side by side.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| ------ | ---- | ---- | ----------- | -------------- | ---------- |
| w1-store-seam | Store (format, lookup, record, sweep), resolve_conflicts, the merge_and_advance switch, store and resolve tests | codex sol (why: operator's lane choice; git object plumbing and a keyed store the tests iterate on) | loom/src/git/merge/regenerated_store.rs, loom/src/git/merge/regenerated_store/tests.rs, loom/src/git/merge/resolve.rs, loom/src/git/merge/resolve/tests.rs, loom/src/git/merge/mod.rs | foundation declarations of the main agent; pinned StoreKey, StoredOutcome, lookup, record, resolve_conflicts; hands w3 the one-line clean_merge_settled change | doc/plans/briefs/compiled-plans/regenerated-merge/w1-store-seam.md |
| w2-regenerate | regenerate_conflict: detection, private index, its own temporary checkout, provision, commands, declared-paths check with git kept off the checkout's .git, result tree, store | opus (why: the confinement boundary and the declared-paths check span git and the runner, and an error there lets a command write into a merged tree) | loom/src/git/merge/regenerate.rs, loom/src/git/merge/regenerate/checkout.rs, loom/src/git/merge/regenerate/tests.rs, loom/src/git/merge/index_conflict.rs | foundation declarations; pinned RegenerationInputs, Regeneration, RegenerationRunner, REFUSED_UNCONFINED; index_git becomes pub(super) (the only edit in index_conflict.rs) | doc/plans/briefs/compiled-plans/regenerated-merge/w2-regenerate.md |
| w3-spawn-precompute | Daemon side: ConfinedRunner with a busy line per command, precompute_regeneration under the resolver lock, spawn loop call and one tick deferral, clean_merge_settled switch, the spawn loop landing a regenerated conflict | opus (why: lock order between the resolver lock, the merge lock and the busy tick, and the unconfined refusal) | loom/src/orchestrator/core/merge_handler/regenerate_precompute.rs, loom/src/orchestrator/core/merge_handler/regenerate_precompute/tests.rs, loom/src/orchestrator/core/merge_handler/resolver_spawn.rs, loom/src/orchestrator/core/merge_handler/resolver_blocks.rs (new), loom/src/orchestrator/core/merge_handler.rs | foundation declarations; pinned ConfinedRunner, Precompute, precompute_regeneration, target_moved; BusyOp::Regeneration from compiled-skeleton; w1 hands the clean_merge_settled change; resolver_spawn.rs is at 393 lines and three probes move to resolver_blocks.rs first | doc/plans/briefs/compiled-plans/regenerated-merge/w3-spawn-precompute.md |
| w4-merge-tests | Merge-level tests over merge_stage with a stored tree and over regenerate_conflict with a plain runner | codex sol (why: operator's lane choice; fixture repos and test iteration against two workers bodies) | loom/src/git/merge/regenerated_merge_tests.rs | foundation declarations; runs after w1 and w2 return | doc/plans/briefs/compiled-plans/regenerated-merge/w4-merge-tests.md |

Order of work. The contract session runs first: it writes the six contracts in loom/src/git/merge/regenerated_merge_contract_tests.rs against the signatures of foundation.md sections 2 to 4, adds their module line and freezes them red on a build failure (common.md rule 14). The main agent then writes the foundation (foundation.md sections 1 to 5: module lines, the pinned declarations with unimplemented bodies, one test file holding one doc line); from there the contracts compile and fail. Wave 1: w1, w2, w3 in one message. Wave 2: w4 once w1 and w2 return. Then the logic probe, the review round and the gate.

Risk checklist (references/v2-contracts.md Section 2).

1. Untrusted input. The store key parts are full object ids; w1's a_key_part_that_is_not_hex_is_refused covers a part with a path separator, and the contract moved-target-invalidates-stored-tree covers a stored id that names no tree. A working_dir with .. or an absolute path is covered by a_missing_working_dir_fails. The checkout's .git is written by the commands: a_git_filter_planted_in_the_checkout_never_runs covers git run on it. Reasons built from plan or command text are stripped of control characters and cut to 300 characters (checked in review; no contract).
2. Filesystem paths and symlinks. a_symlink_in_the_output_fails, a_linked_directory_in_the_output_fails, and the listing and tree diff in write-outside-declared-paths-fails. The working_dir is checked against the canonical checkout root. The store lives under the work directory, outside the repository, and its file name is hex only. No test plants a symlink at the store's temporary name; the work directory is loom's own.
3. Process I/O volume. The listings of changed paths go through run_git_with_env of git/runner.rs, which drains the pipes, and no helper pipes into a limiter. No test uses a large changed set; this gap is stated for the review round.
4. Configuration propagation. a_timed_out_command_leaves_the_conflict sets a 1 s timeout and runs sleep 5; an_unconfined_stage_is_refused_without_running and inherit_confinement_is_refused set Inherit, a non-default value.
5. Lifecycle and concurrency. no-command-runs-under-merge-lock; an_earlier_failure_is_not_retried; moved-target-invalidates-stored-tree; a_moved_target_defers_the_resolver_one_tick; two stages at once each have their own checkout and key (design D17, no test). A daemon restart mid-command leaves no store entry and the next tick starts again (D18); the sweep of stale checkouts is stale_checkouts_are_swept.
6. Reachability. The reachable entries and the wiring lines for precompute_regeneration, resolve_conflicts and BusyOp::Regeneration; the contract regenerated-conflict-lands-without-resolver drives resolve_conflicts with the ref names the daemon passes, then merge_stage; the_spawn_loop_lands_a_regenerated_conflict_without_a_resolver drives the daemon's pass from the stored tree to the merged stage; the two existing spawn_loop_tests run the settle path unchanged.
7. External data. The -z output of diff-files, ls-files, ls-tree and diff-tree is read from real repositories in every test; no fixture is written from memory. Fixtures are text files and JSON files, none Rust.
8. Check-then-use. The result is checked twice, by the states of the changed paths in the checkout (presence, type, mode and content before and after the commands, so a second write to a file the provision changed is seen: a_second_write_to_a_file_the_provision_changed_fails) and by diff-tree against the input tree in the repository (write-outside-declared-paths-fails); an output the provision already rewrote is still stored (an_output_the_provision_already_rewrote_is_stored). The key uses commit ids resolved once; every caller computes the conflict tree from those ids (a_ref_name_finds_the_entry_stored_for_its_commit_id); the tip read before the run is compared with the tip after it (a_moved_target_defers_the_resolver_one_tick); resolve_conflicts confirms the stored tree object exists before landing it.

Frozen tests. A search of the test files for merge_tree_resolving_index, clean_merge_settled and merge_and_advance finds only the index_conflict tests, which keep calling merge_tree_resolving_index. No existing test changes.

Planned edits of existing tests

| Test | File | What changes | Owning worker |
| ---- | ---- | ------------ | ------------- |
| (none) | loom/src/orchestrator/core/merge_handler/spawn_loop_tests.rs | an_index_only_conflict_is_landed_without_a_resolver and a_conflict_that_became_clean_is_landed_without_a_resolver pass unchanged; the file is read, never edited | w3-spawn-precompute |
| (none) | loom/src/git/merge/index_conflict/tests.rs | index_git becomes pub(super); no assertion changes | w2-regenerate |

Expected critical path: contract session 20, w2 35, w4 25, logic probe 10, review and fixes 20, gate 10: about 120 minutes if w4 waits for w2's body, about 95 when w4 starts at once against the foundation (it needs only the pinned surface). The stage says in its description that it does not split: w1, w2 and w3 share one pinned surface, and the expected worker chain w2 then w4 is two long, not three.

Single-path rows. w4 owns one test file alone, one single-path row. w1 owns five paths, w2 four, w3 five, so fewer than four rows own exactly one path and the grouping warning cannot trigger. No path is in two worker rows.

Notes on files of earlier plans. loom/src/git/merge/mod.rs, index_conflict.rs, loom/src/orchestrator/core/merge_handler.rs and resolver_spawn.rs exist at 62beb743c. resolver_spawn.rs is at 393 lines (d1f0d20c6): w3 first moves its three spawn-block probes (64 lines) to merge_handler/resolver_blocks.rs, then adds the precompute call and the deferral. The stage reads, and calls, names built by compiled-skeleton: RegeneratedPath, plan::regenerated::{is_regenerated, matching, read_snapshot, write_snapshot} and BusyOp::Regeneration (ceiling 1,200 s); each brief says to read the merged names first. It also relies on run_spec_in_stage_network and run_provision_in_stage, whose signatures w3's brief states; w3 reads them at the stage base. w2 makes its checkout itself, because loom/tests/layering_contracts.rs lets no production file under loom/src/git import crate::verify. Each worker reads its code map again at the stage base, anchors by symbol and never by line number, and reports a name that moved.

Left for the doctrine stage. The resolver signal text still says every conflict gets a session; the doctrine stage updates it (sentinel at the stage base: rg -F 'resolver' loom/src/orchestrator/signals/merge.rs).

Left for plan 5. The cold provision on every attempt (no cache reuse) and whether a confined child dies with the daemon on a crash (unverified, design D18).

Size estimate: production lines added 660, production lines deleted 4, test lines added 800, test lines deleted 0.

### Stage: single-stage (a plan with one implementation stage needs no integration-verify stage)

Purpose. A plan with exactly one standard stage and no integration-verify stage verifies clean when that stage lists an acceptance command that runs a whole test suite and carries `code_review.dimensions`; knowledge-distill stays required. The whole-suite warning skips that stage's acceptance (when it carries the dimensions) and reads each unit's `check` in every standard stage, that one included: `loom test` refuses a whole-suite command there. The redundant-prefix and ungrantable-resource warnings read unit checks as well, and the one stage's suite criterion must carry `exclusive: true`, because the other criteria of a standard stage run beside it. The stage's completion is a confirming run: the one call in `host_verify/child_results.rs` (`open`) passes the integration-verify stage type for the sole standard stage, so plan 1's `classify` keeps its pinned signature and gives `RunClass::Confirming` unless the last full run passed on the same tree. The stage signal renders the review dimensions for it. One predicate, `is_sole_standard_stage`, decides all four; the runtime reads it over the stage records (`is_sole_standard`) and treats an unreadable store as a plain standard stage.

Cost removed: one stage session and its review rounds per plan with one implementation stage. On the measured installation 39 of 110 plans have one implementation stage, and integration-verify ran a median 99 minutes over six runs. What such a plan keeps: the whole-suite command once in its one stage, run at completion with a confirming run on the tree that completes, and the stage's own review rounds.

**Stage Necessity Test: Q1.** Stage compiled-skeleton must be merged first: this stage reads the unit type (`StageDefinition.units`, `UnitSpec.check`) and calls `push_stage_warnings_in_plan`, both built there. Files shared with no other stage: `detect.rs`, `bookends.rs`, `contracts.rs`, `validation_suite.rs`, `preflight_stage.rs`, the new `sole_standard.rs`, `child_results.rs` (the confirming type in `plan_job`), `child_rerun.rs` (two functions moved in), `test_jobs/refusals.rs` (one text) and `generate.rs` (one guard); the sibling stage that edits `validation.rs` is not touched here. Folding the lint and runtime halves into compiled-skeleton would push its critical path past the 90-minute target and mix a schema change with behaviour; the two halves here share only the predicate, which the foundation writes.

Workers (w1 is an agy neon unit and w2 a codex sol unit, each with a reason in the cell; the settled decisions leave no mechanical companion to split into a third row; a Python-flavoured and a Go-flavoured one-stage plan stand beside the Rust one in the lint fixtures):

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| ------ | ---- | ---- | ----------- | -------------- | ---------- |
| w1-lints | S1 and S2: bookends lint with the sole-stage rule, whole-suite warning skip and unit-check warning, the shared predicate, tests (about 30 min) | agy neon (why: operator's lane choice; test iteration over lint fixtures in three ecosystems) | loom/src/plan/schema/detect.rs, loom/src/plan/schema/validation/v2_lints/bookends.rs, loom/src/plan/schema/validation/v2_lints/contracts.rs, loom/src/plan/schema/validation_suite.rs, loom/src/plan/schema/validation/preflight_stage.rs, loom/src/plan/schema/tests/v2_lint_bookend_tests.rs, loom/src/plan/schema/tests/validation_suite_tests.rs, loom/src/plan/schema/tests/v2_contract_lint_tests.rs | pinned predicate and signatures; push_stage_warnings_in_plan exists from compiled-skeleton; validation.rs is read-only | doc/plans/briefs/compiled-plans/single-stage/w1-lints.md |
| w2-runtime | S3 and S4: runtime sole-stage fact, the confirming-type fold at the one classify call, the signal guard, tests (about 25 min) | codex sol (why: operator's lane choice; reads plan 1 host_verify code at the stage base) | loom/src/fs/stage_store/sole_standard.rs, loom/src/fs/stage_store/mod.rs, loom/src/host_verify/child_results.rs, loom/src/host_verify/child_rerun.rs, loom/src/orchestrator/signals/generate.rs, loom/src/orchestrator/signals/v2_section_tests.rs, loom/src/host_verify/sole_stage_tests.rs, loom/src/host_verify/test_jobs/refusals.rs | pinned is_sole_standard and effective_confirming_type; the predicate from detect.rs; classify keeps its signature; child_results.rs is at 394 lines and two functions move to child_rerun.rs first | doc/plans/briefs/compiled-plans/single-stage/w2-runtime.md |

Territories are disjoint; no path is in two worker rows. Two rows with several files each, so the grouping warning cannot trigger. Order of work: the main agent writes the foundation (predicate and re-export, `runs_full_suite` made `pub(super)`, `mod sole_standard;` with an empty file, the `sole_stage_tests` declaration with an empty file), then the contract session writes five contracts in two files, then w1-lints and w2-runtime start together (w2 calls only the foundation's predicate). `validation.rs` is edited by no worker: compiled-skeleton builds `push_stage_warnings_in_plan` and its call, and w1-lints fills its body in `preflight_stage.rs`.

Risk-checklist walk (references/v2-contracts.md Section 2):

- Untrusted input: the lint and the warning read plan commands as text; the warning cuts a command with `truncate_for_display` (already used by the stage-level text). No new parse of input. Covered by a_long_full_suite_command_is_cut_with_an_ellipsis_in_the_warning (unchanged).
- Filesystem paths and symlinks: not touched; the lint builds the working directory with the join `check_full_test_run` already uses.
- Process I/O volume and scale: not touched; per-stage loops over acceptance and unit checks.
- Configuration propagation: the lint context's `repo_root` reaches the sole-stage rule through the `ctx` parameter of `check_verify`; contract `one-standard-stage-plan-verifies-clean` runs the real lint entry for three commands.
- Lifecycle and concurrency: the runtime fact is read from the stage records at each gate job; a failed load gives false (plain standard stage). Covered by the runtime contract and `an_empty_store_is_not_the_sole_stage`.
- Reachability from the entry point: `reachable` checks for `is_sole_standard_stage` from `validate_structural_preflight`, `is_sole_standard` from `append_stage_feedback` and `effective_confirming_type` from `open`; four consumer-side wiring entries.
- External data correctness: the whole-suite commands in fixtures are `cargo test`, `pytest` and `go test ./...`, the forms `runs_full_suite` and the warning's `classify` already read; the finding text names the three together.
- Check-then-use and rule scope: the exemption needs exactly one standard stage and no integration-verify stage (`two-standard-stages-without-integration-verify-fail`); the warning skip needs the dimensions (`one-standard-stage-without-suite-or-dimensions-fails`); the same rule applies to the lint, the warning, the fold and the signal through one predicate; unit checks warn in every standard stage and in no integration-verify stage (`unit-check-suite-command-warns-in-every-standard-stage`). Early returns read: the bookend lint returns for a plan without stages and check_distill returns unless exactly one distill stage exists, so the scenarios carry a bootstrap, the stage and one distill stage that every other stage reaches; the contract for the runtime fact needs a records directory the loader can read.

Planned edits of existing tests (every other existing test stays as it is; none is deleted):

| Test | File | What changes | Owning worker |
| ---- | ---- | ------------ | ------------- |
| the_plan_aware_entry_matches_the_old_one_for_two_stages | loom/src/plan/schema/validation/preflight_stage.rs (inline tests) | rewritten to an explicit expected list only if push_stage_warnings is removed | w1-lints |
| tests of v2_contract_lint_tests.rs that build one standard stage with no integration-verify stage and expect the ancestor finding | loom/src/plan/schema/tests/v2_contract_lint_tests.rs | rewritten to the new rule, only for a hit | w1-lints |
| a hit in doctrine_guard_contracts.rs of a one-standard-stage plan expecting the ancestor finding | loom/tests/doctrine_guard_contracts.rs | not in a worker row; reported to the main agent | none |

Plan 1's contract integration-verify-confirms-once-on-its-last-tree and its unit test an_integration_verify_completion_confirms_unless_the_tree_passed_whole stay as they are, and so do test_preflight_warns_on_full_suite_run_for_standard_stage, a_long_full_suite_command_is_cut_with_an_ellipsis_in_the_warning, go_benchmarks_warn_on_standard_stages and iv_lint_flags_a_standard_stage_no_verify_stage_follows. No acceptance command runs the whole suite.

Expected critical path: about 82 minutes (foundation 5, contracts 10, w1-lints 30 beside w2-runtime 25, logic probe 10, one review round with fixes 15, gate 12). The stage holds no strictly sequential chain of three workers.

Notes on files of earlier plans: `loom/src/host_verify/child_results.rs` and plan 1's `results::classify` exist only after plan 1's gate-results stage has merged; both workers read the code map again at the stage base, anchor by symbol and report a name that moved. `child_results.rs` is at 394 lines (d1f0d20c6): w2-runtime first moves `rerun_note` and `record_by_name` (38 lines) to its child `child_rerun.rs` (174 lines), then adds `effective_confirming_type`; the file ends near 370. If another place in `classify`, the plan-check code or the record reads the stage type for the confirming rule, w2-runtime folds there too and reports it.

Left for the doctrine stage: every sentence that says each standard stage needs a later integration-verify stage; the whole-suite warning's hint "leave the unfiltered suite to the integration-verify stage" for a sole stage; the whole-suite criterion of a sole stage runs at its gate (`loom stage complete`, `loom check`), and `loom test` refuses it there with words that say so. Sentinel: `rg -F 'no later integration-verify' doc loom/src/planning`.

Left for plan 5: nothing.

Size estimate: production +90 lines, -5; tests +330 lines, -0.

### Stage: stage-start-claims (each unit checked against the tree its stage starts from)

Purpose. When a stage starts, the daemon checks every unit's claims (paths, briefs, created and changed symbols, unowned consumers) against the stage worktree, once per stage attempt, after provisioning and before the first agent launches. The result is one daemon-written record per stage, `<work directory>/unit-claims/<stage-id>/state.json`. A unit whose claims no longer resolve is held: a native start of it, or of a unit that waits on it, is refused with the amend command; a Claude spawn whose prompt names its brief is denied by the spawn guard (advisory); the stage signal lists every unit with its failures. `loom stage units show <stage-id>` prints the record. `loom stage units amend <stage-id> <unit-id> --owns ... --creates ... --changes ...` relays the new claims to the daemon, which validates them, checks them again and releases the unit when they resolve. The plan file is never rewritten. The check never blocks a stage start; an error, a timeout or a panic records the units as unchecked. `loom stage complete` prints one line that names the held units once the stage has completed, in a session and in the operator's shell, and never refuses for them.

Cost removed and added. Claims written at plan time drift by the time a later stage starts, because earlier stages change the tree it starts from: a symbol is renamed, a file moves. A stage session that staffs from stale claims finds out after workers have run. The check removes that surprise and costs a few seconds of code per stage start and no model step. It adds one record, one verb, one relay spelling, one hook arm and one signal section.

Why its own stage. Q1 yes: stage plan-claims fills the claim checks this stage calls, and stage units-verify and the doctrine stage quote this stage's texts. Q2 yes: the gate, admission, signal, relay-guard and CLI files it edits are shared with no other stage of the plan. Q4 yes: record, check, daemon amend, enforcement, signal and verb together exceed one session's context. The claim checks are filled by the sibling stage plan-claims, which merges beside this one, so there is no dependency edge to it: every test here injects a fake tree and a `CheckFns`, and the contract file compiles against the pinned names of stage compiled-skeleton only. The plan's integration-verify proves the two stages together.

Workers:

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| ------ | ---- | ---- | ----------- | -------------- | ---------- |
| w1-store | The record: load and save with no-follow writes, the effective units (amended claims applied), the line a completion prints for held units, the read command loom stage units show (about 30 min) | agy neon (why: operator's lane choice) | loom/src/unit_claims/store.rs, loom/src/unit_claims/tests.rs, loom/src/commands/stage/units.rs, loom/src/commands/stage/complete_held_tests.rs | pinned UnitClaims types and load, save, state_path, forget of the foundation; caller holds the admission lock | doc/plans/briefs/compiled-plans/stage-start-claims/w1-store.md |
| w2-check | The check at stage start: claim texts, the call into the injected claim functions, hold rules, unchecked on error, the one call in the gate (about 30 min) | codex sol (why: operator's lane choice; cross-module invariant: the check never changes the gate result or blocks the stage start) | loom/src/orchestrator/core/unit_claims_check.rs, loom/src/orchestrator/core/unit_claims_check_tests.rs, loom/src/orchestrator/core/provision_gate.rs | pinned run_once, check_units, CheckFns; tests inject a fake tree and CheckFns | doc/plans/briefs/compiled-plans/stage-start-claims/w2-check.md |
| w3-amend | The daemon side of amend: validation under the admission lock, the re-check, the settle note (about 30 min) | opus (why: security: session-supplied claims are validated daemon-side) | loom/src/orchestrator/core/inbox_drain/unit_amend.rs, loom/src/orchestrator/core/inbox_drain/unit_amend_tests.rs, loom/src/orchestrator/core/inbox_drain/worker_control.rs, loom/src/relay/payload.rs, loom/src/relay/payload_tests.rs | pinned apply_amend and AmendRequest; calls w2 check_units; runs after w2 | doc/plans/briefs/compiled-plans/stage-start-claims/w3-amend.md |
| w4-enforce | refuse_held_unit in admit_start; the spawn-guard arm in a sourced hook file; hook install constants and the harnesses that copy the hook files (about 20 min) | agy neon (why: operator's lane choice) | loom/src/native_worker/admission.rs, loom/src/native_worker/admission_held_tests.rs, loom-hooks/_unit_claims.sh, loom-hooks/spawn-guard.sh, loom-hooks/tests/spawn-guard-held-unit.sh, loom-hooks/tests/run-all.sh, loom/src/fs/permissions/constants.rs, loom/tests/spawn_guard_model_contracts.rs, loom/tests/spawn_compaction_contracts.rs, loom/tests/reviewer_brief_guard_contracts.rs, loom/tests/integration/hooks_spawn_guard.rs, loom/tests/integration/hooks_spawn_guard_gate.rs | pinned refuse_held_unit; the refusal text; the record format | doc/plans/briefs/compiled-plans/stage-start-claims/w4-enforce.md |
| w5-signal | The units section of the stage session fresh and recovery signals (about 20 min) | agy neon (why: operator's lane choice) | loom/src/orchestrator/signals/units_section.rs, loom/src/orchestrator/signals/units_section_tests.rs, loom/src/orchestrator/signals/v2_section.rs, loom/src/orchestrator/signals/parse.rs | pinned append_units_section; cap 40 units and 8 KiB | doc/plans/briefs/compiled-plans/stage-start-claims/w5-signal.md |
| w6-verb | The CLI side of amend: clap args, dispatch, the command that writes the relay request, relay kind detection in both guards (about 20 min) | codex sol (why: operator's lane choice) | loom/src/cli/types_stage.rs, loom/src/cli/types_stage_units.rs, loom/src/cli/dispatch_stage.rs, loom/src/commands/stage/units_amend.rs, loom/src/hooks/guard/relay/relay_guard/kind.rs, loom/src/hooks/guard/relay/relay_guard/tests.rs, loom-hooks/_relay_kinds.sh, loom-hooks/tests/loom-relay-kinds.sh | pinned UnitsCommands and units_amend; kind.rs and _relay_kinds.sh are a pair | doc/plans/briefs/compiled-plans/stage-start-claims/w6-verb.md |

No path is in two worker rows. The foundation (main agent, before any spawn) declares the modules, adds the `AmendUnit` variant and the stub files, and runs one build; it owns `loom/src/unit_claims/mod.rs`, `loom/src/commands/stage/mod.rs`, `loom/src/cli/mod.rs` and `loom/src/orchestrator/signals/mod.rs`; stage compiled-skeleton already declared its modules in `loom/src/orchestrator/core/mod.rs` and `inbox_drain.rs`, visible to the crate. The contract file `loom/src/unit_claims/contract_tests.rs` is the contract session's, not a worker row.

Planned edits of existing tests:

| Test | File | What changes | Worker |
| ---- | ---- | ------------ | ------ |
| (new) stage_units_amend_relays_as_worker_control, stage_units_show_relays_nothing | loom/src/hooks/guard/relay/relay_guard/tests.rs | two tests added beside the marker-call tests; none changed | w6-verb |
| (script) loom-relay-kinds.sh | loom-hooks/tests/loom-relay-kinds.sh | three expect lines added after the contracts show line | w6-verb |
| (new) an_amend_payload_round_trips | loom/src/relay/payload_tests.rs | one test added; nothing else in the file | w3-amend |
| the spawn-guard hook harnesses | loom/tests/spawn_guard_model_contracts.rs, loom/tests/spawn_compaction_contracts.rs, loom/tests/reviewer_brief_guard_contracts.rs, loom/tests/integration/hooks_spawn_guard.rs, loom/tests/integration/hooks_spawn_guard_gate.rs | each copies the hook files beside spawn-guard.sh and gains the pair for _unit_claims.sh, because spawn-guard.sh now sources it | w4-enforce |
| (script) run-all.sh | loom-hooks/tests/run-all.sh | one run_test line | w4-enforce |
| the LOOM_HOOKS inventory tests | loom/src/fs/permissions/tests/hooks_tests.rs, loom/src/assets/tests/hooks.rs | none expected; they compare against LOOM_HOOKS.len(); w4-enforce reports any test that hardcodes a count | w4-enforce |

No test is deleted. The control_subagents grammar tests are untouched because the new spelling maps to the existing `subagents:control` kind. Signal tests for stages without units are untouched; w5-signal reports any that changes.

Order of work: the contract session, which the installed binary runs and freezes first (rule 14 of the settled decisions); foundation; wave 1 (w1-store, w2-check, w4-enforce, w5-signal, w6-verb); wave 2 w3-amend after w2-check, which it calls; contracts run red to green against the finished code; one review round with the logic probe on unit_claims_check.rs and unit_amend.rs.

Risk-checklist walk (references/v2-contracts.md Section 2):

- Untrusted input: unit ids, paths, symbols and reasons come from plan text and from a session. The daemon validates an amend before the first write (`amend_refuses_owns_outside_the_stage_files`, `amend_refuses_owns_of_another_unit`, `amend_strips_control_characters`, `amend_with_no_claims_is_refused`); the record, signal, refusal, settle note and show output strip control characters (`plan_text_is_cleaned_before_it_is_recorded`, `plan_text_is_single_line`, `signal_lists_a_held_unit`).
- Filesystem paths and symlinks: the store refuses symlinked directories and state file and reads at most 1 MiB (`a_symlinked_state_file_is_refused`, `an_oversized_record_is_refused`, `a_stage_id_that_climbs_out_is_refused`); briefs read for the check skip symlinks, oversized files and paths outside the worktree (`brief_texts_skip_unsafe_and_oversized_files`); the hook reads no symlinked or oversized state file (spawn-guard-held-unit.sh).
- Process I/O volume: one tree read per stage attempt, bounded by a timeout (`a_slow_check_records_unchecked`); the signal section is capped at 40 units and 8 KiB (`the_section_is_capped`); revisit the cap when a stage routinely holds more than 40 units.
- Configuration propagation: no config key. The hook file joins the installed set (`LOOM_HOOKS`), proven by the five harnesses and the wiring entry.
- Lifecycle and concurrency: the record is written only under the stage admission lock the caller already holds (`record_survives_restart_cleared_by_reset`, `an_existing_record_is_not_recomputed`); reset and retry clear it through `forget`, built by compiled-skeleton. The gate result is unchanged (`check_error_records_unchecked_and_the_stage_starts`, the `provision_gate` tests).
- Reachability: six `reachable` entries and eight wiring entries on the consumers; the contracts drive each entry point.
- External data correctness: fixtures are Rust beside Python in every test that reads a project; the verb and guard read no project.
- Check-then-use: amend validates and re-checks under the lock `apply_worker_control` already holds and writes once (`amend_with_resolving_claims_releases_the_unit`, `amend_that_still_fails_stays_held`), for every unit of the stage, since ownership moved (`an_amend_that_uncovers_a_caller_holds_the_other_unit`); a refused amend leaves the record bytes unchanged.
- Rule scope: the hold rules cover a failure with a unit, a warning naming a unit, and a failure with no unit, which holds nothing (`a_plan_file_path_failure_holds_nothing`); the refusal covers the unit id, the record's brief path and `--after` (`a_start_after_a_held_unit_is_refused`); help and show relay nothing (`stage_units_show_relays_nothing`).

Expected critical path: about 88 minutes (contracts 15, w2-check 30 then w3-amend 30, logic probe 5, one review round with fixes 10, gate 8). The longest chain is two workers.

Files of earlier plans it touches: `loom/src/orchestrator/core/provision_gate.rs`, `loom/src/native_worker/admission.rs`, `loom/src/orchestrator/signals/v2_section.rs`, `loom/src/relay/payload.rs`, `loom/src/cli/types_stage.rs` (389 lines at 62beb743c, one variant only), `loom/src/cli/dispatch_stage.rs`, `loom-hooks/spawn-guard.sh` (299 lines; the new function lives in a sourced file because `_spawn_policy.sh` is 399), `loom-hooks/_relay_kinds.sh` and the relay-guard `kind.rs`, read at 62beb743c. Stage compiled-skeleton's names (`unit_claims::forget`, `BusyOp::UnitClaims`, `UnitSpec`, `TreeView`, `ClaimText`, `resolve_claims`, `unowned_consumers`) are conditions at the stage base. Every brief tells its worker to read its code map again at the stage base, anchor by symbol and report a name that moved.

Left for the doctrine stage: the loom-orchestration skill's section on native units (the units section, the held state, `loom stage units amend`); the main-agent signal text that describes the gate; the relay commands table (the new verb relays as a worker control request); the header comment of `loom-hooks/spawn-guard.sh`. Sentinel: `rg -F 'loom stage units amend' skills agents` returns nothing at the end of this stage.

Left for plan 5: no reader of `unit-claims/` in loom status or the web UI; the spawn-guard arm stays prompt-text matching (advisory).

Size estimate: production +640 / -0 lines; tests +760 / -0 lines.

### Stage: contract-liveness (the companion writer's liveness: adoption, routing, heartbeat, quiet predicate, phase)

Implements: none

Purpose. Stage contract-beside starts the contract writer beside the stage session and tracks it in a second map and in Stage.unit_record.contract_session. This stage gives every site that watches a stage's agents that companion. A restart adopts the stage session and the writer each into its own slot, and a stage that is queued again starts its stage session beside a writer that still lives. The coherence repair never links stage.session to the writer. The writer's exit, crash and hang are replaced under the contract budget and never reach the stage session's recovery; a writer at its context ceiling is continued uncharged; a writer that waits for the operator is left alone. A handoff or a stall of the stage session leaves the writer, a park, a block and a verdict take both. The writer writes its own heartbeat file, heartbeat/<stage>.contract.json, which the watcher reads for the writer's record and as no stage. The quiet predicate of plan 1 (TreeWriters) counts a live writer, so neither the daemon's gate trigger nor the worker-out refusal of loom check settles while the writer is out. phase_for and the status surfaces show the contract phase while the writer lives (decisions K3, K6, K7, K8 of the settled-decisions file of this plan).

Why its own stage. Q1 yes: the workers call companion.rs (needs_contract_writer, live_contract_session) and read Orchestrator.contract_sessions and Stage.unit_record.contract_session, which stage contract-beside builds and merges first; the dependency reason sits in the YAML. Q2 no: four files of contract-beside are edited again after it merged, each in another place: core/companion.rs (one call line), event_handler/stage_takedown.rs, event_handler/freeze_refusal.rs (one heartbeat read) and event_handler.rs. Q4 yes: with contract-beside the territory is ten workers of up to 30 minutes. It shares no file with contract-freeze, contract-guard or the doctrine stage. Plan 1 files it touches (submit_quiet.rs, verify_timing.rs) are conditions on plan 1's names (plan 1, stage gate-autorun); plan 1's gate_autorun.rs is not edited.

Workers (l1 runs on opus for the cross-module invariant; l2, l4 and l5, event routing, the persistence path and the takedowns, are codex sol units, and l3 and l6, whose edits are listed one by one, are agy neon units, by the operator's lane choice):

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| ------ | ---- | ---- | ----------- | -------------- | ---------- |
| l1-adoption | Adoption and coherence per kind: adopt the stage session and the writer each into its own slot, coherence repair never relinks stage.session to the writer, restart recovery of both with the budget tests over the companion (about 30 min) | opus (why: cross-module invariant, the repair never re-links the stage session to the writer, and restart adoption works across two maps) | loom/src/orchestrator/core/session_adoption.rs, loom/src/orchestrator/core/coherence.rs, loom/src/orchestrator/coherence.rs, loom/src/orchestrator/core/orphan_adoption.rs, loom/src/orchestrator/core/orphan_adoption/companion.rs (new), loom/src/orchestrator/core/recovery_sessions.rs, loom/src/orchestrator/core/session_adoption_tests.rs, loom/src/orchestrator/core/coherence_tests.rs, loom/src/orchestrator/core/companion_adoption_tests.rs (new), loom/src/orchestrator/core/contract_budget_tests.rs | companion.rs signatures of stage contract-beside (read only); live_contract_writers and live_stage_sessions, (work_dir, stage) -> Result<Vec<Session>>, in orchestrator/coherence.rs; live_worker_sessions keeps counting the writer for its other callers | doc/plans/briefs/compiled-plans/contract-liveness/l1-adoption.md |
| l2-routing | Exit, crash and hung-session routing: the writer's silence is read from its own heartbeat, and it goes to its own path (replace under the budget), never to the stage session recovery (about 30 min) | codex sol (why: operator's lane choice; event routing across the monitor and the handlers; the writer path and the stage path must never cross) | loom/src/orchestrator/monitor/detection.rs, loom/src/orchestrator/monitor/session_events.rs, loom/src/orchestrator/monitor/hung_latch.rs, loom/src/orchestrator/monitor/hung_latch/writer.rs (new), loom/src/orchestrator/core/event_handler/recover_hung.rs, loom/src/orchestrator/core/event_handler/recover_hung_forward.rs, loom/src/orchestrator/core/event_handler/recover_hung_writer.rs (new), loom/src/orchestrator/core/event_handler/recover_hung_writer_tests.rs (new), loom/src/orchestrator/core/crash_handler.rs, loom/src/orchestrator/core/crash_redelivery_tests.rs, loom/src/orchestrator/core/crash_writer_tests.rs (new), loom/src/orchestrator/monitor/session_events/tests.rs, loom/src/orchestrator/monitor/tests/detection.rs | matches_owner, writer_wait::waits and kill_agents of stage contract-beside; contract_heartbeat of l3 through its pinned signature | doc/plans/briefs/compiled-plans/contract-liveness/l2-routing.md |
| l3-heartbeat | The writer heartbeat file heartbeat/<stage>.contract.json: store paths, watcher cache, hook writers, cases added to the existing hook test heartbeat-protocol.sh, one cleanup call in companion.rs; the Stop hook and the refused-freeze quiet test read the writer's file (about 25 min) | agy neon (why: operator's lane choice) | loom/src/orchestrator/monitor/heartbeat_store.rs, loom/src/orchestrator/monitor/heartbeat.rs, loom/src/orchestrator/monitor/heartbeat/side.rs (new), loom/src/orchestrator/monitor/heartbeat/tests.rs, loom-hooks/_heartbeat.sh, loom-hooks/_post-tool-heartbeat.sh, loom-hooks/session-start.sh, loom/src/orchestrator/core/companion.rs, loom-hooks/tests/heartbeat-protocol.sh, loom/src/commands/hook/idle_stop.rs, loom/src/commands/hook/idle_stop_tests.rs, loom/src/orchestrator/core/event_handler/freeze_refusal.rs | pinned CONTRACT_STEM_SUFFIX, contract_heartbeat_path, cleanup_contract_heartbeat, contract_heartbeat, remove_contract; the one companion.rs edit is the call in retire_contract_session; heartbeat.rs is at 392 lines and the judge cache methods move to side.rs first | doc/plans/briefs/compiled-plans/contract-liveness/l3-heartbeat.md |
| l4-quiet-phases | The quiet predicate counts the live writer, the refusal names it, phase_for and the status surfaces show the contract phase while the writer is live (about 25 min) | codex sol (why: operator's lane choice; plan 1 names are conditions and the phase change touches the stage persistence path) | loom/src/host_verify/submit_quiet.rs, loom/src/host_verify/submit_quiet_writers.rs, loom/src/host_verify/submit_quiet_tests.rs, loom/src/commands/verify_timing.rs, loom/src/commands/verify_timing_tests.rs, loom/src/models/stage/phases.rs, loom/src/models/stage/phases_tests.rs, loom/src/fs/stage_store/persistence.rs, loom/src/fs/stage_store/persistence_phase_tests.rs (new), loom/src/status/attention_model.rs, loom/src/status/attention_model_tests.rs, loom/src/status/data/mod.rs, loom/src/status/data/collector.rs | plan 1, stage gate-autorun: TreeWriters, tree_writers, worker_refusal, settled_quiet (conditions); pinned phase_for fifth parameter and StageSummary.contract_writer | doc/plans/briefs/compiled-plans/contract-liveness/l4-quiet-phases.md |
| l5-takedown | Who is taken down with whom: a handoff or a stall of the stage session leaves the writer, a park takes both; the writer's context ceiling ends in an uncharged continuation (about 25 min) | codex sol (why: operator's lane choice; a takedown decides which live agent is killed) | loom/src/orchestrator/core/event_handler/stage_takedown.rs, loom/src/orchestrator/core/event_handler/writer_takedown.rs (new), loom/src/orchestrator/core/event_handler/writer_takedown_tests.rs (new), loom/src/orchestrator/core/event_handler.rs, loom/src/orchestrator/core/loop_recovery/mod.rs, loom/src/orchestrator/monitor/ceiling.rs, loom/src/orchestrator/monitor/handoff_watch.rs | matches_owner, kill_agents and retire_contract_session of stage contract-beside; l2 reports the writer's BudgetExceeded, l5 handles it | doc/plans/briefs/compiled-plans/contract-liveness/l5-takedown.md |
| l6-readers | The remaining readers of a stage's one session: the continuation handoff, the completion, loom attach and the web terminal, loom test admission, loom subagents watch (about 20 min) | agy neon (why: operator's lane choice) | loom/src/handoff/generator/lookup.rs, loom/src/handoff/generator/lookup_tests.rs, loom/src/orchestrator/core/completion_handler.rs, loom/src/orchestrator/core/completion_retire_tests.rs, loom/src/commands/attach/mod.rs, loom/src/commands/attach/tests.rs, loom/src/host_verify/test_jobs/queue.rs, loom/src/host_verify/test_jobs/queue_tests.rs, loom/src/host_verify/test_jobs/drain.rs, loom/src/host_verify/test_jobs/drain_tests.rs, loom/src/commands/subagents/wait/identity.rs | Stage.unit_record.contract_session; matches_any_attempt (stage compiled-skeleton); Orchestrator.contract_sessions | doc/plans/briefs/compiled-plans/contract-liveness/l6-readers.md |

Territories are disjoint; no path sits in two rows (core/companion.rs is in l3's row only, and l1, l2 and l5 read it). Six rows, none owning a single path. The contract session is no row: two contract files, one writer.

Order of work. The contract session writes and freezes loom/src/orchestrator/core/event_handler/writer_liveness_contract_tests.rs (with its mod line in event_handler.rs) and loom/tests/contract_liveness_contracts.rs. One wave: l1 to l6 start together; l2 calls l3's contract_heartbeat through its pinned signature, so its build ends clean once l3 has written that method, and its tests run then. Then git status for edits outside each row, the logic probe on core/session_adoption.rs, core/recovery_sessions.rs and event_handler/writer_takedown.rs, one review round with its fixes, the gate.

Risk-checklist walk (references/v2-contracts.md Section 2):

- Untrusted input: a stage id and a session id name heartbeat files and map keys; the writer file name is built from the stage id plus a fixed suffix, as the judge file is (an id ending in .contract collides, as .adjudication does; stage id rules are out of scope). Contract hung-writer-routed-to-writer-path reads the literal file name.
- Filesystem paths and symlinks: the hook refuses a symlinked heartbeat path for the writer file as for the stage file; the cases added to the hook test heartbeat-protocol.sh cover it with the shared writable gate. No contract; the existing symlink test (post-tool-use-symlinked-heartbeat.sh) stays green.
- Process I/O volume and scale: not touched beyond one more small file in the heartbeat directory per stage.
- Configuration propagation: the hung escalation threshold is the existing one; hung-writer-routed-to-writer-path sets the writer file older than it and the stage file fresh.
- Lifecycle and concurrency: restart-readopts-both (adoption after a daemon restart, no new session, budget unchanged); hung-writer-routed-to-writer-path (kill and replacement, stage untouched; a writer with a fresh heartbeat of its own left alone); stage-session-takedown-leaves-the-writer; the l1 tests for a dead writer, a dead stage session or both after a restart, and for a queued stage beside a live writer; the l5 tests for the ceiling and the park; the hung and budget latches hold session ids, so a writer is latched under its own (l2 tests).
- Reachability from the entry point: reachable checks for live_contract_writers from reconcile_executing_stages and recover_hung_writer from on_session_hung_with; wiring on the watcher, the retire call, the hook and the status flag; unfrozen-writer-not-quiet drives loom check.
- External data correctness: session records and heartbeat JSON are loom's own shapes; the hook test copies the judge test's payload shape; the hook reads LOOM_SESSION_TYPE, whose Contract value is contract (l3 verifies it at the base).
- Check-then-use and rule scope: the repair must not link to the newest live worker of any kind (coherence-never-relinks-to-writer); the quiet predicate reads the record and the pid and not contract_session alone (unfrozen-writer-not-quiet); a writer's heartbeat answers for the writer and never for the stage (writer_heartbeat_never_overwrites_stage_heartbeat); is_contract_phase follows the writer flag and not the kind of stage.session.

Frozen tests (searched over the test files of the changed behaviour; each owned by the worker named):

| Test | File | What changes | Worker |
| ---- | ---- | ------------ | ------ |
| a_live_contract_session_is_adopted_for_a_v2_standard_stage | loom/src/orchestrator/core/session_adoption_tests.rs | the result is Absent and the stage stays Queued; the writer lands in contract_sessions and contract_session; stage.session stays None | l1-adoption |
| a_live_stage_session_wins_over_a_live_contract_session | loom/src/orchestrator/core/session_adoption_tests.rs | renamed both_live_sessions_are_adopted_per_kind; both kinds adopted each into its slot | l1-adoption |
| an_executing_v2_stage_on_its_contract_session_is_left_alone | loom/src/orchestrator/core/coherence_tests.rs | renamed an_executing_stage_naming_its_writer_as_its_session_is_repaired_to_the_stage_session | l1-adoption |
| executing_v2_standard_stage_naming_its_contract_session_is_coherent | loom/src/orchestrator/coherence.rs (mod tests) | renamed ..._is_incoherent; a Contract session in stage.session is a kind mismatch | l1-adoption |
| the seven tests of contract_budget_tests.rs | loom/src/orchestrator/core/contract_budget_tests.rs | the shared fixture puts the dead writer in contract_session beside a dead stage session; names, statuses and budgets stay | l1-adoption |
| a_contract_writers_exit_is_never_redelivered_as_a_crash | loom/src/orchestrator/core/crash_redelivery_tests.rs | the stage names its writer in contract_session and a live Stage session in session; the assertion is unchanged | l2-routing |
| phase_for callers (8) | loom/src/models/stage/phases_tests.rs | a fifth argument false | l4-quiet-phases |
| is_contract_phase tests and every StageSummary literal | loom/src/status/attention_model_tests.rs, loom/src/status/data/mod.rs, loom/src/status/data/collector.rs, loom/src/commands/verify_timing_tests.rs | contract_writer: true where a contract phase is modelled, false elsewhere; other literals found by compile error are edited one construction each and reported | l4-quiet-phases |

Expected critical path: about 90 minutes (contracts 25, slowest worker l1 or l2 30, logic probe 10, review round with fixes 15, gate 10).

Notes on files of earlier plans: loom/src/host_verify/submit_quiet.rs, its child submit_quiet_writers.rs and its test file, and loom/src/commands/verify_timing.rs, are plan 1's (plan 1, stage gate-autorun); while a contract writer is live, settled_quiet stores the key it sees, so the quiet period starts again when the writer retires (read at d1f0d20c6: it returns false without storing, and an old record of the same key would settle at once). monitor/heartbeat.rs is at 392 lines: l3 moves the judge cache methods to heartbeat/side.rs and adds the writer's there. the TreeWriters field, writing(), worker_refusal and settled_quiet are read at the stage base, and a name that moved is applied to its renamed symbol and reported. If plan 1 has not merged, l4 stops and reports. core/companion.rs, core/orchestrator.rs and core/session_lifecycle.rs belong to the finished stage contract-beside; of the first only the one cleanup_contract_heartbeat call in retire_contract_session is edited here, and in event_handler/freeze_refusal.rs only the heartbeat read of writer_is_quiet. monitor/hung_latch.rs is at 364 lines, recover_hung.rs at 396 and stage_takedown.rs at 379: new code goes to hung_latch/writer.rs, recover_hung_writer.rs and writer_takedown.rs. The web side of StageSummary.contract_writer (schema and contract phase) is stage compiled-skeleton's; this stage sends the key and owns no web file.

What stays uncovered, on purpose: an agent that runs with no session record at all is looked for only while no other live record of the stage exists (orphan_evidence), so a recordless stage session beside a live writer is not found; every launch writes its record first. A handoff or a stall of the stage session cancels the stage's host jobs, a running freeze of the writer among them, and the writer runs the freeze again. The lifecycle hooks (a subagent's stop, an idle teammate) refresh no heartbeat for the writer, because they compare with the stage record's session; the tool calls of its subagents do, and a running subagent holds the kill.

Left for the doctrine stage: sentences this stage makes false. A skill or template text that says a status line shows the contract phase only for a Contract session (l4 names the file if it finds one). Sentinels from contract-beside's list that this stage does not change stay with that stage.

Left for plan 5: any knowledge section that describes the writer as the stage's only session (patterns, contract phase) is rewritten there. The writer's subagent heartbeat refresh (loom_lifecycle_refresh_heartbeat gates on the stage record's session field) writes nothing for a writer: a gap reported by l3, not widened.

Size estimate: production +430, production -110, tests +700, tests -190.

### Stage: doctrine (Doctrine on every surface)

Purpose. Rewrite the text that teaches planners and stage sessions, so it matches what stages contract-beside, contract-liveness, contract-freeze, contract-guard, units-verify, plan-claims, regenerated-merge, single-stage and stage-start-claims built. Units replace the worker table; the contract writer is a companion session; claims and waive replace the foundation worker; regenerated paths force no stage edge; a plan with exactly one standard stage has no integration-verify stage. Every example names three ecosystems. The stage also writes the conversion of a plan written with worker tables (V6): one new reference of the plan-writer skill, `references/converting-worker-tables.md`, named in the skill's reference table. It is the one skill file that describes a worker table, because it is what a session reads to remove one.

The plan-template.md block becomes the one-stage form with a two-unit block and passes the worktree's own loom plan verify (pin test template_skeleton_carries_implements_and_verifies). Plan 1's doctrine may already have removed some retired phrases at the stage base; the acceptance rg checks were each read to fail at 3d7d3271f, and the check of a phrase plan 1 removed already passes and needs no action. Q-test: Q2 forces this stage (doctrine text has one owner, common.md rule 2), Q4 against merging it into a code stage.

Why its own stage. It owns skills/**, README.md, CLAUDE.md.template, agents/**, the three pressure texts (commands/pressure.md, codex/skills/pressure/SKILL.md, loom/src/pressure/agy_review.md), the signal text constants and the pins, which no other stage of this plan edits. It would exceed one session if folded into a code stage: six workers, about 1,500 lines of briefs.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| ------ | ---- | ---- | ----------- | -------------- | ---------- |
| w1-skill | plan-writer SKILL.md: sections 2 to 6, the checklist, the v2 field table and the reference table row (about 30 min) | codex sol (why: operator's lane choice; 26 rows in one file near its line limit, with literals pinned by tests that must survive) | skills/loom-plan-writer/SKILL.md | literals pinned by w6; sentinels read again at the stage base | doc/plans/briefs/compiled-plans/doctrine/w1-skill.md |
| w2-refs-plan | v2-contracts, plan-template, bookend-stages, verification-rules (about 30 min) | codex sol (why: operator's lane choice; plan-template.md must pass the worktree build of loom plan verify; 36 KB v2-contracts.md with 12 rows) | skills/loom-plan-writer/references/v2-contracts.md, skills/loom-plan-writer/references/plan-template.md, skills/loom-plan-writer/references/bookend-stages.md, skills/loom-plan-writer/references/verification-rules.md | template brief paths doc/plans/briefs/<slug>/w1-core.md and w2-tests.md read by w6 | doc/plans/briefs/compiled-plans/doctrine/w2-refs-plan.md |
| w3-refs-rest | authoring-detail, parallelization, stage-sizing, grounding-protocols, codex-implementers, sandbox: worker tables become unit blocks; the new conversion reference (about 30 min) | agy neon (why: operator's lane choice) | skills/loom-plan-writer/references/authoring-detail.md, skills/loom-plan-writer/references/parallelization.md, skills/loom-plan-writer/references/stage-sizing.md, skills/loom-plan-writer/references/grounding-protocols.md, skills/loom-plan-writer/references/codex-implementers.md, skills/loom-plan-writer/references/sandbox.md, skills/loom-plan-writer/references/converting-worker-tables.md | lane haiku lines counted by w6 (P and A); the conversion reference pasted whole from the brief | doc/plans/briefs/compiled-plans/doctrine/w3-refs-rest.md |
| w4-runtime-doc | orchestration skill, CLAUDE.md.template, lead-engineer agent, README, one sentence of the three pressure texts (about 30 min) | codex sol (why: operator's lane choice; byte ceilings with 4 bytes of room on the template and none on the skill; the literal share a design decision pinned on six surfaces) | skills/loom-orchestration/SKILL.md, CLAUDE.md.template, agents/loom-lead-engineer.md, README.md, commands/pressure.md, codex/skills/pressure/SKILL.md, loom/src/pressure/agy_review.md | 40 frozen template lines stay; sizes measured by w6 | doc/plans/briefs/compiled-plans/doctrine/w4-runtime-doc.md |
| w5-signal-text | text constants of the contract signal, stage signal and merge signal; two skills (about 25 min) | agy neon (why: operator's lane choice) | loom/src/orchestrator/signals/contract/rules.rs, loom/src/orchestrator/signals/contract.rs, loom/src/orchestrator/signals/v2_section.rs, loom/src/orchestrator/signals/merge.rs, skills/loom-dead-code-check/SKILL.md, skills/loom-swift/SKILL.md | string literals and one new branch of v2_section.rs, given whole in the brief; cargo check of its crate part | doc/plans/briefs/compiled-plans/doctrine/w5-signal-text.md |
| w6-pins | pin tests, byte ceilings, tests that assert retired text (about 30 min) | codex sol (why: operator's lane choice; iterates on failing pins that read surfaces five other workers wrote, and sets ceilings from measured sizes) | loom/tests/routing_guidance_contracts.rs, loom/tests/planning_guidance_contracts.rs, loom/src/orchestrator/signals/tests_size.rs, loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs, loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs, loom/src/orchestrator/signals/tests_doctrine_prefixes.rs, loom/src/orchestrator/signals/tests_doctrine_v2.rs, loom/src/orchestrator/signals/contract_tests.rs, loom/src/orchestrator/signals/tests_merge.rs, loom/src/orchestrator/signals/v2_section_tests.rs, loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs | wave 2, after w1 to w5; the frozen contract file is read only | doc/plans/briefs/compiled-plans/doctrine/w6-pins.md |

Order of work. The contract session first (rule 14 of the settled decisions), then the foundation (a check that the mod.rs line of the contract file stands), wave 1 (w1 to w5 in one message), wave 2 (w6-pins), the review round and the gate.

Risk checklist walk (references/v2-contracts.md Section 2):
- Doctrine units, lane why rule: units-replace-worker-tables, lane-why-rule-is-taught.
- Claims and waive: claims-replace-foundation-worker.
- Regenerated paths: regenerated-paths-are-taught.
- Companion writer in the signal text: contract-writer-works-beside; the branch for a stage that is not frozen yet: test an_unfrozen_stage_is_told_its_writer_works_beside_it.
- One-stage plans: one-stage-plan-needs-no-iv.
- Staffing from the units section: stage-session-staffs-from-units.
- Byte ceilings, pins, template verify: tests_size.rs and delegation byte_caps_hold, the three routing and planning pin tests (acceptance).
- Retired phrases: 36 rg -F criteria expecting exit 1, each of which finds its phrase at d1f0d20c6 (four phrases plan 1 already removed are left to the contracts and the sweep of w6-pins), each with its -g globs before the `--` (after it rg reads them as paths and exits 2). The conversion reference passes each: it names the columns of a worker table as a comma list and holds none of the phrases.
- Conversion of old plans: conversion-reference-states-its-rules, verify-names-an-existing-reference; plan_writer_references_are_embedded (the reference ships with the skill).
- Concurrency, security, persistence, error paths: none; text only.
Contract preconditions: the surfaces are read through include_str! and test_prose; no function with an early return runs.

Planned edits of existing tests

| Test | File | What changes | Owner |
| ---- | ---- | ------------ | ----- |
| worked_examples_carry_haiku_rows | loom/tests/routing_guidance_contracts.rs | counts lane haiku unit blocks (1 and 2) instead of Tier tables | w6-pins |
| plan_writer_states_the_routing_rules | loom/tests/routing_guidance_contracts.rs | first needle becomes "Start every unit on the floor lane." | w6-pins |
| template_skeleton_carries_implements_and_verifies | loom/tests/planning_guidance_contracts.rs | plan path PLAN-feature-a.md; an empty file at each brief path | w6-pins |
| claude_md_template_stays_under_its_size_ceiling, orchestration_skill_stays_under_its_size_ceiling | loom/src/orchestrator/signals/tests_size.rs | both ceilings set to the measured sizes | w6-pins |
| byte_caps_hold | loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs | both caps set to the measured sizes | w6-pins |
| floor_lanes_name_luna_and_helium_with_a_stated_reason, plan_writer_surfaces_state_the_shape_and_worker_rules | loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs (plan 1, stage doctrine; only if present) | plan-writer needles read the unit wording | w6-pins |
| any test found by rg -F for a retired phrase | owned test files | needle becomes the new wording | w6-pins |

Size ceilings. This stage raises one ceiling. The old values are measured at d1f0d20c6; the new ones are measured on a copy of the file with the brief's replacement texts applied.

| Ceiling | Constants | File size now | Old | New | Change |
| ------- | --------- | ------------- | --- | --- | ------ |
| Orchestration skill, bytes | `ORCHESTRATION_SKILL_MAX_BYTES`, `ORCHESTRATION_SKILL_CAP` | 28,966 | 28,966 | 29,797 | raised by 831 |
| CLAUDE.md template, bytes | `CLAUDE_MD_TEMPLATE_MAX_BYTES`, `CLAUDE_MD_TEMPLATE_CAP` | 21,746 | 21,750 | 21,745 | lowered by 5 |

The raise is the units and contract writer text of rows O1, O2, O4 and O5 in the skill every stage main session loads; the skill has no room today. w6-pins sets each constant to the size `wc -c` gives after w4-runtime-doc returns. A size above 29,797 for the skill or 21,750 for the template is not covered by this plan: w4 shortens its text. Unchanged: `STABLE_PREFIX_MAX_BYTES` and `STANDARD_PREFIX_CEILING` (8,418), `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES` (9,902), `PREAMBLE_BLOCK_MAX_BYTES` (765), `PLAN_OVERVIEW_MAX_BYTES` (4,096). The plan-writer skill has no byte ceiling (60,271 bytes now, about 64,200 after w1-skill); its line limit stays 397: w1's rows alone would bring it from 395 to 400, so w1 first joins the wrapped Implementation lanes paragraph into one line, which takes 10 off.

Plan 2's `verification_core_doctrine_contract_tests.rs` reads five surfaces this stage edits (the orchestration skill, the plan-writer skill, v2-contracts.md, sandbox.md, README.md) and the unedited template line and review-gate text. None of its pinned phrases stands in a sentence a row of this stage replaces, and no replacement text holds a phrase it retires (each checked at d1f0d20c6), so the file stays outside `files`; the acceptance command over `orchestrator::signals::` runs it.

Expected critical path: foundation 3, wave 1 slowest worker 30, w6-pins 25, review round 15, gate 15: about 90 minutes at the limit, 80 expected.

Files of earlier plans touched: the plan-writer and orchestration skills, README.md and the template (plan 1 and the agy plan edit them first: sentinels are read again), plan 1's tail_shape_doctrine_contract_tests.rs (only if present).

Left for the doctrine stage: nothing. Left for plan 5: template sentences about units and the contract writer (the template is reduced there); knowledge topics that describe the serial contract phase and worker tables (knowledge-distill); the text of loom/src/orchestrator/signals/format/native_doctrine.rs that still says "file-ownership table"; hand_off_frozen_contract_phases text if no caller remains.

Size estimate: production lines added 680, deleted 700 (skills, README, agents; about 40 lines of Rust string constants); test lines added 220 (contract file about 150), deleted 60.

### integration-verify

**Stage type: bookend.** It runs after `doctrine` on the merged tree. Its acceptance is the repository's whole gate: every test target, the doc tests, the lint with warnings as errors, the formatter, the documentation build, the web suite and its typecheck. The stage's session and the gate run the installed loom, which predates this plan, so the acceptance proves each stage's change through a contract test it names in the whole suite's `stdout_contains`, or through `cargo run` of the worktree's own binary:

- Every contract of the eleven stages passes by name in the whole suite.
- The plan template (a one-stage plan with units and no integration-verify stage) and the fixture of real unit blocks from plans 4 and 5 verify clean: the pin test `template_skeleton_carries_implements_and_verifies` and the contract `later_plan_unit_blocks_verify` run in the whole suite and are named in its expected output.
- `stage units --help` of the worktree's binary lists `show` and `amend`.
- No stub remains: no file under `loom/src` holds the text `replaced by stage` followed by a stage id. The phrase without an id stays in one pin test of plan 1 (`loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs`), so the search asks for the id.
- The conversion of a plan written with worker tables is followed once: one subagent that has read nothing of this plan converts a copy of the old-form fixture by the skill's reference and runs the worktree build's `loom plan verify --strict` on the result; the session compares the result with five statements the stage's description gives (the `after` entries of the stage with a stated order, the stage with no stated order left without units, nothing invented for the stage with no table, what verify still names, nothing else changed). It is a reported step: one run by one model on one small plan shows that the text can be followed. It does not show that every plan converts right.
- The freeze of a companion writer passes the whole relay: `contract-beside` and `contract-freeze` merge side by side and each builds one of its two checks, so this stage's session writes the test `a_companion_writers_freeze_passes_the_whole_relay`, which the whole suite's expected output names.
- The two stages that merged side by side around the claim checks, `plan-claims` and `stage-start-claims`, are proved together: this stage's session writes the test `an_amend_over_a_real_repository_releases_the_unit`, which runs the check and an amend with the real claim functions over a real repository and a distinct worktree id, and one reviewer drives the stage-start check over a fixture stage in a project that is not Rust.

Reviewers run in parallel: concurrency (two sessions on one stage: adoption, coherence, exit and hang routing, the freeze beside a live worktree, the regeneration outside the merge lock, the claims record under the admission lock), security (writer-authored code in the base checkout, plan-supplied regeneration commands from the init snapshot under confinement, session-supplied claims in the amend, plan text printed in messages and the signal, the commit guard as the separation between the party that writes a test and the party that must pass it), and doctrine against code (every key, command, message and section name the skills, the signal and the README give exists with that spelling in the worktree's build; every example on a generic surface is given for at least three ecosystems). One reviewer walks the plan-time checks through a single-package project in another language, a Python service and a Go module, and states what verify reports for a missing path, a changed symbol with an unowned caller, and a regenerated lockfile.

The session measures the lines added and deleted outside tests and reports both numbers; no bar binds them.

### knowledge-distill

**Stage type: bookend.** It curates the stage memories into `doc/loom/knowledge/`, applying every `stale-knowledge:` memory first. Sections this plan makes stale, named by the stages and found at 3d7d3271f: `architecture/contract-phase.md` (the serial order, the tracking key, which the tree spells `loom-v2-contract-<stage>`), `architecture/contract-collection.md` (where a contract runs at the freeze), `architecture/plan-lifecycle-and-fields.md` ("Plan Version 2", "What `loom plan verify` Rejects Before a Stage Runs": units, waive, regenerated, claims, the consumers bucket, the one-stage plan), `conventions/plan-yaml-and-hooks.md` (the worker-table rule), `architecture/merge-flow.md` (regeneration at merge), `architecture/orchestrator-loop.md` and `mistakes/sessions-and-liveness.md` (its current-state pointers only: two sessions on one stage), `architecture/stage-build-cache.md` (the freeze checkout and its cache), `patterns/subagent-hierarchy.md` and `mistakes/plan-authoring.md` (worker tables; the mistake entries stay as history). Two pages need no rewrite, read at d2c60544e. `architecture/signal-generation.md` holds no text about units: the stage adds a section there on the units section of the stage signal (`append_units_section` in `loom/src/orchestrator/signals/units_section.rs`), and replaces nothing. `patterns/doctrine-cross-surface.md`, section "Doctrine Block Cross-Surface Pinning", names the four ceiling constants of `loom/src/orchestrator/signals/tests_size.rs` and sends the reader there for their values; it states no byte figure, so the ceilings this plan moves need no correction in it. It checks `README.md` against the merged binary where the doctrine stage wrote rows.

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  provision:
    - working_dir: "web"
      command: "test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile --ignore-scripts --backend=copyfile --config=/dev/null"
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read:
        ["~/.ssh/**", "~/.aws/**", "~/.config/gcloud/**", "~/.gnupg/**"]
    network:
      allowed_domains:
        [
          "crates.io",
          "index.crates.io",
          "static.crates.io",
          "registry.npmjs.org",
        ]
      allow_local_binding: false
      allow_unix_sockets: []
  stages:
    - id: compiled-skeleton
      name: "Unit types, regenerated paths, claim signatures and registrations"
      summary: "Adds the plan keys units, waive and regenerated with their types and the unit lanes, carries units on the stage record, snapshots regenerated paths at init, pins the claim-check signatures with stubs that fail loudly, and registers two busy operations and the unit-claims read directory. A plan without the new keys behaves as before."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        Build decisions U1 to U6 of doc/plans/briefs/compiled-plans/common.md (section "Stage compiled-skeleton" and "The unit schema"): the unit types, the Lane words, the keys units, waive and regenerated, the copy of units onto the stage record, the regenerated-path matcher and its init snapshot, the claim-check signatures with stubs that fail loudly, two BusyOp variants with their web enum, and the unit-claims state read directory. Read that file, then your own brief. A plan without the new keys parses, serialises and runs as before.
        Five seams later stages share are built too (worker w5-seams): matches_any_attempt beside matches_attempt in loom/src/stage_service/ownership.rs (true for the stage session or the contract writer session, no caller switched), loom::unit_claims::forget with calls at stage reset (inside reset_and_cancel, where the results::forget call moves too), stage retry and a new worktree (there a failed claims forget warns and never blocks the start), loom::unit_claims::completion_note(work_dir, stage_id) -> Option<String>, None until stage stage-start-claims writes the record, called by loom stage complete after the stage completed (follow_application in commands/stage/complete_relay.rs and complete in commands/stage/complete.rs, which print the line), an empty consumers bucket on VerifyWarnings at every consumer of the warnings, and push_stage_warnings_in_plan in loom/src/plan/schema/validation/preflight_stage.rs (it calls push_stage_warnings and ignores the slice of stages) with the call in validate_structural_preflight switched to it, so stages single-stage and units-verify each keep their own file.
        Use parallel subagents and skills to maximize performance.
        
        PUBLIC SURFACE (the contract session writes loom/tests/compiled_skeleton_contracts.rs against these; every name is pub):
        - loom::models::stage::{UnitSpec, UnitFacts, RiskClass, Lane, WaivedPath, UnitRecord} in loom/src/models/stage/units.rs; all but UnitRecord are re-exported from loom::plan::schema. Lane has ALL, as_str, provider, is_floor; the ten lane words are haiku, sonnet, opus, codex luna, codex terra, codex sol, codex astra, agy helium, agy neon, agy carbon, and any other word fails with serde's unknown variant text that lists the ten. UnitFacts defaults to settled true, mechanical false, risk none; RiskClass is kebab-case. UnitSpec, UnitFacts, WaivedPath and RegeneratedPath deny unknown keys.
        - StageDefinition gains units and waive; Stage gains unit_record: UnitRecord (flattened; units, waive, contract_session: Option<String>). copy_shared_stage_fields! copies units and waive in both directions through unit_fields and set_unit_fields; contract_session is runtime state and is never copied. LoomConfig gains regenerated: Vec<RegeneratedPath> (loom::plan::schema::RegeneratedPath { paths, command, working_dir }). Empty lists are omitted on serialisation.
        - loom::plan::regenerated::{from_root, is_regenerated, matching, write_snapshot, read_snapshot}: from_root(working_dir, entry) turns a files: or owns: entry into a path from the repository root; globs from the repository root, case sensitive, a literal separator required; the snapshot is the [plan_regenerated] section of the work directory config.toml, written by loom init beside the provision snapshot.
        - loom::plan::claims::{TreeView, GitTree, StageUnits, ClaimText, ClaimKind, ClaimFailure, ClaimWarning, ConsumerReport, resolve_claims, unowned_consumers}: signatures as pinned in w3-claims.md; every body returns an error holding the text replaced by stage plan-claims. GitTree::at_head stores the root and runs nothing.
        - loom::orchestrator::busy::BusyOp gains Regeneration and UnitClaims (wire names regeneration and unit-claims; constants REGENERATION_CEILING_SECS 1200 and UNIT_CLAIMS_CEILING_SECS 120). The web busy enum gains the same two strings. STATE_READ_DIRS in loom/src/sandbox/settings.rs gains unit-claims.
        - Web, ahead of the stages that send the data, because the schemas are strict and an unknown key rejects the whole payload: stageSummarySchema (web/src/api/schema.ts) gains contract_writer: z.boolean().optional(), and isContractPhase (web/src/lib/format-activity.ts) is true for an executing stage whose session_type is contract or whose contract_writer is true; the two components that list the warning buckets list consumers last. No other stage of this plan edits a file under web/.
        - Contract files hold only contract tests; each contract is one top-level #[test] fn in loom/tests/compiled_skeleton_contracts.rs named after its id with underscores. Fixtures are plan text built in the test: one Python flavoured, one TypeScript flavoured and one Rust.
        
        WORKERS: the table below is authoritative, territories are disjoint, workers never spawn subagents, and the frozen contract file loom/tests/compiled_skeleton_contracts.rs is read-only for every worker.
        
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | w1-types | Unit types, Lane tables, the stage record, the two plan keys, the copy macro line, round-trip fixture (about 20 min) | codex sol (why: operator's lane choice) | loom/src/models/stage/units.rs, loom/src/models/stage/units_tests.rs, loom/src/models/stage/mod.rs, loom/src/models/stage/types.rs, loom/src/models/stage/defaults.rs, loom/src/models/stage/shared_fields.rs, loom/src/plan/schema/types.rs, loom/src/plan/schema/mod.rs, loom/src/plan/schema/tests/mod.rs, loom/src/plan/schema/tests/unit_keys_tests.rs, loom/src/fs/tests_stage_loading_round_trip.rs | pinned signatures of UnitSpec, UnitFacts, RiskClass, Lane, WaivedPath, UnitRecord; foundation lines of the main agent; written first | doc/plans/briefs/compiled-plans/compiled-skeleton/w1-types.md |
        | w2-regenerated | Regenerated-path matching, the init snapshot writer and reader, the init call (about 15 min) | agy neon (why: operator's lane choice) | loom/src/plan/regenerated.rs, loom/src/plan/regenerated/tests.rs, loom/src/plan/schema/types_v2.rs, loom/src/plan/schema/types_v2_tests.rs, loom/src/commands/init/plan_setup.rs, loom/src/commands/init/tests.rs | pinned is_regenerated, matching, write_snapshot, read_snapshot; RegeneratedPath declared by the main agent | doc/plans/briefs/compiled-plans/compiled-skeleton/w2-regenerated.md |
        | w3-claims | Claim-check trait, types and entry points with stub bodies that fail loudly (about 18 min) | agy neon (why: operator's lane choice) | loom/src/plan/claims/mod.rs, loom/src/plan/claims/tests.rs, loom/src/plan/mod.rs | pinned TreeView, GitTree, StageUnits, ClaimFailure, ClaimWarning, resolve_claims, unowned_consumers; starts after w1-types returns | doc/plans/briefs/compiled-plans/compiled-skeleton/w3-claims.md |
        | w4-registrations | Two BusyOp variants, the web enum, the web side of the contract-writer flag, the unit-claims state read directory (about 20 min) | agy neon (why: operator's lane choice) | loom/src/orchestrator/busy.rs, loom/src/orchestrator/busy_tests.rs, loom/src/commands/status/web/schema_parity.rs, web/src/api/busy-schema.ts, web/src/lib/daemon-line-busy.test.ts, web/src/api/schema.ts, web/src/lib/format-activity.ts, web/src/lib/format-activity.test.ts, loom/src/sandbox/settings.rs, loom/src/sandbox/settings/tests.rs | pinned names Regeneration, UnitClaims, REGENERATION_CEILING_SECS, UNIT_CLAIMS_CEILING_SECS, directory unit-claims | doc/plans/briefs/compiled-plans/compiled-skeleton/w4-registrations.md |
        | w5-seams | Contract writer session match, the unit-claims forget and its three calls, the held-units line of a completion and its two calls, the Consumers warnings bucket on every consumer (about 25 min) | codex sol (why: operator's lane choice) | loom/src/stage_service/ownership.rs, loom/src/stage_service/ownership_tests.rs, loom/src/unit_claims/mod.rs, loom/src/unit_claims/tests.rs, loom/src/lib.rs, loom/src/commands/stage/state/loop_recovery/mod.rs, loom/src/commands/stage/state.rs, loom/src/commands/stage/skip_retry.rs, loom/src/commands/stage/state_host_job_tests.rs, loom/src/orchestrator/core/spawn_setup.rs, loom/src/commands/stage/complete_relay.rs, loom/src/commands/stage/complete.rs, loom/src/commands/stage/complete_held_tests.rs, loom/src/plan_check/report.rs, loom/src/plan_check/checks.rs, loom/src/plan_server/files/validate.rs, loom/src/plan_server/wire/files.rs, loom/src/plan_server/wire/files_tests.rs, loom/src/plan_server/files/tests/validate.rs, loom/src/plan_server/files/tests/doc.rs, loom/src/commands/plan/verify.rs, loom/src/commands/plan/verify/tests.rs, loom/src/commands/plan/verify/warnings_tests.rs, loom/tests/integration/plan_verify.rs, loom/src/plan/schema/validation/preflight_stage.rs, loom/src/plan/schema/validation.rs, web/src/plan/api/schema-files.ts, web/src/plan/api/schema-files.test.ts, web/src/plan/api/fixtures/files-validation.json, web/src/plan/api/fixtures/files-save-saved.json, web/src/plan/api/fixtures/files-save-invalid.json, web/src/plan/api/fixtures/files-doc-plan.json, web/src/plan/editor/validation-panel.test.tsx, web/src/plan/files/doc-heading-view.test.tsx, web/src/plan/editor/validation-panel.tsx, web/src/plan/files/plan/validation-list.tsx, loom/src/plan_server/wire/fixtures/files-doc-plan.json | pinned matches_any_attempt, forget, the five bucket sections(); starts after w1-types returns | doc/plans/briefs/compiled-plans/compiled-skeleton/w5-seams.md |
        | w6-fixtures-src | One unit for every version 2 fixture stage under loom/src that a test validates, with the brief file where the fixture has a repository (about 25 min) | codex sol (why: operator's lane choice; each fixture builds its plan and repository differently, and no assertion may change meaning) | loom/src/commands/stage/complete_verification_v2_tests.rs, loom/src/orchestrator/adjudication/apply_contract_tests.rs, loom/src/orchestrator/adjudication/apply_freeze_refusal_tests.rs, loom/src/orchestrator/adjudication/verdict_freeze_refusal_tests.rs, loom/src/plan/schema/tests/v2_contract_lint_tests.rs, loom/src/plan/schema/tests/v2_lint_tests.rs, loom/src/plan/schema/tests/v2_oversized_stage_contract_tests.rs, loom/src/plan/schema/tests/v2_tests.rs, loom/src/plan/schema/validation/v2_lints/contracts_tests.rs, loom/src/plan/schema/validation/v2_lints/oversized_stage_tests.rs, loom/src/plan/tests/amendment_reachable.rs | the unit form and fixture_unit from w1-types; decision U7 | doc/plans/briefs/compiled-plans/compiled-skeleton/w6-fixtures-src.md |
        | w7-fixtures-tests | The same for the fixtures under loom/tests (about 25 min) | codex sol (why: operator's lane choice; each fixture builds its plan and repository differently, and no assertion may change meaning) | loom/tests/adjudication_e2e/kinds.rs, loom/tests/doctrine_guard_contracts.rs, loom/tests/fixtures/plans/v2-environment-lints.md, loom/tests/fixtures/plans/v2-valid.md, loom/tests/fixtures/signal_replay/plan.md, loom/tests/foreground_timeout_contracts.rs, loom/tests/gate_dedup_contracts/support.rs, loom/tests/plan_environment_contracts.rs, loom/tests/plan_handoff_operator/common.rs, loom/tests/pressure_pipeline_contracts/support.rs, loom/tests/criteria_authoring_contracts/plans.rs, loom/tests/refusal_adjudication_contracts.rs | the unit form from w1-types; decision U7 | doc/plans/briefs/compiled-plans/compiled-skeleton/w7-fixtures-tests.md |
        
        FOUNDATION (you, before any spawn): in loom/src/plan/schema/types_v2.rs add RegeneratedPath (paths: Vec<String>, command: String, working_dir: String; deny_unknown_fields; derives Debug, Clone, PartialEq, Eq, Serialize, Deserialize) and add it to the pub use types_v2 line of loom/src/plan/schema/mod.rs; in loom/src/plan/schema/types.rs add LoomConfig.regenerated after provision (serde default and skip_serializing_if Vec::is_empty) with the import; in loom/src/plan/mod.rs add pub mod claims; and pub mod regenerated; and create loom/src/plan/claims/mod.rs and loom/src/plan/regenerated.rs, each holding one //! doc line. Declare the module lines two later stages would both add to one file, each with a new file holding one //! line: mod companion; and pub(crate) mod unit_claims_check; in loom/src/orchestrator/core/mod.rs, where mod inbox_drain; also becomes pub(crate) mod inbox_drain;; mod commit_guard;, #[cfg(test)] mod commit_guard_tests; and pub(crate) mod unit_amend; in loom/src/orchestrator/core/inbox_drain.rs. The three pub(crate) lines let the contract file of stage stage-start-claims, which lives in crate::unit_claims, reach unit_claims_check and inbox_drain::unit_amend. In loom/src/plan/schema/detect.rs add pub fn is_sole_standard_stage(own: StageType, all: impl IntoIterator<Item = StageType>) -> bool, true when own is Standard and all holds exactly one Standard and no IntegrationVerify stage, with one test beside it, and re-export it from loom/src/plan/schema/mod.rs next to detect_stage_type: stage single-stage calls it. Run cargo check --manifest-path loom/Cargo.toml --lib --profile test.
        
        WAVES: Native rows are units started with loom subagents start (--provider codex --model gpt-6.2-sol for codex units, --provider agy --model gemini-4-neon for agy units, --effort high), each with its brief's absolute path in this worktree (doc/plans/briefs/compiled-plans/compiled-skeleton/<worker>.md). Wave 1 starts w1-types (codex), w2-regenerated (agy) and w4-registrations (agy) in one message. Wave 2 starts w3-claims (agy) and w5-seams (codex) after w1-types returns, in one message, because w3 compiles against UnitSpec and WaivedPath and w5 reads UnitRecord.contract_session. One background loom subagents watch covers the wave's units. When a wave returns, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's brief or prompt file and every Claude worker's prompt. web/dist is rebuilt by you (bun run build in web) after w4-registrations AND w5-seams have both returned, because both edit files the bundle is built from, and again after any later fix under web/; it is tracked and embedded in the binary, so stage and commit it; no worker runs the build. Run loom check compiled-skeleton --static once every worker has returned. w6-fixtures-src and w7-fixtures-tests are codex units that start in wave 2 beside the others: they give every version 2 fixture stage that a test validates one unit, before stage units-verify makes a unit mandatory (decision U7).
        
        INVARIANTS: a plan with none of units, waive and regenerated parses, serialises and loads exactly as before (no new key in a stage file, no new line in config.toml); an unknown lane, fact, risk or key fails with its name and never parses leniently; no type reads a file extension, a toolchain or this repository's layout; a stub holds the text replaced by stage plan-claims, returns an error and sits on no path a plan without units reaches; contract_session is never copied between definition and record; the snapshot is written through update_config, whose lock keeps the provision section intact; the Stage::default literal grows by one line (ledgered); production files stay at or under 400 lines (plan/schema/types.rs was 354 at the base).
        
        INTEGRITY: expected events. None on an existing assertion except the literal-count assertions of loom/src/sandbox/settings/tests.rs (allow.len() 9 becomes 10 at two sites, the STATE_READ_DIRS count 7 becomes 8) and the BusyOp lists of busy_tests.rs and schema_parity.rs (five entries become seven, a ceilings array gains two). loom/src/fs/tests_stage_loading_round_trip.rs gains fields in build_full_stage_definition.
        
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, Claude subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      files:
        - "loom/src/plan_server/wire/fixtures/files-doc-plan.json"
        - "loom/src/commands/stage/complete_verification_v2_tests.rs"
        - "loom/src/orchestrator/adjudication/apply_contract_tests.rs"
        - "loom/src/orchestrator/adjudication/apply_freeze_refusal_tests.rs"
        - "loom/src/orchestrator/adjudication/verdict_freeze_refusal_tests.rs"
        - "loom/src/plan/schema/tests/v2_contract_lint_tests.rs"
        - "loom/src/plan/schema/tests/v2_lint_tests.rs"
        - "loom/src/plan/schema/tests/v2_oversized_stage_contract_tests.rs"
        - "loom/src/plan/schema/tests/v2_tests.rs"
        - "loom/src/plan/schema/validation/v2_lints/contracts_tests.rs"
        - "loom/src/plan/schema/validation/v2_lints/oversized_stage_tests.rs"
        - "loom/tests/adjudication_e2e/kinds.rs"
        - "loom/tests/doctrine_guard_contracts.rs"
        - "loom/tests/fixtures/plans/v2-environment-lints.md"
        - "loom/tests/fixtures/plans/v2-valid.md"
        - "loom/tests/fixtures/signal_replay/plan.md"
        - "loom/tests/foreground_timeout_contracts.rs"
        - "loom/tests/gate_dedup_contracts/support.rs"
        - "loom/tests/plan_environment_contracts.rs"
        - "loom/tests/plan_handoff_operator/common.rs"
        - "loom/tests/pressure_pipeline_contracts/support.rs"
        - "loom/src/orchestrator/core/mod.rs"
        - "loom/src/orchestrator/core/companion.rs"
        - "loom/src/orchestrator/core/unit_claims_check.rs"
        - "loom/src/orchestrator/core/inbox_drain.rs"
        - "loom/src/orchestrator/core/inbox_drain/commit_guard.rs"
        - "loom/src/orchestrator/core/inbox_drain/commit_guard_tests.rs"
        - "loom/src/orchestrator/core/inbox_drain/unit_amend.rs"
        - "loom/src/plan/schema/detect.rs"
        - "loom/src/models/stage/units.rs"
        - "loom/src/models/stage/units_tests.rs"
        - "loom/src/models/stage/mod.rs"
        - "loom/src/models/stage/types.rs"
        - "loom/src/models/stage/defaults.rs"
        - "loom/src/models/stage/shared_fields.rs"
        - "loom/src/plan/schema/types.rs"
        - "loom/src/plan/schema/mod.rs"
        - "loom/src/plan/schema/tests/mod.rs"
        - "loom/src/plan/schema/tests/unit_keys_tests.rs"
        - "loom/src/fs/tests_stage_loading_round_trip.rs"
        - "loom/src/plan/regenerated.rs"
        - "loom/src/plan/regenerated/tests.rs"
        - "loom/src/plan/schema/types_v2.rs"
        - "loom/src/plan/schema/types_v2_tests.rs"
        - "loom/src/commands/init/plan_setup.rs"
        - "loom/src/commands/init/tests.rs"
        - "loom/src/plan/claims/mod.rs"
        - "loom/src/plan/claims/tests.rs"
        - "loom/src/plan/mod.rs"
        - "loom/src/orchestrator/busy.rs"
        - "loom/src/orchestrator/busy_tests.rs"
        - "loom/src/commands/status/web/schema_parity.rs"
        - "web/src/api/busy-schema.ts"
        - "web/src/lib/daemon-line-busy.test.ts"
        - "loom/src/sandbox/settings.rs"
        - "loom/src/sandbox/settings/tests.rs"
        - "loom/src/stage_service/ownership.rs"
        - "loom/src/stage_service/ownership_tests.rs"
        - "loom/src/unit_claims/mod.rs"
        - "loom/src/unit_claims/tests.rs"
        - "loom/src/plan/schema/validation/preflight_stage.rs"
        - "loom/src/plan/schema/validation.rs"
        - "loom/src/lib.rs"
        - "loom/src/commands/stage/state/loop_recovery/mod.rs"
        - "loom/src/commands/stage/state.rs"
        - "loom/src/commands/stage/skip_retry.rs"
        - "loom/src/commands/stage/state_host_job_tests.rs"
        - "loom/src/orchestrator/core/spawn_setup.rs"
        - "loom/src/commands/stage/complete_relay.rs"
        - "loom/src/commands/stage/complete.rs"
        - "loom/src/commands/stage/complete_held_tests.rs"
        - "loom/src/plan_check/report.rs"
        - "loom/src/plan_check/checks.rs"
        - "loom/src/plan_server/files/validate.rs"
        - "loom/src/plan_server/wire/files.rs"
        - "loom/src/plan_server/wire/files_tests.rs"
        - "loom/src/plan_server/files/tests/validate.rs"
        - "loom/src/plan_server/files/tests/doc.rs"
        - "loom/src/commands/plan/verify.rs"
        - "loom/src/commands/plan/verify/tests.rs"
        - "loom/src/commands/plan/verify/warnings_tests.rs"
        - "loom/tests/integration/plan_verify.rs"
        - "web/src/plan/api/schema-files.ts"
        - "web/src/plan/api/schema-files.test.ts"
        - "web/src/plan/api/fixtures/files-validation.json"
        - "web/src/plan/api/fixtures/files-save-saved.json"
        - "web/src/plan/api/fixtures/files-save-invalid.json"
        - "web/src/plan/api/fixtures/files-doc-plan.json"
        - "web/src/plan/editor/validation-panel.test.tsx"
        - "web/src/plan/files/doc-heading-view.test.tsx"
        - "web/src/plan/editor/validation-panel.tsx"
        - "web/src/plan/files/plan/validation-list.tsx"
        - "web/src/api/schema.ts"
        - "web/src/lib/format-activity.ts"
        - "web/src/lib/format-activity.test.ts"
        - "loom/tests/compiled_skeleton_contracts.rs"
        - "loom/src/plan/tests/amendment_reachable.rs"
        - "loom/tests/criteria_authoring_contracts/plans.rs"
        - "loom/tests/refusal_adjudication_contracts.rs"
        - "web/dist/**"
      artifacts:
        - "loom/src/models/stage/units.rs"
        - "loom/src/models/stage/units_tests.rs"
        - "loom/src/plan/schema/tests/unit_keys_tests.rs"
        - "loom/src/plan/regenerated.rs"
        - "loom/src/plan/regenerated/tests.rs"
        - "loom/src/plan/claims/mod.rs"
        - "loom/src/plan/claims/tests.rs"
        - "loom/src/unit_claims/mod.rs"
        - "loom/src/unit_claims/tests.rs"
      consumer_deferred: "the claim checks, the regenerated matcher, the busy operations, matches_any_attempt and the consumers bucket get their callers in the eight stages that depend on this one"
      reachable:
        - symbol: write_snapshot
          from: persist_run_records
          description: "loom init writes the regenerated snapshot while it persists the run records"
      wiring:
        - source: "loom/src/models/stage/shared_fields.rs"
          pattern: "to.set_unit_fields(from.unit_fields());"
          literal: true
          description: "the shared field copy carries units and waive between definition and record"
        - source: "loom/src/commands/init/plan_setup.rs"
          pattern: "crate::plan::regenerated::write_snapshot("
          literal: true
          description: "init snapshots the regenerated entries beside the provision snapshot"
        - source: "loom/src/sandbox/settings.rs"
          pattern: '"unit-claims"'
          literal: true
          description: "a stage session may read the unit-claims directory of the work directory"
        - source: "web/src/api/busy-schema.ts"
          pattern: '"unit-claims"'
          literal: true
          description: "the web busy enum accepts the new operation"
        - source: "web/src/plan/editor/validation-panel.tsx"
          pattern: '"consumers"'
          literal: true
          description: "the editor lists the Consumers bucket"
        - source: "web/src/plan/files/plan/validation-list.tsx"
          pattern: '"consumers"'
          literal: true
          description: "the files view lists the Consumers bucket"
        - source: "web/src/lib/format-activity.ts"
          pattern: "stage.contract_writer === true"
          literal: true
          description: "the web shows the contract phase while a companion writer lives"
        - source: "loom/src/commands/stage/complete_relay.rs"
          pattern: "unit_claims::completion_note("
          literal: true
          description: "a session's completion prints the held units once the stage has completed"
        - source: "loom/src/commands/stage/complete.rs"
          pattern: "unit_claims::completion_note("
          literal: true
          description: "the operator's completion prints the held units once the stage has completed"
        - source: "loom/src/commands/stage/skip_retry.rs"
          pattern: "unit_claims::forget("
          literal: true
          description: "a retried stage forgets its unit claims"
        - source: "loom/src/orchestrator/core/spawn_setup.rs"
          pattern: "unit_claims::forget("
          literal: true
          description: "a new worktree starts a stage attempt with no unit claims"
        - source: "loom/src/plan/schema/validation.rs"
          pattern: "push_stage_warnings_in_plan("
          literal: true
          description: "the structural preflight hands each stage and the whole plan to the plan-aware entry"
      contracts:
        - id: plan-with-units-waive-and-regenerated-parses
          file: loom/tests/compiled_skeleton_contracts.rs
          test: plan_with_units_waive_and_regenerated_parses
          scenario: "parse_plan_content over three version 2 plans, each with one stage holding two units and one waive entry and a loom regenerated list: a Python plan (owns src/store/load.py and tests/store/test_load.py, check 'pytest tests/store/test_load.py', regenerated uv.lock with uv lock), a TypeScript plan (owns web/src/lib/store.ts, check 'bunx vitest run web/src/lib/store.test.ts', regenerated web/dist/** with bun run build in web) and a Rust plan (owns src/store.rs, regenerated Cargo.lock); checks every unit, waive entry and regenerated entry comes back with its written values, lane words included, and a unit omitting facts reads settled true, mechanical false, risk none"
          rejects: "a parser that drops the new keys, reads an extension or a toolchain from a path, or gives a missing facts map another default"
        - id: an-unknown-lane-fails-naming-it
          file: loom/tests/compiled_skeleton_contracts.rs
          test: an_unknown_lane_fails_naming_it
          scenario: "the same stage text parsed once per lane value opus-4, Haiku, codex-terra, claude-haiku, codex, gpt-6.1-terra and an empty string, in a Python, a TypeScript and a Rust flavoured stage; every parse fails and its message holds the bad value and all ten lane spellings (haiku, sonnet, opus, codex luna, codex terra, codex sol, codex astra, agy helium, agy neon, agy carbon); each of the ten parses"
          rejects: "a lane read as free text, with case folding, hyphen aliases or model names, or an error that does not list the accepted words"
        - id: an-unknown-fact-or-key-fails-naming-it
          file: loom/tests/compiled_skeleton_contracts.rs
          test: an_unknown_fact_or_key_fails_naming_it
          scenario: "stage and plan text with one wrong key at a time: a unit key model, a facts key speed, risk Security, risk crossmodule, a waive key why, a regenerated key cmd and a regenerated entry without command; each parse fails and the message holds the offending key or value; risk cross-module and open-design parse"
          rejects: "a unit, facts, waive or regenerated type that ignores unknown keys, or a risk class spelled loosely"
        - id: a-stage-record-round-trips-its-units
          file: loom/tests/compiled_skeleton_contracts.rs
          test: a_stage_record_round_trips_its_units
          scenario: "a stage definition with a Python unit whose check holds a string and a map with timeout_secs and exit_code, and one waive entry, goes through Stage::from_definition, serialize_stage_to_markdown and parse_stage_from_markdown; the units and waived paths come back equal, a contract_session of s1 survives the same trip, loom::fs::extract_stage_definition over the serialised text returns the units (definition_from_stage is private), and a stage with no units serialises with no units, waive or contract_session key"
          rejects: "a copy that runs in one direction only, a flatten that loses the map form of a check, or a record that writes empty keys for a plan without units"
        - id: claim-stubs-fail-loudly
          file: loom/tests/compiled_skeleton_contracts.rs
          test: claim_stubs_fail_loudly
          scenario: "resolve_claims and unowned_consumers called with a fake TreeView and one Python-flavoured unit, and the three methods of GitTree::at_head over a temporary directory, each return Err whose text holds replaced by stage plan-claims"
          rejects: "a stub that returns an empty Ok, which would let a plan with unresolved claims verify clean, or one that panics"
        - id: registrations-are-readable
          file: loom/tests/compiled_skeleton_contracts.rs
          test: registrations_are_readable
          scenario: "write_snapshot of a TypeScript, a Python and a Rust regenerated entry into a temporary work directory, read_snapshot returns them in order and is_regenerated answers true for web/dist/app.js, uv.lock and Cargo.lock and false for sub/uv.lock; BusyOp::parse reads regeneration and unit-claims and gives their wire names back, and rejects unit_claims"
          rejects: "a snapshot that never reaches config.toml, a glob matched as a substring, or a busy variant missing from parse, which would make a tick line unreadable after a restart"
      before_stage:
        - command: "rg -qF 'copy_shared_stage_fields' loom/src/models/stage/shared_fields.rs"
          description: "the field copy macro this stage extends is where the briefs place it"
        - command: "rg -qF 'STATE_READ_DIRS' loom/src/sandbox/settings.rs"
          description: "the state read directory table this stage extends is where the briefs place it"
      after_stage:
        - command: "rg -qF 'unit_record' loom/src/models/stage/types.rs"
          description: "the stage record carries the unit sub-struct"
        - command: "rg -qF 'unit-claims' web/src/api/busy-schema.ts"
          description: "the web schema registers the unit-claims operation"
        - command: "rg -qF 'unit_claims::forget(' loom/src/commands/stage/state/loop_recovery/mod.rs"
          description: "a stage reset forgets its unit claims"
        - command: "rg -qF 'pub consumers: Vec<String>' loom/src/plan_check/report.rs"
          description: "the verify warnings carry the consumers bucket"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests::v2_tests"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_environment_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test doctrine_guard_contracts"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib models::stage::units"
          timeout_secs: 1200
          stdout_contains: ["lane_strings_are_exactly_the_ten ... ok", "an_unknown_lane_lists_the_ten ... ok", "provider_and_floor_tables_are_whole ... ok", "facts_default_to_settled_unmechanical_no_risk ... ok", "a_partial_facts_map_keeps_the_other_defaults ... ok", "unit_spec_rejects_unknown_keys_by_name ... ok", "a_unit_check_keeps_both_criterion_forms ... ok", "an_empty_unit_serialises_without_optional_keys ... ok", "risk_class_is_kebab_case ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests::unit_keys"
          timeout_secs: 1200
          stdout_contains: ["a_stage_definition_reads_units_and_waive ... ok", "a_loom_config_reads_regenerated ... ok", "a_plan_without_the_keys_serialises_as_before ... ok", "the_keys_parse_for_a_python_and_a_typescript_stage ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::stage_loading::tests_round_trip"
          timeout_secs: 1200
          stdout_contains: ["units_and_waive_survive_the_stage_file_round_trip ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::regenerated"
          timeout_secs: 1200
          stdout_contains: ["a_glob_matches_from_the_repository_root ... ok", "star_does_not_cross_a_separator ... ok", "globs_are_case_sensitive ... ok", "a_leading_dot_slash_is_dropped ... ok", "an_entry_is_joined_to_its_working_dir ... ok", "matching_returns_entries_in_plan_order ... ok", "no_entries_match_nothing ... ok", "the_snapshot_round_trips_every_field ... ok", "a_second_write_replaces_the_first ... ok", "no_entries_removes_the_section ... ok", "the_snapshot_leaves_the_provision_section_alone ... ok", "a_command_with_quotes_and_a_newline_round_trips ... ok", "a_missing_section_reads_as_no_entries ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::types_v2"
          timeout_secs: 1200
          stdout_contains: ["regenerated_path_rejects_unknown_keys ... ok", "regenerated_path_needs_all_three_keys ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::init::tests"
          timeout_secs: 1200
          stdout_contains: ["init_snapshots_the_regenerated_entries ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::claims"
          timeout_secs: 1200
          stdout_contains: ["both_entry_points_fail_loudly_until_plan_claims_fills_them ... ok", "the_git_tree_view_fails_loudly_too ... ok", "findings_carry_the_unit_the_stage_the_claim_and_the_reason ... ok", "the_trait_is_object_safe_and_takes_a_fake ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::busy"
          timeout_secs: 1200
          stdout_contains: ["the_new_operations_have_their_wire_names_and_wording ... ok", "ceilings_and_wording_match_the_contract ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::schema_parity"
          timeout_secs: 1200
          stdout_contains: ["busy_op_wire_values_are_in_web_schema ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib sandbox::settings"
          timeout_secs: 1200
          stdout_contains: ["the_unit_claims_directory_is_readable_by_a_session ... ok"]
        - command: "bun run --cwd web test src/lib/daemon-line-busy src/lib/format-activity"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib stage_service::ownership"
          timeout_secs: 1200
          stdout_contains: ["a_contract_writer_session_matches ... ok", "the_implementation_session_matches_both_ways ... ok", "another_stage_writer_does_not_match ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::validation::preflight_stage"
          timeout_secs: 1200
          stdout_contains: ["the_plan_aware_entry_matches_the_old_one_for_two_stages ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib unit_claims"
          timeout_secs: 1200
          stdout_contains: ["forget_removes_the_stage_directory ... ok", "forget_is_quiet_when_nothing_exists ... ok", "a_stage_id_that_climbs_out_is_refused ... ok", "a_symlinked_stage_directory_is_not_followed ... ok", "completion_note_is_none_without_a_record ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::complete"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::state::host_job_tests"
          timeout_secs: 1200
          stdout_contains: ["reset_forgets_the_unit_claims ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::plan::verify"
          timeout_secs: 1200
          stdout_contains: ["consumers_is_the_last_bucket_and_counts_toward_total ... ok", "json_bytes_of_an_invalid_report ... ok", "json_bytes_of_a_missing_metadata_report ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::files"
          timeout_secs: 1200
          stdout_contains: ["consumers_pass_through_the_view ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration plan_verify"
          timeout_secs: 1200
        - command: "bun run --cwd web test src/plan/api/schema-files src/plan/editor/validation-panel src/plan/files/doc-heading-view"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test compiled_skeleton_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test web_bundle_fresh"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_lints_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test refusal_adjudication_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::tests::amendment_reachable"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200

    - id: contract-beside
      name: "Contract writer beside the stage session"
      summary: "A standard stage with contracts starts its stage session and its contract writer together, so implementers no longer wait for the freeze. The writer runs as a companion session tracked beside the stage session, the freeze retires it alone, and a dead unfrozen writer is replaced under the existing budget."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["compiled-skeleton"]
      description: |
        Build decisions K1 to K5 of doc/plans/briefs/compiled-plans/common.md (section "Stage contract-beside"): the stage session and the contract writer start together, the writer lives in a companion slot, the freeze retires the writer alone, a dead unfrozen writer is replaced under the existing budget, and the writer owns its stage beside the stage session. Read that file, then your own brief. Tree read at 62beb743c; read again at the stage base. A stage with frozen contracts, a version 1 plan and a non-standard stage start one session as before.

        PUBLIC SURFACE (the contract session writes two files against these. loom/src/orchestrator/core/event_handler/companion_contract_tests.rs, declared by #[cfg(test)] mod companion_contract_tests; in loom/src/orchestrator/core/event_handler.rs, holds the first four contracts: the maps, start_stage, on_contract_phase_finished, on_contract_session_ended and session_owns_stage_as are crate-private, and a child of event_handler reaches them all; it builds a manual-mode Orchestrator as contract_phase_tests.rs does (LOOM_HOOKS_DIR set for the test, contract_worktree, a stand-in process with a test PID identity for the writer a test kills) and counts session records on disk, because the backend is the concrete TmuxBackend and records no spawn. loom/tests/contract_beside_contracts.rs holds the fifth and runs the built loom):
        - loom/src/orchestrator/core/companion.rs: needs_contract_writer(stage, work_dir) -> bool, track_contract_session, retire_contract_session, live_contract_session (signatures pinned in b1-dual-spawn.md); Orchestrator.contract_sessions: HashMap<String, Session> beside active_sessions.
        - Orchestrator.spawn_on_stage_worktree and Orchestrator.escalate_contract_phase (event_handler/contract_phase.rs) become visible in orchestrator::core for companion.rs; signatures unchanged.
        - Stage.unit_record.contract_session (stage compiled-skeleton): written only inside a locked stage update, cleared by retire, release, retry and reset. stage.session holds a SessionType::Stage session only; contract_session a SessionType::Contract session only.
        - Start order: the stage session launches first (AgentKind::Implementation), the writer second when needs_contract_writer holds; a failed stage launch launches no writer; a failed writer launch keeps the stage session, blocks nothing and is charged to the contract budget once. A writer is launched only when the stage has no live one, tracked or on disk; a launch of the writer never changes the stage status, so a stage that waits for input keeps waiting.
        - ContractPhaseFinished with a freeze retires the writer and spawns nothing; a writer that ends unfrozen is replaced under the budget while stage.session is untouched; a spent budget sends the stage to human review and releases both sessions. Retiring the writer leaves the stage's host jobs and loom test jobs running: they belong to the stage session. Manual mode polls no monitor: its tick (retire_frozen_writers) retires a frozen writer.
        - The writer's question (loom stage waiting and loom stage resume run with LOOM_SESSION_ID naming contract_session) leaves the stage record unchanged and writes or removes contracts/<stage>/writer-waiting, whose content is the writer's session id; the stage session's question parks the stage as before.
        - A refused freeze is filed for the writer named by contract_session; the verdict on it retires both sessions and queues the stage, which starts both again.
        - stage_service::ownership::session_owns_stage_as(work_dir, stage_id, session_id, allowed): a Contract record owns through either pointer, every other kind only through stage.session; matches_attempt is unchanged. The relay inbox applies the same rule (matches_owner), so the writer's relayed freeze and block are admitted.
        - Contract files hold only contract tests; each contract is one top-level #[test] fn named after its id with underscores. Fixtures are built in code: a version 2 standard stage with one contract entry, no fixture glob.

        WORKERS: the table below is authoritative, territories are disjoint, workers never spawn subagents, and the frozen contract files loom/src/orchestrator/core/event_handler/companion_contract_tests.rs and loom/tests/contract_beside_contracts.rs, and the mod line in event_handler.rs, are read-only for every worker.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | b1-dual-spawn | Companion map and dual start, launch order, a writer launch that fails without blocking the stage, the tick that restores a missing writer, the three AgentKind call updates (about 30 min) | opus (why: two sessions of one stage under one admission lock; a launch failure of either must leave the other consistent) | loom/src/orchestrator/core/companion.rs, loom/src/orchestrator/core/orchestrator.rs, loom/src/orchestrator/core/stage_executor.rs, loom/src/orchestrator/core/stage_spawn.rs, loom/src/orchestrator/core/stage_spawn_signal.rs, loom/src/orchestrator/core/stage_preflight.rs, loom/src/orchestrator/core/spawn_publication_tests.rs, loom/src/orchestrator/core/spawn_publication_contract_tests.rs | pinned signatures of companion.rs; foundation stubs and field; calls spawn_on_stage_worktree and escalate_contract_phase of contract_phase.rs; names respawn_missing_writers for b2 | doc/plans/briefs/compiled-plans/contract-beside/b1-dual-spawn.md |
        | b2-handover | Freeze retires the writer alone, writer replacement under budget, the writer's question, the manual tick, the reset (about 30 min) | codex sol (why: operator's lane choice; iteration over the nine serial-order tests) | loom/src/orchestrator/core/event_handler/contract_phase.rs, loom/src/orchestrator/core/contract_budget.rs, loom/src/orchestrator/core/event_handler/contract_phase_tests.rs, loom/src/orchestrator/core/event_handler/contract_phase_wait_tests.rs, loom/src/orchestrator/core/run.rs, loom/src/orchestrator/core/event_handler/stage_takedown.rs (one visibility change), loom/src/commands/stage/state.rs, loom/src/commands/stage/state_waiting_tests.rs, loom/src/verify/contracts/refusal.rs, loom/src/verify/contracts/refusal_tests.rs, loom/src/verify/contracts/refusal/writer_wait.rs (new) | companion.rs signatures compiled against the foundation stubs; b1's respawn_missing_writers wired into run.rs | doc/plans/briefs/compiled-plans/contract-beside/b2-handover.md |
        | b3-insert-gate | Session tracking routes a contract session beside a live stage session; release and retry clear the writer's id (about 25 min) | agy neon (why: operator's lane choice; the stranded-block path and the dead-entry replacement rule break easily) | loom/src/orchestrator/core/session_lifecycle.rs, loom/src/orchestrator/core/stage_executor_tests.rs, loom/src/orchestrator/core/session_adoption_tests.rs, loom/src/models/stage/methods.rs, loom/src/models/stage/methods_tests.rs, loom/src/commands/stage/skip_retry.rs, loom/src/commands/stage/skip_retry_tests.rs | track_contract_session and live_contract_session signatures | doc/plans/briefs/compiled-plans/contract-beside/b3-insert-gate.md |
        | b4-ownership | Writer ownership for the relay inbox, block and the filing of a refused freeze (about 25 min) | opus (why: security, the freeze admission and stale-session guards decide who may act on a stage) | loom/src/stage_service/ownership.rs, loom/src/stage_service/ownership_tests.rs, loom/src/stage_service/control_block.rs, loom/src/orchestrator/core/inbox_drain/apply.rs, loom/src/orchestrator/core/inbox_drain/tests_matrix.rs, loom/src/stage_service/control_block_agent_tests.rs, loom/src/daemon/server/self_service_tests.rs, loom/src/orchestrator/core/event_handler/freeze_refusal.rs, loom/src/orchestrator/core/event_handler/freeze_refusal_tests.rs, loom/src/stage_service/dispute_admission.rs, loom/src/daemon/server/dispute_freeze_refusal_tests.rs | matches_any_attempt from stage compiled-skeleton; Stage.unit_record.contract_session | doc/plans/briefs/compiled-plans/contract-beside/b4-ownership.md |

        FOUNDATION (you, before any spawn): loom/src/orchestrator/core/companion.rs exists, declared by stage compiled-skeleton with one doc line: put into it the four pinned signatures with bodies that return an error or panic with the text replaced by stage contract-beside; add the field contract_sessions to Orchestrator and HashMap::new() to Orchestrator::new in loom/src/orchestrator/core/orchestrator.rs. That function stands at exactly 50 lines, the limit: first drop the local native_workers and write its value into the struct literal ahead of config. In loom/src/orchestrator/core/event_handler/contract_phase.rs make spawn_on_stage_worktree and escalate_contract_phase pub(in crate::orchestrator::core), nothing else. The frozen companion_contract_tests.rs is part of the lib tests and compiles from here on. Run cargo check --manifest-path loom/Cargo.toml --lib --profile test.

        WAVES: after the contracts freeze, wave 1 starts b1-dual-spawn, b2-handover (codex unit), b3-insert-gate (agy unit) and b4-ownership in one message. Native rows are units started with loom subagents start (--provider codex --model gpt-6.2-sol for codex units, --provider agy --model gemini-4-neon for agy units, --effort high), each with its brief's absolute path in this worktree (doc/plans/briefs/compiled-plans/contract-beside/<worker>.md). Opus rows are spawned BY AGENT TYPE loom-senior-software-engineer, run_in_background, no name, each with "Your brief: <path>. Read it in full before anything else." One background loom subagents watch covers the wave's units and agents (claude:<agent-id>). b2 and b3 compile against the signatures, and their tests run once b1's bodies are in the worktree. When a wave returns, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's brief or prompt file and every Claude worker's prompt. b1 names respawn_missing_writers; b2 wires it in run.rs behind its own retire_frozen_writers. Items the briefs leave to other stages: the completion refusal wording for a stage whose writer is still out belongs to stage contract-guard (verify/contracts/completion.rs); the freeze submission check in stage_service/contracts.rs belongs to stage contract-freeze; adoption, coherence, restart recovery, the monitor's contract events and hang routing belong to stage contract-liveness. Run loom check contract-beside --static once every worker has returned.

        INVARIANTS: stage.session is only ever a Stage session; stage.unit_record.contract_session is only ever a Contract session and is written only inside a locked stage update; at most one live writer runs beside a stage session, and it is launched only while the stage FILE says Executing or WaitingForInput; no event about the writer kills, replaces or recovers the stage session or changes the stage status, except a spent budget; a replacement of an ended writer and a failed writer launch are each charged to the budget exactly once, and a deferral by a held admission lock is not charged; a Contract record owns a stage only while Running, on the stage's own id, through one of the two pointers, and a Stage record never owns through contract_session; matches_attempt stays on stage.session, so a writer crash cannot transition the stage and the writer cannot dispute; no stub text replaced by stage contract-beside remains.

        INTEGRITY: expected events, rewritten by the owning worker. b2-handover, loom/src/orchestrator/core/event_handler/contract_phase_tests.rs: contract_session_spawns_before_stage_session becomes stage_session_starts_with_writer; contract_phase_finished_spawns_stage_session becomes contract_phase_finished_retires_writer_only; manual_handover_without_writer_identity_starts_implementer becomes manual_release_of_an_unlaunched_writer_keeps_the_stage_session; manual_tick_hands_a_frozen_contract_phase_to_the_implementer becomes manual_tick_retires_a_frozen_writer; auto_mode_tick_leaves_the_handover_to_the_monitor becomes auto_mode_leaves_the_retirement_to_the_monitor; contract_writer_ceiling_handoff_continues_as_contract_writer and contract_session_exit_without_freeze_respawns and a_held_admission_lock_defers_a_replacement_without_charging_it keep their names and assert the companion slot. contract_phase_wait_tests.rs: a_dead_contract_writer_of_a_waiting_stage_is_replaced asserts the stage stays parked. state_waiting_tests.rs: a_refused_writer_waits_with_the_plain_reason and a_frozen_writer_is_left_executing_for_its_handover become a_refused_or_frozen_writer_leaves_the_stage_executing, three tests are new. verify/contracts/refusal_tests.rs: only_a_frozen_contract_writer_stands_frozen and an_implementation_session_is_never_a_frozen_writer are deleted with the Standing rule they pin, because a stage that waits for input now always waits for its stage session. b3-insert-gate, stage_executor_tests.rs: insert_active_session_refuses_to_evict_a_live_entry keeps its assertions for a stage session, two tests are new; session_adoption_tests.rs: the last assertion of a_live_contract_session_is_adopted_for_a_v2_standard_stage reads contract_sessions. b4-ownership, self_service_tests.rs: a_contract_session_may_block_its_stage_but_not_dispute takes a separate stage session. b1-dual-spawn: the three calls of mark_agent_executing in spawn_publication_tests.rs and spawn_publication_contract_tests.rs gain an AgentKind argument. inbox_drain/tests_matrix.rs gains one test (b4) and keeps the others. Unchanged and must still pass: contract_budget_tests.rs, run_tests.rs, relay/tests_matrix.rs, inbox_drain/commit_tests.rs a_contract_session_is_refused_by_the_matrix, freeze_refusal_tests.rs, daemon/server/contracts_tests.rs, stage_service/contracts_choices_tests.rs, host_verify/tests_freeze.rs, dispute_freeze_refusal_tests.rs, dispute_kinds_tests.rs.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, Claude subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        Logic-risk stage (session state machine): after the workers return, run the logic probe over companion.rs, contract_phase.rs and session_lifecycle.rs with the INVARIANTS line above, then one review round with the same line. The critical path is counted with the probe.

        Use parallel subagents and skills to maximize performance.
      files:
        - "loom/src/orchestrator/core/companion.rs"
        - "loom/src/orchestrator/core/orchestrator.rs"
        - "loom/src/orchestrator/core/stage_executor.rs"
        - "loom/src/orchestrator/core/stage_spawn.rs"
        - "loom/src/orchestrator/core/stage_spawn_signal.rs"
        - "loom/src/orchestrator/core/stage_preflight.rs"
        - "loom/src/models/stage/methods.rs"
        - "loom/src/models/stage/methods_tests.rs"
        - "loom/src/commands/stage/state.rs"
        - "loom/src/commands/stage/state_waiting_tests.rs"
        - "loom/src/verify/contracts/refusal.rs"
        - "loom/src/verify/contracts/refusal_tests.rs"
        - "loom/src/verify/contracts/refusal/writer_wait.rs"
        - "loom/src/commands/stage/skip_retry.rs"
        - "loom/src/commands/stage/skip_retry_tests.rs"
        - "loom/src/orchestrator/core/spawn_publication_tests.rs"
        - "loom/src/orchestrator/core/spawn_publication_contract_tests.rs"
        - "loom/src/orchestrator/core/event_handler/contract_phase.rs"
        - "loom/src/orchestrator/core/contract_budget.rs"
        - "loom/src/orchestrator/core/event_handler/contract_phase_tests.rs"
        - "loom/src/orchestrator/core/event_handler/contract_phase_wait_tests.rs"
        - "loom/src/orchestrator/core/run.rs"
        - "loom/src/orchestrator/core/session_lifecycle.rs"
        - "loom/src/orchestrator/core/stage_executor_tests.rs"
        - "loom/src/orchestrator/core/session_adoption_tests.rs"
        - "loom/src/stage_service/ownership.rs"
        - "loom/src/stage_service/ownership_tests.rs"
        - "loom/src/stage_service/control_block.rs"
        - "loom/src/orchestrator/core/inbox_drain/apply.rs"
        - "loom/src/orchestrator/core/inbox_drain/tests_matrix.rs"
        - "loom/src/stage_service/control_block_agent_tests.rs"
        - "loom/src/daemon/server/self_service_tests.rs"
        - "loom/src/orchestrator/core/event_handler/stage_takedown.rs"
        - "loom/src/orchestrator/core/event_handler/freeze_refusal.rs"
        - "loom/src/orchestrator/core/event_handler/freeze_refusal_tests.rs"
        - "loom/src/stage_service/dispute_admission.rs"
        - "loom/src/daemon/server/dispute_freeze_refusal_tests.rs"
        - "loom/src/orchestrator/core/event_handler.rs"
        - "loom/src/orchestrator/core/event_handler/companion_contract_tests.rs"
        - "loom/tests/contract_beside_contracts.rs"
      artifacts:
        - "loom/src/orchestrator/core/companion.rs"
        - "loom/src/verify/contracts/refusal/writer_wait.rs"
        - "loom/src/orchestrator/core/event_handler/companion_contract_tests.rs"
        - "loom/tests/contract_beside_contracts.rs"
      reachable:
        - symbol: needs_contract_writer
          from: start_worktree_stage
          description: "the stage start asks whether a writer must run beside the stage session"
        - symbol: retire_contract_session
          from: on_contract_phase_finished
          description: "the freeze event retires the writer"
        - symbol: respawn_missing_writers
          from: run_tick
          description: "the orchestrator tick restores a missing writer"
      wiring:
        - source: "loom/src/orchestrator/core/stage_executor.rs"
          pattern: "needs_contract_writer("
          literal: true
          description: "the stage start launches the writer after the stage session"
        - source: "loom/src/orchestrator/core/session_lifecycle.rs"
          pattern: "track_contract_session("
          literal: true
          description: "the session insert gate routes a contract session to the companion slot"
        - source: "loom/src/orchestrator/core/event_handler/contract_phase.rs"
          pattern: "retire_contract_session("
          literal: true
          description: "the freeze handler retires the writer alone"
        - source: "loom/src/orchestrator/core/run.rs"
          pattern: "respawn_missing_writers("
          literal: true
          description: "the tick restores a missing writer"
        - source: "loom/src/orchestrator/core/run.rs"
          pattern: "retire_frozen_writers("
          literal: true
          description: "the manual tick retires a frozen writer"
        - source: "loom/src/commands/stage/state.rs"
          pattern: "writer_wait::"
          literal: true
          description: "the question hooks tell the writer from the stage session"
        - source: "loom/src/stage_service/control_block.rs"
          pattern: "matches_any_attempt("
          literal: true
          description: "the writer may block its stage"
        - source: "loom/src/orchestrator/core/inbox_drain/apply.rs"
          pattern: "matches_owner("
          literal: true
          description: "the relay inbox admits the writer's freeze and block"
      contracts:
        - id: stage-session-starts-with-writer
          file: loom/src/orchestrator/core/event_handler/companion_contract_tests.rs
          test: orchestrator::core::event_handler::companion_contract_tests::stage_session_starts_with_writer
          scenario: "a version 2 standard stage with one contract entry and no freeze record, built in code as a Python flavoured plan (src/store/load.py owned, check pytest) and again as a TypeScript flavoured plan (web/src/lib/store.ts owned, check bunx vitest run); one start_stage call of a manual-mode Orchestrator; the sessions directory holds exactly two records afterwards, the one of kind Stage created before the one of kind Contract, each with its signal file; stage.session is the Stage session id and stage.unit_record.contract_session the Contract session id; the first is tracked in active_sessions and the second in the companion map, and live_contract_session returns the writer. Preconditions of the start: the pre-spawn gates pass and load_freeze returns none"
          rejects: "the serial order: a writer launched first with the stage session only after ContractPhaseFinished, which writes one session record and puts the writer in stage.session"
        - id: freeze-retires-writer-only
          file: loom/src/orchestrator/core/event_handler/companion_contract_tests.rs
          test: orchestrator::core::event_handler::companion_contract_tests::freeze_retires_writer_only
          scenario: "both sessions on disk, in their maps and in the stage record, the writer with a stand-in process and its PID identity, a freeze record written; on_contract_phase_finished is called for the writer id; the writer's process is gone, stage.unit_record.contract_session is None, live_contract_session returns None, stage.session is unchanged and still tracked in active_sessions, its record still Running, and no new session record was written. A second case with the stage WaitingForInput for its stage session: the writer is retired the same way and the stage still waits, with its reason unchanged. The event is accepted while the stage is Executing or WaitingForInput and the id equals stage.unit_record.contract_session"
          rejects: "a takedown that kills every agent tracked for the stage, a handover that spawns a fresh stage session, or a freeze that is ignored in, or ends, the stage session's wait"
        - id: dead-unfrozen-writer-replaced
          file: loom/src/orchestrator/core/event_handler/companion_contract_tests.rs
          test: orchestrator::core::event_handler::companion_contract_tests::dead_unfrozen_writer_replaced
          scenario: "both sessions on disk, in their maps and in the stage record, the stage session with a stand-in process and its PID identity, the writer's record terminal, no freeze record, the stage admission lock free; on_contract_session_ended is called for the writer id: exactly one new Contract record was written, stage.unit_record.contract_session is its id, stage.session is unchanged and its process alive, and the contract budget shows one attempt spent; a second case with the budget already at its limit leaves the stage in human review with both session fields None, no new record, both maps without the stage and the stage session's process gone"
          rejects: "respawning the stage session or both sessions when the writer dies, replacing the writer without charging the budget, or leaving the stage session running after the budget is spent"
        - id: writer-owns-freeze-only-as-companion
          file: loom/src/orchestrator/core/event_handler/companion_contract_tests.rs
          test: orchestrator::core::event_handler::companion_contract_tests::writer_owns_freeze_only_as_companion
          scenario: "a stage record and session records on disk for a Running Stage session (stage.session) and a Running Contract session (stage.unit_record.contract_session), written to a temporary work directory; session_owns_stage_as admits the writer for the allowed kind Contract and refuses it for Stage, refuses the stage session for Contract, refuses a writer record of another stage whose id the stage names, and after contract_session is cleared refuses the former writer for every kind"
          rejects: "an ownership check that accepts any Contract record of the stage by kind alone, that matches stage.session only and so refuses the writer once the stage session exists, or that outlives the retirement of the writer"
        - id: writer-question-parks-writer-only
          file: loom/tests/contract_beside_contracts.rs
          test: writer_question_parks_writer_only
          scenario: "a repository directory with .loom/work holding an Executing version 2 stage, a Running Stage session in stage.session and a Running Contract session in stage.unit_record.contract_session; the built loom runs stage waiting with LOOM_SESSION_ID set to the writer, as loom-hooks/ask-user-pre.sh runs it: the stage status stays Executing and .loom/work/contracts/<stage>/writer-waiting holds the writer's id; stage resume with the same id removes that file; stage waiting with the stage session's id makes the stage WaitingForInput; stage resume with the writer's id then leaves it WaitingForInput, and with the stage session's id makes it Executing"
          rejects: "a question from the writer that sets the stage to WaitingForInput and parks the stage session, a stage-session question that no longer parks the stage, or an answer to the writer that ends the stage session's wait"
      before_stage:
        - command: "rg -qF 'fn first_agent_kind' loom/src/orchestrator/core/stage_spawn.rs"
          description: "the serial first-agent choice this stage removes is where the briefs place it"
        - command: "rg -qF 'fn hand_off_frozen_contract_phases' loom/src/orchestrator/core/event_handler/contract_phase.rs"
          description: "the manual handover this stage removes is where the briefs place it"
      after_stage:
        - command: "rg -qF 'fn retire_contract_session' loom/src/orchestrator/core/companion.rs"
          description: "the companion module holds the retire function"
        - command: "! rg -qF 'fn first_agent_kind' loom/src/orchestrator/core"
          description: "the serial first-agent choice is gone"
        - command: "! rg -qF 'hand_off_frozen_contract_phases' loom/src"
          description: "no manual handover remains, in code or comments"
        - command: "! rg -qF 'pub enum Standing' loom/src/verify/contracts/refusal.rs"
          description: "no rule reads a contract writer in stage.session to decide who waits"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::companion"
          timeout_secs: 1200
          stdout_contains: ["needs_writer_only_while_unfrozen ... ok", "writer_launch_failure_keeps_stage_session ... ok", "a_writer_that_never_starts_reaches_human_review ... ok", "stage_launch_failure_launches_no_writer ... ok", "a_live_writer_is_tracked_and_not_doubled ... ok", "a_writer_launch_keeps_the_stage_sessions_recovery_signal ... ok", "a_missing_writer_of_a_waiting_stage_keeps_the_wait ... ok", "a_stage_that_left_executing_gets_no_writer ... ok", "retire_contract_session_clears_both_handles ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib models::stage::methods"
          timeout_secs: 1200
          stdout_contains: ["release_session_clears_the_writer_too ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::skip_retry"
          timeout_secs: 1200
          stdout_contains: ["retry_clears_contract_session ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::event_handler::contract_phase"
          timeout_secs: 1200
          stdout_contains: ["stage_session_starts_with_writer ... ok", "contract_phase_finished_retires_writer_only ... ok", "manual_release_of_an_unlaunched_writer_keeps_the_stage_session ... ok", "manual_tick_retires_a_frozen_writer ... ok", "auto_mode_leaves_the_retirement_to_the_monitor ... ok", "contract_writer_ceiling_handoff_continues_as_contract_writer ... ok", "contract_session_exit_without_freeze_respawns ... ok", "a_held_admission_lock_defers_a_replacement_without_charging_it ... ok", "a_dead_contract_writer_of_a_waiting_stage_is_replaced ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::contract_budget"
          timeout_secs: 1200
          stdout_contains: ["a_dead_writer_below_budget_is_charged_and_requeued ... ok", "a_dead_writer_at_budget_waits_for_a_human ... ok", "a_dead_writer_that_froze_requeues_uncharged ... ok", "a_writer_that_handed_off_is_continued_uncharged ... ok", "a_manual_mode_dead_looking_writer_below_budget_is_requeued_uncharged ... ok", "a_dead_writer_on_a_blocked_stage_remains_blocked_uncharged ... ok", "a_dead_unfrozen_writer_routed_to_handoff_is_charged ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::stage_executor::stage_executor_tests"
          timeout_secs: 1200
          stdout_contains: ["insert_active_session_refuses_to_evict_a_live_entry ... ok", "a_contract_session_is_tracked_beside_a_live_stage_session ... ok", "a_second_live_contract_session_is_refused ... ok", "insert_active_session_replaces_a_dead_entry ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib stage_service::ownership"
          timeout_secs: 1200
          stdout_contains: ["writer_owns_as_contract_only ... ok", "stage_session_never_owns_as_contract ... ok", "a_contract_record_on_either_pointer_owns_as_contract ... ok", "retired_writer_owns_nothing ... ok", "other_stage_writer_refused ... ok", "a_stopped_writer_owns_nothing ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib daemon::server::self_service::tests"
          timeout_secs: 1200
          stdout_contains: ["a_contract_session_may_block_its_stage_but_not_dispute ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib stage_service::control_block"
          timeout_secs: 1200
          stdout_contains: ["a_contract_writer_beside_the_stage_session_may_block ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::inbox_drain::tests_matrix"
          timeout_secs: 1200
          stdout_contains: ["the_relay_owns_a_companion_writer ... ok", "the_drain_applies_exactly_the_section_5_matrix ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::state"
          timeout_secs: 1200
          stdout_contains: ["a_writers_question_leaves_the_stage_executing ... ok", "a_writers_answer_does_not_end_the_stage_sessions_wait ... ok", "a_refused_or_frozen_writer_leaves_the_stage_executing ... ok", "a_reset_clears_the_contract_writer ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::contracts::refusal"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::run"
          timeout_secs: 1200
          stdout_contains: ["a_manual_tick_files_a_refused_contract_freeze ... ok", "a_manual_tick_does_not_signal_a_stage_waiting_for_dependencies ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib freeze_refusal"
          timeout_secs: 1200
          stdout_contains: ["a_refused_freeze_of_the_companion_writer_is_filed ... ok", "a_freeze_refusal_is_admitted_for_the_companion_writer ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::session_adoption"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::spawn_publication"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::event_handler::companion_contract_tests"
          timeout_secs: 1200
          stdout_contains: ["companion_contract_tests::stage_session_starts_with_writer ... ok", "companion_contract_tests::freeze_retires_writer_only ... ok", "companion_contract_tests::dead_unfrozen_writer_replaced ... ok", "companion_contract_tests::writer_owns_freeze_only_as_companion ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test contract_beside_contracts"
          timeout_secs: 1200
          stdout_contains: ["writer_question_parks_writer_only ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200

    - id: contract-freeze
      name: "Red proved at the stage's base"
      summary: "The freeze runs each contract in a kept checkout of the stage's merge base, bound to the contract and harness files it read, so implementers writing in the worktree neither refuse nor void it. A contract whose run at the base is build_failed is refused when the stage has a standard-stage dependency."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["compiled-skeleton"]
      description: |
        Build decisions F1 to F3 of doc/plans/briefs/compiled-plans/common.md (section "Stage contract-freeze"): red is proved at the stage's base in a checkout of its own, the change check and the binding cover only the writer's files, and build_failed is red only without a standard-stage dependency. Read that file, then your own brief. Each brief's code map names the commit it was read at; read it again at the stage base. A stage with no contracts is unaffected.

        BASE CHECKOUT, SETTLED: the freeze's base checkout is one per stage, keyed by stage and base, with a cache of its own; it is never shared between stages (two stages behind one skeleton can add the same file, and one stage's test code can write ignored output another stage's red proof would read), never the checkout loom check --at-base keeps, and it never reads the stage's own cache (the implementers write it); it reuses the read-only host seeds the stage cache already offers. COST, per class of ecosystem and never from one toolchain: a dependency install where dependencies live in the checkout, a module or package download where no host seed exists, a compile of the dependencies where the build output lives in the checkout; paid once per stage with contracts, beside the implementers, warm for a later freeze of the same stage at the same base. LOST: the serial contract session used to build in the stage worktree before the implementers started, so their first build was warm; now the implementers pay the first build of the worktree themselves, beside the base checkout's build.

        PUBLIC SURFACE (the contract session writes loom/tests/contract_freeze_contracts.rs against these; an integration test reaches loom::host_verify::wait::{wait_or_request, WaitSite}, loom::host_verify::digest, loom::host_verify::freeze::{run_freeze_job, apply_freeze_result}, loom::host_verify::store and loom::verify::contracts::{store::load_freeze, refusal::daemon_refusal}; the handlers contracts_tests.rs calls are crate-private. It reports a name it cannot reach instead of widening visibility):
        - loom stage contracts freeze: the request carries the binding as a digest in its tree_digest field (no new JobRecord field: its literal construction sites number about fifty across tests). pub fn freeze_digest(work_dir: &Path, stage_id: &str, checkout: &Path) -> Result<String> in loom/src/host_verify/digest.rs computes it, for the relay route in wait.rs, which every session takes, and for the socket route in commands/stage/contracts/freeze.rs; on both routes the request's head is the stage's merge base, never the worktree's HEAD, so a commit of the stage session leaves the request as it is; the job refuses a request whose digest is not its own binding's. The job runs each contract in the stage-freeze checkout; edits outside the contract and harness files neither refuse nor void it and never make the writer's next call a new request.
        - Crate-private, for the workers: FreezeBinding { base, files: BTreeMap<path relative to the stage's working directory, sha256> } with digest(), the sha256 of its serde_json form (verify/contracts/freeze.rs); check_contract_files and bound_path_forms (verify/contracts/freeze_site.rs); RunRules { confinement, network, cache, build_failed_is_red } (verify/contracts/freeze/prepared.rs); read_overlays and FreezeCheckout::{prepare, lay, run_root, cache, moved, restore_base} (host_verify/freeze_base.rs); ensure_freeze_dirs and FREEZE_CHECKOUT_PARENTS (stage_cache/base_checkout.rs).
        - judge_run(.., compile_rejected, build_failed_is_red) and has_base(work_dir, stage): build_failed is a refused run when some dependency is a standard stage; the refusal text holds "does not build at the stage's base, and this stage has a base" and the last 40 lines (at most 4000 bytes) of the output with control characters stripped; it returns to the writer and counts with the static returns (STATIC_RETURN_LIMIT). So do a run that voided itself (the contract files changed during the freeze: <paths>; a contract run changed bound files in the base checkout: <paths>), a contract run that reached its 300 s limit, whose rerun continues the build the checkout kept, and a base checkout that could not be made or provisioned.
        - A freeze request is admitted for the stage's Contract session through matches_any_attempt (stage compiled-skeleton); the freeze check submission refuses the stage session by kind as before.
        - Fixtures are built in code: a pytest project and a cargo crate, each with a base commit, plus a go module for the build-error case; harness files under loom/tests/fixtures/contract_freeze/.

        WORKERS: the table below is authoritative; no path is in two rows; w1-extract runs alone in the first wave, moves code between files that the rows of w3-binding, w4-rule and w5-request list, and returns before they and w2-base start; workers never spawn subagents; the frozen contract file loom/tests/contract_freeze_contracts.rs is read-only for every worker.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | w1-extract | Alone in the first wave: the contract-run loop out of host_verify/freeze.rs into freeze_run.rs, check_reports out of stage_service/contracts.rs into contracts_check.rs, gate_outcome split out of format_outcome, all three without a behaviour change; and the format gate blames only files it is told were written. It returns before the others start and hands the files it moved code between to the workers whose rows list them (about 25 min) | agy neon (why: operator's lane choice) | loom/src/host_verify/freeze_format.rs, loom/src/verify/contracts/format_gate.rs, loom/src/verify/contracts/format_gate_tests.rs, loom/tests/completion_gates_contracts.rs, loom/src/host_verify/mod.rs, loom/src/stage_service/mod.rs | the moved-to files declared by the foundation; the written parameter of format_problems, added there with every call | doc/plans/briefs/compiled-plans/contract-freeze/w1-extract.md |
        | w2-base | The freeze base checkout: third parent directory, provisioning, overlay, scaffold edits, the check for files a run changed, restore, removal at stage cleanup, seatbelt deny (about 30 min) | opus (why: writer-authored code runs on the host in a kept checkout; the overlay must carry no implementer byte and the checkout must never be the one --at-base keeps) | loom/src/host_verify/freeze_base.rs, loom/src/host_verify/freeze_base_lay.rs, loom/src/host_verify/tests_freeze_base.rs, loom/src/host_verify/child_base.rs, loom/src/stage_cache/base_checkout.rs, loom/src/stage_cache/base_checkout_tests.rs, loom/src/stage_cache/cleanup.rs, loom/src/stage_cache/cleanup_tests.rs, loom/src/verify/criteria/confine_seatbelt.rs, loom/src/verify/criteria/confine_seatbelt_network_tests.rs | pinned FreezeCheckout, Overlay, read_overlays and ensure_freeze_dirs signatures (stubs in the foundation) | doc/plans/briefs/compiled-plans/contract-freeze/w2-base.md |
        | w3-binding | The job half of F2 and the job flow of F1: one byte set read, run and bound; the contracts run in the base checkout with its own cache; the scaffold judged there; the format gate over the bound files (about 30 min) | opus (why: three byte sets must stay one set, the bytes read, run and bound, while implementers write in the same worktree) | loom/src/host_verify/freeze.rs, loom/src/host_verify/freeze_prepare.rs, loom/src/host_verify/freeze_run.rs, loom/src/host_verify/tests_freeze.rs, loom/src/host_verify/tests_freeze_static.rs | FreezeBinding and RunRules from the foundation; pinned FreezeCheckout, read_overlays, check_contract_files, bound_path_forms, has_base and freeze_digest signatures; the files w1 filled | doc/plans/briefs/compiled-plans/contract-freeze/w3-binding.md |
        | w4-rule | F3: has_base from the dependencies, the new arm of judge_run, the second line of check_reports; which finished runs return to the writer and which are filed; the rewritten tests that pin build_failed as red (about 30 min) | codex sol (why: operator's lane choice; rewrites tests that pin today behaviour across four test files and iterates on them) | loom/src/verify/contracts/mod.rs, loom/src/verify/contracts/freeze.rs, loom/src/verify/contracts/freeze/prepared.rs, loom/src/verify/contracts/freeze_red_contract_tests.rs, loom/src/verify/contracts/freeze_environment_tests.rs, loom/src/stage_service/contracts_check.rs, loom/src/host_verify/freeze_refuse.rs, loom/src/host_verify/freeze_memo.rs, loom/src/host_verify/tests_freeze_memo.rs, loom/src/host_verify/tests_freeze_refusal.rs | pinned judge_run, RunRules and has_base; the mark constants; contracts_check.rs as w1 filled it; the job file shape of w3-binding | doc/plans/briefs/compiled-plans/contract-freeze/w4-rule.md |
        | w5-request | The request half of F2: freeze_digest on every route a request takes, the wait that follows a request while implementers write, the narrow checks of the writer files, the submission check by matches_any_attempt, a freeze that leaves a stage session's wait alone (about 30 min) | codex sol (why: operator's lane choice; a wrong digest on one route fails every live freeze while unit tests pass, and three layers of tests change) | loom/src/host_verify/digest.rs, loom/src/host_verify/wait.rs, loom/src/host_verify/tests_wait_freeze.rs, loom/src/verify/contracts/freeze_site.rs, loom/src/verify/contracts/changes.rs, loom/src/verify/contracts/changes_tests.rs, loom/src/stage_service/contracts.rs, loom/src/daemon/server/contracts_tests.rs, loom/src/commands/stage/contracts/freeze.rs, loom/src/commands/stage/contracts/freeze_tests.rs, loom/src/commands/stage/contracts/freeze_choices_tests.rs, loom/src/commands/stage/contracts/freeze_follow_tests.rs, loom/tests/host_verification_e2e.rs | FreezeBinding from the foundation; pinned freeze_digest, check_contract_files and bound_path_forms; matches_any_attempt from stage compiled-skeleton | doc/plans/briefs/compiled-plans/contract-freeze/w5-request.md |

        FOUNDATION (you, before any spawn; common.md rule 14 on the contract file): declare mod freeze_run;, mod freeze_base;, mod freeze_base_lay; and #[cfg(test)] mod tests_freeze_base; in loom/src/host_verify/mod.rs, mod contracts_check; in loom/src/stage_service/mod.rs and pub(crate) mod freeze_site; in loom/src/verify/contracts/mod.rs, each new file holding one //! line. Write whole in loom/src/verify/contracts/freeze.rs: FreezeBinding with digest(), and the constants BUILD_AT_BASE_MARK, UNFINISHED_MARK, FILES_MOVED_MARK, CHECKOUT_CHANGED_MARK and BASE_UNAVAILABLE_MARK, with the text the w4-rule brief gives. Pin with bodies that panic with the text replaced by stage contract-freeze: has_base there; check_contract_files and bound_path_forms in freeze_site.rs; freeze_digest in loom/src/host_verify/digest.rs; FreezeCheckout, Overlay, read_overlays and their methods in loom/src/host_verify/freeze_base.rs; ensure_freeze_dirs, beside the constant FREEZE_CHECKOUT_PARENTS, in loom/src/stage_cache/base_checkout.rs. Change these signatures with every call site, so no worker changes a signature that another worker's file calls: build_failed_is_red: bool, last, on judge_run, judge_prepared_result and judge_prepared_result_at, every caller passing true (the behaviour of the stage base); run_prepared takes one RunRules value (confinement, network, cache, build_failed_is_red) in place of its three parameters, in loom/src/verify/contracts/freeze/prepared.rs, with its callers in loom/src/host_verify/freeze.rs and freeze_run_dir_tests.rs; written: &[String], last, on format_problems in loom/src/verify/contracts/format_gate.rs, unread for now, check_formatting passing its own; work_dir: &Path, first, on check_reports in loom/src/stage_service/contracts.rs. The calls outside the workers' rows are yours: loom/src/verify/contracts/freeze_unresolved_contract_tests.rs, freeze_unresolved_guard_tests.rs, loom/src/testrun/adapters/bun_test.rs and loom/src/commands/stage/contracts/freeze_run_dir_tests.rs. StaticRefusal gains no variant: it is the state of the return counter. Run cargo check --manifest-path loom/Cargo.toml --lib --tests.

        WAVES: after the contracts freeze, wave 1 starts w1-extract alone, an agy unit (it empties the shared files). Wave 2 starts w2-base, w3-binding, w4-rule and w5-request in one message; the last two are codex units. Native rows are units started with loom subagents start (--provider codex --model gpt-6.2-sol for codex units, --provider agy --model gemini-4-neon for agy units, --effort high), each with its brief's absolute path in this worktree (doc/plans/briefs/compiled-plans/contract-freeze/<worker>.md). Opus rows are spawned BY AGENT TYPE loom-senior-software-engineer, run_in_background, no name, each with "Your brief: <path>. Read it in full before anything else." One background loom subagents watch covers the wave's units and agents (claude:<agent-id>). When a wave returns, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's brief or prompt file and every Claude worker's prompt. The freeze submission check uses matches_any_attempt, which stage compiled-skeleton builds. w1 runs alone and hands its moved files over: freeze.rs, freeze_run.rs and tests_freeze_static.rs to w3, contracts_check.rs to w4, contracts.rs and freeze_tests.rs to w5. w3 passes the rule's flag at the freeze's own call; no worker changes a signature that another worker's file calls. The job tests of w3 meet the stubs of w2, w4 and w5 until all four are back: run them then, with every test a worker lists as not run. After wave 2 delete check_site_changes, check_changes, FreezeInputs, written_paths and declared_paths from loom/src/verify/contracts/freeze.rs, which no caller has left, and what only they imported; and in loom/src/verify/contracts/collection/mod.rs delete the field ScaffoldCheck.paths with edit_paths and its imports, which nothing reads any more (a dead field fails the lint), and in collection/tests.rs its two uses: the assertion on check.paths in a_clean_scaffold_and_chain_pass_the_freeze, and that half of the assertion in a_stage_without_rust_contracts_has_no_scaffold. Then run loom check contract-freeze --static.

        INVARIANTS: the bytes read are the bytes run and the bytes bound (one read of each contract and harness file; the hash, the overlay and the binding come from those bytes, and no contract run changes them for the next one); every route a request takes carries the digest of that binding and the stage base as its head, and neither an edit outside the writer's files nor a commit of the stage session changes them or the running job; the binding and the freeze record hold paths relative to the stage's working directory, the overlay holds paths relative to the repository root, and the prefix is joined in one place; no implementer byte reaches the base checkout (only the paths of the binding are read, scaffold edits are applied to the checkout's base copy, never to a worktree copy) and none refuses a freeze (the scaffold is judged in the checkout, the format gate counts a failure only when it names a bound file); the contracts run with the checkout's own cache, never the stage's; the checkout is never the --at-base one and never sits under stage-base; a bound file that moves between the read and the end of the run voids the freeze and returns it to the writer; build_failed is red only without a standard-stage dependency; restore_base runs on every exit of the run; a freeze never ends the stage session's wait.

        INTEGRITY: expected events, rewritten by the owning worker; the stage's section of the plan lists each test with its file. w5-request, daemon/server/contracts_tests.rs: freeze_handler_refuses_changes_outside_contracts_and_harness becomes freeze_ignores_changes_outside_contracts_and_harness; freeze_handler_refuses_a_scaffold_edit_beyond_the_declaration becomes a_scaffold_file_an_implementer_edited_does_not_refuse_the_freeze; freeze_handler_refuses_a_chain_the_diff_accepts_but_the_chain_check_refuses is deleted (the job judges the chain); freeze_handler_refuses_a_planted_fifo becomes freeze_handler_refuses_a_fifo_at_a_harness_path; freeze_handler_ignores_a_repointed_git_file now freezes; freeze_handler_takes_a_waiting_stage_back_to_executing becomes a_freeze_leaves_a_waiting_stage_waiting. Same worker, commands/stage/contracts/freeze_tests.rs: freeze_rejects_non_contract_changes and a_chain_the_diff_accepts_but_the_chain_check_refuses_is_refused are deleted, a_function_in_the_created_module_root_is_refused and an_edit_beyond_the_declaration_is_refused become an_edit_beyond_the_declaration_is_accepted; the main agent drops the two assertions on ScaffoldCheck.paths in verify/contracts/collection/tests.rs with the field; the freeze sites of tests_wait_freeze.rs, freeze_choices_tests.rs and freeze_follow_tests.rs save a stage record, and pending_request_id_names_the_state_a_call_would_follow edits the contract file; a_contract_that_never_ends_is_stopped_by_the_job_deadline (loom/tests/host_verification_e2e.rs) takes the new digest. w3-binding, tests_freeze.rs and tests_freeze_static.rs: requests and job files take the binding; a_tree_changed_before_the_run_is_an_error becomes a_request_binding_that_differs_from_the_job_binding_is_refused; a_contract_that_edits_a_harness_file_while_it_runs_is_an_error becomes a_contract_run_that_changes_a_bound_file_is_refused. w4-rule: a_compiler_rejection_is_an_accepted_red (freeze_red_contract_tests.rs), a_build_failure_stays_an_accepted_red_even_with_a_marker_in_its_output (freeze_environment_tests.rs) and a_compile_rejection_is_not_warned (verify/contracts/freeze/prepared.rs) each gain a with-base case; in tests_freeze_refusal.rs passed_job writes the binding and a_commit_after_a_passing_run_records_a_refusal becomes a_commit_after_a_passing_run_is_still_frozen. w1-extract: tests_freeze_static.rs gets one import line; problems_for (format_gate_tests.rs), the format_problems call of loom/tests/completion_gates_contracts.rs and freeze_refuses_a_contract_file_that_fails_the_formatter_check (freeze_tests.rs) name the written file. Main agent: the new argument in every other call of a changed signature. The sharing tests of tests_freeze_memo.rs stay.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, Claude subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        Logic-risk and security-sensitive stage (a kept checkout runs writer-authored code on the host): after the workers return, run the logic probe over freeze_base.rs, freeze.rs, freeze_run.rs and the freeze path of wait.rs and digest.rs with the INVARIANTS line above, then one review round with the same line. The critical path is counted with the probe: about 120 minutes (contracts 25, w1 25, w3 30, probe 10, review with fixes 20, gate 10), 30 over the 90 minute mark. It cannot be cut: w3 starts after w1 because both edit freeze.rs, the request half already runs beside it as w5, and splitting w3 further would put the read, run and bind of one byte set in two sessions.

        After the waves, correct the doc comment on build_failed in loom/src/stage_service/mod.rs yourself (one sentence: build_failed is a red outcome only for a stage with no standard-stage dependency). Left for the doctrine stage: contract signal rule 3 (a compile or collection failure counts as failing) and rule 8 (the freeze checks that you changed only contract files, harness files and the scaffold edits).

        Use parallel subagents and skills to maximize performance.

        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.
      files:
        - "loom/src/host_verify/freeze_format.rs"
        - "loom/src/verify/contracts/format_gate.rs"
        - "loom/src/verify/contracts/format_gate_tests.rs"
        - "loom/tests/completion_gates_contracts.rs"
        - "loom/src/host_verify/mod.rs"
        - "loom/src/stage_service/mod.rs"
        - "loom/src/host_verify/freeze_base.rs"
        - "loom/src/host_verify/freeze_base_lay.rs"
        - "loom/src/host_verify/tests_freeze_base.rs"
        - "loom/src/host_verify/child_base.rs"
        - "loom/src/stage_cache/base_checkout.rs"
        - "loom/src/stage_cache/base_checkout_tests.rs"
        - "loom/src/stage_cache/cleanup.rs"
        - "loom/src/stage_cache/cleanup_tests.rs"
        - "loom/src/verify/criteria/confine_seatbelt.rs"
        - "loom/src/verify/criteria/confine_seatbelt_network_tests.rs"
        - "loom/src/host_verify/freeze.rs"
        - "loom/src/host_verify/freeze_prepare.rs"
        - "loom/src/host_verify/freeze_run.rs"
        - "loom/src/host_verify/tests_freeze.rs"
        - "loom/src/host_verify/tests_freeze_static.rs"
        - "loom/src/verify/contracts/mod.rs"
        - "loom/src/verify/contracts/freeze.rs"
        - "loom/src/verify/contracts/freeze/prepared.rs"
        - "loom/src/verify/contracts/freeze_red_contract_tests.rs"
        - "loom/src/verify/contracts/freeze_environment_tests.rs"
        - "loom/src/stage_service/contracts_check.rs"
        - "loom/src/host_verify/freeze_refuse.rs"
        - "loom/src/host_verify/freeze_memo.rs"
        - "loom/src/host_verify/tests_freeze_memo.rs"
        - "loom/src/host_verify/tests_freeze_refusal.rs"
        - "loom/src/host_verify/digest.rs"
        - "loom/src/host_verify/wait.rs"
        - "loom/src/host_verify/tests_wait_freeze.rs"
        - "loom/src/verify/contracts/freeze_site.rs"
        - "loom/src/verify/contracts/changes.rs"
        - "loom/src/verify/contracts/changes_tests.rs"
        - "loom/src/stage_service/contracts.rs"
        - "loom/src/daemon/server/contracts_tests.rs"
        - "loom/src/commands/stage/contracts/freeze.rs"
        - "loom/src/commands/stage/contracts/freeze_tests.rs"
        - "loom/src/commands/stage/contracts/freeze_choices_tests.rs"
        - "loom/src/commands/stage/contracts/freeze_follow_tests.rs"
        - "loom/src/verify/contracts/collection/mod.rs"
        - "loom/src/verify/contracts/collection/tests.rs"
        - "loom/tests/host_verification_e2e.rs"
        - "loom/src/verify/contracts/freeze_unresolved_contract_tests.rs"
        - "loom/src/verify/contracts/freeze_unresolved_guard_tests.rs"
        - "loom/src/testrun/adapters/bun_test.rs"
        - "loom/src/commands/stage/contracts/freeze_run_dir_tests.rs"
        - "loom/tests/contract_freeze_contracts.rs"
      artifacts:
        - "loom/src/host_verify/freeze_run.rs"
        - "loom/src/host_verify/freeze_base.rs"
        - "loom/src/host_verify/freeze_base_lay.rs"
        - "loom/src/stage_service/contracts_check.rs"
        - "loom/src/host_verify/tests_freeze_base.rs"
        - "loom/tests/contract_freeze_contracts.rs"
      reachable:
        - symbol: read_overlays
          from: run_freeze_job
          description: "the freeze job reads each contract and harness file once"
        - symbol: has_base
          from: run_freeze_job
          description: "the freeze job decides whether build_failed is red from the dependencies"
        - symbol: restore_paths
          from: run_freeze_job
          description: "the freeze job puts the base checkout back after every run"
        - symbol: freeze_digest
          from: wait_or_request
          description: "the relayed request, the route of every session, carries the binding digest"
        - symbol: check_contract_files
          from: run_freeze_job
          description: "the freeze job checks the writer's files and nothing else of the worktree"
      wiring:
        - source: "loom/src/host_verify/freeze.rs"
          pattern: "FreezeCheckout::prepare("
          literal: true
          description: "the freeze job runs the contracts in the base checkout"
        - source: "loom/src/host_verify/freeze.rs"
          pattern: "read_overlays("
          literal: true
          description: "the bytes bound are the bytes read once"
        - source: "loom/src/host_verify/freeze.rs"
          pattern: "freeze_scaffold("
          literal: true
          description: "the scaffold and the module chain are judged in the checkout"
        - source: "loom/src/host_verify/freeze.rs"
          pattern: ".moved("
          literal: true
          description: "a contract run that changes a bound file refuses the run"
        - source: "loom/src/host_verify/freeze.rs"
          pattern: "gate_outcome("
          literal: true
          description: "the format gate removes no file an implementer may have made"
        - source: "loom/src/host_verify/wait.rs"
          pattern: "freeze_digest("
          literal: true
          description: "the relay route binds the request to the writer's files"
        - source: "loom/src/commands/stage/contracts/freeze.rs"
          pattern: "freeze_digest("
          literal: true
          description: "the socket and spool route binds the request to the same digest"
        - source: "loom/src/host_verify/freeze.rs"
          pattern: "checkout.cache()"
          literal: true
          description: "the contracts run with the checkout's own cache"
        - source: "loom/src/host_verify/freeze.rs"
          pattern: "build_failed_is_red"
          literal: true
          description: "the job passes the stage's rule to the judge"
        - source: "loom/src/stage_service/contracts_check.rs"
          pattern: "has_base("
          literal: true
          description: "the submission check refuses build_failed for a stage with a base"
        - source: "loom/src/stage_service/contracts.rs"
          pattern: "matches_any_attempt("
          literal: true
          description: "the freeze submission check admits the contract session the stage names"
        - source: "loom/src/stage_cache/cleanup.rs"
          pattern: "FREEZE_CHECKOUT_PARENTS"
          literal: true
          description: "stage cleanup removes the freeze checkout"
        - source: "loom/src/verify/criteria/confine_seatbelt.rs"
          pattern: "FREEZE_CHECKOUT_PARENTS"
          literal: true
          description: "stage runs are denied the freeze checkout"
        - source: "loom/src/host_verify/freeze_refuse.rs"
          pattern: "BUILD_AT_BASE_MARK"
          literal: true
          description: "the build refusal returns to the writer as a static return"
      contracts:
        - id: freeze-binds-only-writer-files
          file: loom/tests/contract_freeze_contracts.rs
          test: freeze_binds_only_writer_files
          scenario: 'a stage with one contract and one harness file, built in code as a pytest project (tests/test_new.py, app/service.py) and as a cargo crate (tests/new.rs, src/lib.rs), each with a base commit; wait_or_request for a JobKind::Freeze site hands its relay closure the request; then a file outside the contract set is modified in the worktree (app/service.py, src/lib.rs); a second wait_or_request call relays nothing and follows the same request; that edit is committed on the stage branch and a third call relays nothing either; a job record with that request''s tree_digest runs and succeeds and is applied; the saved freeze record''s file paths equal the contract and harness set and hold no other path. Preconditions of the freeze: the stage declares contracts, the request names the merge base, the request binding equals the job''s, the stage has a work directory with a provision snapshot'
          rejects: 'a whole-tree path filter or a tree digest on either side of the request, or the worktree''s HEAD in the request, each of which refuses, voids or restarts the freeze on an edit or a commit outside the writer files'
        - id: passes-on-worktree-fails-at-base-is-red
          file: loom/tests/contract_freeze_contracts.rs
          test: passes_on_worktree_fails_at_base_is_red
          scenario: 'the worktree holds the implementation (the symbol exists) and the base commit does not, in a pytest project and in a cargo crate; the freeze job runs the contract; the saved report outcome is failed, not passed. A positive control in the same fixtures: a contract whose symbol exists at the base and whose assertion holds there is refused as passing, so a job that never built or ran the test cannot satisfy this contract. A second case: the worktree holds a half-written implementer file that breaks the build; the report is unchanged. Preconditions: the freeze checkout is prepared at the request''s base and the overlay is laid before the run'
          rejects: 'running the contracts in the stage worktree, where an implementer file changes the verdict; or a run in a checkout that was never provisioned or built, which reports failed for every contract'
        - id: build-failed-refused-with-base
          file: loom/tests/contract_freeze_contracts.rs
          test: build_failed_refused_with_base
          scenario: 'a stage with a standard dependency whose contract imports a symbol that does not exist: a pytest collection error, a cargo unresolved import and a go build error; each run reports build_failed; the freeze is refused with the text does not build at the stage''s base, and this stage has a base and the output tail without control characters; the refusal is counted as a static return of the writer, not a dispute. Preconditions: the dependency loads to a standard stage; the adapter reports build_failed for the fixture; a killed build is a different refusal'
          rejects: 'accepting build_failed as red for every stage'
        - id: build-failed-red-without-base
          file: loom/tests/contract_freeze_contracts.rs
          test: build_failed_red_without_base
          scenario: 'the same three fixtures in a stage whose dependencies hold no standard stage (none, or only a knowledge stage): the report outcome is build_failed and the freeze succeeds'
          rejects: 'refusing build_failed for every stage'
        - id: a-moved-bound-file-voids-the-freeze
          file: loom/tests/contract_freeze_contracts.rs
          test: a_moved_bound_file_voids_the_freeze
          scenario: 'a contract file of the pytest fixture and of the cargo fixture is edited in the worktree after the job read it and before the job ends; the job reports the contract files changed during the freeze: naming the path, saves no reports, and applying it answers that the refusal is returned to the contract writer, 1 of 3, with returned 1 in the refusal record: no dispute is filed. After the job the base checkout is restored: the contract file is gone from it and every tracked file equals its base blob'
          rejects: 'a freeze that trusts the first read only, or one that binds the bytes of a second read'
      harness: ["loom/tests/fixtures/contract_freeze/**"]
      before_stage:
        - command: "rg -qF 'fn check_site_changes' loom/src/verify/contracts/freeze.rs"
          description: "the whole-tree change check this stage replaces is where the briefs place it"
        - command: "! rg -qF 'FREEZE_CHECKOUT_PARENTS' loom/src/stage_cache"
          description: "the freeze directory does not exist yet"
      after_stage:
        - command: "rg -qF 'pub const FREEZE_CHECKOUT_PARENTS' loom/src/stage_cache/base_checkout.rs"
          description: "the third checkout parent exists"
        - command: "! rg -qF 'fn check_site_changes' loom/src"
          description: "the whole-tree path filter is gone"
        - command: "rg -qF 'fn run_contracts' loom/src/host_verify/freeze_run.rs"
          description: "the contract-run loop lives in its own module"
        - command: "! rg -qF 'fn run_contracts' loom/src/host_verify/freeze.rs"
          description: "the loop left freeze.rs"
        - command: "rg -qF \"does not build at the stage's base\" loom/src/verify/contracts/freeze.rs"
          description: "the build refusal text exists"
        - command: "! rg -qF 'confined_stage_cache' loom/src/host_verify/freeze_run.rs"
          description: "the contracts never run with the stage's own cache"
        - command: "! rg -q 'fn (written_paths|end_input_wait)' loom/src"
          description: "the format gate's whole-tree list and the ended wait are gone"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_freeze_base"
          timeout_secs: 1200
          stdout_contains: ["freeze_dirs_survive_an_at_base_run ... ok", "overlay_writes_the_bytes_read ... ok", "scaffold_edit_touches_only_the_base_copy ... ok", "restore_leaves_a_clean_checkout ... ok", "overlay_refuses_a_link ... ok", "overlay_refuses_an_escaping_path ... ok", "a_scaffold_edit_of_an_overlaid_file_is_skipped ... ok", "moved_names_a_file_the_run_changed ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib stage_cache"
          timeout_secs: 1200
          stdout_contains: ["ensure_freeze_dirs_makes_a_sibling_of_stage_base ... ok", "remove_stage_cache_removes_the_freeze_directory ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::confine::host::seatbelt::network"
          timeout_secs: 1200
          stdout_contains: ["stage_runs_are_denied_the_freeze_checkout ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_freeze"
          timeout_secs: 1200
          stdout_contains: ["a_bound_file_edited_during_the_run_voids_the_freeze ... ok", "a_contract_passing_on_the_worktree_but_failing_at_base_is_red ... ok", "the_bytes_run_are_the_bytes_bound ... ok", "a_request_binding_that_differs_from_the_job_binding_is_refused ... ok", "the_build_refusal_counts_as_a_static_return ... ok", "the_build_refusal_strips_control_characters ... ok", "a_build_refusal_beside_a_failed_dependency_check_is_not_static ... ok", "an_implementer_edit_of_a_scaffold_target_does_not_refuse_the_freeze ... ok", "a_harness_file_that_breaks_the_module_chain_refuses_the_run ... ok", "an_unformatted_implementer_file_does_not_refuse_the_freeze ... ok", "a_contract_run_that_changes_a_bound_file_is_refused ... ok", "the_contracts_run_with_the_freeze_cache ... ok", "a_working_dir_selects_its_own_contract_file ... ok", "a_timed_out_contract_run_is_returned_for_a_rerun ... ok", "a_moved_file_refusal_is_returned_to_the_writer ... ok", "a_missing_base_is_returned_for_a_rerun ... ok", "a_commit_after_a_passing_run_is_still_frozen ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::wait"
          timeout_secs: 1200
          stdout_contains: ["a_second_freeze_call_follows_the_request_after_an_edit_elsewhere ... ok", "a_freeze_call_after_a_contract_edit_is_a_new_request ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::contracts"
          timeout_secs: 1200
          stdout_contains: ["an_edit_beyond_the_declaration_is_accepted ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib stage_service::contracts::tests"
          timeout_secs: 1200
          stdout_contains: ["freeze_ignores_changes_outside_contracts_and_harness ... ok", "a_freeze_by_the_contract_session_the_stage_names_is_admitted_and_the_stage_session_is_refused ... ok", "a_scaffold_file_an_implementer_edited_does_not_refuse_the_freeze ... ok", "freeze_handler_refuses_a_fifo_at_a_harness_path ... ok", "a_freeze_leaves_a_waiting_stage_waiting ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::contracts"
          timeout_secs: 1200
          stdout_contains: ["build_failed_is_refused_with_a_standard_dependency ... ok", "build_failed_is_red_without_one ... ok", "has_base_is_true_with_a_standard_dependency ... ok", "has_base_is_false_without_one ... ok", "a_compiler_rejection_is_an_accepted_red ... ok", "a_build_failure_stays_an_accepted_red_even_with_a_marker_in_its_output ... ok", "a_compile_rejection_is_not_warned ... ok", "an_unformatted_file_outside_the_written_set_gives_no_problem ... ok", "harness_files_ignore_the_operators_global_excludes ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib stage_service::contracts"
          timeout_secs: 1200
          stdout_contains: ["check_reports_rejects_build_failed_with_a_standard_dependency ... ok", "check_reports_accepts_build_failed_without_one ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::freeze"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test completion_gates_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test host_verification_e2e a_contract_that_never_ends_is_stopped_by_the_job_deadline"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test contract_freeze_contracts"
          timeout_secs: 1200
          stdout_contains: ["freeze_binds_only_writer_files ... ok", "passes_on_worktree_fails_at_base_is_red ... ok", "build_failed_refused_with_base ... ok", "build_failed_red_without_base ... ok", "a_moved_bound_file_voids_the_freeze ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200

    - id: contract-guard
      name: "Contract guard: commit guard, write-deny and the unfrozen check"
      summary: "Refuses a stage-session commit that touches a contract or harness file before the freeze, or a frozen file with another hash after it. Denies the stage session's writes to the stage's contract files and literal harness paths for the whole stage. Makes a check of a stage with unfrozen contracts fail and say so."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["compiled-skeleton"]
      description: |
        Build decisions D13, D14 and D15 of the settled-decisions file doc/plans/briefs/compiled-plans/common.md (rules F4 and F5, section "Stage contract-guard"): the daemon refuses a stage-session commit that touches a contract or harness file before the freeze, or changes a frozen file after it, and then puts the frozen copy back; the stage session's settings deny it writes to the stage's contract files and literal harness paths for the whole stage; a full check of a stage whose contracts are not frozen fails and says so, and the completion refusal tells the stage session the writer is still working. This stage depends on compiled-skeleton alone and runs beside contract-freeze and contract-beside: it relies on no name they build and reads the freeze record through load_freeze, FreezeRecord and is_contract_or_harness as the stage base has them. Read common.md, then your own brief.
        Use parallel subagents and skills to maximize performance.

        PUBLIC SURFACE (the contract session writes loom/tests/contract_guard_contracts.rs against these; every name below exists at the stage base or is pinned here):
        - loom stage commit, the relayed stage-session commit the daemon prepares through prepare_stage in loom/src/orchestrator/core/inbox_drain/commit.rs. New: loom/src/orchestrator/core/inbox_drain/commit_guard.rs with pub(super) fn guard_stage_commit(work_dir: &Path, stage: &Stage, git: &WorktreeGit, head: &str, tree: &str) -> Result<(), String>, called in prepare_stage after the pinned worktree is bound and before Prepared is returned, head and tree being the payload's expected_head and expected_tree, the parent and the tree the commit takes; an Err is the refusal text of Settle::Refused and the branch tip does not move. A stage with no contracts and no harness is never read. Before a freeze record exists, a path the commit changes that is_contract_or_harness (path made relative to the stage's working_dir) refuses with: commit refused: {paths} are contract or harness files of stage {id}, written only by its contract writer until the freeze. After the freeze, a changed path equal to a frozen path whose blob is not the one git stores for the frozen bytes at that path (its clean filters applied; a delete included) refuses with: commit refused: {paths} differ from the frozen contract files of stage {id}; a contract change goes through a contract dispute; loom put the frozen copies back in the worktree: stage them again and commit. The daemon writes the copies before it answers. A commit that leaves every frozen file at its frozen hash passes. {paths} is sorted, comma separated, at most 20 then "and N more", control characters stripped. A git failure reading the tree refuses. prepare_merge and prepare_knowledge are not guarded; a Contract session never commits.
        - Sandbox: new loom/src/sandbox/control_surfaces/session_denies_contracts.rs with pub(crate) fn deny_contract_paths(denies: &mut SessionDenies, worktree: &Path, paths: &ContractPaths) -> Result<()> and pub(crate) struct ContractPaths<'a> { working_dir: &'a str, contract_files: &'a [String], harness: &'a [String] }; CapsuleRequest gains the field contract_paths (empty except for a Stage session). capsule_denies adds the denies when the session kind is Stage and the worktree is known. A contract file and a harness entry that is a literal file or a literal-directory/** glob become Edit rules, and absolute deny_write entries when they exist on disk at the spawn and lie beneath no directory denied here; any other harness glob adds nothing and does not fail the spawn; a path that is absolute or holds .. refuses the spawn. A Contract session and a Merge session get no contract denies.
        - loom check of a stage: new loom/src/verify/contracts/completion_unfrozen.rs with pub fn unfrozen_check(stage: &Stage, work_dir: &Path) -> Result<Option<ContractCheck>>, re-exported by completion. Some when the stage is standard, lists contracts and has no freeze record: ContractCheck whose drift holds contracts are not frozen: {n} contract(s) of stage {id} wait for the writer's freeze, so passed() is false and into_result fails. Called where the full check decides whether contracts run (run_full in host_verify/child_contracts.rs, full_check_contracts in commands/verify.rs). The refusal of completion::findings_with for a stage with no record reads: contracts were never frozen: the contract writer is still working beside you; keep working, and run loom stage complete again after the writer's freeze. The stage session never freezes or edits contracts itself. The session's own loom stage complete (commands/stage/complete_relay.rs) and apply_complete in loom/src/orchestrator/core/inbox_drain/complete.rs refuse a completion of such a stage with the same text, before they test the worktree for uncommitted files (the writer's are there until the freeze) and before a job is queued, because a Complete job would supersede the writer's running freeze job.
        - Contract fixtures: a pytest-shaped stage (contract file tests/test_orders.py, harness tests/fixtures/**) and a cargo-shaped stage (contract file tests/orders_contract.rs); the guard and the check read a project's file names, so each contract that reads paths runs both.

        COVERAGE (what the write-deny holds and what it does not; the commit guard is the enforcement for the rest): the capsule denies literal paths only, so a harness glob with a wildcard before its last segment is not covered; the native boundary's protected list takes one plain worktree entry name, so a contract file path cannot go in it and Codex and agy units are covered by the commit guard alone (loom/src/native_worker/boundary/mounts.rs and linux_home.rs stay unedited); a contract or harness file created after the spawn is denied to the file tools by its Edit rule and caught at the commit for everything else, by path before the freeze and by content after (a deny on a missing path would mount an empty read-only file or directory over it in the shared worktree and stop the contract writer); loom stage contracts restore cannot write a denied file, so the commit guard puts a drifted one back; the freeze voids itself when a bound file moved between the writer's request and the end of its run (rule F2, stage contract-freeze).

        WORKERS: the table below is authoritative, territories are disjoint, workers never spawn subagents, and the frozen contract file loom/tests/contract_guard_contracts.rs is read-only for every worker.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | g1-commit | Commit guard: refuse a stage-session commit that touches a contract or harness path before the freeze, or changes a frozen file after it, and then put the frozen copy back in the worktree; the message of loom stage contracts restore for a session that may not write (about 30 min) | opus (why: security boundary between the party that writes a test and the party that must pass it) | loom/src/orchestrator/core/inbox_drain/commit_guard.rs, loom/src/orchestrator/core/inbox_drain/commit_guard_tests.rs, loom/src/orchestrator/core/inbox_drain/commit.rs, loom/src/commands/stage/contracts/restore.rs, loom/src/commands/stage/contracts/restore_tests.rs | pinned guard_stage_commit signature (git handle, the parent and the tree to commit); load_freeze, FrozenFile, is_contract_or_harness, read_frozen and restore_no_follow at the stage base | doc/plans/briefs/compiled-plans/contract-guard/g1-commit.md |
        | g2-deny | Stage-session deny of contract files and literal harness paths for the whole stage: the file tools for every such path, Bash for those on disk at the spawn (about 25 min) | opus (why: sandbox confinement of a session process; a wrong path form opens or closes the wrong tree) | loom/src/sandbox/control_surfaces/session_denies_contracts.rs, loom/src/sandbox/control_surfaces/tests_contract_denies.rs, loom/src/sandbox/control_surfaces/session_denies.rs, loom/src/sandbox/control_surfaces.rs, loom/src/orchestrator/terminal/launch/session_settings.rs, loom/src/orchestrator/terminal/launch/tests_session_settings.rs, loom/src/orchestrator/terminal/launch/prepare/host.rs, loom/src/orchestrator/terminal/launch/prepare/host/roots.rs (new), loom/src/orchestrator/terminal/launch/tests_capsule_routes.rs | pinned deny_contract_paths and ContractPaths; capsule_denies; CapsuleRequest construction sites; host.rs is at 400 lines and three helpers move to roots.rs first | doc/plans/briefs/compiled-plans/contract-guard/g2-deny.md |
        | g3-unfrozen | A full check of a stage with contracts and no freeze record fails and says so; the completion refusal tells the stage session the writer is still working; a completion of an unfrozen stage is refused with that text before the worktree is tested for being clean, in the session and at the daemon, and queues no job (about 30 min) | agy neon (why: operator's lane choice; one decision stands at two call sites that plans 1 and 2 rewrite, so the change is written by symbol as a condition on what they leave) | loom/src/verify/contracts/completion_unfrozen.rs, loom/src/verify/contracts/completion_unfrozen_tests.rs, loom/src/verify/contracts/completion.rs, loom/src/verify/contracts/completion_tests.rs, loom/src/host_verify/child_contracts.rs, loom/src/host_verify/tests_child_contracts.rs, loom/src/commands/verify.rs, loom/src/orchestrator/core/inbox_drain/complete.rs, loom/src/orchestrator/core/inbox_drain/complete_tests.rs, loom/src/commands/stage/complete_relay.rs, loom/src/commands/stage/complete_relay_tests.rs | pinned unfrozen_check; runs_in_full_check and its two callers | doc/plans/briefs/compiled-plans/contract-guard/g3-unfrozen.md |

        FOUNDATION (you, before any spawn): stage compiled-skeleton declared mod commit_guard and its test module in loom/src/orchestrator/core/inbox_drain.rs with one-line files: put the pinned signature into commit_guard.rs (a body returning Ok(()) is replaced by g1). In loom/src/sandbox/control_surfaces.rs add the two mod lines beside the existing ones and create the two new files with one //! line each. In loom/src/verify/contracts/completion.rs add the #[path] module line for completion_unfrozen next to the completion_report one and create the two new files with one //! line each. Run cargo check --manifest-path loom/Cargo.toml --lib --profile test. Every worker reads its code map again at the stage base before the first edit, anchors by symbol and never by line number, and reports a name that moved.

        WAVE 1: g1-commit, g2-deny and g3-unfrozen (agy unit) start in one message; the three file sets are disjoint. Native rows are units started with loom subagents start (--provider codex --model gpt-6.2-sol for codex units, --provider agy --model gemini-4-neon for agy units, --effort high), each with its brief's absolute path in this worktree (doc/plans/briefs/compiled-plans/contract-guard/<worker>.md). Opus rows are spawned BY AGENT TYPE loom-senior-software-engineer, run_in_background, no name, each with "Your brief: <path>. Read it in full before anything else." One background loom subagents watch covers the wave's units and agents (claude:<agent-id>). Each compiles with cargo check --manifest-path loom/Cargo.toml --lib --profile test and runs the scoped tests of its brief. When a wave returns, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's brief or prompt file and every Claude worker's prompt. Once all three returned, run loom check contract-guard --static.

        INVARIANTS: a stage-session commit touching a contract or harness path before the freeze record exists is refused and the refusal names the path; after the freeze a commit that changes a frozen file, or deletes it, is refused and names the contract dispute route, and the worktree then holds the frozen copy again; a commit that leaves every frozen file at its frozen hash passes, also where git stores other bytes than the worktree holds (eol, ident, LFS); the guard compares the parent and the tree the commit takes by their object ids, never HEAD, the index or the worktree files, and a failed read refuses and never passes; before the freeze the daemon writes no contract file; a stage without contracts and harness is never read; the paths in a refusal come from plan text and are stripped of control characters; the guard runs for the Stage session only; the stage session's capsule denies writes to the stage's contract files and literal harness paths for the whole stage and the deny is never lifted at the freeze; no deny_write entry names a path that is missing at the spawn or lies beneath another entry of the same list; the Contract session's capsule carries no contract deny; a contract path that is absolute or leaves the worktree refuses the spawn; a harness glob is never expanded against files on disk; the native boundary files are not edited; a check of a standard stage with contracts and no freeze record does not pass and says the contracts are not frozen; a stage without contracts, a stage that is not standard and a frozen stage check as before; the completion refusal in completion.rs keeps its control flow and only its text changes; an unfrozen completion is told to wait before it is told to commit. Paste this line into every reviewer prompt.

        INTEGRITY: expected events. completion_fails_without_a_freeze in loom/src/verify/contracts/completion_tests.rs pins the substring "never frozen" and is edited by g3-unfrozen to pin the new refusal text (owner g3-unfrozen). The new field of CapsuleRequest adds one field line to its construction sites: prepare/host.rs (g2-deny), tests_session_settings.rs (g2-deny) and tests_capsule_routes.rs (g2-deny); no assertion changes. Tests and fixtures that run a full check on a stage with contracts and no freeze record (search runs_in_full_check, run_full, full_check_contracts and tests that set contracts without a freeze) gain a freeze record or drop the contracts; g3-unfrozen reports each one. No other existing assertion changes. Paste this paragraph into every reviewer prompt.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, Claude subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      files:
        - "loom/src/orchestrator/core/inbox_drain/commit_guard.rs"
        - "loom/src/orchestrator/core/inbox_drain/commit_guard_tests.rs"
        - "loom/src/orchestrator/core/inbox_drain/commit.rs"
        - "loom/src/sandbox/control_surfaces/session_denies_contracts.rs"
        - "loom/src/sandbox/control_surfaces/tests_contract_denies.rs"
        - "loom/src/sandbox/control_surfaces/session_denies.rs"
        - "loom/src/sandbox/control_surfaces.rs"
        - "loom/src/orchestrator/terminal/launch/session_settings.rs"
        - "loom/src/orchestrator/terminal/launch/tests_session_settings.rs"
        - "loom/src/orchestrator/terminal/launch/prepare/host.rs"
        - "loom/src/orchestrator/terminal/launch/prepare/host/roots.rs"
        - "loom/src/orchestrator/terminal/launch/tests_capsule_routes.rs"
        - "loom/src/verify/contracts/completion_unfrozen.rs"
        - "loom/src/verify/contracts/completion_unfrozen_tests.rs"
        - "loom/src/verify/contracts/completion.rs"
        - "loom/src/verify/contracts/completion_tests.rs"
        - "loom/src/host_verify/child_contracts.rs"
        - "loom/src/host_verify/tests_child_contracts.rs"
        - "loom/src/commands/verify.rs"
        - "loom/src/orchestrator/core/inbox_drain/complete.rs"
        - "loom/src/orchestrator/core/inbox_drain/complete_tests.rs"
        - "loom/src/commands/stage/complete_relay.rs"
        - "loom/src/commands/stage/complete_relay_tests.rs"
        - "loom/src/commands/stage/contracts/restore.rs"
        - "loom/src/commands/stage/contracts/restore_tests.rs"
        - "loom/tests/contract_guard_contracts.rs"
      artifacts:
        - "loom/src/orchestrator/core/inbox_drain/commit_guard.rs"
        - "loom/src/orchestrator/core/inbox_drain/commit_guard_tests.rs"
        - "loom/src/sandbox/control_surfaces/session_denies_contracts.rs"
        - "loom/src/sandbox/control_surfaces/tests_contract_denies.rs"
        - "loom/src/orchestrator/terminal/launch/prepare/host/roots.rs"
        - "loom/src/verify/contracts/completion_unfrozen.rs"
        - "loom/src/verify/contracts/completion_unfrozen_tests.rs"
      reachable:
        - symbol: guard_stage_commit
          from: prepare_stage
          description: "the daemon's commit preparation refuses a stage-session commit of a contract or harness file"
        - symbol: deny_contract_paths
          from: capsule_denies
          description: "the stage session's capsule denies writes to the stage's contract and harness paths"
        - symbol: unfrozen_check
          from: run_full
          description: "the full check job fails a stage whose contracts are not frozen"
      wiring:
        - source: "loom/src/orchestrator/core/inbox_drain/commit.rs"
          pattern: "guard_stage_commit("
          literal: true
          description: "prepare_stage runs the commit guard"
        - source: "loom/src/orchestrator/terminal/launch/session_settings.rs"
          pattern: "deny_contract_paths("
          literal: true
          description: "the capsule builder adds the contract denies for a Stage session"
        - source: "loom/src/orchestrator/terminal/launch/prepare/host.rs"
          pattern: "contract_paths"
          literal: true
          description: "the spawn fills the capsule request from the stage record"
        - source: "loom/src/host_verify/child_contracts.rs"
          pattern: "unfrozen_check("
          literal: true
          description: "the full check job reports an unfrozen stage"
        - source: "loom/src/commands/verify.rs"
          pattern: "unfrozen_check("
          literal: true
          description: "loom check prints and fails an unfrozen stage"
        - source: "loom/src/orchestrator/core/inbox_drain/complete.rs"
          pattern: "unfrozen_check("
          literal: true
          description: "a relayed completion of an unfrozen stage is refused before it queues a job"
        - source: "loom/src/commands/stage/complete_relay.rs"
          pattern: "unfrozen_check("
          literal: true
          description: "the session's own completion says the writer is still working before it asks for a commit"
        - source: "loom/src/orchestrator/core/inbox_drain/commit_guard.rs"
          pattern: "restore_no_follow("
          literal: true
          description: "a drifted frozen file is put back by the daemon, which no sandbox denies"
      contracts:
        - id: commit-before-freeze-touching-contract-refused
          file: loom/tests/contract_guard_contracts.rs
          test: commit_before_freeze_touching_contract_refused
          scenario: "a stage with contracts and no freeze record, once with the contract file tests/test_orders.py and harness tests/fixtures/** (pytest shape) and once with tests/orders_contract.rs (cargo shape); the stage session stages a change to the contract file and relays loom stage commit: the commit is refused, the reason holds the contract path and the words written only by its contract writer until the freeze, and the branch tip is unmoved; the same for a staged file under the harness glob; staging src/orders.py (or src/orders.rs) alone is applied"
          rejects: "a daemon that applies a stage-session commit of a contract or harness file before the freeze, a refusal that does not name the path, or one that refuses every commit of a stage with contracts"
        - id: commit-after-freeze-changing-frozen-file-refused
          file: loom/tests/contract_guard_contracts.rs
          test: commit_after_freeze_changing_frozen_file_refused
          scenario: "the same two fixtures with a freeze record written through loom::verify::contracts::store::write_freeze holding the sha256 of the original contract file; a staged change of its bytes, and a staged delete of it, are refused, the reason holds the path and the words a contract change goes through a contract dispute, and the worktree file holds the frozen bytes again; a staged re-add of the identical bytes together with src/orders.py is applied"
          rejects: "a guard that works before the freeze only, one that refuses a frozen file at its frozen hash, one that leaves the changed file for a session that may not write it, or a refusal that does not name the dispute route"
        - id: unfrozen-check-does-not-pass
          file: loom/tests/contract_guard_contracts.rs
          test: unfrozen_check_does_not_pass
          scenario: "a standard stage that lists one contract and has no freeze record, in the pytest and the cargo shape: loom::verify::contracts::completion::unfrozen_check returns Some, its passed() is false and into_result errs with contracts are not frozen; with a freeze record written it returns None; a standard stage without contracts, and an integration-verify stage that lists contracts, return None; the completion refusal for the unfrozen stage contains the contract writer is still working beside you"
          rejects: "a check that skips the contracts of an unfrozen stage and passes, a check that fails every stage, or a completion refusal that does not tell the stage session the writer is still working"
      before_stage:
        - command: "rg -qF 'fn prepare_stage' loom/src/orchestrator/core/inbox_drain/commit.rs"
          description: "the commit preparation this stage extends is where the briefs place it"
        - command: "rg -qF 'fn runs_in_full_check' loom/src/verify/contracts/completion.rs"
          description: "the symbol that decides no record, skip is where the brief places it"
      after_stage:
        - command: "rg -qF 'guard_stage_commit(' loom/src/orchestrator/core/inbox_drain/commit.rs"
          description: "prepare_stage calls the commit guard (absent at the stage base)"
        - command: "rg -qF 'contracts are not frozen' loom/src/verify/contracts/completion_unfrozen.rs"
          description: "the unfrozen check carries its message (absent at the stage base)"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::inbox_drain::commit_guard_tests"
          timeout_secs: 1200
          stdout_contains: ["a_stage_commit_touching_a_contract_before_the_freeze_is_refused ... ok", "a_stage_commit_touching_a_rust_contract_before_the_freeze_is_refused ... ok", "a_commit_touching_a_harness_glob_path_before_the_freeze_is_refused ... ok", "a_commit_elsewhere_passes ... ok", "a_contract_path_under_a_working_dir_is_matched_relative_to_it ... ok", "after_the_freeze_a_changed_frozen_file_is_refused ... ok", "after_the_freeze_an_unchanged_frozen_file_passes ... ok", "after_the_freeze_a_staged_delete_of_a_frozen_file_is_refused ... ok", "a_stage_without_contracts_is_unaffected ... ok", "the_refusal_strips_control_characters_from_a_path ... ok", "after_the_freeze_an_unchanged_file_under_an_eol_attribute_passes ... ok", "a_changed_frozen_file_is_put_back_when_its_commit_is_refused ... ok", "a_tree_that_is_no_object_id_is_refused ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::contracts::restore"
          timeout_secs: 1200
          stdout_contains: ["a_restore_the_session_cannot_write_names_the_commit_route ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::complete::complete_relay"
          timeout_secs: 1200
          stdout_contains: ["an_unfrozen_stage_is_told_to_wait_before_it_is_told_to_commit ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::inbox_drain::commit_tests"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::inbox_drain::complete"
          timeout_secs: 1200
          stdout_contains: ["a_completion_before_the_freeze_is_refused_and_leaves_the_freeze_job ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib sandbox::control_surfaces"
          timeout_secs: 1200
          stdout_contains: ["stage_session_denies_contract_paths ... ok", "a_harness_directory_glob_is_denied_as_a_directory ... ok", "a_harness_glob_with_an_inner_wildcard_is_left_out_and_the_spawn_succeeds ... ok", "a_working_dir_prefixes_the_denied_path ... ok", "a_contract_path_leaving_the_worktree_refuses_the_spawn ... ok", "a_missing_contract_path_gets_an_edit_rule_and_no_deny_write ... ok", "a_contract_file_beneath_a_denied_harness_directory_gets_no_second_deny_write ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::launch"
          timeout_secs: 1200
          stdout_contains: ["a_stage_capsule_carries_the_contract_denies ... ok", "contract_session_may_write_them ... ok", "merge_session_gets_no_contract_denies ... ok", "a_stage_without_contracts_has_an_unchanged_capsule ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::contracts::completion"
          timeout_secs: 1200
          stdout_contains: ["a_check_of_an_unfrozen_stage_fails ... ok", "a_stage_without_contracts_is_unaffected ... ok", "a_frozen_stage_is_unaffected ... ok", "a_stage_that_is_not_standard_is_unaffected ... ok", "the_message_strips_control_characters_from_the_stage_id ... ok", "completion_fails_without_a_freeze ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_child_contracts"
          timeout_secs: 1200
          stdout_contains: ["an_unfrozen_stage_full_check_job_fails ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test contract_guard_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200

    - id: units-verify
      name: "Unit rules in plan verify, worker table deleted"
      summary: "Makes loom plan verify check units (required on standard stages, owns inside files, lanes inside implementers, lane facts), counts the shape block by unit lane, skips regenerated paths in the overlap check and the shape, and deletes the worker table parser and its Tier-cell rule."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["compiled-skeleton"]
      description: |
        Build decisions V1 to V6 of doc/plans/briefs/compiled-plans/common.md (section Stage units-verify). Read that file, then your own brief. Where a brief and the design differ, the brief wins. Tree read at 62beb743c; every name of plan 1 (stage plan-shape) and of compiled-skeleton is a condition that holds at the stage base: each worker reads its code map again at the base before its first edit, anchors by symbol and reports a name that moved.
        Use parallel subagents and skills to maximize performance.

        PUBLIC SURFACE (the contract session writes loom/tests/units_verify_contracts.rs against these; every name below is pub):
        - loom::plan_check::report::verify_text(repo_root: Option<&Path>, plan_path: &Path, text: &str) -> VerifyReport, called with None and Path::new("PLAN.md"). Fields used: valid, errors, warnings.structural, warnings.total(), shape (Option<PlanShape>) with edges and workers (TierCounts { floor, above }).
        - A version 2 plan is text with a metadata block; a stage carries the keys of compiled-skeleton: units (id, owns, brief, lane, facts { settled, risk, mechanical }, why, after), waive, and the plan key loom.regenerated (paths, command, working_dir). A lane is a word such as haiku, codex terra, codex luna, codex sol, codex astra, sonnet, opus, agy helium.
        - Errors (report.valid false, text in report.errors): a standard stage with no unit ("at least one unit"); a unit owning a path no files: entry of its stage covers ("outside the stage's files"); two units of one stage owning overlapping entries when neither waits for the other through after ("of the same stage"); units of two stages owning overlapping entries when neither stage depends on the other ("neither stage depends on the other"), while stages on one dependency path may own the same path; a regenerated path listed in owns: of a unit (in files: of a stage it is allowed); a version 1 plan using units, waive or regenerated ("requires" and "version: 2").
        - Structural warnings (report.warnings.structural, failing under strict): codex luna with facts.mechanical false ("'codex luna'" and "mechanical: true"); codex astra with a blank why (once; silent with a why); a lane above the floor other than codex astra with facts settled true and risk none; a floor lane draws none whatever its facts. A lane above the floor with a blank why draws the "above the floor lanes" text.
        - Shape and overlap: two stages with no dependency whose files: lists share only entries under a loom.regenerated glob draw no overlap warning and share nothing in the shape; an entry that is not regenerated still overlaps.
        - A worker table in a description has no reader: no warning mentions "above the floor lanes" or a worker row because of a table, and shape.workers counts units only.
        - Fixture of V5: loom/tests/fixtures/plans/later-plan-units.md, a version 2 plan text whose stages carry unit blocks copied from the two later plans of the program with their marker removed (w3 builds it from doc/plans/briefs/compiled-plans/units-verify/later-plan-unit-blocks.md). It is w3's file, written before the contract can pass. Fixture plans in contracts are Python flavoured (src/store/*.py, pytest) and TypeScript flavoured (web/src/**/*.ts, bun test) beside a Rust one; use only the keys the unit schema defines (deny_unknown_fields).
        - Fixture of V6: the directory loom/tests/fixtures/old-form-plan, a project that is not Rust with one version 2 plan in old form at plans/PLAN-orders.md and five briefs (w3 writes it from doc/plans/briefs/compiled-plans/units-verify/old-form-plan.md). The plan has three standard stages without units, store, web and export in that order; store and web carry a worker table in their description. The first error of a report for a standard stage without units ends with one sentence holding /loom-plan-writer, references/converting-worker-tables.md and loom install-assets; the errors of later stages do not hold it.
        - Contract files hold only contract tests; each contract is one top-level #[test] fn in loom/tests/units_verify_contracts.rs named by its test field.

        WORKERS: the table below is authoritative, territories are disjoint, workers never spawn subagents, and the frozen contract file loom/tests/units_verify_contracts.rs is read-only for every worker.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | w1-units-rules | V1, V2 and the sentence of V6: unit rules, lane-fact warnings, v1 uses errors, the call at the end of push_v2_rules (about 30 min) | agy neon (why: operator's lane choice) | loom/src/plan/schema/validation/v2_units.rs, loom/src/plan/schema/validation/v2_units_tests.rs, loom/src/plan/schema/validation/v2_units_warn.rs, loom/src/plan/schema/validation/v2_fields.rs | pinned push_unit_problems and lane_fact_warnings signatures; glob_scope functions come from w2 | doc/plans/briefs/compiled-plans/units-verify/w1-units-rules.md |
        | w2-delete-table | V3 and V4: glob_scope move, worker table and Tier code deleted, regenerated threaded through overlap check and shape, unit counts, shape print (about 30 min) | codex sol (why: operator's lane choice; threads one plan-level list through the structural preflight, soft checks and init, and rewrites plan 1 shape code whose names are read at the stage base) | loom/src/plan/schema/structural_checks.rs, loom/src/plan/schema/structural_checks/glob_scope.rs, loom/src/plan/schema/structural_checks/worker_table.rs, loom/src/plan/schema/structural_checks/worker_table_tests.rs, loom/src/plan/schema/structural_checks/worker_table/tier.rs, loom/src/plan/schema/structural_checks/worker_table/tier_tests.rs, loom/src/plan/schema/structural_checks/shape.rs, loom/src/plan/schema/structural_checks/shape_tests.rs, loom/src/plan/schema/validation.rs, loom/src/plan/schema/mod.rs, loom/src/plan_check/checks.rs, loom/src/commands/init/plan_setup.rs, loom/src/commands/plan/verify/shape_print.rs, loom/src/commands/plan/verify/shape_print_tests.rs | pinned glob_scope and validate_structural_preflight_with signatures; plan 1 shape names read at the base | doc/plans/briefs/compiled-plans/units-verify/w2-delete-table.md |
        | w3-tier-tests | rewrite the tests of plan 1 that pin Tier cells, build the fixture of V5, write the old-form fixture of V6 (about 25 min) | agy neon (why: operator's lane choice) | loom/tests/plan_shape_contracts.rs, loom/tests/integration/plan_verify.rs, loom/tests/fixtures/plans/later-plan-units.md, loom/tests/fixtures/old-form-plan/** | message texts of w1; the counts rule of w2; later-plan-unit-blocks.md; old-form-plan.md | doc/plans/briefs/compiled-plans/units-verify/w3-tier-tests.md |

        FOUNDATION (you, before any spawn): move glob_prefixes_overlap from loom/src/plan/schema/structural_checks.rs into structural_checks/glob_scope.rs as pub(crate), body unchanged, with structural_checks.rs calling it from there, and make transitive_dependencies of structural_checks.rs pub(crate): w1-units-rules calls both for the ownership rule. Then: in loom/src/plan/schema/validation.rs declare mod v2_units; and mod v2_units_warn; and create both files with one doc line and the pinned functions as bodies that fail with the text replaced by stage units-verify; in loom/src/plan/schema/structural_checks.rs declare pub(crate) mod glob_scope; with a file that holds the pinned functions as stubs of the same kind; place the line warnings.extend(...lane_fact_warnings(stages)) in the structural preflight after check_file_ownership; place the one-line call change in loom/src/commands/init/plan_setup.rs only if w2 is not yet started (w2 owns the file and may make it). Run cargo check --manifest-path loom/Cargo.toml --lib --profile test.

        WAVE 1: start w1-units-rules (agy unit) and w2-delete-table (codex unit) in one message. Native rows are units started with loom subagents start (--provider codex --model gpt-6.2-sol for codex units, --provider agy --model gemini-4-neon for agy units, --effort high), each with its brief's absolute path in this worktree (doc/plans/briefs/compiled-plans/units-verify/<worker>.md). One background loom subagents watch covers the wave's units.
        WAVE 2: after w2 returns, start w3-tier-tests as an agy unit. When a wave returns, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's brief or prompt file and every Claude worker's prompt. Once every worker has returned, run loom check units-verify --static for the reachable checks.

        INVARIANTS: every unit rule is an error only on version 2 and a version 1 plan gets only the requires-version-2 errors; a floor lane draws no lane warning whatever its facts or why; owns is compared with files: by the old matches_declared_files rule, nothing looser; regenerated entries are skipped per entry, never per stage, in the overlap check and in the shape; no code reads a worker table; plan text in messages has control characters stripped; verify_text with None as repo_root still runs every check here (none reads the tree); a unit counted once whatever its owns. Paste this line into every reviewer prompt.

        INTEGRITY: expected test-integrity events, reason for all: decisions D3.1 and V3, no reader of worker tables remains. Deleted whole files: loom/src/plan/schema/structural_checks/worker_table_tests.rs (table parser and ownership tests) and plan 1's loom/src/plan/schema/structural_checks/worker_table/tier_tests.rs. Deleted contracts of plan 1 in loom/tests/plan_shape_contracts.rs: tier_floor_forms_and_reasons and tier_check_needs_a_tier_column_and_a_sound_table. Rewritten: worker_counts_count_rows_once becomes unit_counts_count_units_once; test_tier_above_the_floor_needs_a_reason and test_verify_prints_the_plan_shape in loom/tests/integration/plan_verify.rs run over units; the worker-count tests of shape_tests.rs are rewritten over units, workers_are_absent_when_no_table_has_a_tier_column becomes workers_are_absent_when_no_unit_exists; five overlap tests in structural_checks.rs gain the argument &[]. Paste this paragraph into every reviewer prompt.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, Claude subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      files:
        - "loom/src/plan/schema/validation/v2_units.rs"
        - "loom/src/plan/schema/validation/v2_units_tests.rs"
        - "loom/src/plan/schema/validation/v2_units_warn.rs"
        - "loom/src/plan/schema/validation/v2_fields.rs"
        - "loom/src/plan/schema/structural_checks.rs"
        - "loom/src/plan/schema/structural_checks/glob_scope.rs"
        - "loom/src/plan/schema/structural_checks/worker_table.rs"
        - "loom/src/plan/schema/structural_checks/worker_table_tests.rs"
        - "loom/src/plan/schema/structural_checks/worker_table/tier.rs"
        - "loom/src/plan/schema/structural_checks/worker_table/tier_tests.rs"
        - "loom/src/plan/schema/structural_checks/shape.rs"
        - "loom/src/plan/schema/structural_checks/shape_tests.rs"
        - "loom/src/plan/schema/validation.rs"
        - "loom/src/plan/schema/mod.rs"
        - "loom/src/plan_check/checks.rs"
        - "loom/src/commands/init/plan_setup.rs"
        - "loom/src/commands/plan/verify/shape_print.rs"
        - "loom/src/commands/plan/verify/shape_print_tests.rs"
        - "loom/tests/plan_shape_contracts.rs"
        - "loom/tests/integration/plan_verify.rs"
        - "loom/tests/fixtures/plans/later-plan-units.md"
        - "loom/tests/fixtures/old-form-plan/**"
        - "loom/tests/units_verify_contracts.rs"
      artifacts:
        - "loom/src/plan/schema/validation/v2_units.rs"
        - "loom/src/plan/schema/validation/v2_units_tests.rs"
        - "loom/src/plan/schema/validation/v2_units_warn.rs"
        - "loom/src/plan/schema/structural_checks/glob_scope.rs"
        - "loom/tests/fixtures/plans/later-plan-units.md"
        - "loom/tests/fixtures/old-form-plan/plans/PLAN-orders.md"
      reachable:
        - symbol: push_unit_problems
          from: verify_text
          description: "verify_text reports unit errors through the schema validation"
        - symbol: lane_fact_warnings
          from: verify_text
          description: "verify_text reports lane fact warnings through the structural preflight"
        - symbol: unit_lane_counts
          from: verify_text
          description: "verify_text counts units by lane for the shape"
      wiring:
        - source: "loom/src/plan/schema/validation/v2_fields.rs"
          pattern: "push_unit_problems(metadata, errors)"
          literal: true
          description: "the version 2 rules end with the unit rules"
        - source: "loom/src/plan/schema/validation.rs"
          pattern: "lane_fact_warnings(stages)"
          literal: true
          description: "the structural preflight reports lane fact warnings"
        - source: "loom/src/plan_check/checks.rs"
          pattern: "validate_structural_preflight_with"
          literal: true
          description: "the soft checks pass the plan's regenerated list to the preflight"
        - source: "loom/src/commands/init/plan_setup.rs"
          pattern: "validate_structural_preflight_with"
          literal: true
          description: "loom init passes the plan's regenerated list to the preflight"
      contracts:
        - id: standard-stage-needs-units
          file: loom/tests/units_verify_contracts.rs
          test: standard_stage_needs_units
          scenario: "verify_text(None, Path::new(\"PLAN.md\"), text) over three version 2 plans (Python flavoured: files src/store/*.py, pytest; TypeScript flavoured: files web/src/**/*.ts, bun test; Rust flavoured: files loom/src/store/**) whose standard stage build has a summary, acceptance and one contract but no units; an integration-verify stage and a knowledge stage with no units draw nothing. Precondition: the stage's other fields are valid, because soft checks and the unit rules run only when schema validation reaches them. Each report has valid false and an error that names stage build and contains 'at least one unit'; the same plan with one haiku unit owning a path under files is valid"
          rejects: "a check that runs only when units is non-empty, or for every stage type, so a bookend stage fails"
        - id: luna-needs-mechanical
          file: loom/tests/units_verify_contracts.rs
          test: luna_needs_mechanical
          scenario: "version 2 plans in the three flavours with implementers [claude, codex] and a codex luna unit with facts mechanical false: report.valid is true and warnings.structural holds one entry containing \"'codex luna'\" and 'mechanical: true'; warnings.total() is above 0 (the structural bucket fails under strict); with mechanical true the structural bucket is empty"
          rejects: "a warning raised for floor lanes in general, or none at all, or an error instead of a warning"
        - id: astra-needs-why
          file: loom/tests/units_verify_contracts.rs
          test: astra_needs_why
          scenario: "version 2 plans in the three flavours with implementers [claude, codex] and a codex astra unit with facts settled false, risk open-design and a blank why: one structural warning containing 'codex astra' and 'why is blank'; with why set to a sentence, no structural warning"
          rejects: "treating codex astra as a floor lane, or warning twice"
        - id: settled-above-floor-warns
          file: loom/tests/units_verify_contracts.rs
          test: settled_above_floor_warns
          scenario: "version 2 plans in the three flavours: an opus unit with a why, facts settled true and risk none draws one structural warning containing 'settled'; the same unit with risk cross-module draws none; a haiku unit with settled true and risk security draws none"
          rejects: "a rule that also warns floor units, or ignores risk"
        - id: regenerated-path-forces-no-edge
          file: loom/tests/units_verify_contracts.rs
          test: regenerated_path_forces_no_edge
          scenario: "version 2 plans of two standard stages without a dependency between them whose files are src/a/** plus web/dist/** and src/b/** plus web/dist/**, with loom.regenerated paths web/dist/** (Python flavour: app/store/** plus app/static/build/**; TypeScript flavour: web/dist/**): no structural warning contains 'overlaps' and report.shape edges stay empty; the same plan without the loom.regenerated key warns about the overlap; two stages whose other entries overlap (web/src/** and web/src/app.ts) still warn although the regenerated entry is skipped. Precondition: the plan is valid, because the shape and the soft checks are absent after a schema error"
          rejects: "a filter by stage instead of by entry, or one that ignores the plan-level regenerated list"
        - id: unit-owning-outside-files-fails
          file: loom/tests/units_verify_contracts.rs
          test: unit_owning_outside_files_fails
          scenario: "version 2 plans in the three flavours with a unit owning a path no files: entry of its stage covers, while another stage's files cover it: valid false and an error containing 'outside the stage's files'; the unit owning a path under a files: glob is valid"
          rejects: "no comparison, a comparison against another stage's files, or a prefix-only comparison"
        - id: path-ownership-follows-the-dependency-path
          file: loom/tests/units_verify_contracts.rs
          test: path_ownership_follows_the_dependency_path
          scenario: "verify_text (no repository root) over three version 2 plans in a Python flavour: a skeleton stage whose unit owns src/store/load.py and a stage depending on it whose unit owns the same path, and a third stage that depends on the second and owns it too (the skeleton reached through a stage in between): the report holds no ownership error; two sibling stages owning src/store and src/storefront: no error, since one prefix does not end at a path-component boundary of the other; two stages that both depend on the skeleton and not on each other, each with a unit owning src/store/load.py: valid false and an error containing 'neither stage depends on the other'; one stage with two units, one owning src/store/** and one owning src/store/load.py, with no after between them: valid false and an error containing 'of the same stage'; the same stage with the second unit listing the first in after: no ownership error. Every unit's owns is inside its stage's files and every other unit rule is met"
          rejects: "a plan-wide rule that fails a path owned by two units anywhere in the plan, which refuses every plan with a skeleton stage; or a rule per stage only, which lets two stages that run side by side write one file; or a rule that refuses two units of one stage ordered through after, which forces a second stage for a handover; or a comparison of entry text for equality, which misses a glob over a file"
        - id: regenerated-in-owns-fails
          file: loom/tests/units_verify_contracts.rs
          test: regenerated_in_owns_fails
          scenario: "a version 2 plan whose stage lists web/dist/app.js in files: and whose unit owns it, with loom.regenerated paths web/dist/** (TypeScript flavour), and the Python flavour app/static/build/app.js: valid false and an error containing 'regenerated path' that names the unit; the same path in files: alone is valid; a stage with working_dir web whose unit owns dist/app.js draws the error too; with no regenerated key none appears"
          rejects: "a check that ignores owns, one that refuses files: and so makes the skip in the overlap check unreachable, or one that compares an entry relative to working_dir as if it started at the repository root"
        - id: no-worker-table-reader
          file: loom/tests/units_verify_contracts.rs
          test: no_worker_table_reader
          scenario: "a version 2 plan whose stage description holds a worker table with a sonnet row and no reason, and whose units are all haiku: valid, no entry of any warnings bucket contains 'above the floor lanes' or 'worker', and shape.workers is floor equal to the unit count and above 0 (Python, TypeScript and Rust flavours)"
          rejects: "a surviving table reader or a count that reads the table"
        - id: v1-plan-units-error
          file: loom/tests/units_verify_contracts.rs
          test: v1_plan_units_error
          scenario: "a version 1 plan using units, waive and loom.regenerated: valid false, errors contain 'units', 'waive' and 'regenerated' each with 'requires' and 'version: 2'; no other unit rule text appears"
          rejects: "unit rules running on a version 1 plan, or one of the three keys passing"
        - id: later-plan-unit-blocks-verify
          file: loom/tests/units_verify_contracts.rs
          test: later_plan_unit_blocks_verify
          scenario: "verify_text(None, Path::new(\"PLAN.md\"), text) over the text of the fixture loom/tests/fixtures/plans/later-plan-units.md, read at run time with std::fs::read_to_string from CARGO_MANIFEST_DIR (never include_str!, which would not compile without the file): a valid report, no error and no structural warning; and the text holds the six unit ids of the blocks (p1-pressure, b-guard-shell, d1-admission-delete, template, orchestration-skill, ceilings), six lines starting a unit with a lane, and nowhere the text after-plan-3, so a trivial plan in the fixture's place fails. The fixture is w3's file, written before the contract can pass, and is absent at the freeze: the contract fails red at freeze because the fixture is absent (the read panics); a base that has the fixture would fail it because units are unknown keys there. The contract session writes no fixture"
          rejects: "a schema that refuses a key the later plans use, or a rule that fails their lanes, facts or checks"
        - id: old-form-plan-names-the-conversion
          file: loom/tests/units_verify_contracts.rs
          test: old_form_plan_names_the_conversion
          scenario: "verify_text(None, Path::new(\"PLAN.md\"), text) over the text of the fixture loom/tests/fixtures/old-form-plan/plans/PLAN-orders.md, read at run time with std::fs::read_to_string from CARGO_MANIFEST_DIR (never include_str!): a version 2 plan in old form for a project that is not Rust, with a Python stage store and a TypeScript stage web that each carry a worker table in the description, and a Go stage export that carries none. The report has valid false and exactly three errors, one naming each of the stages store, web and export, each containing 'at least one unit'; exactly one of them contains '/loom-plan-writer', 'references/converting-worker-tables.md' and 'loom install-assets', and it is the error of stage store, the first of the three in plan order. The fixture text holds 'Files owned' twice and no line that starts a units key, so a plan in unit form in the fixture's place fails. An inline version 2 plan whose one standard stage carries a haiku unit has no error containing '/loom-plan-writer'. The fixture is w3's file, written before the contract can pass, and is absent at the freeze: the contract is red at the freeze because the read panics. The contract session writes no fixture"
          rejects: "the sentence repeated on every stage's error, left out, or printed for a plan that has units; an error that sends the author to a command or a file other than the plan-writer skill's reference"
      before_stage:
        - command: "rg -qF 'fn worker_claims' loom/src/plan/schema/structural_checks/worker_table.rs"
          description: "the worker table parser this stage deletes is where the briefs place it"
      after_stage:
        - command: 'rg -q "worker_claims|check_worker_table_ownership|check_worker_tiers|worker_tier_counts|WorkerRow|worker_rows" loom/src'
          exit_code: 1
          description: "no reader of worker tables remains (decision D3.1 and V3)"
        - command: "test ! -e loom/src/plan/schema/structural_checks/worker_table.rs && test ! -e loom/src/plan/schema/structural_checks/worker_table_tests.rs && test ! -e loom/src/plan/schema/structural_checks/worker_table"
          description: "the worker table parser, its tests and plan 1's Tier-cell directory are gone"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::validation::v2_units"
          timeout_secs: 1200
          stdout_contains: ["a_standard_stage_without_units_is_an_error ... ok", "owns_outside_files_is_an_error ... ok", "two_units_of_one_stage_owning_one_path_is_an_error ... ok", "units_ordered_through_after_may_share_a_path ... ok", "a_brief_must_be_a_relative_path_inside_the_repository ... ok", "sibling_stages_owning_one_path_is_an_error ... ok", "a_skeleton_unit_and_a_later_stage_unit_may_own_one_path ... ok", "after_cycle_and_unknown_after_are_errors ... ok", "unit_ids_must_be_well_formed_and_unique_in_the_plan ... ok", "lane_provider_must_be_in_implementers ... ok", "regenerated_path_in_owns_is_an_error ... ok", "stages_of_two_packages_may_own_the_same_relative_path ... ok", "regenerated_entries_are_checked ... ok", "waive_entries_need_a_path_and_a_reason ... ok", "v1_plan_with_units_waive_regenerated_is_an_error ... ok", "control_characters_are_stripped_from_messages ... ok", "lane_fact_warnings_per_lane ... ok", "the_first_stage_without_units_names_the_conversion ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::structural_checks::"
          timeout_secs: 1200
          stdout_contains: ["unit_counts_use_is_floor ... ok", "regenerated_shared_file_is_not_listed ... ok", "regenerated_overlap_is_silent_but_a_real_overlap_still_warns ... ok", "default_parallel_and_workers_pass_through_unchanged ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::plan::verify::"
          timeout_secs: 1200
          stdout_contains: ["workers_are_absent_when_no_unit_exists ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_shape_contracts"
          timeout_secs: 1200
          stdout_contains: ["unit_counts_count_units_once ... ok", "grouping_warning_is_gone ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration plan_verify::"
          timeout_secs: 1200
          stdout_contains: ["test_tier_above_the_floor_needs_a_reason ... ok", "test_verify_prints_the_plan_shape ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test units_verify_contracts"
          timeout_secs: 1200
          stdout_contains: ["standard_stage_needs_units ... ok", "luna_needs_mechanical ... ok", "astra_needs_why ... ok", "settled_above_floor_warns ... ok", "regenerated_path_forces_no_edge ... ok", "unit_owning_outside_files_fails ... ok", "path_ownership_follows_the_dependency_path ... ok", "regenerated_in_owns_fails ... ok", "no_worker_table_reader ... ok", "v1_plan_units_error ... ok", "later_plan_unit_blocks_verify ... ok", "old_form_plan_names_the_conversion ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200

    - id: plan-claims
      name: "Plan claims: paths, briefs, symbols and consumers checked at HEAD"
      summary: "loom plan verify checks the paths and briefs a plan names and the symbols its units create or change against the tracked files at HEAD, and warns about unowned consumers of a changed symbol. Unresolved claims are errors; consumers fill the Consumers warnings bucket."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["compiled-skeleton"]
      description: |
        Fill the claim checks that stage compiled-skeleton pinned with loud stubs, and wire them into loom plan verify. Decisions P1 to P6 of doc/plans/briefs/compiled-plans/common.md (section "Stage plan-claims"). Read it, then your own brief.
        P1 is the measured rule: of 6,195 backticked spans in the 35 briefs of the program's first plan, 231 are claims, 170 exist, 60 are new files a worker owns, and one is a false failure. Git is read through plumbing only (ls-tree and grep against HEAD); the plan text never builds a pattern.
        The warnings bucket consumers, its consumers and every site that lists the buckets, the two web components included, are built by compiled-skeleton: this stage fills the bucket and owns no bucket site and no file under web/. claim_findings takes the plan text as a parameter. A unit's brief is checked as a plan input is today and never against HEAD.
        Use parallel subagents and skills to maximize performance.

        PUBLIC SURFACE (the contract session writes loom/tests/plan_claims_contracts.rs against loom plan verify run as a binary):
        - loom plan verify exits 1 with an error for a path or brief a plan names that neither exists at HEAD nor is owned by a unit, for a changes symbol with no whole-word hit that no unit of the plan creates, and for a creates symbol that exists outside the unit's owns. Hits in the plan file, in any of its inputs (every file of the brief bundle, a JSON fixture as well as a brief) and under contract, harness or regenerated paths never count.
        - A changed symbol held by a file no unit owns and no waive lists is a Consumers warning; --strict fails it. A qualified symbol matches files holding both segments. A too common unqualified name draws a note and no warning.
        - plan_check::claims::claim_findings(root: Option<&Path>, plan_path: &Path, plan_text: &str, config: &LoomConfig) -> ClaimFindings { errors, consumers, notes }.
        - Messages: "claim checks skipped: no repository root"; "no tracked file holds {sym} as a whole word"; "{sym} already exists in {path}"; "is too common to check; qualify it with its type, module or package"; "does not exist at the base and no unit owns it"; "is not a plan input".

        Workers:

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | w1-git-tree | GitTree over git plumbing at HEAD (about 20 min) | agy neon (why: operator's lane choice) | loom/src/plan/claims/git_tree.rs, loom/src/plan/claims/git_tree_tests.rs | pinned GitTree fields, MAX_GIT_OUTPUT, TreeView | doc/plans/briefs/compiled-plans/plan-claims/w1-git-tree.md |
        | w2-paths | Path claims (P1) and path and brief resolution (P2) (about 30 min) | codex sol (why: operator's lane choice; the measured token rule and its false-failure fixtures need test iteration) | loom/src/plan/claims/paths.rs, loom/src/plan/claims/paths_tests.rs | pinned paths.rs signatures; the rule of P1 | doc/plans/briefs/compiled-plans/plan-claims/w2-paths.md |
        | w3-symbols | Symbol claims (P3), consumers (P5), the two entry points, deletion of the skeleton stubs (about 30 min) | codex sol (why: operator's lane choice; fills the two entry points stage-start-claims calls; test iteration over three fixture languages) | loom/src/plan/claims/symbols.rs, loom/src/plan/claims/consumers.rs, loom/src/plan/claims/mod.rs, loom/src/plan/claims/tests.rs, loom/tests/compiled_skeleton_contracts.rs | calls w2 owned_by and resolve_paths by pinned signature; runs its tests after w2 returns | doc/plans/briefs/compiled-plans/plan-claims/w3-symbols.md |
        | w4-verify-wiring | claim_findings in plan_check and the call in validate() (about 25 min) | agy neon (why: operator's lane choice) | loom/src/plan_check/claims.rs, loom/src/plan_check/claims_tests.rs, loom/src/plan_check/mod.rs, loom/src/plan_check/report.rs | pinned claim_findings signature (with plan_text); the consumers bucket built by compiled-skeleton | doc/plans/briefs/compiled-plans/plan-claims/w4-verify-wiring.md |

        FOUNDATION (main agent, before any spawn): in loom/src/plan/claims/mod.rs add mod git_tree; mod paths; mod symbols; mod consumers; and the test module lines for git_tree_tests and paths_tests; create the four new production files and the two new test files holding a //! line and the pinned signatures with bodies that return Err holding "replaced by stage plan-claims"; move the GitTree impl block into git_tree.rs and give the struct the private files field, a std::sync::OnceLock (GitTree stays Send + Sync: sibling stage stage-start-claims moves it to a thread, and only the merged tree would show a OnceCell failing to compile); add mod claims; to loom/src/plan_check/mod.rs and create plan_check/claims.rs with the pinned claim_findings signature and an empty body.
        WAVES: one wave, w1-git-tree (agy unit), w2-paths (codex unit), w3-symbols (codex unit) and w4-verify-wiring (agy unit) in one message. Native rows are units started with loom subagents start (--provider codex --model gpt-6.2-sol for codex units, --provider agy --model gemini-4-neon for agy units, --effort high), each with its brief's absolute path in this worktree (doc/plans/briefs/compiled-plans/plan-claims/<worker>.md). One background loom subagents watch covers the wave's units. When a wave returns, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's brief or prompt file and every Claude worker's prompt. w3 and w4 run their tests after the main agent reports that the others returned. The contract session froze its file before your session started (rule 14 of common.md).
        INVARIANTS: verify reads git plumbing against HEAD only and never the working tree; no pattern is built from plan text; every printed claim, path and reason has control characters stripped; no claim is made for a too common unqualified name; a missing repository root or HEAD is a note, never an error; production files stay under 400 lines and functions under 50.
        INTEGRITY: delete both_entry_points_fail_loudly_until_plan_claims_fills_them and the_git_tree_view_fails_loudly_too (loom/src/plan/claims/tests.rs) and the contract claim_stubs_fail_loudly (loom/tests/compiled_skeleton_contracts.rs), with the private STUB and stub helpers: they pin the stubs this stage replaces (worker w3-symbols). The FakeTree of tests.rs changes shape and its two surviving tests follow (w3-symbols).
        MEMORY: record mistakes, decisions and surprises with loom memory immediately, subagents too; never Claude Code auto-memory.
      files:
        - "loom/src/plan/claims/git_tree.rs"
        - "loom/src/plan/claims/git_tree_tests.rs"
        - "loom/src/plan/claims/paths.rs"
        - "loom/src/plan/claims/paths_tests.rs"
        - "loom/src/plan/claims/symbols.rs"
        - "loom/src/plan/claims/consumers.rs"
        - "loom/src/plan/claims/mod.rs"
        - "loom/src/plan/claims/tests.rs"
        - "loom/tests/compiled_skeleton_contracts.rs"
        - "loom/src/plan_check/claims.rs"
        - "loom/src/plan_check/claims_tests.rs"
        - "loom/src/plan_check/mod.rs"
        - "loom/src/plan_check/report.rs"
        - "loom/tests/plan_claims_contracts.rs"
      artifacts:
        - "loom/src/plan/claims/git_tree.rs"
        - "loom/src/plan/claims/paths.rs"
        - "loom/src/plan/claims/symbols.rs"
        - "loom/src/plan/claims/consumers.rs"
        - "loom/src/plan_check/claims.rs"
        - "loom/tests/plan_claims_contracts.rs"
      reachable:
        - symbol: claim_findings
          from: validate
          description: "loom plan verify runs the claim checks after the input checks"
        - symbol: resolve_paths
          from: resolve_claims
          description: "path and brief claims are resolved by the claim entry point"
        - symbol: resolve_symbols
          from: resolve_claims
          description: "symbol claims are resolved by the claim entry point"
      wiring:
        - source: "loom/src/plan_check/report.rs"
          pattern: "claims::claim_findings("
          literal: true
          description: "validate() calls the claim checks"
      contracts:
        - id: brief-naming-a-missing-path-fails
          file: loom/tests/plan_claims_contracts.rs
          test: brief_naming_a_missing_path_fails
          scenario: "Preconditions of every scenario: the temporary git repository holds one commit; the plan file inside it is version 2 with one stage that holds units and passes the schema checks (claim checks run only then), the unit rules of the sibling stage units-verify included, so the fixture stays valid after both merge: every owns inside the stage's files, no overlapping owns, every lane's provider in implementers, one contract per standard stage; loom plan verify is run with the repository as working directory, so a repository root is passed; the plan file and its briefs are committed or present in the checkout. Python repository (src/store/load.py) and Go repository (internal/store/load.go): a unit brief names src/store/missing.py, resp. internal/store/missing.go, with an existing parent and no unit owning it; verify exits 1 and the error holds does not exist at the base and no unit owns it; with a unit owning the path it exits 0"
          rejects: "an extractor that ignores briefs, or one that accepts every path with a tracked first component"
        - id: changes-symbol-without-a-hit-fails
          file: loom/tests/plan_claims_contracts.rs
          test: changes_symbol_without_a_hit_fails
          scenario: "Preconditions of every scenario: the temporary git repository holds one commit; the plan file inside it is version 2 with one stage that holds units and passes the schema checks (claim checks run only then), the unit rules of the sibling stage units-verify included, so the fixture stays valid after both merge: every owns inside the stage's files, no overlapping owns, every lane's provider in implementers, one contract per standard stage; loom plan verify is run with the repository as working directory, so a repository root is passed; the plan file and its briefs are committed or present in the checkout. Go repository holding LoadStoreV8 and Python repository holding load_store: a unit changes LoadStoreV9, resp. load_stor; verify exits 1 and the error holds no tracked file holds <symbol> as a whole word; changing the existing names exits 0"
          rejects: "a scan that skips changes, or a substring match"
        - id: creates-symbol-existing-outside-owns-fails
          file: loom/tests/plan_claims_contracts.rs
          test: creates_symbol_existing_outside_owns_fails
          scenario: "Preconditions of every scenario: the temporary git repository holds one commit; the plan file inside it is version 2 with one stage that holds units and passes the schema checks (claim checks run only then), the unit rules of the sibling stage units-verify included, so the fixture stays valid after both merge: every owns inside the stage's files, no overlapping owns, every lane's provider in implementers, one contract per standard stage; loom plan verify is run with the repository as working directory, so a repository root is passed; the plan file and its briefs are committed or present in the checkout. Python repository where an unowned file src/store/load.py defines load_store, and a Rust repository where loom/src/store.rs defines load_all_rows: a unit creates the name and owns another file; verify exits 1 and the error holds already exists in <path> outside the unit's owns; owning the defining file exits 0"
          rejects: "a check that ignores the unit's owns"
        - id: unowned-consumer-warns-and-strict-fails
          file: loom/tests/plan_claims_contracts.rs
          test: unowned_consumer_warns_and_strict_fails
          scenario: "Preconditions of every scenario: the temporary git repository holds one commit; the plan file inside it is version 2 with one stage that holds units and passes the schema checks (claim checks run only then), the unit rules of the sibling stage units-verify included, so the fixture stays valid after both merge: every owns inside the stage's files, no overlapping owns, every lane's provider in implementers, one contract per standard stage; loom plan verify is run with the repository as working directory, so a repository root is passed; the plan file and its briefs are committed or present in the checkout. Python repository and Go repository: a unit changes a symbol held by an unowned file; verify exits 0 and prints the Consumers warning naming the file, and verify --strict exits 1; with a unit owning the file, and with a waive entry listing it, both commands exit 0"
          rejects: "a bucket that is not counted by the strict total, or one raised as an error"
        - id: qualified-symbol-matches-files-holding-both
          file: loom/tests/plan_claims_contracts.rs
          test: qualified_symbol_matches_files_holding_both
          scenario: "Preconditions of every scenario: the temporary git repository holds one commit; the plan file inside it is version 2 with one stage that holds units and passes the schema checks (claim checks run only then), the unit rules of the sibling stage units-verify included, so the fixture stays valid after both merge: every owns inside the stage's files, no overlapping owns, every lane's provider in implementers, one contract per standard stage; loom plan verify is run with the repository as working directory, so a repository root is passed; the plan file and its briefs are committed or present in the checkout. Rust repository with Store::load_all in loom/src/store.rs and loom/src/app.rs and a file loom/src/report.rs holding only load_all; Python equivalent store.load_store: the unit changes the qualified name and owns the two files; report.rs draws no consumer warning; a unit changing Report::load_all fails as having no whole-word hit"
          rejects: "a match on the last segment alone"
        - id: too-common-name-notes-without-warning
          file: loom/tests/plan_claims_contracts.rs
          test: too_common_name_notes_without_warning
          scenario: "Preconditions of every scenario: the temporary git repository holds one commit; the plan file inside it is version 2 with one stage that holds units and passes the schema checks (claim checks run only then), the unit rules of the sibling stage units-verify included, so the fixture stays valid after both merge: every owns inside the stage's files, no overlapping owns, every lane's provider in implementers, one contract per standard stage; loom plan verify is run with the repository as working directory, so a repository root is passed; the plan file and its briefs are committed or present in the checkout. Python and Go repositories: a unit changes the unqualified name load held by an unowned file; verify exits 0 under both modes, prints the note asking for the qualified form, and prints no Consumers warning and no error for it; a second unit that lists the unqualified name run in creates and has no changes entry draws the same note for run, once"
          rejects: "a scan of short names, which floods the plan with consumers, or a note on a creates name that nobody prints"
        - id: checks-read-head-not-the-working-tree
          file: loom/tests/plan_claims_contracts.rs
          test: checks_read_head_not_the_working_tree
          scenario: "Preconditions of every scenario: the temporary git repository holds one commit; the plan file inside it is version 2 with one stage that holds units and passes the schema checks (claim checks run only then), the unit rules of the sibling stage units-verify included, so the fixture stays valid after both merge: every owns inside the stage's files, no overlapping owns, every lane's provider in implementers, one contract per standard stage; loom plan verify is run with the repository as working directory, so a repository root is passed; the plan file and its briefs are committed or present in the checkout. Python and Go repositories: a symbol written into an uncommitted file does not satisfy a changes claim and draws no consumer warning; a committed file whose copy is deleted in the working tree still counts as a holder; the result follows HEAD in both"
          rejects: "a check that reads the working tree"
      before_stage:
        - command: "rg -qF 'replaced by stage plan-claims' loom/src/plan/claims"
          description: "the skeleton stubs this stage replaces are in place"
      after_stage:
        - command: "rg -F 'replaced by stage plan-claims' loom/src/plan/claims"
          exit_code: 1
          description: "no stub text remains in the claims module"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::claims"
          timeout_secs: 1200
          stdout_contains: ["tracked_files_lists_head_only ... ok", "a_word_in_the_working_tree_only_is_not_held ... ok", "a_word_matches_whole_words_in_every_language ... ok", "a_dash_word_and_regex_chars_are_literal ... ok", "an_unsafe_word_is_refused_before_git_runs ... ok", "exists_answers_files_and_directories ... ok", "a_directory_that_is_not_a_repository_is_an_error ... ok", "a_missing_path_named_in_a_brief_fails ... ok", "a_new_file_a_unit_owns_passes ... ok", "a_crate_relative_path_is_no_claim ... ok", "a_path_inside_a_tests_temporary_project_uses_a_placeholder_root ... ok", "placeholders_urls_and_globs_are_no_claims ... ok", "a_suffix_is_cut_before_the_check ... ok", "fenced_blocks_and_bare_prose_are_not_read ... ok", "a_brief_outside_the_inputs_fails ... ok", "only_stage_limits_the_check ... ok", "owned_by_matches_globs_directories_and_literals ... ok", "segments_split_on_every_separator ... ok", "the_too_common_rule_is_length_underscore_and_inner_capital ... ok", "a_changes_symbol_without_a_hit_fails ... ok", "a_creates_symbol_outside_owns_fails ... ok", "a_qualified_symbol_needs_both_segments ... ok", "a_too_common_name_draws_a_note_only ... ok", "an_unowned_consumer_warns_and_owning_or_waiving_clears_it ... ok", "over_fifty_consumers_make_one_line ... ok", "the_plan_and_its_briefs_are_never_consumers ... ok", "the_plan_and_its_briefs_are_no_hits ... ok", "a_symbol_another_unit_creates_may_be_changed ... ok", "generated_and_contract_files_are_no_hits ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_check"
          timeout_secs: 1200
          stdout_contains: ["claims_skip_with_a_note_without_a_root ... ok", "a_plan_without_units_draws_no_claim_note ... ok", "a_repository_without_a_commit_is_a_note ... ok", "a_failed_claim_is_an_error_under_its_stage ... ok", "an_unowned_consumer_is_a_warning_in_its_own_bucket ... ok", "owns_are_read_from_the_working_dir ... ok", "a_committed_plan_does_not_answer_its_own_claims ... ok", "a_data_file_of_the_bundle_answers_no_claim ... ok", "claim_text_is_stripped_of_control_characters ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test compiled_skeleton_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_claims_contracts"
          timeout_secs: 1200
          stdout_contains: ["brief_naming_a_missing_path_fails ... ok", "changes_symbol_without_a_hit_fails ... ok", "creates_symbol_existing_outside_owns_fails ... ok", "unowned_consumer_warns_and_strict_fails ... ok", "qualified_symbol_matches_files_holding_both ... ok", "too_common_name_notes_without_warning ... ok", "checks_read_head_not_the_working_tree ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200

    - id: regenerated-merge
      name: "Regenerated outputs merged by regenerating them"
      summary: "A merge whose only conflicts are regenerated outputs declared by the plan is resolved by running the declared commands over the merged inputs in a temporary confined checkout, outside the merge lock, and landing the stored result without a resolver session. A failure leaves the conflict to the resolver as before."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["compiled-skeleton"]
      description: |
        Build decisions R1 to R5 of doc/plans/briefs/compiled-plans/common.md (section "Stage regenerated-merge") and the decisions D1 to D19 of the design they come from: a merge whose every conflicted path falls under a regenerated glob of the init snapshot is resolved without a session. The daemon, on the spawn tick and outside the merge lock, makes a temporary detached checkout of the merged inputs, runs the plan's provision snapshot there, runs the matching entries' commands confined with the network denied, checks that only declared paths changed without ever reading the checkout's own .git, builds the result tree in the repository's object store and stores it under the work directory keyed by the target tip, the branch tip and the conflict tree. merge_stage then uses a stored tree for that exact key and runs no command. Any failure leaves the conflict as found and the resolver starts as at the stage base. Read common.md, foundation.md and your own brief; the briefs win over any other text.
        Cost, for any project: each regenerating merge pays a cold provision (no cache reuse) and the declared commands, against a resolver session and the full acceptance rerun that follows it. A web bundle (paths of the build output, command the bundler, working_dir the web directory), a generated API client (paths of the generated sources, command the generator reading a spec in the tree) and a lockfile (paths the lockfile, command the package manager's lock refresh) each map to one entry. The network is denied, so a lockfile refresh works only offline from the provisioned cache; otherwise the attempt fails and the resolver runs.
        Limits, for any project (common.md R1, R2): a merge with no textual conflict on a declared path runs no command, so its output can be stale and the plan's last stage checks it; a completion without a daemon and a plan with automatic merge off never regenerate; a command that reads git history fails here and the resolver runs.
        Check slots: the provision and the commands run on the daemon's tick thread, outside a host job, and take no check slot. This is intended (common.md R2): a wait for a slot would stop the tick, and the daemon runs one regeneration at a time with no network, in a checkout and cache of its own. Never wrap them in a job pool or a slot.
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        PUBLIC SURFACE (the contract session writes loom/src/git/merge/regenerated_merge_contract_tests.rs against these; it runs before the foundation, so the names below are not in the tree yet: take every signature from foundation.md sections 2 to 4, and freeze on the build failure, which the installed binary accepts as red, common.md rule 14):
        - crate::git::merge::{regenerate_conflict, Regeneration, RegenerationInputs, RegenerationRunner, EARLIER_ATTEMPT_FAILED, REFUSED_UNCONFINED, resolve_conflicts, merge_stage, MergeLock}. RegenerationInputs { repo, work_dir, scratch_parent, target, branch, entries, provision, confinement }; Regeneration is NotApplicable, Stored { tree } or Failed { reason }; RegenerationRunner has provision(entry, root) and run(command, tree, working_dir), each returning Result of unit or String. resolve_conflicts(repo, work_dir, target, branch) returns Result of TreeMerge and accepts a full ref name or a commit id for either revision: it resolves both to commit ids before merge-tree, because git writes the names it is given into the conflict markers and so into the conflict tree id.
        - Store, pub(super) in git::merge: StoreKey { target, branch, conflict } of full object ids, StoredOutcome::{Resolved { tree }, Failed}, lookup, record. Entry file name target-branch-conflict under work_dir/regenerated-merges, one text line resolved <tree> or failed.
        - Daemon side, pub(super) in merge_handler: ConfinedRunner { scratch, confinement, timeout, work_dir, stage_id }, Precompute::{Skipped, Stored { target_tip }, Failed}, Orchestrator::precompute_regeneration(stage_id, branch, target), target_moved(&Precompute, current_tip).
        - Messages tests assert: EARLIER_ATTEMPT_FAILED, REFUSED_UNCONFINED, a reason holding "outside the declared paths: <path>", a reason holding "working_dir <dir> is absent from the merged tree".
        - Contract fixture: a temporary repository with a.txt, b.txt and gen/out.txt equal to their concatenation; one regenerated entry with paths gen/**, command "cat a.txt b.txt > gen/out.txt", working_dir "."; a plain runner running sh -c in the working directory; a second fixture concatenates api/*.json into client/gen.json. No fixture is Rust. A contract's merge setup lets the work directory differ from the repository and uses full commit ids for keys. The confinement of a confined stage is CommandConfinement::Confined; Inherit is the unconfined one.

        WORKERS: the table below is authoritative, territories are disjoint, workers never spawn subagents, and the frozen contract file is read-only for every worker.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | w1-store-seam | Store (format, lookup, record, sweep), resolve_conflicts, the merge_and_advance switch, store and resolve tests | codex sol (why: operator's lane choice; git object plumbing and a keyed store the tests iterate on) | loom/src/git/merge/regenerated_store.rs, loom/src/git/merge/regenerated_store/tests.rs, loom/src/git/merge/resolve.rs, loom/src/git/merge/resolve/tests.rs, loom/src/git/merge/mod.rs | foundation declarations of the main agent; pinned StoreKey, StoredOutcome, lookup, record, resolve_conflicts; hands w3 the one-line clean_merge_settled change | doc/plans/briefs/compiled-plans/regenerated-merge/w1-store-seam.md |
        | w2-regenerate | regenerate_conflict: detection, private index, its own temporary checkout, provision, commands, declared-paths check with git kept off the checkout's .git, result tree, store | opus (why: the confinement boundary and the declared-paths check span git and the runner, and an error there lets a command write into a merged tree) | loom/src/git/merge/regenerate.rs, loom/src/git/merge/regenerate/checkout.rs, loom/src/git/merge/regenerate/tests.rs, loom/src/git/merge/index_conflict.rs | foundation declarations; pinned RegenerationInputs, Regeneration, RegenerationRunner, REFUSED_UNCONFINED; index_git becomes pub(super) (the only edit in index_conflict.rs) | doc/plans/briefs/compiled-plans/regenerated-merge/w2-regenerate.md |
        | w3-spawn-precompute | Daemon side: ConfinedRunner with a busy line per command, precompute_regeneration under the resolver lock, spawn loop call and one tick deferral, clean_merge_settled switch, the spawn loop landing a regenerated conflict | opus (why: lock order between the resolver lock, the merge lock and the busy tick, and the unconfined refusal) | loom/src/orchestrator/core/merge_handler/regenerate_precompute.rs, loom/src/orchestrator/core/merge_handler/regenerate_precompute/tests.rs, loom/src/orchestrator/core/merge_handler/resolver_spawn.rs, loom/src/orchestrator/core/merge_handler/resolver_blocks.rs (new), loom/src/orchestrator/core/merge_handler.rs | foundation declarations; pinned ConfinedRunner, Precompute, precompute_regeneration, target_moved; BusyOp::Regeneration from compiled-skeleton; w1 hands the clean_merge_settled change; resolver_spawn.rs is at 393 lines and three probes move to resolver_blocks.rs first | doc/plans/briefs/compiled-plans/regenerated-merge/w3-spawn-precompute.md |
        | w4-merge-tests | Merge-level tests over merge_stage with a stored tree and over regenerate_conflict with a plain runner | codex sol (why: operator's lane choice; fixture repos and test iteration against two workers bodies) | loom/src/git/merge/regenerated_merge_tests.rs | foundation declarations; runs after w1 and w2 return | doc/plans/briefs/compiled-plans/regenerated-merge/w4-merge-tests.md |

        FOUNDATION (you, before any spawn; the text is in foundation.md, sections 1 to 5): in loom/src/git/merge/mod.rs add the module lines regenerate, regenerated_store and resolve, the pub use of regenerate_conflict, Regeneration, RegenerationInputs, RegenerationRunner, EARLIER_ATTEMPT_FAILED, REFUSED_UNCONFINED and of resolve_conflicts, and the cfg(test) module line regenerated_merge_tests (the line and the file regenerated_merge_contract_tests are there, frozen by the contract session: never write either); create regenerate.rs, regenerated_store.rs and resolve.rs with the pinned declarations (bodies unimplemented, resolve_conflicts delegating to merge_tree_resolving_index), and regenerated_merge_tests.rs holding one doc line; in loom/src/orchestrator/core/merge_handler.rs add the module line for regenerate_precompute and create that file with the pinned signatures of w3's brief bodied unimplemented. Names from stage compiled-skeleton (RegeneratedPath, regenerated::{is_regenerated, matching, read_snapshot, write_snapshot}, BusyOp::Regeneration) are read at the merged tree first; use the merged names and tell the workers any that differ. Check: cargo check --manifest-path loom/Cargo.toml --lib --profile test.

        WAVES: wave 1 starts w1-store-seam (codex unit), w2-regenerate and w3-spawn-precompute in one message. Wave 2 starts w4-merge-tests as a codex unit after w1 and w2 return. Native rows are units started with loom subagents start (--provider codex --model gpt-6.2-sol for codex units, --provider agy --model gemini-4-neon for agy units, --effort high), each with its brief's absolute path in this worktree (doc/plans/briefs/compiled-plans/regenerated-merge/<worker>.md). Opus rows are spawned BY AGENT TYPE loom-senior-software-engineer, run_in_background, no name, each with "Your brief: <path>. Read it in full before anything else." One background loom subagents watch covers the wave's units and agents (claude:<agent-id>). w3 applies the clean_merge_settled change that w1 reports. When a wave returns, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's brief or prompt file and every Claude worker's prompt. Run loom check regenerated-merge --static once every worker has returned. Critical path: contract session 20, w2 35, w4 25, logic probe 10, review and fixes 20, gate 10: about 120 minutes serially; start w4 as soon as w2's pinned surface compiles (it needs only the foundation) and the path is about 95. The stage says this and does not split: w1, w2 and w3 share one pinned surface.

        INVARIANTS: no command runs while the merge lock is held (the precompute takes only the resolver lock, around busy lines of one command each, and merge_stage runs no command); the commands run from the init snapshot of regenerated and provision entries and never from the live plan file; only declared paths may differ (the states of the changed paths before and after the commands, content and mode included, and the tree diff are both compared); from the first provision entry on no git command of loom's discovers the checkout's own .git, which the commands can write; the result tree takes every declared path that differs from the checkout's commit, also one the provision rewrote; only full commit ids reach merge-tree where a key is computed; no production file under loom/src/git names crate::verify; any failure (provision, command, timeout, write outside the declared paths, a symlink, an absent working_dir, an unconfined environment) leaves the conflict as found and the resolver path of the stage base; a stage whose commands run unconfined is refused before any command; a stored tree is used only for the exact target tip, branch tip and conflict tree, and only when its tree object exists; nothing runs or is written in the operator's checkout; the stage branch never moves; the new objects land in the repository's object store, not the checkout's; every reason built from plan or command text is stripped of control characters and cut to 300 characters; the knowledge-index in-process case is tried first.

        INTEGRITY: no test is deleted or weakened. an_index_only_conflict_is_landed_without_a_resolver and a_conflict_that_became_clean_is_landed_without_a_resolver (loom/src/orchestrator/core/merge_handler/spawn_loop_tests.rs) and every test of loom/src/git/merge/index_conflict/tests.rs, index_conflict_contract_tests.rs, landing_contract_tests.rs and stage_tests.rs pass unchanged. A search of the test files for merge_tree_resolving_index, clean_merge_settled and merge_and_advance finds only the index_conflict tests, which keep their calls. index_git becoming pub(super) changes no test.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, Claude subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      files:
        - "loom/src/git/merge/regenerated_store.rs"
        - "loom/src/git/merge/regenerated_store/tests.rs"
        - "loom/src/git/merge/resolve.rs"
        - "loom/src/git/merge/resolve/tests.rs"
        - "loom/src/git/merge/mod.rs"
        - "loom/src/git/merge/regenerate.rs"
        - "loom/src/git/merge/regenerate/checkout.rs"
        - "loom/src/git/merge/regenerate/tests.rs"
        - "loom/src/git/merge/index_conflict.rs"
        - "loom/src/orchestrator/core/merge_handler/regenerate_precompute.rs"
        - "loom/src/orchestrator/core/merge_handler/regenerate_precompute/tests.rs"
        - "loom/src/orchestrator/core/merge_handler/resolver_spawn.rs"
        - "loom/src/orchestrator/core/merge_handler/resolver_blocks.rs"
        - "loom/src/orchestrator/core/merge_handler.rs"
        - "loom/src/git/merge/regenerated_merge_tests.rs"
        - "loom/src/git/merge/regenerated_merge_contract_tests.rs"
      artifacts:
        - "loom/src/git/merge/regenerated_store.rs"
        - "loom/src/git/merge/regenerated_store/tests.rs"
        - "loom/src/git/merge/resolve.rs"
        - "loom/src/git/merge/regenerate.rs"
        - "loom/src/git/merge/regenerate/checkout.rs"
        - "loom/src/git/merge/regenerate/tests.rs"
        - "loom/src/orchestrator/core/merge_handler/regenerate_precompute.rs"
        - "loom/src/orchestrator/core/merge_handler/regenerate_precompute/tests.rs"
        - "loom/src/git/merge/regenerated_merge_tests.rs"
        - "loom/src/git/merge/regenerated_merge_contract_tests.rs"
      reachable:
        - symbol: precompute_regeneration
          from: spawn_resolver_if_due
          description: "the resolver spawn loop regenerates a conflict made only of regenerated outputs before it starts a session"
        - symbol: resolve_conflicts
          from: merge_and_advance
          description: "the merge under the merge lock uses a stored regenerated tree through the one resolving function"
        - symbol: regenerate_conflict
          from: spawn_resolver_if_due
          description: "the daemon reaches the regeneration through the precompute"
      wiring:
        - source: "loom/src/orchestrator/core/merge_handler/resolver_spawn.rs"
          pattern: "self.precompute_regeneration("
          literal: true
          description: "the spawn loop calls the precompute before clean_merge_settled"
        - source: "loom/src/orchestrator/core/merge_handler/resolver_spawn.rs"
          pattern: "resolve_conflicts("
          literal: true
          description: "clean_merge_settled decides through the stored-tree seam"
        - source: "loom/src/git/merge/mod.rs"
          pattern: "resolve::resolve_conflicts("
          literal: true
          description: "merge_and_advance decides through the stored-tree seam"
        - source: "loom/src/orchestrator/core/merge_handler/regenerate_precompute.rs"
          pattern: "BusyOp::Regeneration"
          literal: true
          description: "the regeneration shows its busy line while the commands run"
      contracts:
        - id: regenerated-conflict-lands-without-resolver
          file: loom/src/git/merge/regenerated_merge_contract_tests.rs
          test: git::merge::regenerated_merge_contract_tests::regenerated_conflict_lands_without_resolver
          scenario: "in a temporary repository on main with a.txt, b.txt and gen/out.txt, the branch edits a.txt and regenerates gen/out.txt and main edits b.txt and regenerates it, so only gen/out.txt conflicts; regenerate_conflict with entries [paths gen/**, command cat a.txt b.txt > gen/out.txt, working_dir .], no provision, confinement Confined, full commit ids as target and branch, a work_dir and scratch_parent outside the repository and a plain runner returns Stored; resolve_conflicts, called with refs/heads/main and refs/heads/loom/<id> as the daemon calls it, then returns Clean with that tree; merge_stage on main with MergeGate::Enforce and the same work_dir returns Success and the target gen/out.txt equals new a.txt plus new b.txt. The same through api/*.json concatenated into client/gen.json. Preconditions: entries not empty, both revisions resolve to commits, the index-conflict pass yields Conflict, every conflicted path matches a glob, the confinement is not Inherit, no stored Failed for the key"
          rejects: "a landing that takes either side of the generated file, a store that resolve_conflicts ignores, or a key computed from ref names, which no later call finds"
        - id: conflict-outside-globs-goes-to-resolver
          file: loom/src/git/merge/regenerated_merge_contract_tests.rs
          test: git::merge::regenerated_merge_contract_tests::conflict_outside_globs_goes_to_resolver
          scenario: "both sides also edit c.txt incompatibly, so the conflicted paths are c.txt and gen/out.txt; regenerate_conflict returns NotApplicable, the runner is never called, the store directory holds nothing, and resolve_conflicts still returns Conflict listing both paths"
          rejects: "regenerating a partial conflict and landing a tree that holds an unresolved c.txt"
        - id: write-outside-declared-paths-fails
          file: loom/src/git/merge/regenerated_merge_contract_tests.rs
          test: git::merge::regenerated_merge_contract_tests::write_outside_declared_paths_fails
          scenario: "the command also appends to a.txt and, in a second case, removes b.txt; in a third case a provision entry whose runner appends a line to a.txt runs first and the command then appends another; regenerate_conflict returns Failed whose reason holds \"outside the declared paths: a.txt\" (b.txt in the second case), the store holds Failed for the key, and resolve_conflicts returns Conflict. Preconditions as in the first contract, with a plain runner whose commands run"
          rejects: "a regeneration that stores whatever the command left in the checkout, or a check that compares path names and misses a second write to a file the provision had changed"
        - id: failing-or-timed-out-command-leaves-conflict
          file: loom/src/git/merge/regenerated_merge_contract_tests.rs
          test: git::merge::regenerated_merge_contract_tests::failing_or_timed_out_command_leaves_conflict
          scenario: "a runner whose run returns Err (a non-zero exit, then a timeout text) and a second runner whose provision returns Err; each regenerate_conflict returns Failed, a second call with a runner that counts calls returns Failed with EARLIER_ATTEMPT_FAILED and the count stays zero, and resolve_conflicts returns Conflict; with confinement Inherit the result is Failed with REFUSED_UNCONFINED and no call is made"
          rejects: "storing the input tree after a failed command, retrying a recorded failure, or running a command unconfined"
        - id: moved-target-invalidates-stored-tree
          file: loom/src/git/merge/regenerated_merge_contract_tests.rs
          test: git::merge::regenerated_merge_contract_tests::moved_target_invalidates_stored_tree
          scenario: "after a Stored result a new commit on main changes the target tip; resolve_conflicts returns Conflict for the new tip and merge_stage returns Conflict naming gen/out.txt; a stored tree whose object id names no tree object is also ignored"
          rejects: "a store key built from the branch alone, or landing a tree id that is not in the repository"
        - id: no-command-runs-under-merge-lock
          file: loom/src/git/merge/regenerated_merge_contract_tests.rs
          test: git::merge::regenerated_merge_contract_tests::no_command_runs_under_merge_lock
          scenario: "a runner whose run calls MergeLock::try_acquire_in(work_dir) and records that it got the lock, then writes the output; regenerate_conflict returns Stored and the recorded value is true; with a stored tree, merge_stage run with a runner that panics on any call lands the merge"
          rejects: "regenerating inside merge_stage or while the merge lock is held"
      before_stage:
        - command: "rg -qF 'merge_tree_resolving_index(' loom/src/orchestrator/core/merge_handler/resolver_spawn.rs"
          description: "clean_merge_settled still decides through merge_tree_resolving_index, the call this stage switches"
        - command: "rg -qF 'fn spawn_resolver_if_due' loom/src/orchestrator/core/merge_handler/resolver_spawn.rs"
          description: "the spawn loop this stage extends is where the briefs place it"
      after_stage:
        - command: "rg -qF 'resolve_conflicts(' loom/src/orchestrator/core/merge_handler/resolver_spawn.rs"
          description: "the spawn loop's settle check uses the stored-tree seam"
        - command: "rg -qF 'precompute_regeneration(' loom/src/orchestrator/core/merge_handler/resolver_spawn.rs"
          description: "the spawn loop runs the precompute"
        - command: "rg -F 'replaced by w' loom/src/git/merge loom/src/orchestrator/core/merge_handler"
          exit_code: 1
          description: "no body of the foundation is left unfilled"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib git::merge::regenerated_store"
          timeout_secs: 1200
          stdout_contains: ["a_recorded_tree_is_found_for_its_exact_key ... ok", "another_target_tip_misses ... ok", "a_failed_outcome_round_trips ... ok", "garbage_in_an_entry_reads_as_a_miss ... ok", "a_key_part_that_is_not_hex_is_refused ... ok", "record_sweeps_entries_older_than_seven_days ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib git::merge::resolve"
          timeout_secs: 1200
          stdout_contains: ["a_stored_tree_resolves_the_exact_conflict ... ok", "a_ref_name_finds_the_entry_stored_for_its_commit_id ... ok", "a_stored_failure_leaves_the_conflict ... ok", "a_stored_tree_missing_from_the_repository_is_ignored ... ok", "a_moved_target_misses ... ok", "a_clean_merge_is_returned_without_a_lookup ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib git::merge::regenerate::tests"
          timeout_secs: 1200
          stdout_contains: ["a_conflict_confined_to_regenerated_paths_is_stored ... ok", "a_path_outside_the_globs_is_not_applicable ... ok", "a_write_outside_the_declared_paths_fails ... ok", "a_deleted_tracked_file_outside_the_globs_fails ... ok", "a_failing_command_fails_and_is_recorded ... ok", "an_earlier_failure_is_not_retried ... ok", "inherit_confinement_is_refused ... ok", "a_missing_working_dir_fails ... ok", "two_matching_entries_both_run_in_snapshot_order ... ok", "a_glob_matching_nothing_never_runs ... ok", "a_clean_merge_is_not_applicable ... ok", "a_symlink_in_the_output_fails ... ok", "stale_checkouts_are_swept ... ok", "an_output_the_provision_already_rewrote_is_stored ... ok", "a_git_filter_planted_in_the_checkout_never_runs ... ok", "a_linked_directory_in_the_output_fails ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::merge_handler::regenerate_precompute"
          timeout_secs: 1200
          stdout_contains: ["the_precompute_holds_no_merge_lock ... ok", "a_moved_target_defers_the_resolver_one_tick ... ok", "a_timed_out_command_leaves_the_conflict ... ok", "an_unconfined_stage_is_refused_without_running ... ok", "the_spawn_loop_lands_a_regenerated_conflict_without_a_resolver ... ok", "a_plan_without_regenerated_paths_is_skipped_untouched ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib git::merge::regenerated_merge_tests"
          timeout_secs: 1200
          stdout_contains: ["merge_stage_lands_a_stored_regenerated_tree ... ok", "merge_stage_with_a_moved_target_reports_the_conflict ... ok", "a_stored_failure_leaves_the_conflict ... ok", "a_stored_tree_missing_from_the_object_store_leaves_the_conflict ... ok", "regenerate_then_merge_lands_the_command_output ... ok", "regenerate_then_merge_over_json_inputs ... ok", "a_regenerated_merge_runs_no_command_inside_merge_stage ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib git::merge::regenerated_merge_contract_tests"
          timeout_secs: 1200
          stdout_contains: ["regenerated_conflict_lands_without_resolver ... ok", "conflict_outside_globs_goes_to_resolver ... ok", "write_outside_declared_paths_fails ... ok", "failing_or_timed_out_command_leaves_conflict ... ok", "moved_target_invalidates_stored_tree ... ok", "no_command_runs_under_merge_lock ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::merge_handler::resolver_spawn::tests"
          timeout_secs: 1200
          stdout_contains: ["an_index_only_conflict_is_landed_without_a_resolver ... ok", "a_conflict_that_became_clean_is_landed_without_a_resolver ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib git::merge::index_conflict"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib git::merge::landing_contract_tests"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200

    - id: single-stage
      name: "A plan with one implementation stage needs no integration-verify stage"
      summary: "A plan with exactly one standard stage and no integration-verify stage verifies clean when that stage runs the whole test suite and names review dimensions. Its whole-suite command draws no warning, its completion confirms once, and its signal carries the review dimensions."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["compiled-skeleton"]
      description: |
        Build decisions S1 to S5 of doc/plans/briefs/compiled-plans/common.md and the sole-stage rules of the two briefs: a plan with exactly one standard stage and no integration-verify stage verifies clean when that stage lists a whole-suite acceptance command and carries code_review.dimensions; its whole-suite command draws no whole-suite warning, while the warning reads the unit checks of every standard stage, that one included; its completion is a confirming run; its signal renders the review dimensions. Read the common file, then your own brief.
        Use parallel subagents and skills to maximize performance.

        PUBLIC SURFACE (the contract session writes the two contract files, loom/src/plan/schema/tests/single_stage_contract_tests.rs and loom/src/fs/stage_store/sole_standard_contract_tests.rs, and adds the #[cfg(test)] mod line of each to loom/src/plan/schema/tests/mod.rs and loom/src/fs/stage_store/mod.rs; the second reaches crate::host_verify::results, which is pub(crate)):
        - crate::plan::schema::is_sole_standard_stage(own: StageType, all: impl IntoIterator<Item = StageType>) -> bool: true when own is Standard and all holds exactly one Standard and no IntegrationVerify stage. Built by stage compiled-skeleton in detect.rs and re-exported from loom/src/plan/schema/mod.rs.
        - The lint entry crate::plan::schema::validation::v2_lints::run(&LintContext, &mut Vec<String>) -> Vec<LintFinding>; a finding has stage_id: Option<String>, message and error_in_v2. For a sole standard stage it gives up to two findings, both error_in_v2 and both containing "is the only standard stage and no integration-verify stage follows it": no acceptance command that runs a whole test suite (message also contains "whole test suite"), and no code_review.dimensions (message also contains "code_review.dimensions"). Two standard stages without an integration-verify stage keep the finding "is not an ancestor of any integration-verify stage" for each.
        - validate_structural_preflight(&[StageDefinition], None) -> Vec<String>: no warning containing "runs the whole test suite" for the sole standard stage when it carries code_review.dimensions; for every standard stage, the sole one included, a unit check that is a whole-suite command warns with the text "Unit '<unit>' check #<n> runs the whole test suite". A whole-suite acceptance criterion of the sole stage without exclusive: true warns with a text that holds "mark it exclusive: true". The redundant working_dir and ungrantable-resource warnings name a unit check as "Unit '<unit>' check #<n>".
        - crate::fs::stage_store::is_sole_standard(work_dir: &Path, stage: &Stage) -> bool: reads the stage records of the work directory with the same predicate; an unreadable store gives false.
        - plan 1's classify(results, stage_type, kind, tree, forced) keeps its signature; host_verify/child_results.rs open passes effective_confirming_type(work_dir, stage), which is StageType::IntegrationVerify for the sole standard stage and the stage's own type otherwise. A Complete job of that stage classifies as Confirming unless the last full run passed on the same tree.
        - loom test refuses a whole-suite command in a standard stage; for the sole standard stage the refusal says that the full suite runs at this stage's gate, not in integration-verify, which such a plan has not.
        - Plan fixtures carry the whole-suite command in three ecosystems: cargo test, pytest and go test ./... with working_dir ".".

        WORKERS: the table below is authoritative, territories are disjoint, workers never spawn subagents, and the frozen contract files are read-only for every worker.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | w1-lints | S1 and S2: bookends lint with the sole-stage rule, whole-suite warning skip and unit-check warning, the shared predicate, tests (about 30 min) | agy neon (why: operator's lane choice; test iteration over lint fixtures in three ecosystems) | loom/src/plan/schema/detect.rs, loom/src/plan/schema/validation/v2_lints/bookends.rs, loom/src/plan/schema/validation/v2_lints/contracts.rs, loom/src/plan/schema/validation_suite.rs, loom/src/plan/schema/validation/preflight_stage.rs, loom/src/plan/schema/tests/v2_lint_bookend_tests.rs, loom/src/plan/schema/tests/validation_suite_tests.rs, loom/src/plan/schema/tests/v2_contract_lint_tests.rs | pinned predicate and signatures; push_stage_warnings_in_plan exists from compiled-skeleton; validation.rs is read-only | doc/plans/briefs/compiled-plans/single-stage/w1-lints.md |
        | w2-runtime | S3 and S4: runtime sole-stage fact, the confirming-type fold at the one classify call, the signal guard, tests (about 25 min) | codex sol (why: operator's lane choice; reads plan 1 host_verify code at the stage base) | loom/src/fs/stage_store/sole_standard.rs, loom/src/fs/stage_store/mod.rs, loom/src/host_verify/child_results.rs, loom/src/host_verify/child_rerun.rs, loom/src/orchestrator/signals/generate.rs, loom/src/orchestrator/signals/v2_section_tests.rs, loom/src/host_verify/sole_stage_tests.rs, loom/src/host_verify/test_jobs/refusals.rs | pinned is_sole_standard and effective_confirming_type; the predicate from detect.rs; classify keeps its signature; child_results.rs is at 394 lines and two functions move to child_rerun.rs first | doc/plans/briefs/compiled-plans/single-stage/w2-runtime.md |

        FOUNDATION (you, before any spawn; a few lines so both workers compile side by side): is_sole_standard_stage exists in loom/src/plan/schema/detect.rs, built and re-exported by stage compiled-skeleton; make runs_full_suite in loom/src/plan/schema/validation/v2_lints/contracts.rs pub(super); declare "mod sole_standard;" and "pub use sole_standard::is_sole_standard;" in loom/src/fs/stage_store/mod.rs with an empty loom/src/fs/stage_store/sole_standard.rs; declare "#[cfg(test)] #[path = \"sole_stage_tests.rs\"] mod sole_stage_tests;" at the end of loom/src/host_verify/child_results.rs with an empty loom/src/host_verify/sole_stage_tests.rs. No edit to loom/src/plan/schema/validation.rs: stage compiled-skeleton already calls preflight_stage::push_stage_warnings_in_plan(stage, stages, &docs, &mut warnings), and w1-lints fills its body. Run cargo check --manifest-path loom/Cargo.toml --lib --profile test.

        WAVES: start both units together in ONE message, w1-lints as an agy unit and w2-runtime as a codex unit. Native rows are units started with loom subagents start (--provider codex --model gpt-6.2-sol for codex units, --provider agy --model gemini-4-neon for agy units, --effort high), each with its brief's absolute path in this worktree (doc/plans/briefs/compiled-plans/single-stage/<worker>.md). One background loom subagents watch covers the wave's units. w2-runtime calls only the foundation's predicate, so it does not wait for w1-lints. Each worker compiles with cargo check only and runs its own scoped tests. When a wave returns, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's brief or prompt file and every Claude worker's prompt. Once both return, run loom check single-stage --static.

        INVARIANTS: exactly one Standard stage and no IntegrationVerify stage is the only shape that is exempt, and any integration-verify stage restores today's behaviour; the one predicate is_sole_standard_stage decides the lint, the warning skip, the classify fold and the signal guard; the warning skip needs code_review.dimensions, so a one-stage fixture without them keeps its warning; classify keeps its pinned signature and gains no parameter; a failed record load makes the stage a plain standard stage and never an error; knowledge-distill stays required (check_distill is unchanged); the finding and warning texts name cargo, pytest and go test together and no other toolchain outside tests. Paste this line into every reviewer prompt.

        INTEGRITY: no existing test is deleted and none changes in the integration-verify path. Plan 1's contract integration-verify-confirms-once-on-its-last-tree and its unit test an_integration_verify_completion_confirms_unless_the_tree_passed_whole stay as they are: the fold is made at the one call in host_verify/child_results.rs open, where the sole standard stage passes the integration-verify type, and classify and its callers keep their signature (no existing test changes there). Tests that change: the_plan_aware_entry_matches_the_old_one_for_two_stages in the inline tests of loom/src/plan/schema/validation/preflight_stage.rs is rewritten by w1-lints to an explicit expected list only when push_stage_warnings is removed; v2_contract_lint_tests.rs changes only where a hit builds a one-standard-stage plan and expects the ancestor finding. test_preflight_warns_on_full_suite_run_for_standard_stage, a_long_full_suite_command_is_cut_with_an_ellipsis_in_the_warning, go_benchmarks_warn_on_standard_stages and iv_lint_flags_a_standard_stage_no_verify_stage_follows stay unchanged and must stay green. loom/tests/doctrine_guard_contracts.rs is not in any worker row: a hit there that builds a one-standard-stage plan goes to the main agent. Paste this paragraph into every reviewer prompt.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, Claude subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.

        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.
      files:
        - "loom/src/plan/schema/detect.rs"
        - "loom/src/plan/schema/validation/v2_lints/bookends.rs"
        - "loom/src/plan/schema/validation/v2_lints/contracts.rs"
        - "loom/src/plan/schema/validation_suite.rs"
        - "loom/src/plan/schema/validation/preflight_stage.rs"
        - "loom/src/plan/schema/tests/v2_lint_bookend_tests.rs"
        - "loom/src/plan/schema/tests/validation_suite_tests.rs"
        - "loom/src/plan/schema/tests/v2_contract_lint_tests.rs"
        - "loom/src/fs/stage_store/sole_standard.rs"
        - "loom/src/fs/stage_store/mod.rs"
        - "loom/src/host_verify/child_results.rs"
        - "loom/src/host_verify/child_rerun.rs"
        - "loom/src/orchestrator/signals/generate.rs"
        - "loom/src/orchestrator/signals/v2_section_tests.rs"
        - "loom/src/host_verify/sole_stage_tests.rs"
        - "loom/src/host_verify/test_jobs/refusals.rs"
        - "loom/src/plan/schema/tests/single_stage_contract_tests.rs"
        - "loom/src/plan/schema/tests/mod.rs"
        - "loom/src/fs/stage_store/sole_standard_contract_tests.rs"
      artifacts:
        - "loom/src/fs/stage_store/sole_standard.rs"
        - "loom/src/host_verify/sole_stage_tests.rs"
      reachable:
        - symbol: is_sole_standard_stage
          from: validate_structural_preflight
          description: "the structural preflight decides the whole-suite warning skip with the shared predicate"
        - symbol: is_sole_standard
          from: append_stage_feedback
          description: "the stage signal renders the review dimensions for the sole standard stage"
        - symbol: effective_confirming_type
          from: open
          description: "the gate job of the sole standard stage classifies its completion as confirming"
      wiring:
        - source: "loom/src/plan/schema/validation/v2_lints/bookends.rs"
          pattern: "is_sole_standard_stage("
          literal: true
          description: "the verify lint exempts the sole standard stage through the shared predicate"
        - source: "loom/src/plan/schema/validation/preflight_stage.rs"
          pattern: "is_sole_standard_stage("
          literal: true
          description: "the preflight computes the sole-stage flag with the shared predicate"
        - source: "loom/src/host_verify/child_results.rs"
          pattern: "is_sole_standard(work_dir, stage)"
          literal: true
          description: "the gate job folds the sole standard stage into the confirming type"
        - source: "loom/src/orchestrator/signals/generate.rs"
          pattern: "is_sole_standard(work_dir, stage)"
          literal: true
          description: "the stage signal renders the review dimensions for the sole standard stage"
      contracts:
        - id: one-standard-stage-plan-verifies-clean
          file: loom/src/plan/schema/tests/single_stage_contract_tests.rs
          test: plan::schema::tests::single_stage_contract_tests::one_standard_stage_plan_verifies_clean
          scenario: 'a v2 plan of knowledge-bootstrap (stage_type knowledge), stage feature (standard, depends on the bootstrap, working_dir ''.'', code_review dimensions [correctness], acceptance one whole-suite command in the map form with exclusive: true) and knowledge-distill (depends on feature); the loop runs the acceptance over cargo test, pytest and go test ./... . Preconditions: the lint returns at once for a plan without stages; check_distill needs exactly one distill stage that every other stage reaches; the bookend lint reads stage types from stage_type. Asserts: v2_lints::run gives no finding for any stage, and validate_structural_preflight over the stages has no warning containing ''runs the whole test suite'' or ''mark it exclusive: true'' for each of the three commands; the same command in the string form draws the second.'
          rejects: 'a lint that still demands an integration-verify stage, a warning that is not skipped for the sole stage, or a suite that may run beside the stage''s other criteria without a word'
        - id: one-standard-stage-without-suite-or-dimensions-fails
          file: loom/src/plan/schema/tests/single_stage_contract_tests.rs
          test: plan::schema::tests::single_stage_contract_tests::one_standard_stage_without_suite_or_dimensions_fails
          scenario: 'the plan of the first contract with the acceptance cargo test --lib x::, pytest tests/test_x.py and go test ./pkg/x in turn gives exactly one finding, stage_id Some(''feature''), error_in_v2, message containing ''no integration-verify stage follows'' and ''whole test suite''; the same plan with a suite command and no code_review, and with an empty dimensions list, gives exactly one finding containing ''code_review.dimensions''; validate_structural_preflight over a sole stage with a suite command and no code_review still has the ''runs the whole test suite'' warning'
          rejects: 'a lint that accepts any one-stage plan, or a warning skip that ignores the dimensions'
        - id: two-standard-stages-without-integration-verify-fail
          file: loom/src/plan/schema/tests/single_stage_contract_tests.rs
          test: plan::schema::tests::single_stage_contract_tests::two_standard_stages_without_integration_verify_fail
          scenario: 'stages a and b (b depends on a), both standard with a suite command and dimensions, between the bootstrap and the distill stage: v2_lints::run gives one finding per stage, each containing ''not an ancestor of any integration-verify stage'', and none containing ''is the only standard stage''; adding an integration-verify stage that depends on both leaves no finding'
          rejects: 'a lint that exempts standard stages whenever no integration-verify stage exists'
        - id: unit-check-suite-command-warns-in-every-standard-stage
          file: loom/src/plan/schema/tests/single_stage_contract_tests.rs
          test: plan::schema::tests::single_stage_contract_tests::unit_check_suite_command_warns_in_every_standard_stage
          scenario: 'validate_structural_preflight over two standard stages a and b where a has a unit u1 whose check is pytest (then cargo test, then go test ./...): a warning contains the stage id a and "Unit ''u1'' check #1 runs the whole test suite"; the same unit in a sole standard stage with dimensions, whose own acceptance holds the suite, draws the same warning; the same unit in an integration-verify stage draws none'
          rejects: 'a warning that ignores unit checks, or a skip that approves a unit check loom test refuses'
        - id: sole-stage-completion-confirms-once
          file: loom/src/fs/stage_store/sole_standard_contract_tests.rs
          test: fs::stage_store::sole_standard_contract_tests::sole_stage_completion_confirms_once
          scenario: 'a temp work dir holding stage records of a knowledge stage, one standard stage feature and a distill stage: crate::fs::stage_store::is_sole_standard is true for feature and false once a second standard record or an integration-verify record is added or the directory is empty; classify called with the type the fold gives (integration-verify for the sole stage, standard otherwise), JobKind Complete: a tree with no passed full run gives RunClass::Confirming, the same tree after a passed full run does not, and the standard type never gives Confirming. Preconditions: classify reads the stage type only as its argument and treats a passed full run on the same tree as already confirmed; the store loader gives false on an error'
          rejects: 'a completion that always confirms, one that never confirms, or a runtime fact that needs an integration-verify record'
      before_stage:
        - command: "rg -qF is_sole_standard_stage loom/src/plan/schema/detect.rs"
          description: "stage compiled-skeleton is merged: the shared predicate exists"
      after_stage:
        - command: "rg -qF 'fn is_sole_standard' loom/src/fs/stage_store/sole_standard.rs"
          description: "the runtime fact this stage writes exists"
        - command: "rg -qF is_sole_standard loom/src/orchestrator/signals/generate.rs"
          description: "the signal guard reads the runtime fact"
        - command: "rg -qF 'job.stage.stage_type == StageType::IntegrationVerify' loom/src/host_verify/child_results.rs"
          exit_code: 1
          description: "both reads of the stage type in plan_job, the classify argument and the confirming test below it, use the folded type"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests::v2_lint_tests::bookend_lints"
          timeout_secs: 1200
          stdout_contains: ["a_sole_standard_stage_with_a_suite_and_dimensions_passes_verify ... ok", "a_sole_standard_stage_without_a_suite_command_is_flagged ... ok", "a_sole_standard_stage_without_dimensions_is_flagged ... ok", "two_standard_stages_without_integration_verify_still_fail ... ok", "iv_lint_flags_a_standard_stage_no_verify_stage_follows ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests::validation_suite_tests"
          timeout_secs: 1200
          stdout_contains: ["the_sole_stage_with_dimensions_draws_no_whole_suite_warning ... ok", "a_sole_stage_without_dimensions_keeps_the_warning ... ok", "a_unit_check_that_is_a_whole_suite_command_warns_in_a_standard_stage ... ok", "a_unit_check_in_the_sole_stage_warns_too ... ok", "the_sole_stage_suite_must_be_exclusive ... ok", "a_unit_check_draws_the_command_lints ... ok", "a_unit_check_in_integration_verify_draws_no_unit_warning ... ok", "test_preflight_warns_on_full_suite_run_for_standard_stage ... ok", "go_benchmarks_warn_on_standard_stages ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests::v2_contract_lint_tests"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::validation::preflight_stage"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::child_results::sole_stage_tests"
          timeout_secs: 1200
          stdout_contains: ["a_lone_standard_record_is_the_sole_stage ... ok", "a_second_standard_record_ends_it ... ok", "an_integration_verify_record_ends_it ... ok", "an_empty_store_is_not_the_sole_stage ... ok", "the_sole_stage_completion_classifies_as_confirming_and_a_passed_tree_does_not ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib an_integration_verify_completion_confirms_unless_the_tree_passed_whole"
          timeout_secs: 1200
          stdout_contains: ["an_integration_verify_completion_confirms_unless_the_tree_passed_whole ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::v2_section::tests"
          timeout_secs: 1200
          stdout_contains: ["the_sole_standard_stage_renders_review_dimensions ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::test_jobs"
          timeout_secs: 1200
          stdout_contains: ["a_sole_stage_refusal_names_the_gate ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests::single_stage_contract_tests"
          timeout_secs: 1200
          stdout_contains: ["one_standard_stage_plan_verifies_clean ... ok", "two_standard_stages_without_integration_verify_fail ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::stage_store::sole_standard_contract_tests"
          timeout_secs: 1200
          stdout_contains: ["sole_stage_completion_confirms_once ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200

    - id: stage-start-claims
      name: "Stage start claims: each unit checked against the tree its stage starts from"
      summary: "At stage start the daemon checks every unit's claims against the stage worktree, records the result, holds units whose claims no longer resolve, and lists them in the stage signal. loom stage units show prints the record and loom stage units amend releases a held unit."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["compiled-skeleton"]
      description: |
        Start every stage attempt by checking each unit's claims against the stage worktree and recording the result: held units are refused to native workers and to Claude spawns that name their brief, listed in the stage signal, and released through loom stage units amend. Decisions C1 to C5 of doc/plans/briefs/compiled-plans/common.md (section "Stage stage-start-claims"; UnitClaim carries brief; the read verb is loom stage units show <stage-id>). Read it, then your own brief.
        Cost removed and added: claims written at plan time drift by the time a later stage starts, because earlier stages change the tree it starts from; the check costs a few seconds of code per stage start and no model step. The claim checks (resolve_claims, unowned_consumers, GitTree) are filled by stage plan-claims, which merges beside this stage: every test here injects a fake tree and a CheckFns, and the contract file compiles against stage compiled-skeleton's pinned names only. The plan's integration-verify proves the two stages together.
        No surface removal: this stage adds the verb, the record, one gate call, one admission call, one hook arm and one signal section.
        Use parallel subagents and skills to maximize performance.

        PUBLIC SURFACE (the contract session writes loom/src/unit_claims/contract_tests.rs and declares it as a test module of loom/src/unit_claims/mod.rs, so it reaches pub(crate) items; it names only what stage compiled-skeleton and this description pin, and freezes on a build failure because the foundation comes after it):
        - unit_claims::{UnitClaims, UnitClaim, ClaimState, AmendedClaims, load, save, forget, state_path}; ClaimState { Resolved, Held, Unchecked } serialised kebab-case; UnitClaim { state, failures: Vec<String>, amended: Option<AmendedClaims>, brief: String }; UnitClaims { stage_id, units: BTreeMap<String, UnitClaim>, notes: Vec<String> } with is_held(unit_id) false for an unknown unit; effective_units(work_dir, stage) -> Result<Vec<UnitSpec>>, the stage's units with the amended claims of its record applied, the one place that applies them; completion_note(work_dir, stage_id) -> Option<String>, the line loom stage complete prints after the stage completed (declared with the body None and called from complete_relay.rs and complete.rs by stage compiled-skeleton, filled here). The record is <work_dir>/unit-claims/<stage_id>/state.json.
        - crate::orchestrator::core::unit_claims_check::{run_once(work_dir: &Path, stage: &Stage, worktree: &Path), run_with(work_dir, stage, worktree, tree: Arc<dyn TreeView + Send + Sync>, check: CheckFns, timeout: Duration), PlanContext { stages: Vec<Stage>, regenerated: Vec<String> } (Default), read_plan_context(work_dir) -> Result<PlanContext>, read_claim_texts(work_dir, worktree, units) -> Result<Vec<ClaimText>>, check_units(tree: &dyn TreeView, plan: &PlanContext, stage: &Stage, units: &[UnitSpec], texts: &[ClaimText], check: CheckFns) -> UnitClaims, CheckFns { resolve, consumers }}; pub(crate), CheckFns takes plain fn items. check_units neither reads nor writes the disk; run_with loads the record, runs the check on a thread and saves the result; run_once binds the real tree and functions to run_with. Ownership and waive come from every stage record of the plan with each stage's amended claims applied, and the texts are the plan file and all its inputs, an input that is no Markdown file with an empty text.
        - crate::orchestrator::core::inbox_drain::unit_amend::{apply_amend(work_dir, stage, AmendRequest<'_>) -> Result<String, String>, apply_amend_with(work_dir: &Path, stage: &Stage, request: AmendRequest<'_>, tree: &dyn TreeView, worktree: &Path, check: CheckFns) -> Result<String, String>, AmendRequest<'a> { unit_id: &'a str, owns, creates, changes: &'a [String] }}, pub(crate); apply_amend binds the real tree to apply_amend_with, the seam the contracts use. The Ok text is the settle note: "unit <id> released" or "unit <id> still held: <failures>", followed by "; now held: <id>: <failure>" or "; also released: <id>" for each other unit the moved ownership changed. WorkerControlPayload::AmendUnit { stage_id, unit_id, owns, creates, changes }.
        - native_worker::admission::refuse_held_unit(work_dir, stage, unit_id, brief_path, after) -> Result<(), String>; refusal text "unit <id> is held: <first failure>; run loom stage units amend <stage> <id> --owns ... and start it again".
        - crate::orchestrator::signals::units_section::append_units_section(content: &mut String, stage, work_dir), pub(crate) in a pub(crate) module: texts "is held:", "loom stage units amend", "and N more units".
        - loom stage units show <stage-id> prints the record; loom stage units amend <stage-id> <unit-id> [--owns P]... [--creates S]... [--changes S]... relays kind subagents:control, never rewrites the plan file.

        Workers:

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | w1-store | The record: load and save with no-follow writes, the effective units (amended claims applied), the line a completion prints for held units, the read command loom stage units show (about 30 min) | agy neon (why: operator's lane choice) | loom/src/unit_claims/store.rs, loom/src/unit_claims/tests.rs, loom/src/commands/stage/units.rs, loom/src/commands/stage/complete_held_tests.rs | pinned UnitClaims types and load, save, state_path, forget of the foundation; caller holds the admission lock | doc/plans/briefs/compiled-plans/stage-start-claims/w1-store.md |
        | w2-check | The check at stage start: claim texts, the call into the injected claim functions, hold rules, unchecked on error, the one call in the gate (about 30 min) | codex sol (why: operator's lane choice; cross-module invariant: the check never changes the gate result or blocks the stage start) | loom/src/orchestrator/core/unit_claims_check.rs, loom/src/orchestrator/core/unit_claims_check_tests.rs, loom/src/orchestrator/core/provision_gate.rs | pinned run_once, check_units, CheckFns; tests inject a fake tree and CheckFns | doc/plans/briefs/compiled-plans/stage-start-claims/w2-check.md |
        | w3-amend | The daemon side of amend: validation under the admission lock, the re-check, the settle note (about 30 min) | opus (why: security: session-supplied claims are validated daemon-side) | loom/src/orchestrator/core/inbox_drain/unit_amend.rs, loom/src/orchestrator/core/inbox_drain/unit_amend_tests.rs, loom/src/orchestrator/core/inbox_drain/worker_control.rs, loom/src/relay/payload.rs, loom/src/relay/payload_tests.rs | pinned apply_amend and AmendRequest; calls w2 check_units; runs after w2 | doc/plans/briefs/compiled-plans/stage-start-claims/w3-amend.md |
        | w4-enforce | refuse_held_unit in admit_start; the spawn-guard arm in a sourced hook file; hook install constants and the harnesses that copy the hook files (about 20 min) | agy neon (why: operator's lane choice) | loom/src/native_worker/admission.rs, loom/src/native_worker/admission_held_tests.rs, loom-hooks/_unit_claims.sh, loom-hooks/spawn-guard.sh, loom-hooks/tests/spawn-guard-held-unit.sh, loom-hooks/tests/run-all.sh, loom/src/fs/permissions/constants.rs, loom/tests/spawn_guard_model_contracts.rs, loom/tests/spawn_compaction_contracts.rs, loom/tests/reviewer_brief_guard_contracts.rs, loom/tests/integration/hooks_spawn_guard.rs, loom/tests/integration/hooks_spawn_guard_gate.rs | pinned refuse_held_unit; the refusal text; the record format | doc/plans/briefs/compiled-plans/stage-start-claims/w4-enforce.md |
        | w5-signal | The units section of the stage session fresh and recovery signals (about 20 min) | agy neon (why: operator's lane choice) | loom/src/orchestrator/signals/units_section.rs, loom/src/orchestrator/signals/units_section_tests.rs, loom/src/orchestrator/signals/v2_section.rs, loom/src/orchestrator/signals/parse.rs | pinned append_units_section; cap 40 units and 8 KiB | doc/plans/briefs/compiled-plans/stage-start-claims/w5-signal.md |
        | w6-verb | The CLI side of amend: clap args, dispatch, the command that writes the relay request, relay kind detection in both guards (about 20 min) | codex sol (why: operator's lane choice) | loom/src/cli/types_stage.rs, loom/src/cli/types_stage_units.rs, loom/src/cli/dispatch_stage.rs, loom/src/commands/stage/units_amend.rs, loom/src/hooks/guard/relay/relay_guard/kind.rs, loom/src/hooks/guard/relay/relay_guard/tests.rs, loom-hooks/_relay_kinds.sh, loom-hooks/tests/loom-relay-kinds.sh | pinned UnitsCommands and units_amend; kind.rs and _relay_kinds.sh are a pair | doc/plans/briefs/compiled-plans/stage-start-claims/w6-verb.md |

        FOUNDATION (main agent, before any spawn; it owns loom/src/unit_claims/mod.rs and edits nothing else in it): the stage compiled-skeleton built loom/src/unit_claims/mod.rs with forget, already called by reset, retry and new-worktree creation, so this stage edits no reset or retry site. Add to mod.rs the pinned types above, mod store; pub use store::{load, save, state_path, effective_units, completion_note}; (removing the skeleton's completion_note from mod.rs); beside the #[cfg(test)] mod contract_tests; line the contract session added (never write its frozen file). Stage compiled-skeleton declared mod unit_claims_check in loom/src/orchestrator/core/mod.rs and mod unit_amend in loom/src/orchestrator/core/inbox_drain.rs with one-line files: put into unit_claims_check.rs the pinned items of PUBLIC SURFACE as loud stubs ("replaced by stage stage-start-claims"), and into unit_amend.rs AmendRequest and stubs of apply_amend and apply_amend_with (both modules are pub(crate) already, so the contract file reaches them); the AmendUnit variant of WorkerControlPayload (loom/src/relay/payload.rs) with its arm in apply_worker_control calling unit_amend::apply_amend (that function is exactly 50 lines, the limit, at d1f0d20c6: first move the body of its Start arm, the destructuring into StartRequest and the call of apply_start, into a private fn apply_start_payload in the same file, so the match holds one line per variant), and an arm in every other exhaustive match the compiler names; mod units; mod units_amend; with pub use of units_show and units_amend in loom/src/commands/stage/mod.rs and stub files; mod types_stage_units; in loom/src/cli/mod.rs with an empty file; pub(crate) mod units_section; in loom/src/orchestrator/signals/mod.rs with a stub. Run cargo build once.
        WAVES: wave 1, in one message: w1-store (agy), w2-check (codex), w4-enforce (agy), w5-signal (agy) and w6-verb (codex). Wave 2: w3-amend after w2-check returns, because it calls the pub(crate) check_units. Opus rows are spawned BY AGENT TYPE loom-senior-software-engineer, run_in_background, no name, each with "Your brief: <path>. Read it in full before anything else." Native rows are units started with loom subagents start (--provider codex --model gpt-6.2-sol for codex units, --provider agy --model gemini-4-neon for agy units, --effort high), each with its brief's absolute path in this worktree (doc/plans/briefs/compiled-plans/stage-start-claims/<worker>.md). One background loom subagents watch covers the wave's units and agents (claude:<agent-id>). When a wave returns, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's brief or prompt file and every Claude worker's prompt. The contract session froze its file before your session started (rule 14 of common.md).
        INVARIANTS: an amend moves ownership, so its check updates the state of every unit of the stage and keeps every unit's amended claims; the check never blocks or fails a stage start (pre_spawn_gates_passed returns what it returned before; every error, timeout or panic of the check becomes Unchecked); the record is written only by the daemon under the stage admission lock (run_once inside start_stage, apply_amend inside apply_worker_control; no session path calls save); a held unit never feeds the worker-out predicate, a check or a completion (nothing in loom check, the completion host job or the worker-out predicate reads unit-claims/; completion lists held units and never refuses: the process that completed the stage reads the record afterwards, for its report alone); session-supplied claims are validated daemon-side (the unit exists, owns inside the stage files and outside every unit it is not ordered with through after, single line, at most 512 bytes, at most 64 entries per flag, validated before the first write); plan text is stripped of control characters before it is printed or matched (signal, refusal, settle note, loom stage units show, the hook); an Err from load inside admit_start admits and logs.
        INTEGRITY: no existing test is deleted. Extended: loom/src/hooks/guard/relay/relay_guard/tests.rs (two new tests, stage_units_amend_relays_as_worker_control and stage_units_show_relays_nothing; w6-verb), loom-hooks/tests/loom-relay-kinds.sh (three expect lines; w6-verb), loom/src/relay/payload_tests.rs (one new test an_amend_payload_round_trips; w3-amend), loom/tests/spawn_guard_model_contracts.rs, loom/tests/spawn_compaction_contracts.rs, loom/tests/reviewer_brief_guard_contracts.rs, loom/tests/integration/hooks_spawn_guard.rs and loom/tests/integration/hooks_spawn_guard_gate.rs (each copies the hook files beside spawn-guard.sh and gains the pair for _unit_claims.sh; w4-enforce), loom-hooks/tests/run-all.sh (one run_test line; w4-enforce). The inventory tests over LOOM_HOOKS compare against its length and need no edit; w4-enforce reports any test that hardcodes a count. The control_subagents grammar and its tests are untouched. The signal tests of loom/src/orchestrator/signals build stages without units: w5-signal reports any that changes.
        MEMORY: record mistakes, decisions and surprises with loom memory immediately, subagents too; never Claude Code auto-memory.
      files:
        - "loom/src/unit_claims/store.rs"
        - "loom/src/unit_claims/tests.rs"
        - "loom/src/commands/stage/units.rs"
        - "loom/src/commands/stage/complete_held_tests.rs"
        - "loom/src/orchestrator/core/unit_claims_check.rs"
        - "loom/src/orchestrator/core/unit_claims_check_tests.rs"
        - "loom/src/orchestrator/core/provision_gate.rs"
        - "loom/src/orchestrator/core/inbox_drain/unit_amend.rs"
        - "loom/src/orchestrator/core/inbox_drain/unit_amend_tests.rs"
        - "loom/src/orchestrator/core/inbox_drain/worker_control.rs"
        - "loom/src/relay/payload.rs"
        - "loom/src/relay/payload_tests.rs"
        - "loom/src/native_worker/admission.rs"
        - "loom/src/native_worker/admission_held_tests.rs"
        - "loom-hooks/_unit_claims.sh"
        - "loom-hooks/spawn-guard.sh"
        - "loom-hooks/tests/spawn-guard-held-unit.sh"
        - "loom-hooks/tests/run-all.sh"
        - "loom/src/fs/permissions/constants.rs"
        - "loom/tests/spawn_guard_model_contracts.rs"
        - "loom/tests/spawn_compaction_contracts.rs"
        - "loom/tests/reviewer_brief_guard_contracts.rs"
        - "loom/tests/integration/hooks_spawn_guard.rs"
        - "loom/tests/integration/hooks_spawn_guard_gate.rs"
        - "loom/src/orchestrator/signals/units_section.rs"
        - "loom/src/orchestrator/signals/units_section_tests.rs"
        - "loom/src/orchestrator/signals/parse.rs"
        - "loom/src/orchestrator/signals/v2_section.rs"
        - "loom/src/cli/types_stage.rs"
        - "loom/src/cli/types_stage_units.rs"
        - "loom/src/cli/dispatch_stage.rs"
        - "loom/src/commands/stage/units_amend.rs"
        - "loom/src/hooks/guard/relay/relay_guard/kind.rs"
        - "loom/src/hooks/guard/relay/relay_guard/tests.rs"
        - "loom-hooks/_relay_kinds.sh"
        - "loom-hooks/tests/loom-relay-kinds.sh"
        - "loom/src/unit_claims/mod.rs"
        - "loom/src/unit_claims/contract_tests.rs"
        - "loom/src/commands/stage/mod.rs"
        - "loom/src/cli/mod.rs"
        - "loom/src/orchestrator/signals/mod.rs"
      artifacts:
        - "loom/src/unit_claims/store.rs"
        - "loom/src/orchestrator/core/unit_claims_check.rs"
        - "loom/src/orchestrator/core/inbox_drain/unit_amend.rs"
        - "loom/src/native_worker/admission_held_tests.rs"
        - "loom-hooks/_unit_claims.sh"
        - "loom/src/orchestrator/signals/units_section.rs"
        - "loom/src/cli/types_stage_units.rs"
        - "loom/src/commands/stage/units.rs"
        - "loom/src/commands/stage/units_amend.rs"
        - "loom/src/unit_claims/contract_tests.rs"
      reachable:
        - symbol: run_once
          from: pre_spawn_gates_passed
          description: "the stage start runs the claim check"
        - symbol: refuse_held_unit
          from: admit_start
          description: "a native start is checked against the record"
        - symbol: append_units_section
          from: append_v2_section
          description: "the stage signal lists the units"
        - symbol: apply_amend
          from: apply_worker_control
          description: "the daemon applies an amend"
        - symbol: units_amend
          from: dispatch_stage
          description: "the CLI reaches the amend relay"
        - symbol: units_show
          from: dispatch_stage
          description: "the CLI reaches the record print"
      wiring:
        - source: "loom/src/orchestrator/core/unit_claims_check.rs"
          pattern: "crate::plan::claims::resolve_claims"
          literal: true
          description: "the production check binds the real claim functions, so a unit is checked and not recorded unchecked"
        - source: "loom/src/orchestrator/core/provision_gate.rs"
          pattern: "unit_claims_check::run_once("
          literal: true
          description: "pre_spawn_gates_passed runs the claim check after provisioning"
        - source: "loom/src/native_worker/admission.rs"
          pattern: "refuse_held_unit("
          literal: true
          description: "admit_start refuses a held unit"
        - source: "loom/src/orchestrator/signals/v2_section.rs"
          pattern: "append_units_section("
          literal: true
          description: "the stage signal renders the units section"
        - source: "loom-hooks/spawn-guard.sh"
          pattern: "_unit_claims.sh"
          literal: true
          description: "the spawn guard sources the held-unit hook"
        - source: "loom-hooks/spawn-guard.sh"
          pattern: "loom_held_unit_spawn"
          literal: true
          description: "the spawn guard denies a spawn naming a held unit"
        - source: "loom/src/orchestrator/core/inbox_drain/worker_control.rs"
          pattern: "unit_amend::apply_amend("
          literal: true
          description: "apply_worker_control routes an amend to the daemon side"
        - source: "loom/src/cli/dispatch_stage.rs"
          pattern: "UnitsCommands::Amend"
          literal: true
          description: "the stage dispatch reaches the amend command"
        - source: "loom/src/fs/permissions/constants.rs"
          pattern: "_unit_claims.sh"
          literal: true
          description: "the hook file is installed with the other sourced hooks"
      contracts:
        - id: held-at-start-names-the-removed-symbol
          file: loom/src/unit_claims/contract_tests.rs
          test: unit_claims::contract_tests::held_at_start_names_the_removed_symbol
          scenario: "Preconditions of every scenario: a temporary work directory holding .work/stages/<id>.md, a worktree directory holding both brief files (each under 256 KiB), stage.unit_record.units with u-rust (a Rust fixture, owning src/store/load.rs, changing load_store) and u-py (a Python fixture, owning src/store/load.py, changing parse_args) and stage.files set to src/store/**; CheckFns are injected fake fn items and the tree is a fake TreeView, so no symbol index is needed. run_with(work_dir, stage, worktree, Arc of the fake tree, the fake CheckFns, a 10 s timeout) runs with stage.unit_record.units non-empty and no record on disk; the fake resolve returns one ClaimFailure with unit_id u-py and reason \"symbol parse_args not found\". Assert that load then returns a record in which u-py is Held with that reason as a failure, u-rust is Resolved, and each brief is set."
          rejects: "holding every unit on any failure; dropping the reason"
        - id: check-error-records-unchecked-and-the-stage-starts
          file: loom/src/unit_claims/contract_tests.rs
          test: unit_claims::contract_tests::check_error_records_unchecked_and_the_stage_starts
          scenario: "Preconditions of every scenario: a temporary work directory holding .work/stages/<id>.md, a worktree directory holding both brief files (each under 256 KiB), stage.unit_record.units with u-rust (a Rust fixture, owning src/store/load.rs, changing load_store) and u-py (a Python fixture, owning src/store/load.py, changing parse_args) and stage.files set to src/store/**; CheckFns are injected fake fn items and the tree is a fake TreeView, so no symbol index is needed. Same preconditions; the fake consumers returns Err(\"index unavailable\") to run_with. Assert run_with returns without panicking and load then gives both units Unchecked with that text as their one failure; the gate result is asserted by the acceptance test of provision_gate."
          rejects: "propagating the error; leaving no record"
        - id: amend-releases-and-leaves-the-plan-untouched
          file: loom/src/unit_claims/contract_tests.rs
          test: unit_claims::contract_tests::amend_releases_and_leaves_the_plan_untouched
          scenario: "Preconditions of every scenario: a temporary work directory holding .work/stages/<id>.md, a worktree directory holding both brief files (each under 256 KiB), stage.unit_record.units with u-rust (a Rust fixture, owning src/store/load.rs, changing load_store) and u-py (a Python fixture, owning src/store/load.py, changing parse_args) and stage.files set to src/store/**; CheckFns are injected fake fn items and the tree is a fake TreeView, so no symbol index is needed. apply_amend runs with a record on disk holding u-py Held, u-py in stage.unit_record.units, the new owns entry src/store/args.py matching a stage.files glob and no other unit owns entry, every string single line and under 512 bytes at most 64 entries, the stage Executing, and the fake resolve returning no failure for the amended claims (through apply_amend_with; the pinned apply_amend reads the real tree). Hash the plan file before; assert the note \"unit u-py released\", u-py Resolved with amended set, plan bytes unchanged."
          rejects: "writing the plan; releasing without the re-check"
        - id: held-native-unit-refused-released-admitted
          file: loom/src/unit_claims/contract_tests.rs
          test: unit_claims::contract_tests::held_native_unit_refused_released_admitted
          scenario: "Preconditions of every scenario: a temporary work directory holding .work/stages/<id>.md, a worktree directory holding both brief files (each under 256 KiB), stage.unit_record.units with u-rust (a Rust fixture, owning src/store/load.rs, changing load_store) and u-py (a Python fixture, owning src/store/load.py, changing parse_args) and stage.files set to src/store/**; CheckFns are injected fake fn items and the tree is a fake TreeView, so no symbol index is needed. refuse_held_unit runs with stage.unit_record.units non-empty and a record with u-py Held whose record brief is the brief path of the start: a start naming u-py, then a start naming u-rust with after holding \"codex:u-py\", then the record saved with u-py Resolved and the u-py start again. Assert Err containing \"is held:\" and \"loom stage units amend\" for the first two, then Ok."
          rejects: "checking only the unit id and ignoring after; refusing a released unit"
        - id: record-survives-restart-cleared-by-reset
          file: loom/src/unit_claims/contract_tests.rs
          test: unit_claims::contract_tests::record_survives_restart_cleared_by_reset
          scenario: "Preconditions of every scenario: a temporary work directory holding .work/stages/<id>.md, a worktree directory holding both brief files (each under 256 KiB), stage.unit_record.units with u-rust (a Rust fixture, owning src/store/load.rs, changing load_store) and u-py (a Python fixture, owning src/store/load.py, changing parse_args) and stage.files set to src/store/**; CheckFns are injected fake fn items and the tree is a fake TreeView, so no symbol index is needed. save a record, load it by a fresh call (a simulated restart) and assert it equals the saved one; call forget, assert load returns Ok(None) and the directory of state_path is gone."
          rejects: "an in-memory record; a forget that leaves state.json"
        - id: signal-lists-a-held-unit
          file: loom/src/unit_claims/contract_tests.rs
          test: unit_claims::contract_tests::signal_lists_a_held_unit
          scenario: "Preconditions of every scenario: a temporary work directory holding .work/stages/<id>.md, a worktree directory holding both brief files (each under 256 KiB), stage.unit_record.units with u-rust (a Rust fixture, owning src/store/load.rs, changing load_store) and u-py (a Python fixture, owning src/store/load.py, changing parse_args) and stage.files set to src/store/**; CheckFns are injected fake fn items and the tree is a fake TreeView, so no symbol index is needed. append_units_section runs on an empty String for a stage with units and a record with u-py Held whose failure holds an ESC byte and a newline. Assert the text contains u-py, \"is held:\", \"loom stage units amend\", no ESC byte, and the failure on one line."
          rejects: "printing plan text raw; omitting the amend command"
      before_stage:
        - command: "rg -qF 'pub fn forget' loom/src/unit_claims/mod.rs"
          description: "the unit claims module and its forget function are built by stage compiled-skeleton"
      after_stage:
        - command: "rg -q 'fn check_units' loom/src/orchestrator/core/unit_claims_check.rs"
          description: "the claim check this stage adds exists"
        - command: "rg -qF 'stage:units)' loom-hooks/_relay_kinds.sh"
          description: "the shell relay table knows the units verb"
        - command: 'rg -qF "(\"stage\", \"units\")" loom/src/hooks/guard/relay/relay_guard/kind.rs'
          description: "the relay guard knows the units verb"
        - command: "rg -q 'AmendUnit' loom/src/relay/payload.rs"
          description: "the relay payload carries the amend variant"
        - command: "test $(wc -l < loom/src/cli/types_stage.rs) -lt 400"
          description: "the stage CLI types file stays under the size limit"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib unit_claims"
          timeout_secs: 1200
          stdout_contains: ["a_record_survives_reload_and_is_cleared ... ok", "a_symlinked_state_file_is_refused ... ok", "an_oversized_record_is_refused ... ok", "is_held_is_false_for_an_unknown_unit ... ok", "a_stage_id_that_climbs_out_is_refused ... ok", "save_leaves_no_temp_file ... ok", "held_at_start_names_the_removed_symbol ... ok", "check_error_records_unchecked_and_the_stage_starts ... ok", "amend_releases_and_leaves_the_plan_untouched ... ok", "held_native_unit_refused_released_admitted ... ok", "record_survives_restart_cleared_by_reset ... ok", "signal_lists_a_held_unit ... ok", "effective_units_apply_the_amended_claims ... ok", "completion_note_names_each_held_unit_once ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::complete::complete_relay"
          timeout_secs: 1200
          stdout_contains: ["a_completion_names_its_held_units_once ... ok", "an_unreadable_claims_record_leaves_the_completion_alone ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib unit_claims_check"
          timeout_secs: 1200
          stdout_contains: ["a_removed_symbol_holds_only_its_unit ... ok", "a_consumer_warning_holds_the_unit_it_names ... ok", "an_error_records_every_unit_unchecked ... ok", "every_record_entry_carries_its_unit_brief ... ok", "a_plan_file_path_failure_holds_nothing ... ok", "an_existing_record_is_not_recomputed ... ok", "a_stage_without_units_runs_no_check ... ok", "a_slow_check_records_unchecked ... ok", "plan_text_is_cleaned_before_it_is_recorded ... ok", "brief_texts_skip_unsafe_and_oversized_files ... ok", "the_texts_cover_the_plan_and_every_brief ... ok", "a_consumer_another_stage_owns_holds_nothing ... ok", "an_amended_owner_of_another_stage_is_read ... ok", "owns_are_mapped_to_the_repository_root ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib provision_gate"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib unit_amend"
          timeout_secs: 1200
          stdout_contains: ["amend_with_resolving_claims_releases_the_unit ... ok", "amend_that_still_fails_stays_held ... ok", "amend_refuses_owns_outside_the_stage_files ... ok", "amend_refuses_owns_of_another_unit ... ok", "amend_strips_control_characters ... ok", "amend_without_a_record_is_refused ... ok", "amend_with_no_claims_is_refused ... ok", "an_empty_value_clears_a_claim_list ... ok", "an_amend_that_uncovers_a_caller_holds_the_other_unit ... ok", "an_amend_keeps_the_claims_amended_before ... ok", "the_amended_worktree_is_found_under_the_repository_root ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib worker_control"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib relay::payload"
          timeout_secs: 1200
          stdout_contains: ["an_amend_payload_round_trips ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib admission_held"
          timeout_secs: 1200
          stdout_contains: ["a_held_unit_is_refused_with_the_amend_command ... ok", "a_released_unit_is_admitted ... ok", "a_start_after_a_held_unit_is_refused ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units_section"
          timeout_secs: 1200
          stdout_contains: ["a_held_unit_lists_its_failure_and_amend_command ... ok", "the_section_is_capped ... ok", "plan_text_is_single_line ... ok", "a_stage_without_units_gets_no_section ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib relay_guard"
          timeout_secs: 1200
          stdout_contains: ["stage_units_amend_relays_as_worker_control ... ok", "stage_units_show_relays_nothing ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib types_stage_units"
          timeout_secs: 1200
          stdout_contains: ["units_amend_collects_repeated_flags ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::units"
          timeout_secs: 1200
          stdout_contains: ["an_amend_with_no_claim_is_refused ... ok", "an_operator_shell_is_refused ... ok", "render_prints_a_held_unit_with_its_amend_command ... ok", "render_of_a_resolved_unit_has_no_amend_line ... ok"]
        - command: "bash loom-hooks/tests/loom-relay-kinds.sh"
          timeout_secs: 1200
        - command: "bash loom-hooks/tests/spawn-guard-held-unit.sh"
          timeout_secs: 1200
        - command: "bash loom-hooks/tests/spawn-guard-reviewer-model.sh"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test spawn_guard_model_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test spawn_compaction_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test reviewer_brief_guard_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200

    - id: contract-liveness
      name: "The companion writer's liveness: adoption, routing, heartbeat, quiet predicate and phase"
      summary: "Gives every site that watches a stage's agents the contract writer that runs beside the stage session: adoption and coherence per session kind, exit, crash and hung-session routing, the writer's own heartbeat file, a quiet predicate that counts a live writer, and the contract phase shown while it lives."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["contract-beside"]
      dependency_why:
        contract-beside: "its tests start a stage with both sessions and call the companion session map that stage builds"
      description: |
        Liveness half of the companion contract writer (decisions K3, K6, K7 and K8 of doc/plans/briefs/compiled-plans/common.md, section Stage contract-liveness). Stage contract-beside starts the writer beside the stage session and tracks it in Orchestrator.contract_sessions and Stage.unit_record.contract_session. This stage gives every site that watches a stage's agents the companion: adoption and coherence per session kind, exit, crash and hung-session routing, the takedowns and the writer's context ceiling, the writer's own heartbeat file, the quiet predicate (a live writer is a writer), the contract phase while the writer is live, and the remaining readers of a stage's one session. Read common.md and your own brief; plan 1 names (TreeWriters, tree_writers, worker_refusal, settled_quiet) are conditions: read them again at the stage base, anchor by symbol, report a name that moved.
        Use parallel subagents and skills to maximize performance.

        PUBLIC SURFACE (the contract session writes two files against these; both compile at the stage base without this stage's new symbols, and it reads the names again there. loom/src/orchestrator/core/event_handler/writer_liveness_contract_tests.rs, declared by #[cfg(test)] mod writer_liveness_contract_tests; in loom/src/orchestrator/core/event_handler.rs, holds four contracts: every entry they drive is crate-private and a child of event_handler reaches them all; live agents are stand-in processes with a test PID identity, as in takedown_identity_tests.rs, and a new agent is counted as a new session record on disk, because the backend is the concrete TmuxBackend. loom/tests/contract_liveness_contracts.rs holds unfrozen-writer-not-quiet, which runs the built loom):
        - From stage contract-beside: Orchestrator.contract_sessions, Stage.unit_record.contract_session, companion::{needs_contract_writer, live_contract_session, track_contract_session, retire_contract_session}, SessionType::{Stage, Contract}, load_freeze.
        - Existing entries at d1f0d20c6: reconcile_executing_stages and repair_incoherent_stage (orchestrator/core/coherence.rs), adopt_live_session_if_present (core/session_adoption.rs), recover_current_sessions (core/recovery_sessions.rs), on_needs_handoff (core/event_handler.rs), Monitor::poll and handle_events, on_session_hung_with (event_handler/recover_hung.rs), handle_session_crashed (core/crash_handler.rs), the hung monitor (monitor/hung_latch.rs).
        - The check for the quiet predicate runs loom check as loom/tests/check_timing_contracts.rs does (a fixture stage whose contract_session names a Contract session record Running with the test process pid, no starts.jsonl row): loom check exits 3 and names the writer; with the record Completed it is requested. Contracts name no symbol this stage adds (contract_writer, contract_heartbeat_path, live_contract_writers, live_stage_sessions, recover_hung_writer, take_down_writer): the heartbeat file name heartbeat/<stage>.contract.json is written as a literal path.
        - Behaviour: stage.session is only ever a Stage (Knowledge) session and stage.unit_record.contract_session only ever a Contract session; adoption puts each kind into its own map; a stage queued again beside a live writer starts a stage session and no second writer; a coherence repair never links stage.session to the writer; a writer's exit, crash or hang is replaced under the contract budget and never touches the stage session; a writer that hands off at its context ceiling is continued uncharged; a writer whose question to the operator is open is never hung; a handoff or a stall of the stage session leaves the writer, a park, a block or a verdict ends both; the writer's heartbeat is heartbeat/<stage>.contract.json and the watcher reads it as no stage; a live writer makes the stage not quiet; phase_for shows Contract while contract_session is set.

        WORKERS: the table is authoritative; territories are disjoint; workers never spawn subagents; the frozen contract files loom/src/orchestrator/core/event_handler/writer_liveness_contract_tests.rs and loom/tests/contract_liveness_contracts.rs, and the mod line in event_handler.rs, are read-only for every worker.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | l1-adoption | Adoption and coherence per kind: adopt the stage session and the writer each into its own slot, coherence repair never relinks stage.session to the writer, restart recovery of both with the budget tests over the companion (about 30 min) | opus (why: cross-module invariant, the repair never re-links the stage session to the writer, and restart adoption works across two maps) | loom/src/orchestrator/core/session_adoption.rs, loom/src/orchestrator/core/coherence.rs, loom/src/orchestrator/coherence.rs, loom/src/orchestrator/core/orphan_adoption.rs, loom/src/orchestrator/core/orphan_adoption/companion.rs (new), loom/src/orchestrator/core/recovery_sessions.rs, loom/src/orchestrator/core/session_adoption_tests.rs, loom/src/orchestrator/core/coherence_tests.rs, loom/src/orchestrator/core/companion_adoption_tests.rs (new), loom/src/orchestrator/core/contract_budget_tests.rs | companion.rs signatures of stage contract-beside (read only); live_contract_writers and live_stage_sessions, (work_dir, stage) -> Result<Vec<Session>>, in orchestrator/coherence.rs; live_worker_sessions keeps counting the writer for its other callers | doc/plans/briefs/compiled-plans/contract-liveness/l1-adoption.md |
        | l2-routing | Exit, crash and hung-session routing: the writer's silence is read from its own heartbeat, and it goes to its own path (replace under the budget), never to the stage session recovery (about 30 min) | codex sol (why: operator's lane choice; event routing across the monitor and the handlers; the writer path and the stage path must never cross) | loom/src/orchestrator/monitor/detection.rs, loom/src/orchestrator/monitor/session_events.rs, loom/src/orchestrator/monitor/hung_latch.rs, loom/src/orchestrator/monitor/hung_latch/writer.rs (new), loom/src/orchestrator/core/event_handler/recover_hung.rs, loom/src/orchestrator/core/event_handler/recover_hung_forward.rs, loom/src/orchestrator/core/event_handler/recover_hung_writer.rs (new), loom/src/orchestrator/core/event_handler/recover_hung_writer_tests.rs (new), loom/src/orchestrator/core/crash_handler.rs, loom/src/orchestrator/core/crash_redelivery_tests.rs, loom/src/orchestrator/core/crash_writer_tests.rs (new), loom/src/orchestrator/monitor/session_events/tests.rs, loom/src/orchestrator/monitor/tests/detection.rs | matches_owner, writer_wait::waits and kill_agents of stage contract-beside; contract_heartbeat of l3 through its pinned signature | doc/plans/briefs/compiled-plans/contract-liveness/l2-routing.md |
        | l3-heartbeat | The writer heartbeat file heartbeat/<stage>.contract.json: store paths, watcher cache, hook writers, cases added to the existing hook test heartbeat-protocol.sh, one cleanup call in companion.rs; the Stop hook and the refused-freeze quiet test read the writer's file (about 25 min) | agy neon (why: operator's lane choice) | loom/src/orchestrator/monitor/heartbeat_store.rs, loom/src/orchestrator/monitor/heartbeat.rs, loom/src/orchestrator/monitor/heartbeat/side.rs (new), loom/src/orchestrator/monitor/heartbeat/tests.rs, loom-hooks/_heartbeat.sh, loom-hooks/_post-tool-heartbeat.sh, loom-hooks/session-start.sh, loom/src/orchestrator/core/companion.rs, loom-hooks/tests/heartbeat-protocol.sh, loom/src/commands/hook/idle_stop.rs, loom/src/commands/hook/idle_stop_tests.rs, loom/src/orchestrator/core/event_handler/freeze_refusal.rs | pinned CONTRACT_STEM_SUFFIX, contract_heartbeat_path, cleanup_contract_heartbeat, contract_heartbeat, remove_contract; the one companion.rs edit is the call in retire_contract_session; heartbeat.rs is at 392 lines and the judge cache methods move to side.rs first | doc/plans/briefs/compiled-plans/contract-liveness/l3-heartbeat.md |
        | l4-quiet-phases | The quiet predicate counts the live writer, the refusal names it, phase_for and the status surfaces show the contract phase while the writer is live (about 25 min) | codex sol (why: operator's lane choice; plan 1 names are conditions and the phase change touches the stage persistence path) | loom/src/host_verify/submit_quiet.rs, loom/src/host_verify/submit_quiet_writers.rs, loom/src/host_verify/submit_quiet_tests.rs, loom/src/commands/verify_timing.rs, loom/src/commands/verify_timing_tests.rs, loom/src/models/stage/phases.rs, loom/src/models/stage/phases_tests.rs, loom/src/fs/stage_store/persistence.rs, loom/src/fs/stage_store/persistence_phase_tests.rs (new), loom/src/status/attention_model.rs, loom/src/status/attention_model_tests.rs, loom/src/status/data/mod.rs, loom/src/status/data/collector.rs | plan 1, stage gate-autorun: TreeWriters, tree_writers, worker_refusal, settled_quiet (conditions); pinned phase_for fifth parameter and StageSummary.contract_writer | doc/plans/briefs/compiled-plans/contract-liveness/l4-quiet-phases.md |
        | l5-takedown | Who is taken down with whom: a handoff or a stall of the stage session leaves the writer, a park takes both; the writer's context ceiling ends in an uncharged continuation (about 25 min) | codex sol (why: operator's lane choice; a takedown decides which live agent is killed) | loom/src/orchestrator/core/event_handler/stage_takedown.rs, loom/src/orchestrator/core/event_handler/writer_takedown.rs (new), loom/src/orchestrator/core/event_handler/writer_takedown_tests.rs (new), loom/src/orchestrator/core/event_handler.rs, loom/src/orchestrator/core/loop_recovery/mod.rs, loom/src/orchestrator/monitor/ceiling.rs, loom/src/orchestrator/monitor/handoff_watch.rs | matches_owner, kill_agents and retire_contract_session of stage contract-beside; l2 reports the writer's BudgetExceeded, l5 handles it | doc/plans/briefs/compiled-plans/contract-liveness/l5-takedown.md |
        | l6-readers | The remaining readers of a stage's one session: the continuation handoff, the completion, loom attach and the web terminal, loom test admission, loom subagents watch (about 20 min) | agy neon (why: operator's lane choice) | loom/src/handoff/generator/lookup.rs, loom/src/handoff/generator/lookup_tests.rs, loom/src/orchestrator/core/completion_handler.rs, loom/src/orchestrator/core/completion_retire_tests.rs, loom/src/commands/attach/mod.rs, loom/src/commands/attach/tests.rs, loom/src/host_verify/test_jobs/queue.rs, loom/src/host_verify/test_jobs/queue_tests.rs, loom/src/host_verify/test_jobs/drain.rs, loom/src/host_verify/test_jobs/drain_tests.rs, loom/src/commands/subagents/wait/identity.rs | Stage.unit_record.contract_session; matches_any_attempt (stage compiled-skeleton); Orchestrator.contract_sessions | doc/plans/briefs/compiled-plans/contract-liveness/l6-readers.md |

        FOUNDATION: none beyond the merged tree of stage contract-beside (companion.rs, Orchestrator.contract_sessions, Stage.unit_record.contract_session, matches_owner, writer_wait exist). l3 adds HeartbeatWatcher::contract_heartbeat, which l2 calls through the signature both briefs pin: until l3 has written it, that missing method is the one build error l2 may report, and you run l2's commands when both have returned. All six start together.

        WAVES: one wave. Start l1-adoption, l2-routing (codex unit), l3-heartbeat (agy unit), l4-quiet-phases (codex unit), l5-takedown (codex unit) and l6-readers (agy unit) in ONE message. Native rows are units started with loom subagents start (--provider codex --model gpt-6.2-sol for codex units, --provider agy --model gemini-4-neon for agy units, --effort high), each with its brief's absolute path in this worktree (doc/plans/briefs/compiled-plans/contract-liveness/<worker>.md). Opus rows are spawned BY AGENT TYPE loom-senior-software-engineer, run_in_background, no name, each with "Your brief: <path>. Read it in full before anything else." One background loom subagents watch covers the wave's units and agents (claude:<agent-id>). When a wave returns, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's brief or prompt file and every Claude worker's prompt. Afterwards run the logic probe on session_adoption.rs, recovery_sessions.rs, coherence.rs and writer_takedown.rs, then the review round.

        INVARIANTS: stage.session is only ever a Stage or Knowledge session and stage.unit_record.contract_session only ever a Contract session; no repair, adoption or recovery path writes a Contract session id into stage.session, and none re-links to the newest live worker of any kind; no path leaves a stage Executing without a stage session; no event about the writer kills, replaces or recovers the stage session, removes its heartbeat or changes the stage status, except a spent budget; a handoff, a stall or a crash of the stage session leaves the writer running and named, a park, a block, a verdict and a spent budget take both agents down before they clear both ids, while a retry and the block of an incoherent stage clear both ids and leave a live writer for the next start to name again; no second writer starts beside a live one; a writer is latched as hung under its own session id; a replacement after an exit, a crash or a hang is charged to the contract budget exactly once, a continuation after the context ceiling and the replacement of a writer found dead too late to judge at a restart are not charged; the writer never writes heartbeat/<stage>.json and the watcher never reads heartbeat/<stage>.contract.json as a stage; a stage with a live writer is never quiet, and liveness is read from the session record on disk and its pid, never from the daemon's memory; the contract phase lasts exactly while contract_session is set. Paste this line into the prober prompt and every reviewer prompt.

        INTEGRITY: expected events. Rewritten because they pin the serial order (K1): session_adoption_tests.rs a_live_contract_session_is_adopted_for_a_v2_standard_stage and a_live_stage_session_wins_over_a_live_contract_session (renamed both_live_sessions_are_adopted_per_kind) (l1); coherence_tests.rs an_executing_v2_stage_on_its_contract_session_is_left_alone (renamed an_executing_stage_naming_its_writer_as_its_session_is_repaired_to_the_stage_session) (l1); contract_budget_tests.rs: the shared fixture puts the dead writer in contract_session beside a dead stage session and the recovery helper no longer counts exactly one retirement, the seven names, statuses and budgets stay (l1); orchestrator/coherence.rs mod tests executing_v2_standard_stage_naming_its_contract_session_is_coherent (renamed ..._is_incoherent) (l1); crash_redelivery_tests.rs a_contract_writers_exit_is_never_redelivered_as_a_crash, with the stage naming its writer in contract_session (l2); phases_tests.rs gains a fifth argument on its 8 phase_for calls (l4); attention_model_tests.rs and the other StageSummary literals gain contract_writer (l4). Unchanged and must pass: session_adoption_tests.rs a_contract_session_is_never_adopted_without_a_contract_phase, malformed_only_session_inventory_prevents_replacement_spawn, start_stage_leaves_a_stage_whose_file_is_not_startable_alone, start_stage_adopts_a_live_worker_once_a_waiting_stage_is_queued; coherence_tests.rs an_executing_stage_pointing_at_an_adjudicator_is_relinked_to_its_live_worker, an_executing_stage_with_no_live_worker_is_blocked, uncertain_worker_inventory_keeps_the_executing_assignment, a_coherent_executing_stage_is_left_alone; tests_session_registry_adoption.rs a_recordless_contract_agent_is_found_by_its_tracking_key and a_stage_session_aliasing_another_stages_contract_keeps_its_owner; freeze_refusal_tests.rs the_fourth_refusal_retires_the_writer_and_escalates and the human_review tests, which count a live writer through live_worker_sessions; the hook tests post-tool-use-judge-heartbeat.sh, session-start-heartbeat-escaping.sh and heartbeat-protocol.sh. Paste this paragraph into every reviewer prompt.


        MEMORY: record mistakes, decisions and surprises via loom memory immediately, Claude subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      files:
        - "loom/src/orchestrator/core/event_handler/stage_takedown.rs"
        - "loom/src/orchestrator/core/event_handler/writer_takedown.rs"
        - "loom/src/orchestrator/core/event_handler/writer_takedown_tests.rs"
        - "loom/src/orchestrator/core/event_handler.rs"
        - "loom/src/orchestrator/core/loop_recovery/mod.rs"
        - "loom-hooks/tests/heartbeat-protocol.sh"
        - "loom/src/orchestrator/core/session_adoption.rs"
        - "loom/src/orchestrator/core/coherence.rs"
        - "loom/src/orchestrator/coherence.rs"
        - "loom/src/orchestrator/core/orphan_adoption.rs"
        - "loom/src/orchestrator/core/orphan_adoption/companion.rs"
        - "loom/src/orchestrator/core/recovery_sessions.rs"
        - "loom/src/orchestrator/core/session_adoption_tests.rs"
        - "loom/src/orchestrator/core/coherence_tests.rs"
        - "loom/src/orchestrator/core/companion_adoption_tests.rs"
        - "loom/src/orchestrator/core/contract_budget_tests.rs"
        - "loom/src/orchestrator/monitor/detection.rs"
        - "loom/src/orchestrator/monitor/session_events.rs"
        - "loom/src/orchestrator/monitor/hung_latch.rs"
        - "loom/src/orchestrator/monitor/hung_latch/writer.rs"
        - "loom/src/orchestrator/monitor/ceiling.rs"
        - "loom/src/orchestrator/monitor/handoff_watch.rs"
        - "loom/src/orchestrator/core/event_handler/recover_hung.rs"
        - "loom/src/orchestrator/core/event_handler/recover_hung_forward.rs"
        - "loom/src/orchestrator/core/event_handler/recover_hung_writer.rs"
        - "loom/src/orchestrator/core/event_handler/recover_hung_writer_tests.rs"
        - "loom/src/orchestrator/core/crash_handler.rs"
        - "loom/src/orchestrator/core/crash_redelivery_tests.rs"
        - "loom/src/orchestrator/core/crash_writer_tests.rs"
        - "loom/src/orchestrator/monitor/session_events/tests.rs"
        - "loom/src/orchestrator/monitor/tests/detection.rs"
        - "loom/src/orchestrator/monitor/heartbeat_store.rs"
        - "loom/src/orchestrator/monitor/heartbeat.rs"
        - "loom/src/orchestrator/monitor/heartbeat/side.rs"
        - "loom/src/orchestrator/monitor/heartbeat/tests.rs"
        - "loom/src/commands/hook/idle_stop.rs"
        - "loom/src/commands/hook/idle_stop_tests.rs"
        - "loom/src/orchestrator/core/event_handler/freeze_refusal.rs"
        - "loom-hooks/_heartbeat.sh"
        - "loom-hooks/_post-tool-heartbeat.sh"
        - "loom-hooks/session-start.sh"
        - "loom/src/orchestrator/core/companion.rs"
        - "loom/src/host_verify/submit_quiet.rs"
        - "loom/src/host_verify/submit_quiet_writers.rs"
        - "loom/src/host_verify/submit_quiet_tests.rs"
        - "loom/src/commands/verify_timing.rs"
        - "loom/src/commands/verify_timing_tests.rs"
        - "loom/src/models/stage/phases.rs"
        - "loom/src/models/stage/phases_tests.rs"
        - "loom/src/fs/stage_store/persistence.rs"
        - "loom/src/fs/stage_store/persistence_phase_tests.rs"
        - "loom/src/status/attention_model.rs"
        - "loom/src/status/attention_model_tests.rs"
        - "loom/src/status/data/mod.rs"
        - "loom/src/status/data/collector.rs"
        - "loom/src/handoff/generator/lookup.rs"
        - "loom/src/handoff/generator/lookup_tests.rs"
        - "loom/src/orchestrator/core/completion_handler.rs"
        - "loom/src/orchestrator/core/completion_retire_tests.rs"
        - "loom/src/commands/attach/mod.rs"
        - "loom/src/commands/attach/tests.rs"
        - "loom/src/host_verify/test_jobs/queue.rs"
        - "loom/src/host_verify/test_jobs/queue_tests.rs"
        - "loom/src/host_verify/test_jobs/drain.rs"
        - "loom/src/host_verify/test_jobs/drain_tests.rs"
        - "loom/src/commands/subagents/wait/identity.rs"
        - "loom/src/orchestrator/core/event_handler/writer_liveness_contract_tests.rs"
        - "loom/tests/contract_liveness_contracts.rs"
        - "loom/src/status/**"
        - "loom/src/commands/status/**"
      artifacts:
        - "loom/src/orchestrator/core/orphan_adoption/companion.rs"
        - "loom/src/orchestrator/core/event_handler/recover_hung_writer.rs"
        - "loom/src/orchestrator/core/event_handler/writer_takedown.rs"
        - "loom/src/orchestrator/monitor/hung_latch/writer.rs"
        - "loom/src/orchestrator/monitor/heartbeat/side.rs"
        - "loom/src/fs/stage_store/persistence_phase_tests.rs"
        - "loom/src/orchestrator/core/event_handler/writer_liveness_contract_tests.rs"
        - "loom/tests/contract_liveness_contracts.rs"
      reachable:
        - symbol: live_contract_writers
          from: reconcile_executing_stages
          description: "the per-tick coherence pass finds the live writer through the kind-specific inventory"
        - symbol: recover_hung_writer
          from: on_session_hung_with
          description: "a hung report for the writer takes the writer path"
      wiring:
        - source: "loom/src/orchestrator/monitor/heartbeat.rs"
          pattern: "strip_suffix(CONTRACT_STEM_SUFFIX)"
          literal: true
          description: "the watcher reads the writer file as no stage"
        - source: "loom/src/orchestrator/core/companion.rs"
          pattern: "cleanup_contract_heartbeat"
          literal: true
          description: "retiring the writer removes its heartbeat file"
        - source: "loom/src/orchestrator/monitor/hung_latch/writer.rs"
          pattern: "contract_heartbeat("
          literal: true
          description: "the hung monitor reads the writer's own heartbeat"
        - source: "loom/src/orchestrator/core/event_handler.rs"
          pattern: "hand_off_writer("
          literal: true
          description: "a writer at its context ceiling takes its own path"
        - source: "loom-hooks/_post-tool-heartbeat.sh"
          pattern: "loom_heartbeat_stem_suffix"
          literal: true
          description: "the post-tool hook writes the contract file for a contract session"
        - source: "loom/src/status/attention_model.rs"
          pattern: "contract_writer"
          literal: true
          description: "the status surfaces read the writer flag for the contract phase"
        - source: "loom/src/fs/stage_store/persistence.rs"
          pattern: "previous_writer"
          literal: true
          description: "a change of contract_session records a phase change"
      contracts:
        - id: stage-session-takedown-leaves-the-writer
          file: loom/src/orchestrator/core/event_handler/writer_liveness_contract_tests.rs
          test: orchestrator::core::event_handler::writer_liveness_contract_tests::stage_session_takedown_leaves_the_writer
          scenario: "a version 2 standard stage with contracts and no freeze record in status NeedsHandoff, a live stage session named in the stage record's session and a live contract writer named in its contract_session, both with Running session records and stand-in processes; on_needs_handoff for the stage session (the path of a handoff and of the context ceiling): the stage session's process is gone and the stage is Queued, the writer's process lives, its record is still Running and the stage record and contract_sessions still name it; then start_stage in manual mode: the stage is Executing with a new Stage session, contract_session is unchanged and no second Contract record is on disk. Preconditions: both records exist on disk with PID identities, LOOM_HOOKS_DIR and the stage worktree exist"
          rejects: "a takedown that gathers every in-progress session of the stage, which kills the contract writer whenever the stage session hands off, a requeue that leaves the stage Executing without a stage session, or a second writer beside the first"
        - id: coherence-never-relinks-to-writer
          file: loom/src/orchestrator/core/event_handler/writer_liveness_contract_tests.rs
          test: orchestrator::core::event_handler::writer_liveness_contract_tests::coherence_never_relinks_to_writer
          scenario: "v2 Standard stage Executing with contracts declared and no freeze record, whose stage.session names an id with no session record and whose contract_session names a live Contract session, the only live agent of the stage; run reconcile_executing_stages. Preconditions of its early returns: the stage is Executing, plan_version 2, the assignment is incoherent (a missing record; a dead Stage record is coherent and proves nothing), the live inventory is certain (no malformed record). Assert stage.session is not the writer id, the stage is Blocked with session None, and the writer's process lives; a second case adds a live Stage session and asserts the stage is re-linked to it, stays Executing and still names the writer in contract_session"
          rejects: "a repair that relinks the stage to the newest live worker of any kind, which writes the writer id into stage.session and makes the stage session the writer"
        - id: unfrozen-writer-not-quiet
          file: loom/tests/contract_liveness_contracts.rs
          test: unfrozen_writer_not_quiet
          scenario: "the fixture of loom/tests/check_timing_contracts.rs (a stage, its worktree, a session, loom check as that file runs it) with plan 1 loom check refusals as they stand at the stage base; the stage names a Contract session in contract_session whose record is Running with the test process pid, no starts.jsonl row, no freeze record: loom check exits 3, names the writer on stderr and writes no ticket; the same stage with the writer record Completed and contract_session cleared is requested (exit 0, output starting Host job: requested); a record Running with a pid that is not alive is requested too. Precondition: the worker-out refusal applies to a full check by the stage session, as at base"
          rejects: "a quiet predicate that reads only the stage session subagent ledgers and native units, or one that trusts contract_session without reading the record and its pid"
        - id: restart-readopts-both
          file: loom/src/orchestrator/core/event_handler/writer_liveness_contract_tests.rs
          test: orchestrator::core::event_handler::writer_liveness_contract_tests::restart_readopts_both
          scenario: "session records on disk for a live Stage session and a live Contract session of one Executing v2 Standard stage whose stage record names both (session and contract_session); a fresh Orchestrator (daemon restart) runs recover_current_sessions. Assert right after it, before any tick, that active_sessions holds the stage session and contract_sessions holds the writer; then one respawn_missing_writers and one reconcile_executing_stages change nothing: no new session record is on disk, both ids stand and the contract budget attempts are unchanged. Preconditions: the contracts are declared and no freeze record exists, both records are Running with a live PID identity, the work dir holds the stage file"
          rejects: "an adoption that keeps one kind only (the stage session wins and the writer is dropped or respawned), or that puts the writer in the stage slot"
        - id: hung-writer-routed-to-writer-path
          file: loom/src/orchestrator/core/event_handler/writer_liveness_contract_tests.rs
          test: orchestrator::core::event_handler::writer_liveness_contract_tests::hung_writer_routed_to_writer_path
          scenario: "Executing v2 stage with a live Stage session and a live Contract writer; the writer heartbeat file heartbeat/<stage>.contract.json (written as a literal path) is older than the hung escalation threshold and the stage heartbeat heartbeat/<stage>.json is fresh; one Monitor::poll and handle_events over its events. Preconditions: both records are Running with live PID identities, the stage is Executing and names the writer in contract_session, the escalation line (three times the stage's subagent timeout) is passed, no host job runs. Assert the writer's process is gone, the stage is still Executing with the same live session, stall_recoveries is 0 and no handoff file is written; a second case with a fresh writer file and a writer record created long before the line: no SessionHung is raised and both processes live"
          rejects: "a hung writer routed through recover_stalled_stage of the stage session, which parks or requeues the stage and leaves the writer running, a monitor that never judges the writer because the stage file names another session, or one that measures a working writer from its spawn"
      before_stage:
        - command: "rg -qF 'fn retire_contract_session' loom/src/orchestrator/core/companion.rs"
          description: "stage contract-beside is merged: the companion functions are in the module"
        - command: "rg -qF 'replaced by stage contract-beside' loom/src/orchestrator/core/companion.rs"
          exit_code: 1
          description: "no stub of contract-beside's foundation is left in the companion module"
        - command: "rg -qF 'fn adopt_live_session_if_present' loom/src/orchestrator/core/session_adoption.rs"
          description: "the adoption entry this stage extends is where the briefs place it"
      after_stage:
        - command: "rg -qF 'CONTRACT_STEM_SUFFIX' loom/src/orchestrator/monitor/heartbeat_store.rs"
          description: "the writer heartbeat stem exists"
        - command: "rg -qF '.contract' loom-hooks/_heartbeat.sh"
          description: "the hooks write the writer file"
        - command: "rg -qF 'contract_writer' loom/src/host_verify/submit_quiet_writers.rs"
          description: "the quiet predicate counts the writer"
        - command: "rg -qF 'fn live_contract_writers' loom/src/orchestrator/coherence.rs"
          description: "the kind-specific inventory of live writers exists"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::event_handler::writer_liveness_contract_tests"
          timeout_secs: 1200
          stdout_contains: ["coherence_never_relinks_to_writer ... ok", "restart_readopts_both ... ok", "hung_writer_routed_to_writer_path ... ok", "stage_session_takedown_leaves_the_writer ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test contract_liveness_contracts"
          timeout_secs: 1200
          stdout_contains: ["unfrozen_writer_not_quiet ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::session_adoption"
          timeout_secs: 1200
          stdout_contains: ["both_live_sessions_are_adopted_per_kind ... ok", "a_live_contract_session_is_adopted_for_a_v2_standard_stage ... ok", "a_contract_session_is_never_adopted_without_a_contract_phase ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::coherence"
          timeout_secs: 1200
          stdout_contains: ["an_executing_stage_naming_its_writer_as_its_session_is_repaired_to_the_stage_session ... ok", "an_executing_stage_with_no_live_worker_is_blocked ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::coherence"
          timeout_secs: 1200
          stdout_contains: ["executing_v2_standard_stage_naming_its_contract_session_is_incoherent ... ok", "a_contract_session_is_incoherent_without_a_contract_phase ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib companion_adoption_tests"
          timeout_secs: 1200
          stdout_contains: ["restart_adopts_both_sessions_each_into_its_slot ... ok", "a_dead_writer_after_restart_leaves_the_live_stage_session_untouched ... ok", "a_dead_stage_session_after_restart_keeps_the_live_writer_tracked ... ok", "a_requeued_stage_restarts_beside_its_live_writer ... ok", "repair_never_links_stage_session_to_the_writer ... ok", "a_recordless_contract_agent_is_registered_in_the_writer_slot ... ok", "second_live_writer_escalates_adoption ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::session_registry::tests::adoption_tests"
          timeout_secs: 1200
          stdout_contains: ["a_recordless_contract_agent_is_found_by_its_tracking_key ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::contract_budget"
          timeout_secs: 1200
          stdout_contains: ["a_dead_writer_below_budget_is_charged_and_requeued ... ok", "a_dead_writer_at_budget_waits_for_a_human ... ok", "a_dead_writer_that_froze_requeues_uncharged ... ok", "a_writer_that_handed_off_is_continued_uncharged ... ok", "a_manual_mode_dead_looking_writer_below_budget_is_requeued_uncharged ... ok", "a_dead_writer_on_a_blocked_stage_remains_blocked_uncharged ... ok", "a_dead_unfrozen_writer_routed_to_handoff_is_charged ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib freeze_refusal"
          timeout_secs: 1200
          stdout_contains: ["the_fourth_refusal_retires_the_writer_and_escalates ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::human_review"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib writer_takedown"
          timeout_secs: 1200
          stdout_contains: ["a_stage_session_takedown_leaves_the_writer ... ok", "a_parked_stage_keeps_no_writer ... ok", "a_writer_at_its_ceiling_is_continued_uncharged ... ok", "a_verdict_retires_both_sessions ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib handoff::generator"
          timeout_secs: 1200
          stdout_contains: ["a_continuation_skips_the_contract_writers_handoff ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::completion_handler"
          timeout_secs: 1200
          stdout_contains: ["a_completed_stage_kills_a_writer_that_outlived_its_retirement ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::attach"
          timeout_secs: 1200
          stdout_contains: ["the_stage_session_is_picked_over_a_newer_contract_writer ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::test_jobs"
          timeout_secs: 1200
          stdout_contains: ["a_running_contract_writer_is_an_agent_of_the_stage ... ok", "a_live_contract_writer_keeps_the_stages_tests ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib recover_hung"
          timeout_secs: 1200
          stdout_contains: ["hung_writer_is_replaced_not_stage ... ok", "a_hung_stage_session_leaves_the_writer_alone ... ok", "a_writer_report_below_the_escalation_line_only_warns ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::crash"
          timeout_secs: 1200
          stdout_contains: ["crashed_writer_never_blocks_the_stage ... ok", "crashed_stage_session_keeps_writer ... ok", "a_contract_writers_exit_is_never_redelivered_as_a_crash ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::monitor"
          timeout_secs: 1200
          stdout_contains: ["a_terminal_writer_named_by_contract_session_raises_session_ended ... ok", "a_vanished_writer_raises_session_ended_and_no_crash ... ok", "a_silent_writer_is_reported_from_its_own_heartbeat ... ok", "contract_heartbeat_path_has_contract_stem ... ok", "writer_heartbeat_never_overwrites_stage_heartbeat ... ok", "a_writers_heartbeat_reaches_its_own_record ... ok", "watcher_forgets_a_retired_writer_heartbeat ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::submit::quiet"
          timeout_secs: 1200
          stdout_contains: ["a_live_contract_writer_is_writing ... ok", "a_retired_or_dead_contract_writer_is_not_writing ... ok", "a_writer_out_blocks_settling ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::hook::idle_stop"
          timeout_secs: 1200
          stdout_contains: ["a_companion_writer_is_blocked_by_its_own_heartbeat ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test idle_stop_writer_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::verify::timing"
          timeout_secs: 1200
          stdout_contains: ["a_live_contract_writer_refuses_and_is_named ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib models::stage::phases"
          timeout_secs: 1200
          stdout_contains: ["phase_is_contract_while_writer_beside_stage_session ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::stage_store"
          timeout_secs: 1200
          stdout_contains: ["retiring_the_writer_opens_the_executing_phase ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib status::attention_model"
          timeout_secs: 1200
          stdout_contains: ["is_contract_phase_follows_the_writer_not_the_session_kind ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib status::data"
          timeout_secs: 1200
        - command: "bash loom-hooks/tests/post-tool-use-judge-heartbeat.sh"
          timeout_secs: 300
        - command: "bash loom-hooks/tests/session-start-heartbeat-escaping.sh"
          timeout_secs: 300
        - command: "bash loom-hooks/tests/heartbeat-protocol.sh"
          timeout_secs: 300
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200

    - id: doctrine
      name: "Doctrine: units, companion contract writer, claims, regenerated paths and one-stage plans on every surface"
      summary: "Rewrites the plan-writer skill and references, the orchestration skill, the README, the contract and stage signal text and their pin tests to teach units, the companion contract writer, claims and waive, regenerated paths and the one-stage plan form."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["contract-beside", "contract-freeze", "contract-guard", "units-verify", "plan-claims", "regenerated-merge", "single-stage", "stage-start-claims", "contract-liveness"]
      dependency_why:
        contract-beside: "its text quotes the companion writer session that a stage session works beside, started with the stage session in the stage worktree"
        contract-freeze: "its text quotes the refusal a contract writer reads when a contract does not build at the base"
        contract-guard: "its text quotes the commit refusal on contract and harness paths"
        units-verify: "its text quotes the unit rules and the warning texts that stage's verify prints"
        plan-claims: "its text quotes the claim errors and the consumers bucket that loom plan verify prints"
        regenerated-merge: "its text quotes the merge that regenerates the declared paths by running their command"
        single-stage: "its text quotes the one-stage plan form that the plan template must pass"
        stage-start-claims: "its text quotes the units section of the stage signal and the loom stage units amend command"
        contract-liveness: "its text quotes the companion writer session that a stage session works beside and the way it ends at the freeze"
      description: |
        Rewrite the doctrine of this plan's code stages onto every surface that teaches it: units replace the worker table, the contract writer works beside the implementers, claims and waive replace the foundation worker, regenerated paths force no stage edge, and a plan with exactly one standard stage has no integration-verify stage. Decisions D1 to D5 of the stage design and common.md of doc/plans/briefs/compiled-plans (section "Stage doctrine"). Read it, then your own brief. Every worker reads its sentinels again at the stage base (plan 1's doctrine stage and the agy plan move lines), anchors by sentinel phrase and never by line number, and reports a sentinel that moved or vanished. Plan 1's doctrine may already have removed some retired phrases: the acceptance rg checks for the retired phrases were each read to fail at 3d7d3271f, so the criterion of a phrase plan 1 removed already passes and needs no action.
        Cost removed and added: no code changes; the surfaces teach what stages contract-beside to stage-start-claims built, so a planner writes units, claims and waive and a stage session staffs from the units section of its signal. The orchestration skill gains about 830 bytes (units and contract writer text), so its byte ceiling is raised to its measured size; the template ceiling is set to its measured size.
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        PUBLIC SURFACE (the contract session writes loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs, a test module the contract session declares in loom/src/orchestrator/signals/mod.rs; it reads surfaces by include_str! and the test_prose consts and names no symbol of a code stage): the needles listed in the contracts below. Pinned literals every worker keeps and w6-pins asserts: "Tier every row downward." is replaced by "Start every unit on the floor lane."; "Bundle within a tier, split across tiers.", "A haiku brief settles four things.", "gpt-6.3-astra", "Route a review round's fixes to ONE worker", "share a design decision" (template, orchestration skill, SKILL.md, authoring-detail.md, lead-engineer agent, README), "waves of at most three" (parallelization.md), "lets the daemon complete the stage while the session that waited keeps waiting" (SKILL.md, v2-contracts.md), "loom project detect", "references/v2-contracts.md", the heading "5. What completion enforces in v2", "assertion statement", "loosens", "loom hook reviewer-brief", "### Explore first", "Implement nothing", "must fail now".

        Workers:

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | w1-skill | plan-writer SKILL.md: sections 2 to 6, the checklist, the v2 field table and the reference table row (about 30 min) | codex sol (why: operator's lane choice; 26 rows in one file near its line limit, with literals pinned by tests that must survive) | skills/loom-plan-writer/SKILL.md | literals pinned by w6; sentinels read again at the stage base | doc/plans/briefs/compiled-plans/doctrine/w1-skill.md |
        | w2-refs-plan | v2-contracts, plan-template, bookend-stages, verification-rules (about 30 min) | codex sol (why: operator's lane choice; plan-template.md must pass the worktree build of loom plan verify; 36 KB v2-contracts.md with 12 rows) | skills/loom-plan-writer/references/v2-contracts.md, skills/loom-plan-writer/references/plan-template.md, skills/loom-plan-writer/references/bookend-stages.md, skills/loom-plan-writer/references/verification-rules.md | template brief paths doc/plans/briefs/<slug>/w1-core.md and w2-tests.md read by w6 | doc/plans/briefs/compiled-plans/doctrine/w2-refs-plan.md |
        | w3-refs-rest | authoring-detail, parallelization, stage-sizing, grounding-protocols, codex-implementers, sandbox: worker tables become unit blocks; the new conversion reference (about 30 min) | agy neon (why: operator's lane choice) | skills/loom-plan-writer/references/authoring-detail.md, skills/loom-plan-writer/references/parallelization.md, skills/loom-plan-writer/references/stage-sizing.md, skills/loom-plan-writer/references/grounding-protocols.md, skills/loom-plan-writer/references/codex-implementers.md, skills/loom-plan-writer/references/sandbox.md, skills/loom-plan-writer/references/converting-worker-tables.md | lane haiku lines counted by w6 (P and A); the conversion reference pasted whole from the brief | doc/plans/briefs/compiled-plans/doctrine/w3-refs-rest.md |
        | w4-runtime-doc | orchestration skill, CLAUDE.md.template, lead-engineer agent, README, one sentence of the three pressure texts (about 30 min) | codex sol (why: operator's lane choice; byte ceilings with 4 bytes of room on the template and none on the skill; the literal share a design decision pinned on six surfaces) | skills/loom-orchestration/SKILL.md, CLAUDE.md.template, agents/loom-lead-engineer.md, README.md, commands/pressure.md, codex/skills/pressure/SKILL.md, loom/src/pressure/agy_review.md | 40 frozen template lines stay; sizes measured by w6 | doc/plans/briefs/compiled-plans/doctrine/w4-runtime-doc.md |
        | w5-signal-text | text constants of the contract signal, stage signal and merge signal; two skills (about 25 min) | agy neon (why: operator's lane choice) | loom/src/orchestrator/signals/contract/rules.rs, loom/src/orchestrator/signals/contract.rs, loom/src/orchestrator/signals/v2_section.rs, loom/src/orchestrator/signals/merge.rs, skills/loom-dead-code-check/SKILL.md, skills/loom-swift/SKILL.md | string literals and one new branch of v2_section.rs, given whole in the brief; cargo check of its crate part | doc/plans/briefs/compiled-plans/doctrine/w5-signal-text.md |
        | w6-pins | pin tests, byte ceilings, tests that assert retired text (about 30 min) | codex sol (why: operator's lane choice; iterates on failing pins that read surfaces five other workers wrote, and sets ceilings from measured sizes) | loom/tests/routing_guidance_contracts.rs, loom/tests/planning_guidance_contracts.rs, loom/src/orchestrator/signals/tests_size.rs, loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs, loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs, loom/src/orchestrator/signals/tests_doctrine_prefixes.rs, loom/src/orchestrator/signals/tests_doctrine_v2.rs, loom/src/orchestrator/signals/contract_tests.rs, loom/src/orchestrator/signals/tests_merge.rs, loom/src/orchestrator/signals/v2_section_tests.rs, loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs | wave 2, after w1 to w5; the frozen contract file is read only | doc/plans/briefs/compiled-plans/doctrine/w6-pins.md |

        CONVERSION REFERENCE (decision V6 of common.md): w3-refs-rest creates skills/loom-plan-writer/references/converting-worker-tables.md with the text its brief gives whole, and w1-skill names it in the reference table of SKILL.md. It is the one skill file that describes a worker table, on purpose; it holds none of the retired phrases, and no worker rewrites it to the unit wording. The error of loom plan verify for a standard stage without units names this path: nobody renames the file.
        FOUNDATION (main agent, before any spawn): in loom/src/orchestrator/signals/mod.rs check that the cfg(test) module line for compiled_plans_doctrine_contract_tests stands beside the other contract test modules (the contract session added it with its frozen file; add the line only if it is missing, and never write the contract file); nothing else.
        WAVES: wave 1, in one message: w1-skill, w2-refs-plan, w4-runtime-doc (codex units), w3-refs-rest, w5-signal-text (agy units). No worker runs a build in wave 1 except w5 (cargo check of the crate). Wave 2: w6-pins (codex unit) after all five return, because its needles read their output. Native rows are units started with loom subagents start (--provider codex --model gpt-6.2-sol for codex units, --provider agy --model gemini-4-neon for agy units, --effort high), each with its brief's absolute path in this worktree (doc/plans/briefs/compiled-plans/doctrine/<worker>.md). One background loom subagents watch covers the wave's units. When a wave returns, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's brief or prompt file and every Claude worker's prompt. The contract session froze its file before your session started (rule 14 of common.md).
        INVARIANTS: every example on every surface is given for three ecosystems at least (a regenerated web bundle web/dist/** by bun run build, a generated API client under clients/ or a Go package by go generate ./..., a lockfile such as Cargo.lock, uv.lock or bun.lock; unit checks pytest tests/store/test_load.py, go test ./store/..., bun test store/load.test.ts, cargo test --lib store::load); no pinned literal is lost; a retired phrase is absent from skills/, agents/, CLAUDE.md.template, AGENTS.md.template and loom/src/orchestrator/signals/ outside test files; no ceiling is above its measured size and the stable prefix ceilings stay (no worker edits stable or semi-stable text); plan-template.md passes the worktree's own loom plan verify (the pin test runs the built binary); units, companion writer, claims and waive, regenerated paths and one-stage plans read the same on every surface; the 40 frozen template lines stay; no path under another plan's briefs is written on any surface.
        INTEGRITY: rewritten tests: worked_examples_carry_haiku_rows (it counted Tier tables; it counts lane haiku unit blocks, 1 and 2) and plan_writer_states_the_routing_rules (its first needle) in loom/tests/routing_guidance_contracts.rs; template_skeleton_carries_implements_and_verifies in loom/tests/planning_guidance_contracts.rs (plan path PLAN-feature-a.md, an empty file at each brief path); claude_md_template_stays_under_its_size_ceiling and orchestration_skill_stays_under_its_size_ceiling in tests_size.rs and byte_caps_hold in delegation_doctrine_contract_tests.rs (ceilings set to measured sizes; the orchestration ceiling rises by the added text); floor_lanes_name_luna_and_helium_with_a_stated_reason and plan_writer_surfaces_state_the_shape_and_worker_rules of plan 1's tail_shape_doctrine_contract_tests.rs (the plan-writer needles read the unit wording); any other test found by rg -F over loom/src and loom/tests for a retired phrase (w6-pins edits the owned files and reports the rest). All owned by w6-pins. Deleted: none.
        MEMORY: record mistakes, decisions and surprises with loom memory immediately, subagents too; never Claude Code auto-memory.
      files:
        - "skills/loom-plan-writer/SKILL.md"
        - "skills/loom-plan-writer/references/v2-contracts.md"
        - "skills/loom-plan-writer/references/plan-template.md"
        - "skills/loom-plan-writer/references/bookend-stages.md"
        - "skills/loom-plan-writer/references/verification-rules.md"
        - "skills/loom-plan-writer/references/authoring-detail.md"
        - "skills/loom-plan-writer/references/parallelization.md"
        - "skills/loom-plan-writer/references/stage-sizing.md"
        - "skills/loom-plan-writer/references/grounding-protocols.md"
        - "skills/loom-plan-writer/references/codex-implementers.md"
        - "skills/loom-plan-writer/references/sandbox.md"
        - "skills/loom-plan-writer/references/converting-worker-tables.md"
        - "skills/loom-orchestration/SKILL.md"
        - "CLAUDE.md.template"
        - "agents/loom-lead-engineer.md"
        - "README.md"
        - "commands/pressure.md"
        - "codex/skills/pressure/SKILL.md"
        - "loom/src/pressure/agy_review.md"
        - "loom/src/orchestrator/signals/contract/rules.rs"
        - "loom/src/orchestrator/signals/contract.rs"
        - "loom/src/orchestrator/signals/v2_section.rs"
        - "loom/src/orchestrator/signals/merge.rs"
        - "skills/loom-dead-code-check/SKILL.md"
        - "skills/loom-swift/SKILL.md"
        - "loom/tests/routing_guidance_contracts.rs"
        - "loom/tests/planning_guidance_contracts.rs"
        - "loom/src/orchestrator/signals/tests_size.rs"
        - "loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_prefixes.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_v2.rs"
        - "loom/src/orchestrator/signals/contract_tests.rs"
        - "loom/src/orchestrator/signals/tests_merge.rs"
        - "loom/src/orchestrator/signals/v2_section_tests.rs"
        - "loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/mod.rs"
        - "loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs"
      artifacts:
        - "loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs"
        - "skills/loom-plan-writer/references/converting-worker-tables.md"
      wiring:
        - source: "loom/src/orchestrator/signals/mod.rs"
          pattern: "compiled_plans_doctrine_contract_tests"
          literal: true
          description: "the contract test module is registered with the other doctrine contract modules"
        - source: "loom/tests/planning_guidance_contracts.rs"
          pattern: "PLAN-feature-a.md"
          literal: true
          description: "the pin test verifies the template under the plan name its brief bundle uses"
      contracts:
        - id: units-replace-worker-tables
          file: loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs
          test: orchestrator::signals::compiled_plans_doctrine_contract_tests::units_replace_worker_tables
          scenario: 'Preconditions of every scenario: the surfaces are read through include_str! constants and the super::test_prose consts (CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL, collapse_whitespace); no function with an early return runs, so no state is set up, and no needle names a symbol of a code stage of this plan. skills/loom-plan-writer/SKILL.md and references/authoring-detail.md each hold "units:" and "lane: haiku" inside a yaml fence and lack "Files owned | Shared context" and "TABLE naming every worker".'
          rejects: 'a skill that keeps the worker table beside units'
        - id: lane-why-rule-is-taught
          file: loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs
          test: orchestrator::signals::compiled_plans_doctrine_contract_tests::lane_why_rule_is_taught
          scenario: 'Preconditions of every scenario: the surfaces are read through include_str! constants and the super::test_prose consts (CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL, collapse_whitespace); no function with an early return runs, so no state is set up, and no needle names a symbol of a code stage of this plan. SKILL.md holds "above the floor" with "why", and "codex luna" with "mechanical"; it lacks "Every row starts at haiku".'
          rejects: 'a Tier cell kept as the only home of the reason'
        - id: claims-replace-foundation-worker
          file: loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs
          test: orchestrator::signals::compiled_plans_doctrine_contract_tests::claims_replace_foundation_worker
          scenario: 'Preconditions of every scenario: the surfaces are read through include_str! constants and the super::test_prose consts (CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL, collapse_whitespace); no function with an early return runs, so no state is set up, and no needle names a symbol of a code stage of this plan. SKILL.md and references/grounding-protocols.md hold "waive" and "loom stage units amend"; both lack "is a FOUNDATION STEP" and "a foundation step within".'
          rejects: 'the foundation worker still taught'
        - id: regenerated-paths-are-taught
          file: loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs
          test: orchestrator::signals::compiled_plans_doctrine_contract_tests::regenerated_paths_are_taught
          scenario: 'Preconditions of every scenario: the surfaces are read through include_str! constants and the super::test_prose consts (CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL, collapse_whitespace); no function with an early return runs, so no state is set up, and no needle names a symbol of a code stage of this plan. SKILL.md and references/v2-contracts.md hold "regenerated" with "web/dist", with "uv.lock" or "Cargo.lock", and with "go generate" or "openapi"; neither holds "no stage owns a ledger on".'
          rejects: 'a one ecosystem example or the old per stage rebuild text'
        - id: contract-writer-works-beside
          file: loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs
          test: orchestrator::signals::compiled_plans_doctrine_contract_tests::contract_writer_works_beside
          scenario: 'Preconditions of every scenario: the surfaces are read through include_str! constants and the super::test_prose consts (CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL, collapse_whitespace); no function with an early return runs, so no state is set up, and no needle names a symbol of a code stage of this plan. the contract signal rules constant (contract/rules.rs, read as include_str!) lacks "implementation session after"; v2_section.rs lacks "A contract session wrote" and holds "do not wait for the writer" and "works beside you in this"; references/v2-contracts.md lacks "starts the implementation" and holds "companion".'
          rejects: 'the serial contract phase text'
        - id: one-stage-plan-needs-no-iv
          file: loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs
          test: orchestrator::signals::compiled_plans_doctrine_contract_tests::one_stage_plan_needs_no_iv
          scenario: 'Preconditions of every scenario: the surfaces are read through include_str! constants and the super::test_prose consts (CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL, collapse_whitespace); no function with an early return runs, so no state is set up, and no needle names a symbol of a code stage of this plan. SKILL.md and references/bookend-stages.md hold "exactly one standard stage"; SKILL.md lacks "integration-verify   (ALWAYS" and "Bookends ordered".'
          rejects: 'integration-verify still taught as always present'
        - id: stage-session-staffs-from-units
          file: loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs
          test: orchestrator::signals::compiled_plans_doctrine_contract_tests::stage_session_staffs_from_units
          scenario: 'Preconditions of every scenario: the surfaces are read through include_str! constants and the super::test_prose consts (CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL, collapse_whitespace); no function with an early return runs, so no state is set up, and no needle names a symbol of a code stage of this plan. skills/loom-orchestration/SKILL.md holds "units section" and lacks "With an `EXECUTION PLAN`"; agents/loom-lead-engineer.md holds "units section" and "share a design decision".'
          rejects: 'skills that still read a plan worker table'
        - id: conversion-reference-states-its-rules
          file: loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs
          test: orchestrator::signals::compiled_plans_doctrine_contract_tests::conversion_reference_states_its_rules
          scenario: 'The file skills/loom-plan-writer/references/converting-worker-tables.md is read at run time with std::fs::read_to_string from the parent directory of CARGO_MANIFEST_DIR (never include_str!, which would not compile before worker w3-refs-rest writes the file; at the freeze the read panics, which is the red outcome). With whitespace collapsed it holds "Never guess an order", "ask the author", "IN_PROGRESS-", "loom plan verify --strict", "Remove the table", "Never widen", "the diff" and "Do not commit"; it holds "pytest", "bun test" and "go test"; it lacks "Files owned | Shared context". PLAN_WRITER_SKILL holds "references/converting-worker-tables.md". No function with an early return runs.'
          rejects: 'a reference that lets a session write an order the plan does not state, converts a running plan, hides a finding by widening files, or gives its example for one ecosystem; a reference the skill never names'
        - id: verify-names-an-existing-reference
          file: loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs
          test: orchestrator::signals::compiled_plans_doctrine_contract_tests::verify_names_an_existing_reference
          scenario: 'crate::plan_check::report::verify_text(None, Path::new("PLAN.md"), text) over an inline version 2 plan in a Python flavour (files src/store/*.py, runner pytest) whose one standard stage has a summary, acceptance, one contract and no units. Precondition: the other fields of the plan are valid, so schema validation reaches the unit rules. One entry of report.errors holds "/loom-plan-writer" and a token that starts with "references/" and ends with ".md". The file skills/loom-plan-writer/ followed by that token exists (checked at run time from the parent directory of CARGO_MANIFEST_DIR) and PLAN_WRITER_SKILL holds the token. verify_text and the error text exist at the stage base, built by stage units-verify; at the freeze the contract is red because the file does not exist.'
          rejects: 'an error that sends the author to a file the skill does not ship or never names'
      before_stage:
        - command: "test -f loom/src/orchestrator/signals/units_section.rs"
          description: "stage stage-start-claims built the units section the doctrine quotes"
      after_stage:
        - command: "rg -qF 'units section' skills/loom-orchestration/SKILL.md"
          description: "the orchestration skill staffs from the units section of the signal"
        - command: "test -f loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs"
          description: "the contract file exists"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib compiled_plans_doctrine_contract_tests'
          timeout_secs: 1200
          stdout_contains: ["units_replace_worker_tables ... ok", "lane_why_rule_is_taught ... ok", "claims_replace_foundation_worker ... ok", "regenerated_paths_are_taught ... ok", "contract_writer_works_beside ... ok", "one_stage_plan_needs_no_iv ... ok", "stage_session_staffs_from_units ... ok", "conversion_reference_states_its_rules ... ok", "verify_names_an_existing_reference ... ok"]
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib plan_writer_references_are_embedded'
          timeout_secs: 1200
          stdout_contains: ["plan_writer_references_are_embedded ... ok"]
        - command: 'cargo test --manifest-path loom/Cargo.toml --test routing_guidance_contracts'
          timeout_secs: 1200
          stdout_contains: ["worked_examples_carry_haiku_rows ... ok", "plan_writer_states_the_routing_rules ... ok"]
        - command: 'cargo test --manifest-path loom/Cargo.toml --test pressure_gate_policy_contracts'
          timeout_secs: 1200
        - command: 'cargo test --manifest-path loom/Cargo.toml --test planning_guidance_contracts template_skeleton'
          timeout_secs: 1200
          stdout_contains: ["template_skeleton_carries_implements_and_verifies ... ok"]
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size'
          timeout_secs: 1200
          stdout_contains: ["claude_md_template_stays_under_its_size_ceiling ... ok", "orchestration_skill_stays_under_its_size_ceiling ... ok"]
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::delegation_doctrine_contract_tests'
          timeout_secs: 1200
          stdout_contains: ["byte_caps_hold ... ok"]
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::'
          timeout_secs: 1200
          stdout_contains: ["every_stage_prefix_states_the_refused_commit_rule ... ok", "byte_caps_hold ... ok", "an_unfrozen_stage_is_told_its_writer_works_beside_it ... ok"]
        - command: 'cargo test --manifest-path loom/Cargo.toml --test maintainability'
          timeout_secs: 1200
        - command: 'cargo test --manifest-path loom/Cargo.toml --test layering_contracts'
          timeout_secs: 1200
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''Every row of a worker table'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''TABLE naming every worker'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''Files owned | Shared context'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''Worker-table example:'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''Hierarchical worker table'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''Include a file-ownership'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''wave tables say'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''Every row starts at haiku'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''scan for `EXECUTION PLAN`'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''With an `EXECUTION PLAN`'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''assign it to a FOUNDATION'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''beside the foundation worker'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''FOUNDATION worker that finishes'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''A compile-order dependency'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''exclusively owns every pre-existing'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''goes to a foundation member'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''before any implementation'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''implementation session after'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''The implementation session'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''A contract session wrote'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''contract session writes them'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''The contract session writes'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''starts the implementation'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''one costs contract-session'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''frozen before implementation'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''Contract session: write the'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''no stage owns a ledger on'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''integration-verify   (ALWAYS'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''after all feature stages'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''Bookends ordered'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''IV runs the full suite'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''Integration-verify lists'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''### Integration Verification'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''from every implementation'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''Every contract test must fail now'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -g "!*tests*" -g "!*_tests.rs" -- ''Every contract must fail now'' skills agents CLAUDE.md.template AGENTS.md.template loom/src/orchestrator/signals'
          exit_code: 1
        - command: 'rg -F -- ''separate contract session'' README.md'
          exit_code: 1

    - id: integration-verify
      name: "Integration Verification"
      summary: "Confirms on the merged tree that the contract writer starts beside the implementers and freezes at the base, that units, claims, regenerated paths and one-stage plans verify and run as the plan says, that the whole suite, lint, docs and web tests pass, and that reviewers found nothing open."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-concurrency", "loom-security-audit"]
      working_dir: "."
      dependencies: ["doctrine"]
      description: |
        Final verification of doc/plans/execution-rebuild/PLAN-compiled-plans.md (IN_PROGRESS- once running). Verify FUNCTIONAL INTEGRATION, not only tests passing. NEVER Claude Code auto-memory.
        Use parallel subagents and skills to maximize performance.
        CONTEXT: read the plan (its Overview, Decisions and stage sections, by line range), doc/plans/briefs/compiled-plans/common.md, loom memory show --all, and the knowledge sections the plan cites. This stage runs at the repository root; every cargo command takes --manifest-path loom/Cargo.toml.
        GATE: the daemon running this plan is the installed binary, which predates this plan. Follow the stage signal's own gate text for this stage: the daemon starts the gate with the session, after a fix only what failed runs again, and one confirming run executes every check on the final tree.
        BUILD AND TEST (zero tolerance; nothing is pre-existing): every acceptance command below, through loom check integration-verify.
        CODE REVIEW: parallel loom-code-reviewer subagents. (1) concurrency with the loom-concurrency skill: two sessions on one stage (the companion map against the stage admission lock, adoption and coherence per kind after a daemon restart, exit, crash and hang routing of the writer, the handover that retires the writer alone), the freeze job beside a worktree the implementers write in (the bytes read are the bytes run and the bytes bound; a bound file that moves voids the freeze), the regeneration outside the merge lock against two stages merging at once and a target that moves, the unit-claims record under the admission lock against an amend and a daemon restart, the quiet predicate with a live writer. (2) security with the loom-security-audit skill: writer-authored code run in the base checkout under confinement and its separation from the checkout loom check --at-base keeps; loom's own git never reads the .git of the regeneration checkout, which the declared commands can write; plan-supplied regeneration commands taken from the init snapshot and never from the live plan file, with the network denied, and refused when unconfined; the commit guard and the write-deny as the separation between the party that writes a test and the party that must pass it, with what stays uncovered for native units stated in the doctrine; session-supplied owns, creates and changes in the amend, validated daemon-side; plan text (unit ids, paths, symbols, why, reason) printed in verify messages, the signal and refusals with control characters stripped; no pattern compiled from plan text without escaping; the unit-claims directory with no symlink followed. (3) doctrine against code: every key, command, flag, message and section name the skills, the template, the signal and the README give exists with that spelling in the worktree's build (cargo run --quiet --manifest-path loom/Cargo.toml -- <subcommand> --help; the plan template verified by the worktree's build); every example of a command, a path or a symbol on a generic surface is given for at least three ecosystems; no surface still teaches the worker table, the foundation worker, or a contract session that finishes before the implementers start (skills/loom-plan-writer/references/converting-worker-tables.md describes a worker table on purpose: it is the conversion of decision V6, and the reviewer checks it against the unit rules the worktree build enforces). (4) one reviewer walks the plan-time checks through a single-package project in another language (a Python service with pytest, a Go module) built as a temporary git repository: what the worktree's loom plan verify reports for a brief naming a missing path, a changed symbol with an unowned caller, a waived caller, a regenerated lockfile listed in files, and a one-stage plan; and drives the stage-start check with the real claim functions over a fixture stage of that project. Fix or dispute every finding; never defer one.
        SEAM TEST (write it first, before the reviewers start; the whole-suite criterion names it, so the first gate run fails on that name until it exists): the freeze of a companion writer passes two checks that two sibling stages built, the owner check of the relay inbox (contract-beside, require_owner in loom/src/orchestrator/core/inbox_drain/apply.rs) and the submission check (contract-freeze, loom/src/stage_service/contracts.rs), and neither stage's gate could see the other's. Create loom/src/orchestrator/core/inbox_drain/tests_companion_freeze.rs with its #[cfg(test)] mod line in loom/src/orchestrator/core/inbox_drain.rs and one test, a_companion_writers_freeze_passes_the_whole_relay, built on inbox_drain/test_support.rs: an executing version 2 stage whose session is a running Stage session and whose unit_record.contract_session is a running Contract session, a worktree with one contract file and one changed file outside the contracts, no freeze record; the writer relays a freeze whose head is the stage's merge base and whose tree_digest is host_verify::digest::freeze_digest of that worktree; one drain settles it as applied and a Freeze job of the writer is recorded; the same request from the Stage session is refused, and so is one from a Contract session the stage does not name. A failure is a defect of one of the two checks: fix it there.
        SEAM TEST 2 (write it with the first; the whole-suite criterion names it too): stage-start-claims tested the amend with an injected tree and fake claim functions, because the real ones were stubs beside it. Create loom/src/orchestrator/core/inbox_drain/tests_unit_amend_seam.rs with its #[cfg(test)] mod line in loom/src/orchestrator/core/inbox_drain.rs and one test, an_amend_over_a_real_repository_releases_the_unit: a temporary git repository whose work directory is .loom/work, a stage whose worktree id differs from its stage id, that worktree registered under .worktrees with a committed Python file holding load_orders, a plan and a brief as committed inputs, a unit whose changes names load_order (no hit); run_once records it Held; apply_amend, the function that reads the real tree, called with changes load_orders answers unit <id> released and the record on disk says Resolved; with changes load_orderz it stays Held. A failure is a defect of the amend, the check or the claim functions: fix it there.
        SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; resolve each one implemented with loom memory resolve <id> --outcome implemented --reason <what changed>; leave the rest pending.
        FUNCTIONAL: this stage's session and its gate run the installed loom, which predates this plan; the acceptance entries prove each stage's change through the contract tests they name and through cargo run of the worktree's binary. Do not look for units, the claims record or a companion session in this stage's own run. Record in loom memory which acceptance entries ran and how each ended.
        LINE COUNT (a report of numbers with no pass or fail, so it is a step of this session and no acceptance entry): the plan reports lines added and deleted outside tests, per stage, and no size bar binds it. From the worktree root run: for s in compiled-skeleton contract-beside contract-freeze contract-guard units-verify plan-claims regenerated-merge single-stage stage-start-claims contract-liveness doctrine; do m=$(git log --first-parent --merges -E --grep="^Merge loom/$s into" --format=%H | head -1); test -n "$m" || { echo "$s: no merge found"; continue; }; git diff --no-renames --numstat "$m^1" "$m" -- loom/src loom-hooks skills agents web/src CLAUDE.md.template README.md | awk -F'\t' -v s="$s" '$1!="-"{n=split($3,p,"/");t=0;for(i=1;i<=n;i++){c=p[i];sub(/\.[^.]*$/,"",c);if((c=="tests"||c ~ /^tests_/||c ~ /^test_/||c ~ /_tests$/)&&c!="impact_tests"&&c!="wiring_tests"&&c!="zero_tests")t=1} if(t){ta+=$1;td+=$2}else{a+=$1;d+=$2}} END{print s": outside tests: added",a+0,"deleted",d+0,"| tests: added",ta+0,"deleted",td+0}'; done. For each stage id the most recent merge of that name is this plan's (earlier plans merged a doctrine stage too, and theirs is older); the diff of a merge against its first parent is what that stage added and deleted. The awk applies the test-path rule of loom/tests/maintainability/scanner.rs (is_test_path) to every path. Record the eleven lines with loom memory note and state them and their sum in your final message. Do not fail the stage on the numbers.
        LATER PLANS (a report, no acceptance entry: a criterion that reads the plans directory draws a verify warning, and those files change before they run): the two later plans of the program carry their units as commented YAML behind the marker written here inside a sentence, #after-plan-3# . For each of doc/plans/execution-rebuild/PLAN-native-units-and-admission.md and doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md that exists: copy it into $LOOM_SCRATCH_DIR, remove the marker from the start of every line that carries it, and run the worktree's build on the copy: cargo run --quiet --manifest-path loom/Cargo.toml -- plan verify <copy>. Outside the repository the claim checks and the brief inputs are skipped, so the run judges the unit form alone. An error or warning about a unit, a lane, a fact, an owns entry or after is a finding: either the rule of stage units-verify refuses a form those plans use, or the plan file needs the change before it runs. Record each with loom memory note and state the result for both files in your final message.
        CONVERSION (a report and no acceptance entry: it is one run of one session over one fixture): decision V6 gives a plan written with worker tables a conversion that a session carries out by following skills/loom-plan-writer/references/converting-worker-tables.md. Spawn one loom-software-engineer subagent that has read nothing of this plan, with this prompt and nothing more: "Copy the directory loom/tests/fixtures/old-form-plan into $LOOM_SCRATCH_DIR and treat the copy as a project of its own; write nowhere else. From this worktree read skills/loom-plan-writer/references/converting-worker-tables.md and the sections of skills/loom-plan-writer/SKILL.md it names. Follow the reference on plans/PLAN-orders.md of the copy. Nobody can answer a question. Wherever the reference runs loom plan verify, run from this worktree: cargo run --quiet --manifest-path loom/Cargo.toml -- plan verify --strict <the plan file of the copy>. Report the path of the plan file, the last verify output, and the list the reference asks you to show." Outside a repository the claim checks and the brief inputs are skipped, so the run judges the unit form alone. Compare the result with five statements: (1) stage store carries three units whose ids are unique in the plan; the unit made from row W2 lists the unit made from W1 in after and the unit made from W3 lists the unit made from W2; the W2 unit is on lane sonnet with the why of its row; the table is gone from the description; (2) stage web carries no units and the report names it as a stage whose order the text leaves open; (3) stage export carries no units and the report holds a proposal and a question for it; (4) the last verify output names web and export as needing at least one unit and holds no error and no warning about store; (5) files, implementers, contracts and acceptance of every stage are unchanged (diff the copy against the fixture). A statement that fails is a finding against the reference text: fix the text and run the conversion once more with a fresh subagent. Record the five results with loom memory note and state them in your final message. What this shows: the text can be followed, and its result verifies, once, by one model on one small plan. It does not show that another model, a larger plan or a form of prose the fixture lacks converts right, and a passing verify does not show that an after is right.
        Record discoveries to loom memory for knowledge-distill, including any knowledge file contradicted by the tree: loom memory note "stale-knowledge: ...".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
          stdout_contains: ["a_companion_writers_freeze_passes_the_whole_relay ... ok", "an_amend_over_a_real_repository_releases_the_unit ... ok", "plan_with_units_waive_and_regenerated_parses ... ok", "an_unknown_lane_fails_naming_it ... ok", "an_unknown_fact_or_key_fails_naming_it ... ok", "a_stage_record_round_trips_its_units ... ok", "registrations_are_readable ... ok", "stage_session_starts_with_writer ... ok", "freeze_retires_writer_only ... ok", "dead_unfrozen_writer_replaced ... ok", "writer_owns_freeze_only_as_companion ... ok", "writer_question_parks_writer_only ... ok", "the_relay_owns_a_companion_writer ... ok", "freeze_binds_only_writer_files ... ok", "passes_on_worktree_fails_at_base_is_red ... ok", "build_failed_refused_with_base ... ok", "build_failed_red_without_base ... ok", "a_moved_bound_file_voids_the_freeze ... ok", "commit_before_freeze_touching_contract_refused ... ok", "commit_after_freeze_changing_frozen_file_refused ... ok", "unfrozen_check_does_not_pass ... ok", "standard_stage_needs_units ... ok", "luna_needs_mechanical ... ok", "astra_needs_why ... ok", "settled_above_floor_warns ... ok", "regenerated_path_forces_no_edge ... ok", "unit_owning_outside_files_fails ... ok", "path_ownership_follows_the_dependency_path ... ok", "regenerated_in_owns_fails ... ok", "no_worker_table_reader ... ok", "v1_plan_units_error ... ok", "later_plan_unit_blocks_verify ... ok", "old_form_plan_names_the_conversion ... ok", "brief_naming_a_missing_path_fails ... ok", "changes_symbol_without_a_hit_fails ... ok", "creates_symbol_existing_outside_owns_fails ... ok", "unowned_consumer_warns_and_strict_fails ... ok", "qualified_symbol_matches_files_holding_both ... ok", "too_common_name_notes_without_warning ... ok", "checks_read_head_not_the_working_tree ... ok", "regenerated_conflict_lands_without_resolver ... ok", "conflict_outside_globs_goes_to_resolver ... ok", "write_outside_declared_paths_fails ... ok", "failing_or_timed_out_command_leaves_conflict ... ok", "moved_target_invalidates_stored_tree ... ok", "no_command_runs_under_merge_lock ... ok", "plan::schema::tests::single_stage_contract_tests::one_standard_stage_plan_verifies_clean ... ok", "plan::schema::tests::single_stage_contract_tests::one_standard_stage_without_suite_or_dimensions_fails ... ok", "plan::schema::tests::single_stage_contract_tests::two_standard_stages_without_integration_verify_fail ... ok", "plan::schema::tests::single_stage_contract_tests::unit_check_suite_command_warns_in_every_standard_stage ... ok", "fs::stage_store::sole_standard_contract_tests::sole_stage_completion_confirms_once ... ok", "held_at_start_names_the_removed_symbol ... ok", "check_error_records_unchecked_and_the_stage_starts ... ok", "amend_releases_and_leaves_the_plan_untouched ... ok", "held_native_unit_refused_released_admitted ... ok", "record_survives_restart_cleared_by_reset ... ok", "signal_lists_a_held_unit ... ok", "coherence_never_relinks_to_writer ... ok", "unfrozen_writer_not_quiet ... ok", "restart_readopts_both ... ok", "hung_writer_routed_to_writer_path ... ok", "stage_session_takedown_leaves_the_writer ... ok", "units_replace_worker_tables ... ok", "lane_why_rule_is_taught ... ok", "claims_replace_foundation_worker ... ok", "regenerated_paths_are_taught ... ok", "contract_writer_works_beside ... ok", "one_stage_plan_needs_no_iv ... ok", "stage_session_staffs_from_units ... ok", "conversion_reference_states_its_rules ... ok", "verify_names_an_existing_reference ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --doc --workspace --all-features -- --test-threads=1"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "bun run --cwd web test"
          timeout_secs: 1800
        - command: "bun run --cwd web typecheck"
          timeout_secs: 900
        - command: "cargo run --quiet --manifest-path loom/Cargo.toml -- stage units --help"
          timeout_secs: 1800
          stdout_contains: ["show", "amend"]
        - command: 'test -f loom/src/plan/claims/symbols.rs || exit 1; rg -l "replaced by stage [a-z]" loom/src; test "$?" -eq 1'
          description: "no stub remains, and the search itself ran: rg ends with 1 when it finds nothing and with 2 when it cannot read a file; a stub's text names a stage id after the phrase; the one pin of the phrase without an id, in loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs, does not match"
      wiring:
        - source: "loom/src/orchestrator/core/provision_gate.rs"
          pattern: "unit_claims_check::run_once("
          literal: true
          description: "the pre-spawn gates run the unit claim check at stage start"
        - source: "loom/src/orchestrator/core/unit_claims_check.rs"
          pattern: "crate::plan::claims::resolve_claims"
          literal: true
          description: "the stage-start check binds the real claim functions"
        - source: "loom/src/orchestrator/core/stage_executor.rs"
          pattern: "needs_contract_writer("
          literal: true
          description: "the stage start launches the contract writer beside the stage session"
        - source: "loom/src/host_verify/freeze.rs"
          pattern: "FreezeCheckout::prepare("
          literal: true
          description: "the freeze job runs the contracts in the base checkout"
        - source: "loom/src/host_verify/wait.rs"
          pattern: "freeze_digest("
          literal: true
          description: "a session's freeze request is bound to the writer's files, not to the tree the implementers write"
        - source: "loom/src/orchestrator/core/inbox_drain/apply.rs"
          pattern: "matches_owner("
          literal: true
          description: "the relay inbox admits the companion writer's freeze"
        - source: "loom/src/stage_service/contracts.rs"
          pattern: "matches_any_attempt("
          literal: true
          description: "the freeze submission admits the companion writer"
        - source: "loom/src/orchestrator/core/inbox_drain/commit.rs"
          pattern: "guard_stage_commit("
          literal: true
          description: "a relayed stage commit passes the contract guard"
        - source: "loom/src/orchestrator/core/merge_handler/resolver_spawn.rs"
          pattern: "self.precompute_regeneration("
          literal: true
          description: "the resolver spawn loop regenerates before it spawns"
        - source: "loom/src/host_verify/child_results.rs"
          pattern: "is_sole_standard(work_dir, stage)"
          literal: true
          description: "the gate job confirms for the one stage of a one-stage plan"
        - source: "loom/src/orchestrator/core/event_handler/stage_takedown.rs"
          pattern: "contract_session"
          literal: true
          description: "a stage-session takedown reads the writer's id to leave it alone"
        - source: "loom/src/plan/schema/validation/v2_fields.rs"
          pattern: "push_unit_problems(metadata, errors)"
          literal: true
          description: "the version 2 rules end with the unit rules"
        - source: "loom/src/plan_check/report.rs"
          pattern: "claim_findings("
          literal: true
          description: "loom plan verify resolves the plan's claims"
        - source: "loom/src/orchestrator/signals/v2_section.rs"
          pattern: "append_units_section("
          literal: true
          description: "the stage signal renders the stage's units"
        - source: "loom/src/native_worker/admission.rs"
          pattern: "refuse_held_unit("
          literal: true
          description: "native admission refuses a held unit"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Records what this plan changed about the contract phase, units and claims in plans, regenerated paths at merge and one-stage plans in the knowledge base, and checks the README against the merged binary."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge; check the user docs. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; memories are compact summaries; keep code spot-reads narrow.
        START with loom memory pending --group (corrections, mistakes, decisions, other); read the plan's stage sections and the knowledge sections they touch.
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; read each command's output to confirm the heading matched. The plan names these as stale: architecture/contract-phase.md (the serial order of the contract session and the implementer; the tracking key), architecture/contract-collection.md (where a contract runs at the freeze), architecture/plan-lifecycle-and-fields.md ("Plan Version 2" and "What loom plan verify Rejects Before a Stage Runs": units, waive, regenerated, claims, the consumers bucket, the one-stage plan), conventions/plan-yaml-and-hooks.md (the worker-table rule), architecture/merge-flow.md (regeneration at merge), architecture/orchestrator-loop.md (two sessions on one stage), mistakes/sessions-and-liveness.md (its current-state pointers only; the history stays), architecture/stage-build-cache.md (the freeze checkout and its cache), patterns/subagent-hierarchy.md (worker tables). One addition, no replacement: architecture/signal-generation.md holds no text about units, so add a section there on the units section of the stage signal (append_units_section in loom/src/orchestrator/signals/units_section.rs) with loom knowledge update architecture/signal-generation; search for no section to rewrite. No correction: patterns/doctrine-cross-surface.md names the four ceiling constants of loom/src/orchestrator/signals/tests_size.rs and states no byte figure, so the ceilings this plan moves change nothing in it; leave it unless a stale-knowledge memory names a sentence of it. Mistake entries about worker tables and the serial contract phase stay: they are history.
        Then curate, current truth only outside the mistakes files: the unit schema and its rules (ownership within a stage and across stages that run side by side, lane facts, the provider rule); path and symbol claims, the matching rule and the consumers bucket; the stage-start check, the unit-claims record, the amend command and what is enforced for a held unit; the companion contract session and every site that reads it; the freeze at the base, its checkout and cache, the binding, the build_failed rule; the commit guard and the write-deny with what they do not cover; regenerated paths: the snapshot, the temporary checkout, the stored tree, the fall back to the resolver; the one-stage plan and its confirming run. Record as a mistake (what happened, why, prevention) the two findings of the authoring day: a plan-wide rule that no path is owned by two units refuses every plan with a skeleton stage, and a stage cannot rewrite its own plan file into a schema the installed binary does not know. TIER ROUTING: findings of about 40 lines or fewer go inline in the tier-1 file; larger ones via loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary plus link and loom knowledge annotate --blurb for a new topic. Prefer folding a finding into an existing topic.
        DOCS: README.md carries the doctrine stage's rows for units, waive, regenerated, claims, the contract writer and the one-stage plan; correct any that the merged binary contradicts. Lint with web/node_modules/.bin/markdownlint-cli2 README.md WITHOUT --fix; a non-zero exit with no "markdownlint-cli2 v" banner means the tool never ran.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
        - "web/node_modules/.bin/markdownlint-cli2 README.md"
        - "web/node_modules/.bin/markdownlint-cli2 README.md 2>&1 | rg -q 'markdownlint-cli2 v'"
      files: ["doc/loom/knowledge/**", "README.md"]
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-22: Claude opus, Codex gpt-6.3-astra, Agy gemini-4-carbon-high; 1 round, Agy review missing in round 1
