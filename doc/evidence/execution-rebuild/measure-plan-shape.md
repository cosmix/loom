# Measurement: plan shape

- Question: What do the plan files on disk look like: standard stages per plan, dependency depth and width, workers per stage, and file overlap between dependent stages?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (sonnet)
- Status: evidence, not instructions

## Method

Two Python scripts walked `doc/plans` (skipping the `briefs` directories) and read the YAML block after the `loom METADATA` marker of each plan file. `plan_dag.py` counted standard stages per plan, the critical path and the maximum width over standard stages, the rows of each stage's worker table and their tiers, the contracts per plan, the citations of the Stage Necessity Test questions Q1 to Q4 in the plan prose, and the dependency edges between standard stages whose `files:` globs overlap. `plan_dag2.py` listed the hot overlap paths, the size of v2 stage descriptions, and the stages of the agy-support plan. Both scripts take the repository root as their only argument and need PyYAML.

The raw output counts 110 plans because it includes the plan written that day. The text of the program in `doc/plans/execution-rebuild/index.md` quotes 109. One path in the output, `web/src/plan/<home>/**`, was written with a placeholder for its `home` directory name.

## Output

````text
=== plan_dag.py output ===
plan | v | std stages | critical path (std) | max width | workers per stage | Q cites | contracts
DONE-PLAN-codex-accounting.md | 2 | 1 | 1 | 1 | [0] | {'Q1': 1, 'Q2': 1, 'Q3': 1, 'Q4': 1} | 9
DONE-PLAN-pressure-fallback-and-plan-stats.md | 2 | 1 | 1 | 1 | [5] | {'Q1': 1, 'Q2': 0, 'Q3': 0, 'Q4': 1} | 16
IN_PROGRESS-PLAN-agy-support.md | 2 | 6 | 5 | 2 | [0, 0, 0, 0, 0, 0] | {'Q1': 2, 'Q2': 5, 'Q3': 1, 'Q4': 5} | 90
PLAN-autonomous-recovery.md | 2 | 5 | 2 | 3 | [6, 5, 3, 3, 4] | {'Q1': 1, 'Q2': 4, 'Q3': 0, 'Q4': 4} | 57
PLAN-ignored-plan-inputs.md | 2 | 1 | 1 | 1 | [0] | {'Q1': 1, 'Q2': 0, 'Q3': 0, 'Q4': 1} | 6
PLAN-live-test-lane.md | 2 | 5 | 4 | 2 | [4, 3, 2, 3, 4] | {'Q1': 1, 'Q2': 0, 'Q3': 2, 'Q4': 5} | 62
PLAN-loom-ui-mods.md | 2 | 1 | 1 | 1 | [3] | {'Q1': 1, 'Q2': 0, 'Q3': 0, 'Q4': 1} | 12
PLAN-model-router-hooks.md | 1 | 2 | 2 | 1 | [0, 0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
PLAN-vm-test-devices.md | 2 | 1 | 1 | 1 | [2] | {'Q1': 1, 'Q2': 0, 'Q3': 0, 'Q4': 1} | 9
PLAN-web-host-graft-followthrough.md | 1 | 1 | 1 | 1 | [7] | {'Q1': 1, 'Q2': 0, 'Q3': 0, 'Q4': 1} | 0
archive/DONE-PLAN-accept-edits-and-remote-control.md | 1 | 1 | 1 | 1 | [0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-anti-slop-thoroughness.md | 1 | 2 | 1 | 2 | [0, 0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-automatic-knowledge-and-source-graph.md | 1 | 4 | 3 | 2 | [0, 0, 0, 0] | {'Q1': 1, 'Q2': 1, 'Q3': 0, 'Q4': 2} | 0
archive/DONE-PLAN-autonomous-criteria-adjudication.md | 1 | 3 | 2 | 2 | [0, 0, 0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-code-quality-remediation.md | 2 | 11 | 9 | 2 | [9, 4, 6, 6, 3, 10, 6, 4, 14, 4, 10] | {'Q1': 1, 'Q2': 11, 'Q3': 2, 'Q4': 2} | 49
archive/DONE-PLAN-codex-native-smoke.md | 1 | 1 | 1 | 1 | [0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-container-backend-hardening.md | 1 | 3 | 3 | 1 | [0, 0, 0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-container-backend.md | 1 | 4 | 4 | 1 | [0, 0, 0, 0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-container-security-hardening.md | 1 | 3 | 3 | 1 | [0, 0, 0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-contract-phase-autonomy.md | 2 | 2 | 2 | 1 | [4, 4] | {'Q1': 1, 'Q2': 1, 'Q3': 0, 'Q4': 0} | 10
archive/DONE-PLAN-cwd-knowledge-resolution.md | 1 | 1 | 1 | 1 | [0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-delegation-doctrine-and-agent-tree.md | 2 | 3 | 2 | 2 | [5, 3, 2] | {'Q1': 0, 'Q2': 1, 'Q3': 0, 'Q4': 2} | 30
archive/DONE-PLAN-docs-root.md | 2 | 2 | 2 | 1 | [0, 0] | {'Q1': 1, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 22
archive/DONE-PLAN-dry-consolidation.md | 2 | 6 | 2 | 3 | [6, 13, 4, 2, 4, 3] | {'Q1': 6, 'Q2': 2, 'Q3': 1, 'Q4': 4} | 35
archive/DONE-PLAN-fewer-disputes.md | 2 | 3 | 3 | 1 | [8, 6, 3] | {'Q1': 1, 'Q2': 3, 'Q3': 1, 'Q4': 1} | 48
archive/DONE-PLAN-findings-rethink.md | 2 | 3 | 3 | 1 | [5, 4, 2] | {'Q1': 2, 'Q2': 1, 'Q3': 0, 'Q4': 0} | 24
archive/DONE-PLAN-fix-codex-findings.md | 1 | 1 | 1 | 1 | [0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-fix-container-backend-ux.md | 1 | 1 | 1 | 1 | [0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-fix-hook-false-positives.md | 1 | 1 | 1 | 1 | [0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-fix-merge-conflict-session.md | 1 | 1 | 1 | 1 | [0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-full-suite-at-gate.md | 2 | 1 | 1 | 1 | [3] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 2
archive/DONE-PLAN-gate-dedup.md | 2 | 1 | 1 | 1 | [5] | {'Q1': 1, 'Q2': 1, 'Q3': 1, 'Q4': 1} | 6
archive/DONE-PLAN-gate-pass-reuse.md | 2 | 2 | 2 | 1 | [3, 2] | {'Q1': 2, 'Q2': 2, 'Q3': 2, 'Q4': 2} | 19
archive/DONE-PLAN-global-statistics.md | 2 | 1 | 1 | 1 | [5] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 16
archive/DONE-PLAN-harden-pre-commit-partial-staging.md | 1 | 1 | 1 | 1 | [2] | {'Q1': 1, 'Q2': 1, 'Q3': 1, 'Q4': 1} | 0
archive/DONE-PLAN-hook-false-positives.md | 2 | 1 | 1 | 1 | [7] | {'Q1': 1, 'Q2': 0, 'Q3': 0, 'Q4': 1} | 9
archive/DONE-PLAN-host-verification.md | 2 | 2 | 2 | 1 | [3, 4] | {'Q1': 2, 'Q2': 1, 'Q3': 1, 'Q4': 2} | 19
archive/DONE-PLAN-kept-pass-reuse.md | 2 | 1 | 1 | 1 | [0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 8
archive/DONE-PLAN-knowledge-bootstrap-command.md | 1 | 1 | 1 | 1 | [3] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-knowledge-source-graph-contracts.md | 1 | 4 | 3 | 2 | [0, 0, 0, 0] | {'Q1': 4, 'Q2': 2, 'Q3': 1, 'Q4': 0} | 0
archive/DONE-PLAN-live-ledger-dashboard.md | 1 | 2 | 2 | 1 | [5, 5] | {'Q1': 0, 'Q2': 1, 'Q3': 1, 'Q4': 1} | 0
archive/DONE-PLAN-logic-bug-review.md | 2 | 1 | 1 | 1 | [0] | {'Q1': 1, 'Q2': 1, 'Q3': 0, 'Q4': 1} | 3
archive/DONE-PLAN-loom-config-command.md | 1 | 2 | 2 | 1 | [0, 0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-loom-context-retrieval-and-containment.md | 1 | 4 | 3 | 2 | [0, 0, 0, 0] | {'Q1': 4, 'Q2': 3, 'Q3': 2, 'Q4': 2} | 0
archive/DONE-PLAN-loom-efficiency-and-acceptance.md | 1 | 5 | 2 | 4 | [2, 2, 6, 2, 3] | {'Q1': 3, 'Q2': 0, 'Q3': 0, 'Q4': 4} | 0
archive/DONE-PLAN-loom-observability-and-hooks.md | 1 | 3 | 2 | 2 | [0, 0, 0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-loom-plan-verify.md | 1 | 1 | 1 | 1 | [0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-loom-pressure-command.md | 1 | 1 | 1 | 1 | [0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-loop-recovery.md | 1 | 3 | 3 | 1 | [0, 0, 0] | {'Q1': 0, 'Q2': 3, 'Q3': 2, 'Q4': 1} | 0
archive/DONE-PLAN-model-allocation.md | 2 | 2 | 2 | 1 | [3, 3] | {'Q1': 3, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 9
archive/DONE-PLAN-model-routing.md | 2 | 2 | 1 | 2 | [5, 3] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 2} | 20
archive/DONE-PLAN-native-codex-workers.md | 2 | 5 | 4 | 2 | [5, 4, 5, 5, 2] | {'Q1': 3, 'Q2': 2, 'Q3': 2, 'Q4': 2} | 31
archive/DONE-PLAN-open-issues-19-24.md | 2 | 3 | 3 | 1 | [5, 3, 7] | {'Q1': 1, 'Q2': 3, 'Q3': 0, 'Q4': 2} | 15
archive/DONE-PLAN-planner-follow-ups.md | 2 | 5 | 4 | 2 | [5, 3, 5, 8, 6] | {'Q1': 8, 'Q2': 5, 'Q3': 0, 'Q4': 7} | 37
archive/DONE-PLAN-planner-hosted-review.md | 2 | 5 | 2 | 4 | [2, 3, 2, 3, 2] | {'Q1': 1, 'Q2': 0, 'Q3': 0, 'Q4': 4} | 26
archive/DONE-PLAN-planner-issue-fixes.md | 2 | 3 | 2 | 2 | [3, 2, 3] | {'Q1': 0, 'Q2': 2, 'Q3': 0, 'Q4': 3} | 16
archive/DONE-PLAN-planner-polish.md | 2 | 2 | 2 | 1 | [3, 7] | {'Q1': 2, 'Q2': 2, 'Q3': 0, 'Q4': 0} | 10
archive/DONE-PLAN-planner-review-fixes.md | 2 | 4 | 3 | 2 | [4, 4, 3, 4] | {'Q1': 4, 'Q2': 6, 'Q3': 0, 'Q4': 2} | 22
archive/DONE-PLAN-planner-ui-redesign.md | 1 | 8 | 5 | 2 | [0, 0, 0, 0, 0, 0, 0, 0] | {'Q1': 7, 'Q2': 2, 'Q3': 0, 'Q4': 3} | 0
archive/DONE-PLAN-portal-token-savings.md | 2 | 3 | 1 | 3 | [2, 2, 2] | {'Q1': 0, 'Q2': 0, 'Q3': 1, 'Q4': 3} | 43
archive/DONE-PLAN-release-versioning-config-and-loom-dir.md | 1 | 7 | 4 | 3 | [4, 0, 0, 0, 0, 0, 0] | {'Q1': 2, 'Q2': 4, 'Q3': 0, 'Q4': 1} | 0
archive/DONE-PLAN-remove-container-backend.md | 1 | 3 | 2 | 2 | [0, 0, 0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-retrieval-adoption.md | 2 | 2 | 1 | 2 | [0, 0] | {'Q1': 0, 'Q2': 2, 'Q3': 0, 'Q4': 2} | 16
archive/DONE-PLAN-review-remediation.md | 2 | 11 | 2 | 7 | [6, 6, 3, 4, 4, 5, 4, 7, 4, 3, 4] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 88
archive/DONE-PLAN-scheduler-busy-status.md | 2 | 1 | 1 | 1 | [3] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 12
archive/DONE-PLAN-settings-lanes.md | 1 | 1 | 1 | 1 | [4] | {'Q1': 1, 'Q2': 1, 'Q3': 1, 'Q4': 1} | 0
archive/DONE-PLAN-solo-multi-chat.md | 2 | 3 | 3 | 1 | [4, 2, 2] | {'Q1': 4, 'Q2': 2, 'Q3': 0, 'Q4': 2} | 24
archive/DONE-PLAN-split-knowledge-distill.md | 1 | 3 | 3 | 1 | [0, 0, 0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-stage-exits-and-environment.md | 2 | 3 | 2 | 2 | [4, 3, 3] | {'Q1': 2, 'Q2': 2, 'Q3': 0, 'Q4': 2} | 16
archive/DONE-PLAN-stage-exits-and-guards.md | 2 | 1 | 1 | 1 | [12] | {'Q1': 1, 'Q2': 1, 'Q3': 1, 'Q4': 1} | 12
archive/DONE-PLAN-stage-throughput.md | 2 | 4 | 2 | 3 | [3, 2, 3, 3] | {'Q1': 1, 'Q2': 1, 'Q3': 0, 'Q4': 3} | 36
archive/DONE-PLAN-subagent-discipline-and-hierarchical-knowledge.md | 1 | 3 | 1 | 3 | [0, 0, 0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-target-ref-guard.md | 2 | 2 | 2 | 1 | [2, 3] | {'Q1': 0, 'Q2': 0, 'Q3': 3, 'Q4': 3} | 27
archive/DONE-PLAN-test-git-support.md | 2 | 2 | 2 | 1 | [1, 11] | {'Q1': 1, 'Q2': 0, 'Q3': 3, 'Q4': 0} | 11
archive/DONE-PLAN-token-flow.md | 2 | 3 | 2 | 2 | [6, 2, 5] | {'Q1': 3, 'Q2': 1, 'Q3': 0, 'Q4': 1} | 37
archive/DONE-PLAN-token-optimization-2026-09-13.md | 1 | 4 | 4 | 1 | [3, 2, 3, 3] | {'Q1': 0, 'Q2': 3, 'Q3': 3, 'Q4': 0} | 0
archive/DONE-PLAN-token-reduction.md | 1 | 5 | 3 | 2 | [0, 0, 0, 0, 0] | {'Q1': 0, 'Q2': 4, 'Q3': 0, 'Q4': 1} | 0
archive/DONE-PLAN-trace-screens-redesign.md | 2 | 1 | 1 | 1 | [5] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 14
archive/DONE-PLAN-typed-config-values.md | 1 | 1 | 1 | 1 | [5] | {'Q1': 1, 'Q2': 1, 'Q3': 1, 'Q4': 1} | 0
archive/DONE-PLAN-unify-acceptance.md | 1 | 1 | 1 | 1 | [0] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 0
archive/DONE-PLAN-verification-v2.md | 1 | 9 | 6 | 3 | [5, 7, 5, 5, 3, 5, 3, 4, 2] | {'Q1': 5, 'Q2': 2, 'Q3': 0, 'Q4': 3} | 0
archive/DONE-PLAN-web-terminal.md | 1 | 1 | 1 | 1 | [6] | {'Q1': 1, 'Q2': 1, 'Q3': 1, 'Q4': 1} | 0
archive/DONE-PLAN-webui-settings-themes-notifications.md | 1 | 1 | 1 | 1 | [3] | {'Q1': 1, 'Q2': 1, 'Q3': 1, 'Q4': 1} | 0
execution-rebuild/PLAN-tail-and-shape.md | 2 | 5 | 2 | 4 | [6, 3, 4, 3, 6] | {'Q1': 4, 'Q2': 4, 'Q3': 2, 'Q4': 6} | 37
feat-planner/archive/DONE-PLAN-feat-planner-01-documents.md | 2 | 2 | 2 | 1 | [8, 12] | {'Q1': 1, 'Q2': 0, 'Q3': 1, 'Q4': 1} | 31
feat-planner/archive/DONE-PLAN-feat-planner-02-server.md | 2 | 3 | 3 | 1 | [1, 19, 14] | {'Q1': 2, 'Q2': 0, 'Q3': 1, 'Q4': 1} | 20
feat-planner/archive/DONE-PLAN-feat-planner-03-file-mode.md | 2 | 3 | 3 | 1 | [11, 11, 12] | {'Q1': 2, 'Q2': 1, 'Q3': 0, 'Q4': 2} | 21
feat-planner/archive/DONE-PLAN-feat-planner-04-summary-store.md | 2 | 2 | 2 | 1 | [13, 0] | {'Q1': 1, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 26
feat-planner/archive/DONE-PLAN-feat-planner-05-concept-mode.md | 2 | 2 | 2 | 1 | [7, 10] | {'Q1': 2, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 19
feat-planner/archive/DONE-PLAN-feat-planner-06-session-sandbox.md | 2 | 1 | 1 | 1 | [8] | {'Q1': 1, 'Q2': 0, 'Q3': 0, 'Q4': 1} | 16
feat-planner/archive/DONE-PLAN-feat-planner-07-session-bridge.md | 2 | 2 | 2 | 1 | [7, 5] | {'Q1': 1, 'Q2': 0, 'Q3': 1, 'Q4': 1} | 33
feat-planner/archive/DONE-PLAN-feat-planner-08-guidance.md | 2 | 1 | 1 | 1 | [12] | {'Q1': 1, 'Q2': 0, 'Q3': 0, 'Q4': 1} | 11
feat-planner/archive/DONE-PLAN-feat-planner-09-chat.md | 2 | 2 | 2 | 1 | [8, 16] | {'Q1': 2, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 32
feat-planner/archive/DONE-PLAN-feat-planner-10-summary-rebuilds.md | 2 | 2 | 2 | 1 | [6, 3] | {'Q1': 2, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 25
feat-planner/archive/DONE-PLAN-feat-planner-11-execution-handoff.md | 2 | 3 | 3 | 1 | [7, 14, 6] | {'Q1': 2, 'Q2': 0, 'Q3': 1, 'Q4': 2} | 30
feat-planner/archive/DONE-PLAN-feat-planner-12-ui-repair.md | 2 | 6 | 3 | 4 | [4, 3, 4, 3, 3, 3] | {'Q1': 2, 'Q2': 1, 'Q3': 0, 'Q4': 2} | 21
feat-planner/archive/DONE-PLAN-feat-planner-13-planner-redesign.md | 2 | 4 | 4 | 1 | [6, 4, 3, 2] | {'Q1': 2, 'Q2': 1, 'Q3': 0, 'Q4': 2} | 22
feat-planner/archive/DONE-PLAN-feat-planner-14-live-preview-editor.md | 2 | 1 | 1 | 1 | [2] | {'Q1': 1, 'Q2': 0, 'Q3': 1, 'Q4': 1} | 22
feat-planner/archive/DONE-PLAN-planner-background-activity-and-skills.md | 2 | 3 | 3 | 1 | [5, 5, 4] | {'Q1': 3, 'Q2': 3, 'Q3': 3, 'Q4': 5} | 22
feat-planner/archive/DONE-PLAN-planner-feedback-fixes.md | 2 | 3 | 1 | 3 | [9, 2, 3] | {'Q1': 1, 'Q2': 0, 'Q3': 0, 'Q4': 3} | 12
feat-planner/archive/DONE-PLAN-planning-trace.md | 2 | 5 | 4 | 2 | [4, 0, 3, 3, 2] | {'Q1': 10, 'Q2': 8, 'Q3': 0, 'Q4': 6} | 35
optim-token/archive/DONE-PLAN-01-doctrine-truth-and-plan-guards.md | 2 | 1 | 1 | 1 | [9] | {'Q1': 0, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 6
optim-token/archive/DONE-PLAN-02-delivery-truth.md | 2 | 1 | 1 | 1 | [5] | {'Q1': 1, 'Q2': 0, 'Q3': 0, 'Q4': 1} | 7
optim-token/archive/DONE-PLAN-03-usage-evidence.md | 2 | 2 | 2 | 1 | [5, 5] | {'Q1': 0, 'Q2': 2, 'Q3': 0, 'Q4': 2} | 18
optim-token/archive/DONE-PLAN-04-dependency-findings.md | 2 | 1 | 1 | 1 | [6] | {'Q1': 1, 'Q2': 1, 'Q3': 1, 'Q4': 1} | 7
optim-token/archive/DONE-PLAN-05-guidance-and-gate-output.md | 2 | 1 | 1 | 1 | [5] | {'Q1': 1, 'Q2': 0, 'Q3': 0, 'Q4': 1} | 1
optim-token/archive/DONE-PLAN-06-sandbox-route-closure.md | 2 | 1 | 1 | 1 | [6] | {'Q1': 1, 'Q2': 1, 'Q3': 1, 'Q4': 1} | 2
planner-collaboration/DONE-PLAN-hosted-foundation.md | 2 | 3 | 2 | 2 | [7, 5, 2] | {'Q1': 3, 'Q2': 0, 'Q3': 0, 'Q4': 0} | 64
planner-collaboration/DONE-PLAN-hosted-live-collaboration.md | 2 | 6 | 6 | 1 | [3, 4, 3, 3, 3, 2] | {'Q1': 2, 'Q2': 0, 'Q3': 1, 'Q4': 3} | 70
planner-collaboration/DONE-PLAN-hosted-rooms-and-reviews.md | 2 | 4 | 3 | 2 | [1, 5, 5, 4] | {'Q1': 4, 'Q2': 3, 'Q3': 1, 'Q4': 1} | 41
PLANS 110
std stages: median 2.0 mean 2.74
critical/std ratio mean 0.86
plans fully serial (crit==std, std>1) 34 of multi-stage 71 single-stage 39
max width ==1 73 width>=3 13
workers/stage: n 301 median 3 mean 3.31 max 19 zero-table 91 hist {0: 91, 1: 3, 2: 31, 3: 55, 4: 34, 5: 33, 6: 19, 7: 10, 8: 5, 9: 3, 10: 3, 11: 3, 12: 4, 13: 2, 14: 3, 16: 1, 19: 1}
tiers {'sonnet': 282, 'haiku': 35, 'opus': 171, 'codex': 459, 'other': 38}
std->std edges 189 with files overlap 130
Q cites total {'Q1': 147, 'Q2': 118, 'Q3': 50, 'Q4': 142}

=== plan_dag2.py output ===
== agy-support stages
agy-boundary | type standard | deps [] | files 24 | contracts 19 | desc chars 25625 | implementers ['claude'] | table header lines []
agy-worker-lane | type standard | deps ['agy-boundary'] | files 54 | contracts 21 | desc chars 16641 | implementers ['claude'] | table header lines []
agy-lane-guidance | type standard | deps ['agy-worker-lane'] | files 34 | contracts 10 | desc chars 8065 | implementers ['claude'] | table header lines []
agy-reviewer-backends | type standard | deps ['agy-worker-lane'] | files 24 | contracts 14 | desc chars 14941 | implementers ['claude'] | table header lines []
agy-quota | type standard | deps ['agy-lane-guidance', 'agy-reviewer-backends'] | files 44 | contracts 17 | desc chars 16101 | implementers ['claude'] | table header lines []
agy-accounting | type standard | deps ['agy-quota'] | files 125 | contracts 9 | desc chars 15251 | implementers ['claude'] | table header lines []
integration-verify | type integration-verify | deps ['agy-accounting'] | files 0 | contracts 0 | desc chars 12401 | implementers ['claude'] | table header lines []
knowledge-distill | type knowledge-distill | deps ['integration-verify'] | files 2 | contracts 0 | desc chars 15560 | implementers ['claude'] | table header lines []
Q> Stage Necessity Test: Q2 and Q3 hold. The next stage (agy-worker-lane) edits
Q> here before the worker lane, the reviewer backends and quota build on them. Q4 holds as well: this
Q> Stage Necessity Test: Q2 and Q4. It shares loom/src/native_worker/supervisor/mod.rs and
Q> Stage Necessity Test: Q1 yes. The signal section needs `AgyLane` and `crate::agy::agy_lane`
Q> Stage Necessity Test: Q2 and Q4. It shares web/dist with the later web stages and sits after
Q> Stage Necessity Test: Q2 and Q4 force the stage. It shares `README.md` with agy-lane-guidance
Q> and it needs both earlier stages merged (Q1: the agy lane wording and the `## Agy Implementers`
Q> Stage Necessity Test: Q2 and Q4. The stage reads journal events that agy-worker-lane
overlap edges 130 with <=2 overlapping paths 62 median overlap ratio 0.31
hot overlap paths [('loom/maintainability-baseline.txt', 15), ('maintainability-baseline.txt', 7), ('loom/src/planning/guidance/**', 7), ('loom/src/cli/dispatch.rs', 7), ('web/src/plan/api/schema.ts', 7), ('web/dist/**', 5), ('src/**', 5), ('tests/**', 5), ('web/src/plan/help/**', 5), ('loom/src/orchestrator/signals/**', 5), ('web/src/plan/ui/DESIGN.md', 5), ('web/src/plan/**', 5), ('loom/src/cli/**', 5), ('loom/src/plan_server/wire/mod.rs', 5), ('loom/src/plan_server/chat/**', 4), ('loom/src/plan_server/routes.rs', 4), ('web/src/plan/<home>/**', 4), ('loom/src/lib.rs', 4), ('loom/src/cli/types.rs', 4), ('loom/src/plan_server/hosted/access/frames.rs', 4), ('loom/src/plan_server/wire/message.rs', 4), ('README.md', 3), ('loom/src/commands/knowledge/**', 3), ('src/native_worker/**', 3), ('loom/src/**', 3)]
v2 std stage: desc chars median 9549.0 p90 17120 | files median 20.5 p90 53 | contracts median 8.0 p90 17 n 198
````

## plan_dag.py

````python
import sys, re, os, json, fnmatch, statistics
try:
    import yaml
except Exception as e:
    print("NOYAML", e); sys.exit(3)
root = sys.argv[1]
files = []
for d, dn, fn in os.walk(os.path.join(root, 'doc/plans')):
    if '/briefs' in d: continue
    for f in fn:
        if f.endswith('.md'): files.append(os.path.join(d, f))
def overlap(a, b):
    for x in a:
        for y in b:
            if x == y or fnmatch.fnmatch(x, y) or fnmatch.fnmatch(y, x): return True
            xs, ys = x.split('*')[0], y.split('*')[0]
            if ('*' in x and y.startswith(xs) and xs) or ('*' in y and x.startswith(ys) and ys): return True
    return False
rows = []; agg_workers = []; agg_tiers = {}; edge_tot = 0; edge_ovl = 0; qc = {}
for p in sorted(files):
    t = open(p, encoding='utf-8', errors='replace').read()
    i = t.find('<!-- loom METADATA')
    if i < 0: continue
    m = re.search(r'~~~yaml\n(.*?)\n~~~|```yaml\n(.*?)\n```', t[i:], re.S)
    if not m: continue
    try:
        y = yaml.safe_load(m.group(1) or m.group(2))
    except Exception as e:
        rows.append((os.path.relpath(p, root), 'YAMLERR')); continue
    lo = y.get('loom', y) if isinstance(y, dict) else {}
    st = lo.get('stages') or []
    ids = {s['id']: s for s in st if isinstance(s, dict) and 'id' in s}
    def typ(s): return s.get('stage_type', 'standard')
    std = [s for s in ids.values() if typ(s) == 'standard']
    depth = {}
    def dep(sid, seen=()):
        if sid in depth: return depth[sid]
        s = ids.get(sid)
        if s is None or sid in seen: return 0
        own = 1 if typ(s) == 'standard' else 0
        d = own + max([dep(x, seen + (sid,)) for x in (s.get('dependencies') or [])] or [0])
        depth[sid] = d; return d
    for s in ids: dep(s)
    crit = max([depth[s['id']] for s in std] or [0])
    lv = {}
    for s in std: lv[depth[s['id']]] = lv.get(depth[s['id']], 0) + 1
    width = max(lv.values() or [0])
    wk = []
    for s in std:
        desc = s.get('description') or ''
        n = 0; tiers = []; hdr = None
        for line in desc.splitlines():
            l = line.strip()
            if l.startswith('|'):
                cells = [c.strip() for c in l.strip('|').split('|')]
                if hdr is None:
                    if any(c.lower() == 'worker' for c in cells): hdr = [c.lower() for c in cells]
                    continue
                if set(''.join(cells)) <= set('-: '): continue
                n += 1
                if 'tier' in hdr and len(cells) == len(hdr): tiers.append(cells[hdr.index('tier')].lower())
            else:
                pass
        wk.append(n); agg_workers.append(n)
        for tr in tiers:
            k = 'codex' if 'codex' in tr else ('haiku' if 'haiku' in tr else ('sonnet' if 'sonnet' in tr else ('opus' if ('opus' in tr or 'lead' in tr) else 'other')))
            agg_tiers[k] = agg_tiers.get(k, 0) + 1
        for d in (s.get('dependencies') or []):
            if d in ids and typ(ids[d]) == 'standard':
                edge_tot += 1
                if overlap(s.get('files') or [], ids[d].get('files') or []): edge_ovl += 1
    prose = t[:i]
    q = {k: len(re.findall(r'\b' + k + r'\b', prose)) for k in ('Q1', 'Q2', 'Q3', 'Q4')}
    for k, v in q.items(): qc[k] = qc.get(k, 0) + v
    ncon = sum(len(s.get('contracts') or []) for s in std)
    rows.append((os.path.relpath(p, root).replace('doc/plans/', ''), lo.get('version', 1), len(std), crit, width, wk, q, ncon))
print('plan | v | std stages | critical path (std) | max width | workers per stage | Q cites | contracts')
for r in rows: print(' | '.join(str(x) for x in r))
ok = [r for r in rows if len(r) > 2 and r[2] > 0]
print('PLANS', len(ok))
print('std stages: median', statistics.median([r[2] for r in ok]), 'mean', round(statistics.mean([r[2] for r in ok]), 2))
print('critical/std ratio mean', round(statistics.mean([r[3] / r[2] for r in ok]), 2))
print('plans fully serial (crit==std, std>1)', sum(1 for r in ok if r[3] == r[2] and r[2] > 1), 'of multi-stage', sum(1 for r in ok if r[2] > 1), 'single-stage', sum(1 for r in ok if r[2] == 1))
print('max width ==1', sum(1 for r in ok if r[4] == 1), 'width>=3', sum(1 for r in ok if r[4] >= 3))
aw = [w for w in agg_workers]
print('workers/stage: n', len(aw), 'median', statistics.median(aw), 'mean', round(statistics.mean(aw), 2), 'max', max(aw), 'zero-table', sum(1 for w in aw if w == 0), 'hist', {k: aw.count(k) for k in sorted(set(aw))})
print('tiers', agg_tiers)
print('std->std edges', edge_tot, 'with files overlap', edge_ovl)
print('Q cites total', qc)
````

## plan_dag2.py

````python
import sys, re, os, fnmatch, statistics, collections
import yaml
root = sys.argv[1]
files = []
for d, dn, fn in os.walk(os.path.join(root, 'doc/plans')):
    if '/briefs' in d: continue
    for f in fn:
        if f.endswith('.md'): files.append(os.path.join(d, f))
def match(x, y):
    if x == y or fnmatch.fnmatch(x, y) or fnmatch.fnmatch(y, x): return True
    xs, ys = x.split('*')[0], y.split('*')[0]
    return bool(('*' in x and xs and y.startswith(xs)) or ('*' in y and ys and x.startswith(ys)))
hot = collections.Counter(); ratios = []; small = 0; tot = 0; desc_len = []; files_per_stage = []; con_per_stage = []
for p in sorted(files):
    t = open(p, encoding='utf-8', errors='replace').read()
    i = t.find('<!-- loom METADATA')
    if i < 0: continue
    m = re.search(r'```yaml\n(.*?)\n```', t[i:], re.S)
    if not m: continue
    try: y = yaml.safe_load(m.group(1))
    except Exception: continue
    lo = y.get('loom', y)
    st = [s for s in (lo.get('stages') or []) if isinstance(s, dict) and 'id' in s]
    ids = {s['id']: s for s in st}
    std = [s for s in st if s.get('stage_type', 'standard') == 'standard']
    for s in std:
        if lo.get('version', 1) == 2:
            desc_len.append(len(s.get('description') or '')); files_per_stage.append(len(s.get('files') or [])); con_per_stage.append(len(s.get('contracts') or []))
        for d in (s.get('dependencies') or []):
            if d in ids and ids[d].get('stage_type', 'standard') == 'standard':
                a, b = s.get('files') or [], ids[d].get('files') or []
                ov = [x for x in a if any(match(x, z) for z in b)]
                if not ov: continue
                tot += 1
                r = len(ov) / max(1, min(len(a), len(b)))
                ratios.append(r)
                if len(ov) <= 2: small += 1
                for x in ov: hot[x] += 1
    if 'agy-support' in p and 'codex-' not in p:
        print('== agy-support stages')
        for s in st:
            d = s.get('description') or ''
            print(s['id'], '| type', s.get('stage_type', 'standard'), '| deps', s.get('dependencies'), '| files', len(s.get('files') or []), '| contracts', len(s.get('contracts') or []), '| desc chars', len(d), '| implementers', s.get('implementers'), '| table header lines', [l.strip()[:90] for l in d.splitlines() if l.strip().startswith('|') and ('Brief' in l or 'brief' in l)][:1])
        pr = t[:i]
        for mm in re.finditer(r'[^\n]*\bQ[1-4]\b[^\n]*', pr):
            print('Q>', mm.group(0)[:420])
print('overlap edges', tot, 'with <=2 overlapping paths', small, 'median overlap ratio', round(statistics.median(ratios), 2))
print('hot overlap paths', hot.most_common(25))
print('v2 std stage: desc chars median', statistics.median(desc_len), 'p90', sorted(desc_len)[int(len(desc_len) * 0.9)], '| files median', statistics.median(files_per_stage), 'p90', sorted(files_per_stage)[int(len(files_per_stage) * 0.9)], '| contracts median', statistics.median(con_per_stage), 'p90', sorted(con_per_stage)[int(len(con_per_stage) * 0.9)], 'n', len(desc_len))
````
