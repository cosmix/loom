# Map of areas 4–8 (read-only; nothing changed)

- Question: Where in the tree do disputes and adjudication, review rounds, merge handling, and plan verification live, and how large are the files involved?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (sonnet)
- Status: evidence, not instructions

Lookups used: `loom map --outline` on most files named below, `rg` for literals and callers, and `wc -l`. The map graph is stale (990 files changed since it was built), so I confirmed callers with `rg`. "(inferred)" marks anything I did not read directly.

## Area 4: disputes and adjudication

**Command path.**

- CLI parsing is in `loom/src/cli/types_stage_disputes.rs` (277), `types_stage.rs` (**389**) and `dispatch_stage.rs` (280).
- `loom/src/commands/stage/dispute_kinds.rs` (283) runs `file_dispute` and the client-side precheck. `dispute_criteria.rs` (84), `dispute_next_step.rs` (93) and `dispute_transport.rs` (**399**, socket or relay) do the sending.
- `daemon/server/stage_control.rs::serve_file_dispute` hands the filing to `stage_service/dispute.rs` (**394**, criteria) or `stage_service/dispute_kinds.rs` (320, the other kinds).
- Admission is `stage_service/dispute_admission.rs` (327). Writes go through `dispute_store.rs` (231, `file_under_stage_lock`).
- Budgets: `MAX_DISPUTES_PER_KIND = 3` and `MAX_DISPUTES_PER_STAGE = 6`, both in `models/stage/dispute_budgets.rs:14,17` (**392**, tests inline). Exhaustion calls `refuse_for_review`, which escalates the stage to human review.
- `verdict --wait` lives in `commands/stage/verdict_wait.rs` (**370**), `verdict_wait/report.rs` (**383**), `round.rs` (109) and `refused_filing.rs` (35). The cap is `MAX_VERDICT_WAIT_SECS = 540`.

**The adjudication module** (`loom/src/orchestrator/adjudication/`, 22k lines including tests):

| Group | Files (lines) | Role |
|---|---|---|
| Verdict | `verdict.rs` (**391**), `verdict_kinds.rs` (176), `verdict_narrowing.rs` (350), `verdict_contract.rs` (335), `verdict_freeze_refusal.rs` (**399**), `verdict_indices.rs` (76) | Parse and validate verdicts per kind |
| Apply | `apply.rs` (**378**), `apply_kinds.rs` (363), `apply_accept.rs` (235), `apply_contract*.rs`, `apply_freeze_refusal.rs` (267), `apply_impact.rs`, `apply_integrity.rs`, `apply_persist.rs`, `apply_receipt.rs` | Materialise a verdict into stage state |
| Session | `session.rs` (333), `scan.rs` (229), `record.rs` (213), `requeue.rs` (196), `escalation.rs` (184), `closed_disputes.rs` (173), `counter.rs` (99), `mod.rs` (352) | Judge sessions, scanning, budgets |
| Feedback and patch | `feedback.rs` (327) plus `feedback/`, `plan_patch.rs` (304) | What the next session sees; amendments |
| Prompts | `prompt.rs` (209) and `prompt/*` | Pinned byte for byte by `prompt/tests_golden.rs` (315) |

Prompt files at 370 lines or more: `prompt/criterion.rs` **398**, `freeze_refusal_evidence.rs` **393**, `contract.rs` **372**.

**Core, model and host-verify files (all production):**

- `orchestrator/core/verdict_apply.rs` (311) applies pending verdicts.
- `orchestrator/core/verdict_resume.rs` (211) keeps the waiting session.
- `orchestrator/core/verdict_completion.rs` (210) completes held stages.
- `models/stage/verdict_resume.rs` (99) holds the `resume_from_verdict` transition.
- `host_verify/verdict_complete.rs` (356) and `verdict_reuse.rs` (179) run the completion after a hold.

**What happens to the stage session** (all read):

- **Filing.** `handle_dispute_criteria_for_session` calls `s.try_request_adjudication(...)`. The stage becomes `NeedsAdjudication`. `stage.session` is not cleared by the filing.
- **Waiting.** The agent runs `verdict --wait`, which takes the verdict-wait lease. That is an exclusive `flock` on the session's scratch directory.
- **Landing.** `apply_one_verdict` (`verdict_apply.rs`) claims the verdict. It calls `waiting_session_to_keep` (`verdict_resume.rs:34`), which returns the session only if it is the sole agent, a `Running` stage session, alive, holding a `Held` lease, and the stage is not held.
- **Kept.** If it is kept, the session is not retired first. `settle_kept_session` then does one of two things:
  - A verdict that re-queues resumes the same session. `Stage::resume_from_verdict` moves the stage to `Executing` with no new attempt.
  - A verdict that holds, escalates or parks retires the session afterwards, under the same claim.
- **Otherwise.** `retire_agents_for_verdict` retires the agents, and a fresh session starts on re-queue.
- **Fresh session vs hold.** Per the knowledge doc, a criterion Accept that amends the plan, needs-more-evidence, an accepted contract dispute and a freeze-refusal ruling queue a fresh session. An accepted integrity or impact dispute, or a findings ruling that upholds nothing, holds the stage and the daemon completes it. The doc also lists an upheld finding as a fresh-session case. The code that picks between resume and fresh session for these kinds is not traced.

**The refusal "changes contracts this filing does not dispute".**

- It is raised in `verify/contracts/record_view.rs:128` (158 lines), in `undisputed_refusal`. `store.rs:39` re-exports it.
- Callers: the client precheck `commands/stage/dispute_kinds.rs:126` and daemon admission `stage_service/dispute_admission.rs:172`. `trial_filing_line` feeds `host_verify/wait_report.rs:221`.
- To pass it, every `--replacement <frozen-file>=<path>` must come with a `--contract <id>` for every current contract that frozen file holds. The check uses the freeze record's file map plus the stage's `contracts`. A contract deleted by an amendment is not counted.
- Pin: `record_view_tests.rs:145`.

**Verdict latency** (`.loom/work/disputes/`, only stage `agy-boundary`):

| Dispute | Request to verdict | Request to applied | Notes |
|---|---|---|---|
| 1 (integrity) | 23 s (12:55:10 to 12:55:33) | 29 s | 1 attempt; judge model `sonnet` |
| 2 (contract, 19 contracts) | about 2 m 57 s (13:30:56 to 13:33:53) | about 3 m 03 s | request 47 KB, verdict 23 KB; the judge session started 5 s after the filing |

Apply follows the verdict by about 6 s in both. The daemon tick is the likely cause, but I did not check.

**Tests pinning the behaviour.** Adjudication `*_tests.rs` sit beside each file. Notable ones:

- `orchestrator/core/{verdict_apply,verdict_resume}_tests.rs`
- `orchestrator/core/event_handler/verdict_retirement_tests.rs` (374)
- `commands/stage/verdict_wait/tests.rs` (703) and `verdict_wait_contract_tests.rs`
- `daemon/server/dispute_*_tests.rs` (`dispute_kinds_tests.rs` 558; `dispute_tests.rs` 398 sits right under the cap)
- `stage_service/dispute_*_tests.rs`
- `models/dispute_tests.rs`

## Area 5: review gate (`loom/src/verify/review/`, 4,754 lines in total)

Production files, with the only ones at 370 lines or more flagged:

| File (lines) | Role |
|---|---|
| `gate.rs` (338) | `check`, `check_at_completion`, `stale_review`, `covers_review`, `round_covers`, `harvest_hint`; `covers` = plan v2, standard or integration-verify |
| `store.rs` (**380**), `store_scope.rs` (36) | `ReviewRound`, `record_round`, `load_rounds`, rulings and carried findings; `is_scoped`, `counts_for_gate`, `resolves`, `has_unscoped_round` |
| `fingerprint.rs` (178) | `ChangeFingerprint { value, base, files, behaviour }`, `compute` (asks the daemon), `compute_local`, `changed_since` |
| `churn.rs` (92) | `MAX_COUNTED_REVIEW_ROUNDS = 4`, `ReviewChurn`, `park_reason` |
| `base_move.rs` (201) | Does a round still cover the tree after the merge base moved |
| `frozen_cover.rs` (145), `prose.rs` (49) | Same-base exemptions |
| `observer.rs` (228) | Daemon-or-local fingerprint source |
| `report.rs` (243) | Parse the reviewer's `loom-review` block |
| `handoffs.rs` (247), `verdict_records.rs` (155) | Base evidence and handoffs; rulings and acceptances |

**Hooks** (`loom/src/commands/hook/`):

- `review_start.rs` (132) captures the start fingerprint.
- `review_harvest.rs` (**383**) records the round. Sub-files: `review_harvest_{sweep,scope,failure}.rs`, `review_transcript.rs` (154).
- `reviewer_brief*.rs` and `reviewer_model.rs` (193) build the reviewer's brief and model choice.
- `loom-hooks/subagent-start.sh` (318) calls `review-start` and `review-sweep` at lines 302 and 314. `subagent-stop.sh` calls `review-harvest`.
- Status commands: `commands/stage/review_status.rs` (326) and `integrity_status.rs` (39).

**What counts as a round and what invalidates one:**

- **A counting round** is well-formed (not `malformed`) and has no `scope`. That is `counts_for_gate`.
- **Recording.** The reviewer stop hook records one round per agent per reviewed state. The record uses the start snapshot's fingerprint, and a duplicate of the same report is a no-op. An edit since the start snapshot refuses a new round.
- **Scoped rounds** record `scope` files. They never satisfy the gate, because `check` looks only at the latest `counts_for_gate` round. `no_gate_round` explains that scoped rounds do not count.
- **Scope refusal.** A scoped report is refused only if a scope file or the base changed.
- **Scoped resolutions.** A scoped round can still close a finding on a file in its scope (`resolves`).
- **Staleness.** `covers_review` holds when the fingerprint value is equal. It also holds when the base is equal, both `behaviour` maps are non-empty and they match.
- **Exempt edits.** `behaviour_digest` skips unprotected `.md` files. Protected markdown still counts as behaviour: any path under `skills`, `agents`, `commands`, `loom-hooks`, `.claude`, `.codex`, `tests`, `fixtures` or `guidance`, and names starting `CLAUDE` or `AGENTS`.
- **Other exemption.** On the same base, a change limited to accepted frozen replacements at their frozen digest also passes (`only_intact_frozen`).
- **After a base move** `base_move::unproven_for_stage` must prove the stage's changes are the reviewed ones. Prose is ignored there too.
- **Parking.** `ReviewChurn::exhausted` means 4 or more counted rounds since `review_release_at` and at least one finding still open. Callers are `orchestrator/core/loop_recovery/no_progress.rs` (58), `monitor/review_churn_watch.rs` (62) and `monitor/completion_blockers.rs` (298). Parking sends the stage to an operator, who can approve (which releases the budgets), force-complete or reject. The exact transition is inferred from `park_reason` text.

**Tests:** `gate_tests.rs` (464, over the cap), `gate_base_move_tests.rs`, `gate_scoped_contract_tests.rs`, `gate_hint_tests.rs`, `gate_freshness_tests.rs`, `churn_tests.rs`, `fingerprint_tests.rs`, `store_tests.rs`, `prose_tests.rs`, `frozen_cover_contract_tests.rs`, `observer_tests.rs`. Hook side: `review_harvest_*_tests.rs` (`review_harvest_tests.rs` 430), `reviewer_brief_*_tests.rs`, `loom-hooks/tests/subagent-start-ledger.sh`, `subagent-stop-review-harvest.sh`, and `loom/tests/reviewer_brief_guard_contracts.rs`.

## Area 6: integration-verify and merge

**Integration-verify only (read):**

- **Review before check.** `commands/verify_timing.rs` (**372**) holds `iv_review_refusal`. A full `loom check` is refused when no unscoped round exists, or any finding is open. `--force` bypasses it. The round's fingerprint is not compared, because completion's review gate owns freshness. It runs only for a stage the gate covers (plan v2).
- **Other refusals.** Worker and reviewer refusals apply first. Standard stages get `rounds_refusal` instead.
- **Completion** (`verify/completion/complete_verification_v2.rs`, 196): `integration` adds `reverify_reachable`, and `verify/completion/mod.rs:160` (**392**) adds `aggregated::aggregated_wiring` (172), which re-runs every completed stage's wiring.
- **Full-suite criterion.** Not enforced at completion. `plan/schema/validation_suite.rs` (308) warns when a full-suite run appears outside integration-verify. The signal text in `orchestrator/signals/cache/blocks.rs` says the full suite runs only through `loom check`.
- **Review dimensions** come from the stage's `code_review.dimensions` (`CodeReviewConfig`, `plan/schema/types.rs:90`). They are rendered by `signals/generate.rs::render_review_dimensions` (lines 79 and 334-345, file 377).

**Merge handler.** `orchestrator/core/merge_handler.rs` (262) plus `merge_handler/` (about 30 files, including tests).

- Key production files: `landing.rs` (346), `auto_merge_dispatch.rs` (161), `auto_merge_outcome.rs` (148), `merge_gate.rs` (258), `blocked_retry.rs` (276), `leftover_sweep.rs` (129), `review_route.rs` (165), `resolver_spawn.rs` (**393**), `resolver_attempts.rs` (287), `resolver_exit.rs` (222), `resolver_{give_up,handback,recovery,stop}.rs`, `spawn_failure.rs`.
- `orchestrator/merge_lifecycle.rs` (**385**) holds `finish_verified_merge` (line 364).

**Git merge** (`loom/src/git/merge/`):

- `mod.rs` (360, `merge_stage`, `merge_and_advance`), `tree.rs` (347), `control_paths.rs` (357), `status.rs` (341), `resolved.rs` (351), `in_progress.rs` (214), `checkout_state.rs` (273), `checkout_files.rs` (215), `fast_forward.rs` (218), `lock.rs` (169), `inputs.rs` (93).
- `index_conflict.rs` (310) exports `merge_tree_resolving_index`. It runs `merge_tree`; if the only conflict is `<r>/loom/knowledge/INDEX.md`, it regenerates the index from the merged tree's knowledge blobs and returns `Clean`. Any failure returns the original conflict, so a resolver starts as before.
- Callers: `git/merge/mod.rs:233` (the first attempt) and `merge_handler/resolver_spawn.rs:96` (the clean-merge check before a resolver spawns).
- Pins: `index_conflict_contract_tests.rs` (270), `landing_contract_tests.rs`, `stage_overlap_tests.rs`, `target_guard_tests.rs`.

**Where a job after each merge could attach** (inferred from the code read):

- Three paths verify and then call `merge_lifecycle::finish_verified_merge`: `merge_handler.rs:178` (`finalize_auto_merge`), `landing.rs:289` (resolver landing) and `commands/stage/merge/finish.rs:19` (manual).
- A daemon hook there would see every landing, but that file is **385** lines.
- `leftover_sweep.rs` (`sweep_merged_leftovers`) runs per tick over merged stages and is a lower-risk tick-based attach point.

## Area 7: plan checks and doctrine pins

**Overlap warning.** The only place is `plan/schema/structural_checks.rs` (304), `check_overlapping_files_without_dependency` (line 102), called from `check_file_ownership` and then from `plan/schema/validation.rs:105`.

- It compares every `files:` pattern pair of stages with no transitive dependency either way.
- A string comparison on each pattern's literal prefix, up to the first `*`, `?` or `[`, with the trailing `/` trimmed. It is path-component-wise: equal, or one plus `/` is a prefix of the other. An empty prefix (such as `**/*.rs`) overlaps everything. Nothing is expanded on disk.
- `worker_table.rs` (261) adds intra-stage write-owner warnings and `check_worker_granularity`. Neighbours: `declared_skills.rs` (224) and `brief_paths_tests.rs`.
- `commands/plan/verify/dry_run*.rs` (`dry_run.rs` 348; 11 files) does no `files:` comparison. It runs criteria and checks test breadth.

**Doctrine pins** (`loom/src/orchestrator/signals/` unless noted):

| Test file (lines) | Pins |
|---|---|
| `tests_size.rs` (247) | Byte ceilings: `CLAUDE.md.template` 21,062; `skills/loom-orchestration/SKILL.md` 26,373; stable prefix 8,219; standard boilerplate floor 9,705; plan overview 4,096 |
| `delegation_doctrine_contract_tests.rs` (157) | The same two caps, **duplicated** (21,062 and 26,373); the lead rule agrees across template, orchestration skill, plan-writer skill and references, and `agents/loom-lead-engineer.md` |
| `tests_doctrine.rs` (273) with `tests_doctrine_blocks.rs` (221, literal data) | BLOCK-A, B and D agree across `CLAUDE.md.template`, skills, the `agents/*.md` directory scan and `loom-hooks/_subagent-preamble.txt` |
| `tests_doctrine_v2.rs` (226) | BLOCK-E and BLOCK-F, adapters named in language skills, plan-writer references |
| `v2_section_tests.rs` (332) | BLOCK-E verbatim in `v2_section_review.rs`, frozen-contract blocks, suggestion blocks |
| `tests_doctrine_waiting.rs` (63) | BLOCK-C byte for byte in the orchestration skill |
| `tests_doctrine_gate.rs` (160), `_prefixes.rs` (304), `_commands.rs` (187) | The check flow and prefixes; every `loom` command in templates, skills and hooks resolves in the CLI tree |
| `tests_guidance_manifest.rs` (269) | The template's frozen `###` headings and bullets, plus relocations |
| `tests_commit_timing.rs` (286) | Commit-timing sentinels across surfaces |
| `exploration_doctrine_contract_tests.rs` (128), `allocation_contract_tests.rs` (151) | Codex exploration doctrine; agent frontmatter and effort |
| `loom/tests/{pressure_gate_policy,routing_guidance,planning_guidance,skill_trigger_precision,reviewer_brief_guard,spawn_retrieval}_contracts.rs` | Skills, plan-writer and hooks prose |
| `loom/src/{assets/tests.rs, skills/index_catalog.rs, planning/guidance/*tests*}`, `loom-hooks/tests/*.sh` | Asset placement, the skill index, planning guidance, hook output |

Five other `loom/src` tests (`commands/knowledge/check.rs`, `plan/schema/validation_suite.rs`, `hooks/guard/discipline/read_discipline/tests.rs` and two more) and the `loom-hooks/tests/*.sh` scripts also match the "reads skills or templates" pattern. I did not open them. The length cap itself is enforced by `loom/tests/maintainability.rs` and `loom/tests/file_shape_contracts.rs`, against `loom/maintainability-baseline.txt` (49 lines).

## Area 8: the running plan's footprint (`IN_PROGRESS-PLAN-agy-support.md`)

I parsed the plan's YAML with PyYAML. The stages are `agy-boundary`, `agy-worker-lane`, `agy-lane-guidance`, `agy-reviewer-backends`, `agy-quota`, `agy-accounting`, `integration-verify` (no `files:` entries) and `knowledge-distill` (2). Counts are of `files:` entries.

| Stage | Entries under your directories (count) |
|---|---|
| `agy-boundary` (24) | `native_worker` 4, `process` 1, `loom/tests` 2 |
| `agy-worker-lane` (54, after `agy-boundary`) | `native_worker` 6 globs, `orchestrator/core` 7, `commands/stage` 6, `loom/tests` 6, `loom-hooks` 4, `verify` 1, `host_verify` 1, `plan/schema/**` 1 |
| `agy-lane-guidance` (34, after `agy-worker-lane`) | `orchestrator/signals` 23, `skills` 7, `CLAUDE.md.template` 1, `agents` 1, `README.md` 1 |
| `agy-reviewer-backends` (24, after `agy-worker-lane`) | `loom/tests` 4 |
| `agy-quota` (44, after `agy-lane-guidance` and `agy-reviewer-backends`) | `signals` 5, `README.md` 1 |
| `agy-accounting` (125, after `agy-quota`) | `native_worker` 3, `loom/tests` 3, `README.md` 1 |
| `knowledge-distill` (2, after `integration-verify`) | `README.md` 1 |

Zero entries under `verify` (except one), `adjudication`, `git`, `commands/plan`, `commands/check` (the directory does not exist), `stage_service`, `agents` (except one), `AGENTS.md.template` and the baseline.

Entries worth naming:

- `agy-worker-lane` lists these files in your areas:
  - `orchestrator/core/orchestrator.rs`, `stage_executor.rs` and `inbox_drain/*`
  - `commands/stage/{commit.rs, complete_pipeline.rs, state/loop_recovery/mod.rs, human_review_tests.rs}`
  - `verify/completion/knowledge_scope.rs`
  - `host_verify/submit_native_hold_tests.rs`
  - `plan/schema/**`
- `agy-lane-guidance` lists these files in your areas:
  - `orchestrator/signals/{generate.rs, parse.rs, mod.rs}`
  - `tests_size.rs`, `delegation_doctrine_contract_tests.rs`, `tests_doctrine_blocks.rs`, `tests_doctrine_waiting.rs`, `tests_guidance_manifest.rs`
  - `CLAUDE.md.template`, `skills/loom-orchestration/SKILL.md`, `skills/loom-plan-writer/*` and `agents/loom-lead-engineer.md`
- `agy-reviewer-backends` lists `loom/tests/pressure_gate_policy_contracts.rs`.

## Proposed territories (disjoint file sets)

| Territory | Owns |
|---|---|
| **T1 Disputes** | `orchestrator/adjudication/**`, `orchestrator/core/verdict_*`, `stage_service/dispute*`, `commands/stage/{dispute_*,verdict_wait*}`, `cli/types_stage_disputes*`, `models/dispute*`, `models/stage/{dispute_budgets,verdict_resume}.rs`, `daemon/server/dispute_*`, `verify/contracts/record_view*` |
| **T2 Review gate** | `verify/review/**`, `commands/hook/{review_*,reviewer_*}`, `commands/stage/{review_status,integrity_status}.rs`, `monitor/{review_churn_watch,completion_blockers}.rs`, `loop_recovery/no_progress.rs`, `loom-hooks/subagent-{start,stop}.sh` and their tests |
| **T3 Integration-verify and merge** | `commands/verify_timing*`, `verify/completion/{complete_verification_v2,aggregated}.rs`, `merge_handler/**` (`merge_handler.rs` and its directory), `git/merge/**`, `merge_lifecycle.rs`, and a new post-merge job module |
| **T4 Plan checks and doctrine** | `plan/schema/structural_checks*`, `validation*.rs`, `commands/plan/verify/**`, signals `tests_*` and `*_doctrine_*`, `v2_section*`, `CLAUDE.md.template`, `AGENTS.md.template`, `skills/**`, `agents/**`, `loom-hooks/_subagent-preamble.txt` |

**Shared files, with proposed owner:**

- `verify/completion/mod.rs` (**392**): T3, because it holds the integration-verify branch. T1 and T2 only call it.
- `verify/contracts/record_view.rs`: T1. The rest of `verify/contracts/` is outside these areas.
- `orchestrator/signals/generate.rs` (377) and `v2_section_review.rs`: T4. T3's dimension rendering must go through T4. Both are also in the running plan (`agy-lane-guidance`), so avoid them.
- `cli/types_stage.rs` (**389**) and `cli/dispatch_stage.rs`: T1, with T2 contributing only the `review` subcommand arms.
- `commands/stage/human_review*.rs`: T1. It reads dispute budgets, and the running plan touches `human_review_tests.rs`.
- Duplicate byte ceilings in `tests_size.rs` and `delegation_doctrine_contract_tests.rs`, and `maintainability-baseline.txt`: T4 only.
- `host_verify/{child_kept,freeze,wait,wait_report}.rs`: not in scope, but `verdict_complete.rs` and `verdict_reuse.rs` belong to T1. The files at 392–400 lines there are a split risk.

**Seams:**

- **T2 to T3.** `verify_timing` calls `store::has_unscoped_round`, `store::open_findings` and `gate::covers`. T2 keeps those signatures stable.
- **T1 to T2.** Verdict apply writes rulings, carried findings and acceptances through `verify/review/verdict_records.rs`. The `review::store` file formats are the contract.
- **T1 to T2.** `completion_blockers` and `no_progress` read dispute and review budgets.
- **T3 to T1.** `verify/completion` and `adjudication/apply_kinds` both special-case integration-verify, and `stage_service/dispute.rs` refuses `defer` for it.
- **T4 to all.** Doctrine pins quote text that T1 to T3 emit (signal blocks, the refusal text in `verify_timing`, the `loom check` flow). Any text change needs T4 in the same stage.
- **Running plan.** `agy-worker-lane` and `agy-lane-guidance` collide with T4 on signals, skills and templates, and with T1 and T3 on `orchestrator/core`. Schedule the territories after those stages, or exclude the files named above.
