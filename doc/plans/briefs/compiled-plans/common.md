# Compiled Plans: Settled Decisions

Every brief of `doc/plans/execution-rebuild/PLAN-compiled-plans.md` rests on this file. Read it in full before your own brief. A decision here is settled: a worker that finds the tree contradicts one stops and reports, and changes nothing on its own. In the plan and its briefs "the stage base" is the commit the stage's worktree starts from. A statement labelled `at 3d7d3271f` was read at that commit, before the plans this one depends on existed: read the range again at the stage base before relying on it, and anchor every edit by symbol or sentinel phrase, never by line number.

This plan is the third of the execution-rebuild program (`doc/plans/execution-rebuild/index.md`, section "3. Compiled plans"). It makes a plan data that code checks, and it stops the contract writer from making the implementers wait. It carries the operator's decisions of 2026-12-20, recorded in that index; where a brief and those decisions differ, the decisions win and the brief is a defect.

It runs on the tree that `PLAN-agy-support`, plan 1 (`PLAN-tail-and-shape.md`) and plan 2 (`PLAN-verification-core.md`) leave, with their result installed by the operator. Nothing those plans build exists at 3d7d3271f. Section "Needs from earlier plans" lists each name this plan consumes, with the plan and stage that builds it.

## Measured starting point

Every figure comes from one installation (26 completed runs, most of them loom building loom) and from the plan files and briefs on its disk. The figures show where the cost lies. This plan's acceptance bars are structural, so they hold on any codebase.

| Fact | Value | Source |
| --- | --- | --- |
| Contract session, share of a standard stage | median 8 of 57 minutes, before any implementer starts; 32 minutes in one stage | `doc/evidence/execution-rebuild/measure-stage-time.md`, `design-contracts-repair.md` section 1 |
| Contracts frozen on a build failure in that stage | 16 of 19 | `contracts-freeze-diagnosis.md` sections 1 and 2 |
| Plan defects in one planning omissions log, about 665 entries classified | about 150 wrong claims about code, 120 unowned callers, tests or literals, 110 gates that cannot fail, 70 promises with no proof | `omissions-log-classes.md` section C |
| Standard stages on disk with no worker rows | 91 of 301 | `measure-plan-shape.md` |
| Dependency edges forced only by a registry, ledger, generated or documentation path | 8 of 37, in six plans | `measure-counterfactual-schedules.md` |
| Plans with one implementation stage | 39 of 110 | `measure-plan-shape.md` |
| Integration-verify wall-clock | median 99 minutes over six runs | `measure-stage-time.md` |
| Backticked spans in ten briefs that are code identifiers | about 40% of 1,997; the rest are paths, commands, flags and literals | grounding of 2026-12-20, at 3d7d3271f |
| Tracked files holding a changed symbol's last name segment as a whole word, twelve symbols of two merged plans | 2 to 48 for distinctive names (`worker_claims` 2, `CriterionOutcome` 48); 235 to 5,441 for common words (`judge`, `list`, `run`, `new`) | same grounding; 9,165 tracked files, one scan about 0.1 s |

## Rules for every stage of this plan

1. **Read again at the stage base.** Plans 1 and 2 and the agy plan change files this plan also changes: `loom/src/plan/schema/**`, `loom/src/plan_check/**`, `loom/src/commands/plan/verify/**`, `loom/src/host_verify/**`, `loom/src/verify/contracts/**`, `loom/src/orchestrator/core/**`, `loom/src/orchestrator/signals/**`, `skills/**`, `CLAUDE.md.template`, `README.md` and the doctrine pin tests. Every code map in a brief names its commit. Each worker reads its code map again against the stage base before its first edit and reports a name that moved.
2. **Doctrine text has one owner.** Only the `doctrine` stage edits `skills/**`, `CLAUDE.md.template`, `AGENTS.md.template`, `agents/**`, `loom-hooks/_subagent-preamble.txt`, `README.md`, text constants under `loom/src/orchestrator/signals/**` and the tests that pin them. A code stage that makes a sentence false lists the sentence in its report under "Left for the doctrine stage"; the doctrine stage rewrites it.
3. **No surface removal in a code stage.** No code stage removes or renames a CLI command, a flag or a string that a skill, a template, a hook or a signal names. A removal the design needs is listed under "Left for the doctrine stage".
4. **Size limits.** Production files stay at or under 400 lines and functions at or under 50 (`loom/tests/maintainability.rs`, `loom/maintainability-baseline.txt`). Files this plan touches that sat near the limit at 3d7d3271f: `host_verify/freeze.rs` 398, `stage_service/contracts.rs` 398, `orchestrator/core/inbox_drain/apply.rs` 395, `plan/inputs.rs` 394, `orchestrator/core/merge_handler/resolver_spawn.rs` 393, `verify/completion/mod.rs` 392, `orchestrator/signals/contract.rs` 385, `orchestrator/merge_lifecycle.rs` 385, `orchestrator/signals/generate.rs` 385, `verify/contracts/{store,completion,freeze}.rs` 385, 383, 371, `git/merge/mod.rs` 360, `orchestrator/core/stage_spawn.rs` 358, `plan/schema/types.rs` 354, `loom-hooks/_spawn_policy.sh` 399. New code goes into a new module; an extraction comes first where an edit would pass the limit. `skills/loom-plan-writer/SKILL.md` was 397 lines.
5. **Every language.** loom drives projects in many languages. No decision here may depend on one toolchain or on this repository's layout. Where a behaviour needs a test-runner adapter, the brief names the adapter method and what happens for a runner without one. Every test of a check on plan text carries a fixture that is not Rust beside one that is. Every doctrine example of a command, a path or a symbol is given for at least three ecosystems.
6. **No compatibility code.** No migration routine, no reader for worker tables, no alias for a removed name, no reader for an older record shape. A plan written with worker tables is converted by a session that follows a skill text (decision V6, the operator's decision of 2026-12-20); no code reads a table.
7. **Lanes.** The implementation rows of this plan run on native lanes at effort high (operator's decision of 2026-12-21): `codex sol` (gpt-6.2-sol) or `agy neon` (gemini-4-neon). The ten rows whose work is security or concurrency (b1-dual-spawn, b4-ownership, w2-base, w3-binding, g1-commit, g2-deny, w2-regenerate, w3-spawn-precompute, l1-adoption, w3-amend) run on `opus`. Every row above the floor states `(why: <reason>)` in its Tier cell. Claude keeps the contract session, the fix workers, the logic probe, the review and the two bookend stages. When a lane is unavailable its rows go to `loom-software-engineer`.
8. **Worker size.** No worker is estimated above about 30 minutes. This plan states no worker number per provider or per stage.
9. **Acceptance of a standard stage, as a fact about this repository read at 62beb743c.** A standard stage of a plan that changes loom's own code lists in its acceptance what the repository's commit hook will demand of that stage's commit (the format check, the maintainability test and the documentation build with warnings denied, `loom/.githooks/pre-commit`), so a failure shows at the gate, where a continued run executes only what failed, instead of at the commit that ends the stage. It lists the build and the lint for the stage's package, which in a single-package repository is the whole package; that is the smallest scope those tools offer and is what the program's acceptance rule means by "the stage's package". It lists its own tests by filter, target or file. It never lists the unfiltered suite, which runs in `integration-verify`. Under the gate as plan 1 leaves it each of these runs once per stage attempt and is held after it passes.
10. **`loom plan verify` builds nothing.** It has no side effect, runs no build and reads git through plumbing commands only. Anything that builds belongs to `--dry-run`.
11. **Stubs.** A stub the skeleton stage leaves fails loudly when called and holds the text `replaced by stage <id>`. No stub sits on a path that a plan without the new keys reaches. `integration-verify` checks that none remains. A test that pins a stub is deleted by the stage that fills the stub, and its name leaves every list of expected test names in the same plan.
12. **Plan text is untrusted input.** A unit id, a path, a symbol, a `why`, a `reason` and a regenerated `command` come from a plan file. Code that prints one strips control characters; code that matches one compiles no pattern from it without escaping; code that runs a command runs the snapshot `loom init` took, under confinement, never the live plan file.
13. **Native units.** Every implementation worker on a native lane (rule 7) is a codex or agy unit. A unit:
    - runs no git command itself (test code it writes may, in a temporary repository); where a brief says to check `git status` or `git diff`, skip it and list the files you changed (the orchestrator checks);
    - writes nothing under `.loom/`, `.claude/` or `.git/` and runs no `loom memory`, `loom check` or `loom stage` command in the stage worktree; findings go in the report;
    - loads no skill, spawns nothing, and fetches and installs nothing;
    - formats only the files it owns (`rustfmt --edition 2021 <files>`; in `web/`, `node_modules/.bin/oxfmt <files>`), never the whole crate;
    - runs the tests its brief names where the sandbox can, and names in its report each one it could not run;
    - never waits or retries for another worker's file: when the build fails only in files it does not own, it finishes its own edits and reports the first error and the commands still to run;
    - has 1500 s: when time runs short it leaves the tree compiling where possible and reports what is done and what remains, in order.

    A failing test, failed criterion or review finding in code a unit wrote goes to a Claude fix worker (`loom-software-engineer`), never back to a native unit.

## The unit schema

Pinned here for every stage and for plan 4, which schedules units. Built by stage `compiled-skeleton`.

```yaml
units:
  - id: w2-store                 # ^[a-z0-9][a-z0-9-]*$, at most 64 bytes, unique in the plan
    owns: [src/store/load.py, tests/store/test_load.py]   # paths or globs, written as the stage's files: entries are; the key is required and may be an empty list
    creates: [StoreLoad]         # optional; symbols the unit adds
    changes: [load_store]        # optional; existing symbols whose signature or meaning changes
    brief: doc/plans/briefs/<slug>/w2-store.md             # repository-relative; must exist and be a plan input
    after: [w1-types]            # optional; unit ids of the same stage
    lane: haiku                  # haiku | sonnet | opus | codex luna | codex terra | codex sol | codex astra | agy helium | agy neon | agy carbon
    facts:                       # optional as a whole; each field has the default shown
      settled: true              # the brief fixes files, signatures and the check command
      mechanical: false          # scaffolding, very small tests, boilerplate, minor layout
      risk: none                 # none | cross-module | concurrency | security | open-design
    check: ["pytest tests/store/test_load.py"]   # optional; each entry is an acceptance criterion: a command string, or a map with command, timeout_secs, exit_code, stdout_contains. The project's own scoped test command: go test ./store/..., bun test src/store, cargo test --lib store::
    why: ""                      # non-empty when the lane is above the floor
```

Stage key, beside `units`:

```yaml
waive:
  - path: docs/changelog.md      # a tracked file that names a changed symbol and needs no edit
    reason: "history entry; the old name is correct there"
```

Plan key, under `loom:`:

```yaml
regenerated:
  - paths: [web/dist/**]         # globs from the repository root; no stage lists them in files: or owns:
    command: bun run build       # idempotent; writes only inside paths. Other cases: a generated API client (buf generate), a lockfile (uv lock, cargo generate-lockfile)
    working_dir: web             # from the repository root
```

The types, at their final paths:

```rust
// loom/src/models/stage/units.rs, re-exported from crate::plan::schema
#[serde(deny_unknown_fields)]
pub struct UnitSpec {
    pub id: String,
    pub owns: Vec<String>,
    #[serde(default)] pub creates: Vec<String>,
    #[serde(default)] pub changes: Vec<String>,
    pub brief: String,
    #[serde(default)] pub after: Vec<String>,
    pub lane: Lane,
    #[serde(default)] pub facts: UnitFacts,
    #[serde(default)] pub check: Vec<AcceptanceCriterion>,
    #[serde(default)] pub why: String,
}
#[serde(deny_unknown_fields)]
pub struct UnitFacts { pub settled: bool, pub mechanical: bool, pub risk: RiskClass }   // defaults true, false, RiskClass::None
pub enum RiskClass { None, CrossModule, Concurrency, Security, OpenDesign }             // serde kebab-case
pub enum Lane { Haiku, Sonnet, Opus, CodexLuna, CodexTerra, CodexSol, CodexAstra, AgyHelium, AgyNeon, AgyCarbon }
impl Lane {
    pub fn as_str(self) -> &'static str;      // "haiku", "codex luna", "agy helium": the one spelling a plan may use
    pub fn provider(self) -> Implementer;     // Claude, Codex or Agy
    pub fn is_floor(self) -> bool;            // Haiku, CodexLuna, CodexTerra, AgyHelium
}
#[serde(deny_unknown_fields)]
pub struct WaivedPath { pub path: String, pub reason: String }

// loom/src/plan/schema/types_v2.rs
#[serde(deny_unknown_fields)]
pub struct RegeneratedPath { pub paths: Vec<String>, pub command: String, pub working_dir: String }
```

- `StageDefinition` gains `units: Vec<UnitSpec>` and `waive: Vec<WaivedPath>`, both omitted when empty. `LoomConfig` gains `regenerated: Vec<RegeneratedPath>`, omitted when empty.
- The runtime `Stage` record carries `units` and `waive` (through one flattened sub-struct, so the ledgered `Stage::default` literal grows by one line) and both are in `copy_shared_stage_fields!`, so the daemon and the signal read a stage's units from its record.
- `regenerated` is not copied onto `Stage`. `loom init` stores the entries as a snapshot beside the provision snapshot, and the merge code reads that snapshot: the daemon runs the snapshot, never the plan file.
- `lane` is one of exactly ten strings. No model name, agent name, effort note or other spelling parses. Plan 4 adds rungs and the ladder table over `Lane`; this plan gives it no order beyond `is_floor`.
- `check` reuses `AcceptanceCriterion` (`models/stage/checks.rs` at 3d7d3271f), so a unit's check has the string form, the map form with a timeout and an expected result, and every lint that reads a criterion's command. A unit's check is scoped to the unit: the whole-suite warning applies to it.
- A unit carries no model, effort or agent-type field. The lane and the facts are what a scheduler reads.
- The contract writer is not a unit. It is a companion session of the stage (stage `contract-beside`).
- Every unit is a worker, in a stage with one unit too: a unit's lane may be a native lane, which a stage session cannot be. A one-unit stage costs one spawn on top of its session and lets the unit run on its own lane, which may be cheaper than the session's.
- Ownership of a path. Every `owns` entry is inside its own stage's `files:`. Two units of one stage may own overlapping entries only when one waits for the other through `after`, directly or through other units: the earlier unit hands the path over, and the later unit is the path's owner for review scope and for a stray-path check. Any other overlap inside a stage is an error. Units of two stages may not own overlapping entries when neither stage depends on the other, directly or through other stages. Stages on one dependency path may own the same path: the later stage starts after the earlier one has merged, so a skeleton unit and a later stage's unit own the same file, and a doctrine unit owns a file a code stage's unit wrote. Overlap is decided on the text of the entries, never on the files they match: the literal prefix of an entry is its text before the first `*`, `?` or `[`, without a trailing slash; two entries overlap when their prefixes are equal or one is a prefix of the other at a path-component boundary; an entry with no literal prefix overlaps every entry. It is the comparison `loom plan verify` makes between the `files:` lists of two stages.
- `owns` covers what a native unit's own subagents write.
- A unit id is unique among the units of the plan and is compared with nothing else: it may equal a stage id.
- A unit's `check` runs from the stage's `working_dir` through the command plan 2 builds (`loom test [--timeout-secs <n>] -- <command>`, as plan 2's author states it; a condition until that plan merges). A map entry may carry plan 2's `exclusive` mark, a field of `TruthCheck`. The mark takes effect when the daemon submits the check as a test job (`TestRequest.exclusive`, plan 2, stage `check-concurrency`, contract `an-exclusive-test-job-takes-every-slot`: such a job takes every check slot while its command runs). A check a worker runs itself through `loom test` runs beside other checks whatever the mark says: the command has no flag for it and its request file no field, so that no worker can hold every check slot of the project. This plan stores the mark and its workers run their checks themselves; it acts in plan 4, whose tick copies a unit check's mark into the request.

## Stage map

Depth 4 among implementation stages; the widest level holds eight. `loom run -p 8` runs the widest level at once. The default of four runs it in two batches, and `contract-liveness` fits the second. The choice is the operator's. In the YAML the contract stages come first at their level, so they start in the first batch.

| Stage | Level | Depends on | Decisions | Files (territory) |
| --- | --- | --- | --- | --- |
| `compiled-skeleton` | 0 | nothing | U1 to U6: the schema above; every line two later stages would both touch | the unit types under `loom/src/models/stage/`, the schema keys under `loom/src/plan/schema/`, `loom/src/plan/regenerated.rs`, `loom/src/plan/claims/mod.rs` (signatures, stub bodies), the init snapshot call, two `BusyOp` variants with the web schema, one state read directory, the round-trip fixtures |
| `contract-beside` | 1 | `compiled-skeleton` | K1 to K5: both agents start with the stage; the companion map; the handover; the budget; ownership | `loom/src/orchestrator/core/{orchestrator,stage_executor,stage_spawn,stage_preflight,session_lifecycle,contract_budget}.rs`, new `orchestrator/core/companion.rs`, `orchestrator/core/event_handler/contract_phase.rs`, `loom/src/stage_service/ownership.rs`, `loom/src/daemon/server/client.rs`, with the tests beside each |
| `contract-freeze` | 1 | `compiled-skeleton` | F1 to F3: red proved at the base; the binding; the `build_failed` rule | `loom/src/host_verify/{freeze,freeze_run (new),freeze_base (new),freeze_prepare,freeze_refuse,freeze_memo,child_base}.rs`, `loom/src/stage_cache/{base_checkout,cleanup}.rs`, `loom/src/verify/contracts/{mod.rs,freeze.rs,freeze/**}`, `loom/src/stage_service/{contracts,contracts_check (new)}.rs`, `loom/src/commands/stage/contracts/freeze.rs`, with the tests beside each |
| `contract-guard` | 1 | `compiled-skeleton` | F4, F5: the commit guard; the write-deny; an unfrozen stage's check | new `loom/src/orchestrator/core/inbox_drain/commit_guard.rs` and `inbox_drain/commit.rs`, `loom/src/sandbox/control_surfaces/session_denies*.rs` and the session settings that feed them, `loom/src/verify/contracts/completion*.rs`, `loom/src/host_verify/child_contracts.rs`, `loom/src/commands/verify.rs`, with the tests beside each |
| `units-verify` | 1 | `compiled-skeleton` | V1 to V6 | `loom/src/plan/schema/validation/{v2_fields.rs,v2_units*.rs (new)}`, `loom/src/plan/schema/{validation.rs,structural_checks.rs}`, `loom/src/plan/schema/structural_checks/**`, `loom/src/commands/plan/verify/shape_print*.rs`, `loom/tests/plan_shape_contracts.rs`, the fixture plan of V5, the fixture directory `loom/tests/fixtures/old-form-plan/` of V6 |
| `plan-claims` | 1 | `compiled-skeleton` | P1 to P6 | `loom/src/plan/claims/**` (bodies), `loom/src/plan_check/**`, `loom/src/plan_server/files/validate.rs`, `web/src/plan/api/schema-files.ts`, `loom/src/commands/plan/verify/{human.rs,tests.rs}`, `loom/tests/integration/plan_verify.rs` |
| `regenerated-merge` | 1 | `compiled-skeleton` | R1 to R5 | `loom/src/git/merge/**`, `loom/src/orchestrator/core/merge_handler/{resolver_spawn.rs,regenerate_precompute*}`, `loom/src/orchestrator/core/merge_handler.rs` |
| `single-stage` | 1 | `compiled-skeleton` | S1 to S5 | `loom/src/plan/schema/validation/v2_lints/{mod,bookends,contracts}.rs`, `loom/src/plan/schema/validation_suite.rs`, `loom/src/plan/schema/validation/preflight_stage.rs`, plan 1's `loom/src/host_verify/{results,child_results}.rs`, `loom/src/orchestrator/signals/generate.rs` (one guard), with the tests beside each |
| `stage-start-claims` | 1 | `compiled-skeleton` | C1 to C5 | `loom/src/orchestrator/core/provision_gate.rs` (one call), new `loom/src/unit_claims/**`, new `loom/src/orchestrator/core/unit_claims_check*.rs`, new `loom/src/orchestrator/signals/units_section.rs` and one call in `signals/v2_section.rs`, `loom/src/relay/payload.rs`, `loom/src/orchestrator/core/inbox_drain/worker_control.rs`, `loom/src/native_worker/admission.rs`, `loom/src/commands/subagents/**` and the relay grammar files, `loom-hooks/{spawn-guard.sh,_relay_kinds.sh,_unit_claims.sh (new)}` |
| `contract-liveness` | 2 | `contract-beside` | K3 (adoption, coherence, exit, crash and hang routing), K6, K7; the writer's heartbeat | `loom/src/orchestrator/core/{session_adoption,coherence}.rs`, `loom/src/orchestrator/coherence.rs`, `loom/src/orchestrator/monitor/{detection,session_events,heartbeat_store}.rs`, `loom/src/orchestrator/core/event_handler/{recover_hung,crash_handler}.rs`, `loom-hooks/{_heartbeat.sh,_post-tool-heartbeat.sh}`, plan 1's `loom/src/host_verify/submit_quiet.rs`, `loom/src/models/stage/phases.rs`, `loom/src/status/attention_model.rs`, with the tests beside each |
| `doctrine` | 3 | all nine code stages | every text surface | rule 2 |
| `integration-verify` | 4 | `doctrine` | the plan's whole-codebase checks | none |
| `knowledge-distill` | 5 | `integration-verify` | the knowledge the plan's sessions recorded | `doc/loom/knowledge/**` |

A file is in one stage, except where a later level edits a file an earlier level finished with. Where a worker finds that its stage needs a file another stage of the same level lists, it reports and edits nothing in it.

`contract-liveness` waits for `contract-beside` because its tests call the companion session map and the dual start that stage builds. One doctrine stage holds every text surface: plan 1's doctrine contracts and the size, delegation and allocation pin tests each read plan-writer and runtime surfaces from one file, so no line splits them between two stages that run side by side.

## Units behind a marker in the two later plans

Plans 4 and 5 of the program are written before this plan runs, and the binary that verifies them until then rejects the key `units`. They carry their units as commented YAML inside each stage entry, every line starting, after its indentation, with the marker written here inside a sentence: `#after-plan-3# ` (marker, one space, then the YAML with its own relative indentation). They carry no worker table. Before each of them runs, the operator removes the marker and verifies with the installed binary. Stage `units-verify` pins the form with decision V5.

## Stage `compiled-skeleton`

**U1. Types and keys.** The schema above, exactly. `StageDefinition.units`, `StageDefinition.waive`, `LoomConfig.regenerated`, the copy onto `Stage`, the round-trip fixture (`build_full_stage_definition` in `fs/tests_stage_loading_round_trip.rs` lists every field), and the re-exports. A plan with none of the new keys parses and serialises as before.

**U2. `Lane`.** Deserialisation accepts the ten strings and nothing else; the error for any other value lists the ten. `is_floor` and `provider` are written whole with their tests: they are one-line tables, and three later stages read them.

**U3. Regenerated paths.** `loom/src/plan/regenerated.rs` holds `pub fn is_regenerated(path: &str, entries: &[RegeneratedPath]) -> bool` (glob match from the repository root, case-sensitive, a literal separator required, as `verify::contracts::harness_matches` matches at 3d7d3271f), `pub fn matching<'a>(path: &str, entries: &'a [RegeneratedPath]) -> Vec<&'a RegeneratedPath>`, and the snapshot pair `write_snapshot` and `read_snapshot`, written whole. `loom init` writes the snapshot where it writes the provision snapshot.

**U4. Claim-check signatures.** `loom/src/plan/claims/mod.rs` pins, with stub bodies: the tree view the checks read (a trait with a tracked-file list, a whole-word search and an existence test, so a test can pass a fake and the daemon can pass a stage worktree), the failure type, and the two entry points stage `plan-claims` fills: one that resolves the claims of a set of units (D3.3) and one that lists unowned consumers (D3.4). The brief gives the exact signatures.

**U5. Registrations.** Two `BusyOp` variants (regeneration, unit claims) with the web schema; the state read directory for the unit-claims record; module lines. Nothing here changes behaviour for a plan without the new keys.

**U6. `Stage.unit_record.contract_session`.** The record gains the optional id of the stage's contract writer session, in the same flattened sub-struct, for stage `contract-beside`. `Stage.session` keeps naming the stage session.

**U7. Existing version 2 fixtures get a unit before the rule exists.** Stage `units-verify` makes a unit mandatory for every standard stage of a version 2 plan. The plan texts and builders under `loom/src` and `loom/tests` that hold a version 2 plan with a standard stage (twenty files at 62beb743c, the shared builder `create_valid_metadata_v2` among them) each give that stage one unit in this stage, while the key is accepted and nothing requires it. A fixture the search missed fails in `integration-verify`, which fixes it.

Contracts pin registrations: a plan with `units`, `waive` and `regenerated` parses; a unit with an unknown lane, an unknown fact or an unknown key fails with its name; a stage record round-trips its units; a stub fails loudly.

## Stage `contract-beside`

**K1. Both agents start with the stage.** When a version 2 standard stage with contracts and no freeze record starts, the daemon launches the stage session and the contract writer session, both in the stage worktree. No implementer waits for the freeze. A stage whose contracts are frozen starts the stage session alone, as at the stage base.

**K2. The writer is a companion session, never a subagent.** It keeps `SessionType::Contract`, its own signal, its own sandbox and its own model setting. Reason, read at 3d7d3271f: the relay hook drops control kinds from a subagent (`loom-relay.sh`), the relay matrix and the freeze admission accept a freeze only from a Contract session (`relay/matrix.rs`, `stage_service/contracts.rs`), a subagent carries its parent's session id, and a sandbox write-deny is fixed per process. A subagent writer would let the stage session freeze contracts it shaped.

**K3. One exception to one session per stage.** The daemon tracks the writer in a second map beside `active_sessions`, and the stage record names it in `Stage.unit_record.contract_session`. Every site that reads `stage.session` as the stage's only agent is given the companion: adoption and its conflict escalation, the coherence repair (it must never re-link `stage.session` to the writer), ownership checks for the freeze relay, the heartbeat (the writer writes its own heartbeat file), exit and crash handling, hung-session recovery, and the handover takedown, which retires the writer only.

**K4. The freeze ends the writer and nothing else.** `ContractPhaseFinished` retires the writer and spawns nothing. A writer that ends unfrozen is replaced under the existing respawn budget; the stage session is untouched. A stage whose writer budget is spent goes to human review as at the stage base.

**K5. A question from one agent does not park the other.** A writer waiting for input parks the writer; a stage session waiting for input is handled as at the stage base.

Left for the doctrine stage: the contract signal's rules 3 and 4, the sentences that tell the writer an implementation session follows it, and the stage signal's sentence that a contract session wrote the contracts before any implementation.

## Stage `contract-liveness`

Depends on `contract-beside`. It gives every site that watches a stage's agents the companion (the liveness half of K3) and adds:

**K6. A writer still out is a writer.** Plan 1's daemon tick already starts no gate for a standard stage with contracts and no freeze record (`orchestrator/core/gate_autorun.rs`, plan 1, stage `gate-autorun`); that rule stays and that file is not edited. What plan 1's writer list cannot see is a contract writer that is a session: `tree_writers` in `host_verify/submit_quiet.rs` reads the stage session's subagent ledgers and the native-unit records. `TreeWriters` gains one field for the stage's live contract writer session, read by `writing()`, so the daemon's quiet test and the worker-out refusal of `loom check` both count it. Each source of writers is its own field: plan 4 adds its queue the same way.

**K7. Phases.** `phase_for` and the status surfaces show the contract phase while the writer is live or nothing is frozen, beside the implementation phase.

**K8. The writer's heartbeat.** The writer writes its own heartbeat file beside the stage's, as an adjudication session does; the hung-session monitor and the crash handler route a writer to the writer's path (replace under the budget) and never to the stage session's recovery.

## Stage `contract-freeze`

**F1. Red is proved at the stage's base, in a checkout of the base (accepted by the operator on 2026-12-20).** The freeze job takes a kept checkout of the stage's merge base in its own directory (never the one `loom check --at-base` keeps: that one must carry nothing of the stage), provisions it from the plan's provision snapshot, lays the contract and harness files of the request over it with loom's own derived scaffold edits, and runs each contract there. The stage worktree is read only for the bytes and hashes of the contract and harness files. Reason, read at 3d7d3271f: the freeze refuses any changed path outside contract, harness and scaffold, and binds the whole tree digest, so it cannot run in a worktree the implementers are writing in; and a contract that passes or fails to build because of an implementer's half-written file says nothing about the contract. The checkout is one per stage, keyed by stage and base, with a cache of its own. It is never shared between stages: two stages behind one skeleton can add the same file, and one stage's test code can write ignored output or cache entries another stage's red proof would read. It never reads the stage's own cache, which the implementers write. It reuses the read-only host seeds the stage cache already offers. Read at 62beb743c: kept base checkouts are keyed by stage and then base, and `ensure_base_dirs` deletes every other base's checkout under the stage, on the premise that a stage's host jobs run one at a time (`loom/src/stage_cache/base_checkout.rs`, the comments at the top of the file and `ensure_base_dirs`); ignored build output in such a checkout is kept because only base code wrote it, a premise a writer's tests break; no checkout keyed by commit alone exists; the seeds are read in place and never copied (`loom/src/stage_cache/environment.rs`: a module cache offered as a file proxy, a compiler cache as read-only secondary storage, a repository as a read-only tail). Cost, per class of ecosystem: a dependency install where dependencies live in the checkout; a module or package download where no host seed exists; a compile of the dependencies where build output lives in the checkout. It is paid once per stage with contracts, beside the implementers, and a later freeze of the same stage at the same base is warm. It removes the serial contract session of the first row of "Measured starting point". What is lost: the serial session built in the stage worktree before the implementers started, so their first build was warm; now they pay the first build of the worktree themselves, beside the base checkout's build.

**F2. The change check and the binding cover the writer's files.** The freeze checks and binds the contract files, the harness files and the derived scaffold edits. Edits elsewhere in the worktree neither refuse nor void it.

**F3. `build_failed` is red only without a base.** A stage has a base when at least one of its dependencies is a standard stage. For such a stage a contract whose run at the base is `build_failed` is refused: the skeleton merged first, so the contract must build and fail. The refusal returns to the writer as a static refusal does, with the build output, and is counted with them. A stage with no standard-stage dependency keeps `build_failed` as an accepted red outcome. A runner with no adapter, or one whose adapter never reports a build failure, keeps `exit_nonzero_unverified`, and the brief lists which adapters those are at the stage base. A contract that must name a symbol its own stage adds, in a stage with a base, is the case for a freeze-refusal dispute, as at the stage base. For a plan author the rule reads: every symbol a contract of a stage behind a skeleton names exists in the skeleton, whole or as a stub; the doctrine stage teaches it. This plan's own contracts are frozen by the installed binary under the rule of the stage base, and several name symbols only their own stage's foundation creates: they would not pass under F3, which is built for the plans after this one.

## Stage `contract-guard`

Depends on `compiled-skeleton` alone and runs beside `contract-freeze` and `contract-beside`: it reads the freeze record through the functions the stage base has (`load_freeze`, `FreezeRecord`, `is_contract_or_harness`) and relies on no name those stages build.

**F4. The commit guard.** Until the stage's freeze record exists, a commit by the stage session that touches a contract file or a path under the stage's `harness` globs is refused, with the paths and the reason. After the freeze, such a commit is refused unless every touched file matches its frozen hash, and the dispute route is named. The contract writer never commits (relay matrix). The guard runs where the daemon prepares a relayed `loom stage commit`. The stage session's sandbox denies writes to the stage's contract files and to harness paths for the whole stage: a write-deny is fixed per process, and after the freeze those files change only by an accepted replacement the daemon writes. Read at 3d7d3271f: the capsule denies literal paths only, so a harness glob with a wildcard before its last segment is not covered by it, and the native boundary's protected list takes plain entry names of the worktree only, so Codex and agy units are not covered by it. For those cases the commit guard is the enforcement, and the freeze voids itself when a bound file moved between the writer's request and the end of the run (F2).

**F5. An unfrozen stage's check says so.** A check of a stage whose contracts are not frozen reports the contracts as not frozen and does not pass. Completion keeps its refusal.

Left for the doctrine stage: contract signal rule 3 ("A compile or collection failure counts as failing"), the plan-writer's v2 contract reference.

## Stage `units-verify`

**V1. Units are required and well formed.** For a version 2 plan, each of these is an error: a standard stage with no unit; a unit id that does not match the pattern, is longer than 64 bytes (unit ids enter file names and record keys) or repeats in the plan; an `after` entry that names no unit of the same stage, or a cycle among them; a `brief` that is not a relative path inside the repository; an `owns` entry outside the stage's `files:`; overlapping `owns` entries of two units of one stage neither of which waits for the other through `after`, or of units of two stages neither of which depends on the other (the ownership rule of "The unit schema"); a lane whose provider the stage's `implementers` does not list (`implementers` defaults to Claude); a `waive` entry with a blank path or reason; a `regenerated` entry with no path, a blank command, or a path some stage lists in `files:` or `owns:`. A version 1 plan that uses `units`, `waive` or `regenerated` gets the "requires version 2" error. Stages that are not standard may carry units; the same rules apply.

**V2. Lane facts bind the lane (D3.2).** Each is a structural warning, which `--strict` fails: a lane above the floor with a blank `why`; a lane above the floor other than `codex astra` whose facts are `settled: true` and `risk: none`; `codex luna` without `mechanical: true`; `codex astra` with a blank `why`.

**V3. The worker table has no reader.** `worker_table.rs`, its tests, and plan 1's Tier-cell parser and tests are deleted. The shape block's last line counts units by `Lane::is_floor`.

**V4. Regenerated paths force no edge.** `check_overlapping_files_without_dependency` and the shape block's shared-file list skip any `files:` entry under a regenerated glob.

**V5. The commented form of the two later plans verifies.** One fixture plan text, kept under the stage's test fixtures and never read from the plans directory, holds real unit blocks of plans 4 and 5 with the marker removed. A contract verifies it. The fixture is built by removing the marker from blocks copied as they stand in those plans' YAML. It is the minimal case. The whole files are judged once, by the session of `integration-verify`: it removes the marker from a copy of each later plan file and verifies the copy with the worktree's build, as a reported step, because a criterion may not read the plans directory and those files change before they run.

**V6. A plan written with worker tables is refused and told where its conversion is (the operator's decision of 2026-12-20).** V1 stands: a standard stage without units is an error, and verify reads no table. The first such error of a report, in plan order, ends with one sentence, word for word: "To convert a plan written with worker tables, load the plan-writer skill (/loom-plan-writer) and follow its reference references/converting-worker-tables.md; `loom install-assets` installs the skill." The errors of later stages do not repeat it. The conversion itself is a text: the reference `skills/loom-plan-writer/references/converting-worker-tables.md`, which stage `doctrine` writes. There is no command and no code that converts. The fixture `loom/tests/fixtures/old-form-plan/` is a project that is not Rust (a Python, a TypeScript and a Go stage) with one plan in old form and its briefs: one stage states its order, one states none, one has no table. A contract verifies its plan text; the session of `integration-verify` has a copy of it converted by the reference.

## Stage `plan-claims`

**P1. What a path claim is.** A path named in the plan file or in a brief is a backticked token that holds a `/`, holds no whitespace and none of `<`, `>`, `*`, `?`, `{`, `$`, does not start with `/`, `~` or a URL scheme, and, once a trailing `::name`, `#anchor` or `:line` is cut, has a parent directory that exists in the tree at the base or that a unit of the plan owns a path under. Anything else in prose is not a claim. A path inside a fixture or another project is written with a placeholder root in angle brackets, which the rule skips. Measured at 3d7d3271f on the 35 briefs of plan 1: of 6,195 backticked spans 231 are claims; 170 exist, 60 are new files a worker owns, and one is a false failure (a path inside a test's temporary project). The first form of the rule, a tracked first component alone, gave 18 false failures: shortened paths whose first component happens to be a top-level directory.

**P2. Paths resolve (D3.3).** A path claim is an error unless the path exists in the tree at the base, or a unit of the plan owns it, or it is a contract file or falls under a harness glob of a stage of the plan (the contract writer writes those and is no unit), or it falls under a regenerated glob of the plan (a command writes those, and no unit may own them). YAML values (`files:`, `artifacts`, a contract's `file`) are never claims. A directory resolves when it holds a tracked file at the base, or when a unit owns a path under it. A unit's `brief` is checked as a plan input is at the stage base: the file exists in the checkout, and an uncommitted one is a note.

**P3. Symbols resolve (D3.3).** Only the `creates` and `changes` lists are symbol claims; prose is never scanned for symbols (40% of backticked spans are identifiers, and backticks do not tell a symbol a unit changes from one it reads). A `changes` symbol with no whole-word hit in a tracked file is an error. A `creates` symbol with a whole-word hit in a tracked file outside the unit's `owns` is an error.

**P4. Consumers are owned (D3.4).** For each `changes` symbol, every tracked file that holds it is owned by some unit of the plan or listed in a `waive` of the plan; a miss is a warning in its own bucket, which `--strict` fails. The plan file and its own briefs are never consumers.

**P5. Matching, in any language.** A symbol's segments are split on `::`, `.`, `#` and `/`. A file holds a qualified symbol when it holds the last segment as a whole word and the segment before it as a whole word. A file holds an unqualified symbol when it holds the name as a whole word. An unqualified name shorter than eight characters with no underscore and no inner capital is too common to scan: verify prints a note that asks for the qualified form and makes no claim about it. When more than 50 files hold one symbol, the warning is one line with the count and the first five. The scan is lexical, over the tracked files at the base, and never reads the source graph.

**P6. Where it runs.** After the schema checks, when the repository root is known; with no root the checks are skipped with a note. Unresolved claims go to `errors`. Unowned consumers go to a new warnings bucket printed last.

## Stage `regenerated-merge`

**R1. When it applies.** A merge whose every conflicted path falls under a regenerated glob of the init snapshot.

**R2. Where the command runs.** In a temporary detached checkout of the merged tree, made by loom under its own directory, outside the merge lock: the conflict tree with each conflicted regenerated path set to the target's side. The stage worktree is not used: bringing the target into it would move a verified branch and force a full acceptance rerun. The plan's provision snapshot runs in the checkout first. Each matching entry's command then runs in its `working_dir` under the stage's confinement with the network denied and the stage's command timeout. Cost: a cold provision and the command, per regenerating merge, against a resolver session and the full acceptance rerun that follows it.

**R3. Only declared paths may change.** After the commands, every changed or untracked entry must match a glob of an entry that ran; anything else fails the attempt.

**R4. Landing.** The regenerated tree is stored under the work directory, keyed by the target tip, the branch tip and the conflict tree. The merge under the merge lock uses a stored tree for that exact key and runs no command. When the target moved, the key misses and the next tick starts again.

**R5. Any failure is the original conflict.** A failed provision, a failed or timed-out command, a write outside the declared paths, or an unconfined environment leaves the conflict as found, and the resolver starts as at the stage base. The knowledge index stays the in-process case and is tried first.

## Stage `single-stage`

**S1. A plan with one standard stage needs no integration-verify (D3.6).** `check_verify` accepts a plan that has exactly one standard stage and no integration-verify stage when that stage lists a whole-suite acceptance command (the test `check_full_test_run` applies to integration-verify at 3d7d3271f) and carries `code_review.dimensions`. Knowledge-distill stays required.

**S2. Its whole-suite command draws no warning.** `warn_full_suite_outside_integration_verify` skips that stage. For every other stage the warning also reads each unit's `check`.

**S3. It confirms once.** That stage's first run starts as rule G2 says. Its completion is a confirming run: plan 1's `results::classify` gives `RunClass::Confirming` for it as for an integration-verify completion.

**S4. It gets the review dimensions.** The stage signal renders the plan's review dimensions for that stage.

**S6. Its whole suite runs alone, and at the gate only.** Under plan 2 the criteria of a standard stage run at the same time, and `loom test` refuses a whole-suite command in a standard stage. So the doctrine and the plan template mark the one stage's whole-suite criterion `exclusive: true` (plan 2's key; a condition until that plan merges), and tell its workers to prove their units with scoped commands through `loom test`: the suite runs at the gate.

**S5. Every standard stage keeps a contract.** `v2_fields` is unchanged for it.

## Stage `stage-start-claims`

The operator chose option A on 2026-12-20: the unit list stays in the plan, and code checks every unit's claims again when its stage starts.

**C1. When.** At stage start, in the pre-spawn gates after provisioning and before the first agent is launched, once per stage attempt, the daemon runs P2 to P4 over the stage's units against the stage worktree's tree, through the entry points `compiled-skeleton` pins. It never blocks the stage: an error or a timeout records the units as unchecked and the stage starts.

**C2. The record.** One daemon-written file per stage, `<work directory>/unit-claims/<stage-id>/state.json`, readable from the worktree. Module `crate::unit_claims`: `load(work_dir, stage_id) -> Result<Option<UnitClaims>>`; `UnitClaims { stage_id, units: BTreeMap<String, UnitClaim> }`; `UnitClaim { state: ClaimState, brief: String, failures: Vec<String>, amended: Option<AmendedClaims> }`; `ClaimState { Resolved, Held, Unchecked }`; `UnitClaims::is_held(unit_id)`, false for a unit the record does not hold. Stage reset and retry clear it. Plan 4's queue reads it on every tick.

**C3. A held unit.** `loom stage units show <stage-id>` prints the record. `loom stage units amend <stage-id> <unit-id>` with repeatable `--owns`, `--creates` and `--changes` replaces the unit's claims in the record and checks them again; a unit whose claims resolve is released. The plan file is not rewritten.

**C4. What is enforced.** The daemon refuses to start a native unit that is held, and a unit that waits on one (`native_worker::admission::refuse_held_unit`). A Claude spawn that names a held unit's brief is denied by the spawn guard with the amend command (`loom_held_unit_spawn` in the new sourced file `loom-hooks/_unit_claims.sh`; the match is on the brief path the record holds). The stage completes with held units; completion lists them. Plan 4 replaces both refusals with its queue.

**C5. The units section of the signal.** The stage signal renders the stage's units from its record: id, lane, what each waits for, the brief path, the check commands, and for a held unit its failures and the amend command (`append_units_section` in the new `orchestrator/signals/units_section.rs`, called from `append_v2_section`). Plan text in it is single-line and stripped of control characters; the section is capped and ends with a count of what it left out. This is what a stage session staffs from once the worker table is gone.

## Stage `doctrine`

Depends on the nine code stages. Territory: rule 2. It rewrites by sentinel: each brief lists the phrases to find with `rg -F` and what replaces every hit. Byte ceilings are set to the measured sizes after the edits (at 30ecfcef1 the template has 24 bytes of room and the orchestration skill 35; at 3d7d3271f the template had 31). A doctrine worker reads help text and `loom plan verify` output from the worktree's own build, never from the installed `loom`. Unit, contract-writer and regenerated-path doctrine goes in the skills and the signal; the template is edited only where a sentence already stands, and no new template needle is asserted, because plan 5 reduces the template.

- The plan-writer skill: units replace the worker table everywhere (the schema above, the lane facts, the mechanical mark, `check`); claims and `waive` replace the foundation-worker rule; regenerated paths replace per-stage rebuild criteria; one-stage plans drop integration-verify; its plan template becomes a plan the worktree's `loom plan verify` accepts.
- The runtime text: the stage session staffs from the units section of its signal, one worker per unit on the unit's lane, units with an empty `after` together; the contract writer works beside the implementers and the stage session leaves contract and harness paths alone; the contract signal; the README's stage fields.
- Every example of a regenerated command, a unit check, a path or a symbol on these surfaces is given for at least three ecosystems.
- The rule decision F3 puts on an author: every symbol a contract of a stage behind a skeleton names exists in the skeleton, whole or as a stub.
- The conversion of a plan written with worker tables (V6): one new reference of the plan-writer skill, `references/converting-worker-tables.md`, with a row in the skill's reference table. It is a reference and no skill of its own: the session that converts needs the plan-writer's unit rules, and a reference needs no catalog row. What it tells a session: never convert a running plan; convert only the stages verify names; a table in the plan's prose belongs to the stage its nearest heading names, and the session says so when no heading ties it to one; one unit per row with `id`, `owns`, `brief`, `lane` and `why` from the row, the lane through a table from every Tier spelling (the ten lane strings, the bare tier names, the model ids, the agent names) with effort notes dropped and said; a Tier cell that names no lane, a lead row among them, is put to the author; `after` only from an order the plan states, and where the text is silent ask the author, never assert that units are independent, or leave the stage without units; `facts`, `check`, `creates` and `changes` only from what the text says; no invented unit for a stage with no table; never widen `files:`, add a `waive` or change `implementers` to quiet a finding; run `loom plan verify --strict`; remove the table of each stage whose units verify; show the author the diff. It is the one skill file that describes a worker table, and it holds none of the retired phrases this stage searches for.

## Needs from earlier plans

| Need | Built by | Name as built |
| --- | --- | --- |
| The agy lane words and `Implementer::Agy` | `PLAN-agy-support` | `models/stage/implementers.rs::Implementer` (present at 3d7d3271f) |
| The shape block and its types | plan 1, stage `plan-shape` | `PlanShape`, `ShapeEdge`, `TierCounts`, `plan_shape`, `VerifyReport.shape`, `structural_checks/shape.rs`, `commands/plan/verify/shape_print.rs` |
| The Tier-cell rule this plan deletes | plan 1, stage `plan-shape` | `structural_checks/worker_table/tier.rs`, `tier_tests.rs`, `check_worker_tiers` (called in `plan/schema/validation.rs`), `worker_tier_counts` (called in `plan_check/checks.rs::shape_of`, re-exported in `plan/schema/mod.rs`), `WorkerRow` and `worker_rows` in `worker_table.rs`; the contracts `tier-floor-forms-and-reasons`, `tier-check-needs-a-tier-column-and-a-sound-table`, `worker-counts-count-rows-once` and `grouping-warning-is-gone` in `loom/tests/plan_shape_contracts.rs`; `test_tier_above_the_floor_needs_a_reason` and `test_verify_prints_the_plan_shape` in `loom/tests/integration/plan_verify.rs`; the shape block's last line `Workers: {floor} on a floor lane, {above} above it` |
| Reasons on deep edges | plan 1, stage `plan-shape` | stage key `dependency_why`, `check_dependency_reasons` |
| The quiet predicate | plan 1, stage `gate-autorun` | module `crate::host_verify::submit::quiet` in `host_verify/submit_quiet.rs`: `tree_writers(work_dir, stage_id, session_id) -> TreeWriters`, `TreeWriters { out, native, started, quiet_key }` with `writing()`, `AutorunView`, `decide_autorun`, `QUIET_PERIOD_SECS`; the tick `autorun_stage` in `orchestrator/core/gate_autorun.rs`, which returns idle for a standard stage with contracts and no freeze record |
| Run classes | plan 1, stage `gate-results` | `host_verify/results.rs`: `RunClass`, `classify(results, stage_type, kind, tree, forced)`; its one call in `host_verify/child_results.rs::open(job: &GateJob)`; the contract `integration-verify-confirms-once-on-its-last-tree` and the test `an_integration_verify_completion_confirms_unless_the_tree_passed_whole` pin the rule this plan extends |
| The fast slot for assertion-preserving replacements | plan 1, stage `dispute-fast-path` | unchanged by this plan |
| Doctrine texts E1 to E7 | plan 1, stage `doctrine` | the texts plan 1's settled-decisions file gives for its doctrine stage, and the eight doctrine contracts and byte ceilings that pin them; the doctrine briefs of this plan quote the sentinels they replace |
| `loom test [--timeout-secs <n>] -- <command>` | plan 2 | the command a unit's `check` runs through; any process inside a stage worktree may call it, a contract writer session included; it refuses a whole-suite command in a standard stage. This plan stores the check and its doctrine names the command |
| `TruthCheck.exclusive` | plan 2, its skeleton stage | a field of `models/stage/checks.rs::TruthCheck`; a unit's check accepts it. Honoured for a test job the daemon submits (`TestRequest.exclusive`, plan 2, stage `check-concurrency`); never for a worker's own `loom test` call, which has no flag and no request-file field for it |
| Held contract tests in a continued check job | plan 2, its concurrency stage | `host_verify/child_contracts.rs` and `verify/contracts/completion.rs` as plan 2 leaves them; stage `contract-guard` changes both after it and reads them again |
| The check ceiling | plan 2 | nothing consumed in code; a one-stage plan's whole suite runs under it |

## Leaves for later plans

| What | Where | For |
| --- | --- | --- |
| `UnitSpec`, `UnitFacts`, `RiskClass`, `Lane` (`as_str`, `provider`, `is_floor`), `WaivedPath` | `loom/src/models/stage/units.rs`, re-exported from `crate::plan::schema` | plan 4 schedules units, adds rungs over `Lane`, escalates on `check` |
| `Stage.unit_record.units`, `Stage.unit_record.waive` | the stage record | plan 4 builds its queue from the record |
| `Stage.unit_record.contract_session` and the companion session map | the stage record; `orchestrator/core` | plan 4's dispatch and the quiet predicate see a contract writer as a writer that is no unit |
| The unit-claims record (`crate::unit_claims::load`, `UnitClaims::is_held`) and `loom stage units` | `<work directory>/unit-claims/<stage-id>/state.json` | plan 4 never places a held unit, and deletes `refuse_held_unit` and `loom_held_unit_spawn` once its queue holds by construction |
| `loom.regenerated`, its snapshot, `is_regenerated` | `loom/src/plan/regenerated.rs` | none planned |
| Kept on purpose, no orphan: the conversion reference, its row in the reference table of the plan-writer skill, the sentence of V6 in verify's error, the fixture `loom/tests/fixtures/old-form-plan/` | `skills/loom-plan-writer/references/converting-worker-tables.md`, `skills/loom-plan-writer/SKILL.md`, `loom/src/plan/schema/validation/v2_units.rs` | plan 5 leaves them, and a search of its own for worker-table wording skips that reference. The operator deletes them when no plan with a worker table is left to run, at the earliest after plan 5 merges |
| The signal's units section (`append_units_section`) | `loom/src/orchestrator/signals/units_section.rs` | plan 4 replaces staffing from it with the queue |
| One field of `TreeWriters` for the live contract writer | `loom/src/host_verify/submit_quiet.rs` | plan 4 adds its queue as a field of its own |
| Deleted here: `worker_table.rs`, `worker_table_tests.rs`, `worker_table/tier.rs`, `tier_tests.rs`; the serial handover in `contract_phase.rs`; `build_failed` as red for a stage with a base | | plan 5 confirms none is named in doctrine or knowledge |
| Orphaned, for plan 5's inventory: every doctrine sentence on worker tables, Tier cells, the foundation worker and compile-order seams; the serial contract handover text; "integration-verify ALWAYS" for one-stage plans; `hand_off_frozen_contract_phases` if the handover it stood in for has no caller; knowledge topics that describe the serial contract phase | listed per stage in each stage's "Left for plan 5" | plan 5 |

## Seams between stages

| Seam | Owner | Consumer |
| --- | --- | --- |
| The unit types and keys | `compiled-skeleton` | every stage |
| Claim-check signatures and the tree view | `compiled-skeleton` pins, `plan-claims` fills | `stage-start-claims` calls them through the pinned signatures and tests with a fake tree view |
| `is_regenerated` and the snapshot | `compiled-skeleton` | `units-verify` (overlap, shape), `regenerated-merge` (conflict test, commands) |
| `Stage.unit_record.contract_session` | `compiled-skeleton` declares it | `contract-beside` writes and reads it |
| Freeze admission ownership | `contract-beside` (`stage_service/ownership.rs`) | `contract-freeze` calls it unchanged from `stage_service/contracts.rs` |
| The freeze record | `contract-freeze` | `contract-beside` reads its existence for K1, K4 and K6 |
| The whole-suite warning over unit checks | `single-stage` | reads the unit type only |
| Every sentence a code stage makes false | `doctrine` | listed by the code stage |
| The companion session map (`orchestrator/core/companion.rs`) | `contract-beside` | `contract-liveness` calls it |

## Not in this plan

| Left out | Where it goes |
| --- | --- |
| Daemon-launched units, admission, rungs and the ladder in code | plan 4 |
| Concurrent checks, `loom test`, review per file | plan 2 |
| Writing the skeleton or the contract tests at plan time; deleting the contract phase | dropped on 2026-12-20 |
| Symbols extracted from brief prose | not built: the lists are the claims |
| A worktree per unit; starting a dependent before its dependency merges | rejected in the program index |
| Recorded mistakes turned into checks | plan 5 |
| A command that converts a plan, or any reader of worker tables in the binary | not built: the conversion is a skill text (V6) |
