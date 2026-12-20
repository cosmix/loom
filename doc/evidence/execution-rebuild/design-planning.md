# Design: planning

- Question: Which changes to plan writing and plan verification would produce shallower, wider plans with fewer ownership gaps?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (opus)
- Status: evidence, not instructions

I recommend building candidate B, rebuilding A around the project's own compiler instead of the source graph, and keeping only a narrow part of C. A bigger change that none of the candidates name: the plan ships a compiling skeleton commit. Planning would write every new or changed interface, every registry line and every contract test, with stub bodies, and `loom plan verify` would build that commit and run its tests. The evidence and the design follow.

Labels: **[code]** read from code, **[know]** read from knowledge, **[given]** from your measured facts, **[inf]** inferred.

## 1. Verdicts

**A. Plan compiler: change it.**

- **For.** Checks on paths and line anchors are cheap and certain. `loom plan verify` already reads plan text for paths: `extract_prefixed_paths` (`plan/schema/structural_checks.rs:64`), the worker-table parser, `warn_repo_paths` [code].
- **Against: the source graph cannot settle "every consumer is owned".**
  - On this repository, `loom map --impact loom/src/plan/schema/structural_checks/worker_table.rs` returned no hits. It reported 322,048 of 523,923 edges unresolved, and only 43% of bytes covered at symbol level [code, run output].
  - Typed receivers and overloads are never bound. Kotlin and Swift are not supported. C/C++ macros are invisible [know: source-graph-known-gaps, "Typed Receivers…", "Language Limits…"].
  - A check built on that graph gives false assurance.
- **Against: "every criterion fails at base" is wrong as stated.** Build, fmt and regression criteria have to pass at base. Today the dry run flags only a stage with no dependencies whose criteria *all* pass (`dry_run_classify.rs:115-123`). A dependent stage that passes at base raises nothing (`DryOutcome::Passed if stage_has_dependencies => None`, line 108). An empty test selection is only a note [code].
- **What to keep.** Resolve paths, anchors and symbol names; use the compiler (section 2) for signatures and visibility; mark which criteria must fail.

**B. Shape objective: keep it, with one change.**

- **Why the stages chain** (all [code] from the plan texts):
  - agy-support: 6 implementation stages, all justified by Q2+Q4. The shared files are `supervisor/mod.rs`, `README.md`, `web/dist`, and the fixtures `snapshot.json` and `plan-stats-snapshot.json`. Q1 comes from the `AgyLane` type (plan lines 227-232, 326-328, 556-562).
  - hosted-live-collaboration: a pure chain. live-presence follows live-writing because of "registration files", and live-versions follows presence for `personColour` (589-592).
  - code-quality-remediation: 10 implementation stages, nine of them a chain, almost all Q2.
- **The mechanism.** Q4 (a 500k-token, 90-minute cap) splits a stage. The pieces still share a registry, a generated bundle or a ledger, so Q2 puts them in sequence. Neither question asks whether the shared lines could be written earlier [inf].
- **The change.** Do not try to estimate critical-path minutes; there is no per-unit duration model. Minimise stage **depth** under a token budget, and require each edge to name the file or symbol that forces it. Verify then rejects an edge whose only forcing file is generated (`web/dist`, the ledger) or already exists in the skeleton commit.

**C. Planning as delegated steps: change it.**

- **Against.** Ownership gaps come from seams between authors (`mistakes/plan-authoring.md`, "A parallel wave changed signatures whose callers other workers owned" [know]). More planning authors means more seams.
- **For.** Once interfaces are fixed in code, the briefs and contracts for each unit are independent. That step can fan out.
- **The change.** One design lead. Parallel subagents for exploration and for briefs and contracts *after* the skeleton exists. No alternating pressure rounds.

## 2. The design

**Delete:**

- The Stage Necessity Test Q1-Q4.
- "STAGES ARE EXPENSIVE" and "AS FEW SUBAGENTS AS POSSIBLE" (`skills/loom-plan-writer/SKILL.md` §5).
- Rule 7's "as FEW subagents as the work allows" (`skills/loom-orchestration/SKILL.md`).
- The foundation-worker and "w0-seams" pattern.
- The stage-time contract session, and freeze disputes caused by guessed signatures (`references/v2-contracts.md` "written from the stage description alone" [code]).
- Default multi-round `loom pressure` (`commands/pressure.md`, `commands/address.md`).
- Prose `Files owned` parsing (`structural_checks/worker_table.rs`).

**Add:**

1. **Skeleton commit (`plan.skeleton: <ref>`).** The planning lead (or parallel subagents per territory) commits to the plan branch:
   - every new or changed signature, with stub bodies;
   - every module, route, CLI-dispatch and registry line;
   - README section headers;
   - all callers updated so the code compiles;
   - every contract test, compiling and red.

   Stages then own leaf bodies only, so the registry and seam files stop creating Q2 overlaps and the parallelism comes from that. Contract writers already write stubs and throw them away (your note); this keeps them.
2. **`loom plan verify --skeleton`.** It runs the language skill's canonical build and test-collection command (the adapter already exists, `v2-contracts.md:21` [code]) at the skeleton commit, under the gate's own confinement:
   - every contract must be red there, and not from a compile or environment failure (the freeze's existing refusal rules, `v2-contracts.md:66`);
   - each criterion tagged `proves:` must fail at base;
   - zero selected tests is an error.
3. **Structured units in the plan YAML.** Each unit records `id`, `owns: [paths]`, `changes: [symbol]`, `tier` and `brief`. Verify checks two things:
   - every path, anchor and symbol resolves;
   - every file in the repository that contains a changed symbol's name (`rg -w`, so tests and other packages count, in any language) is owned by some unit or waived with a reason.

   This lexical search over-matches, but it misses fewer consumers than the graph [inf].
4. **Shape report in verify:** depth, width at each level, the forcing file of every edge, and an error on edges forced only by generated files.
5. **Generated outputs are not owned by stages.** `web/dist` and similar outputs are rebuilt once, at merge or in integration-verify. The ledger is already lowered by a hook and "no stage owns" it [know: plan-yaml-and-hooks].

**Reuse:**

- `commands/plan/verify/dry_run*.rs` (checkout and confinement).
- `base_tree.rs`.
- The language-skill runner adapters.
- `plan/schema/validation/v2_lints/` for the new lints.
- The merge-resolver sessions for the rare overlap left over (`patterns/merge-and-recovery.md` [know]).
- `loom map --find-all` as a hint only, never as a gate.

**Files affected:** `skills/loom-plan-writer/SKILL.md` §5, `references/stage-sizing.md`, `references/parallelization.md`, `references/v2-contracts.md`, `skills/loom-orchestration/SKILL.md` Rule 7, `commands/pressure.md`, `loom/src/plan/schema/{types_v2.rs, structural_checks*.rs}`, `loom/src/commands/plan/verify/`.

## 3. Expected effect

**Omission classes that become deterministic checks** (estimates, all [inf]):

| Class (entries) | Caught by | Est. caught |
| --- | --- | --- |
| Unverified claim about code (150) | resolve + skeleton compile | ~120 |
| Ownership gap (120) | compile-breaking callers + `rg -w` superset | ~80 |
| Gate that cannot fail (110) | red at skeleton, `proves:` red at base | ~85 |
| Incomplete canonical gate (60) | gate generated from adapter | ~50 |
| Cross-plan overlap, uncommitted inputs (50) | `files:` across in-progress plans, git state | ~45 |
| Size ceiling or ledger (35) | line headroom, ledger unowned | ~25 |
| Contract compile order (25) | removed by skeleton | 25 |
| Environment, sandbox, timeout (45) | skeleton dry run under confinement | ~25 |
| Promise stated only in prose (70) | promise → criterion presence check | ~30 |

That is about 485 of roughly 665 classified entries (~70%). Which entries fall in each class is your measurement; how many each check would catch is my guess.

**What stays with a model reviewer** (one round, read-only): design flaws in behaviour, security and races; contracts that a plausible wrong implementation still passes; "mirror X" property mismatches; whether a criterion actually proves a promise; tests that pin old behaviour and fail only at runtime.

**Depth** [inf]:

- hosted-live: 5 implementation levels → 2 (the spike is a real Q3 checkpoint, then writing, presence and versions run side by side).
- agy-support: 6 → about 2.
- code-quality: barely changes, because large import moves really are ordered.

The median stage-time-to-wall ratio of 1.00 [given] should rise above 1.5 on feature plans. With a standard stage at a 77-minute median [given], each level removed saves about 77 minutes of wall time.

**Planning time** [inf]: the skeleton adds one build-and-fix loop to planning, and the pressure rounds go away. Total planning time should fall if a pressure round costs more than a compile loop. No planning-time measurement exists to confirm this; record one.

## 4. Risks, and what would prove the design wrong

**Risks:**

- Languages with no compile step (Python, JS) only get import and test-collection checks, so ownership coverage there rests on `rg`.
- The skeleton drifts when the base moves under a long planning session.
- More parallel stages means more concurrent sessions, which needs a provider-wide concurrency cap in the scheduler. I did not check whether one exists.
- Shared-worktree collisions between workers' half-finished edits (about 25 logged) are reduced but not removed.

**The design is wrong if** a plan whose skeleton builds still hits unowned compile breaks or contract compile-order failures during stages. It is also wrong if parallel stages create more merge-resolver sessions than the chain time they save.

## 5. Smallest first step

Add only the shape report to `loom plan verify` (no YAML changes): list each edge with the overlapping `files:` entries, sorted into generated, registry and leaf. Run it on all 109 plans. If most of the ~130 overlapping edges are forced only by generated or registry files, the skeleton design is justified.

Then replay hosted-live-collaboration: build its skeleton by hand on its base commit, run the build and the contracts, and count how many of its `planning-omissions.md` entries that would have caught.

## 6. What the candidates miss

- **The candidates check plans; the larger gain is making plans executable.** A skeleton that compiles gets checked by the project's own compiler in any compiled language, which no source-graph extension can match.
- **The agy-boundary failure is an environment mismatch.** Contracts froze in one environment and failed in the gate's (umask 002 temp directories, an unbounded `child.wait()`). Contracts written at plan time and run by `--skeleton` under the gate's own confinement would have shown both before the run. I did not confirm that the dry run uses the gate's umask; check that first.
- **The merge rule counts only tokens** (`stage-sizing.md`, "Size Claude assignments by cost"). A median brief is about 1.85k tokens against about 28k of boot [given], so splitting costs little; the rule should count minutes on the critical path as well.

### Critical Files for Implementation

- skills/loom-plan-writer/SKILL.md
- loom/src/plan/schema/structural_checks.rs
- loom/src/commands/plan/verify/dry_run_classify.rs
- loom/src/commands/plan/verify/dry_run.rs
- skills/loom-plan-writer/references/v2-contracts.md
