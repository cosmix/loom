# Prior work: PLAN-loom-priority-fixes

`doc/plans/PLAN-loom-priority-fixes.md` carves fifteen self-contained fixes out of this plan and runs first. Each of its stages reuses the design of one or more stages here, narrowed to the fix and rewritten against the base tree. After it merges, part of several stages here is already in the tree, and every stage below edits at least one file the smaller plan changed.

Required step: after the smaller plan merges and before `loom init` on this plan, re-scope each stage below against the merged tree (its description, `stage.md`, briefs, `files:`, criteria, contracts and `before_stage` checks), then run `loom plan verify --strict --dry-run doc/plans/PLAN-unhobbling-loom.md` again. Two changes cut across all stages: `README.md` was rewritten by the smaller plan's `knowledge-distill` for fifteen fixes, and the size caps of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md` (`tests_size.rs`, `delegation_doctrine_contract_tests.rs`) now hold the measured sizes the smaller plan left.

Skills mechanism: by owner decision the skills mechanism stays whole (every skill, the `loom-skills` loader, the catalog root, `skill-trigger.sh` with its keyword index, `loom skill-index`, `loom hook project-types`). The smaller plan keeps all of it and fixes the trigger's ordering bug instead. `skill-directives-and-detect-contracts`, `hook-subtractions` and the stages that assumed the prune were revised to keep the skills mechanism; the former skills-pruning stage is replaced by `skill-repairs-and-adapter-pointers`, `skill-split-and-edit` and `skill-delivery`; their sections below describe only what the smaller plan changed.

The affected stages come from two sources: the source mapping below, and every overlap between a `files:` entry here and a `files:` entry of the smaller plan.

## Stage mapping

| Smaller-plan stage | Source stage(s) here |
| --- | --- |
| `credential-guard-reads` | `file-tool-guard-port` |
| `commit-path-and-target-guard` | `git-hardening` |
| `outer-wall-closures` | `outer-wall-closures` |
| `approve-and-reachable-dispute` | `approve-and-reachable-dispute` |
| `retry-bounds` | `retry-bounds` |
| `subagent-handback` | `subagent-handback` |
| `subagent-handback-consumers` | `subagent-handback-consumers` |
| `signal-defects` | `signal-defects-and-prefix` |
| `foreground-timeout` | `pressure-bounds` |
| `brittle-checks` | `brittle-checks` |
| `small-live-bugs` | `kept-pass-nextest`, `file-tool-guard-port`, `doctrine-prose-alignment` |
| `bash-guard-parse-interest` | `guard-dispatch-and-relaxations` |
| `host-git-routing` | `host-git-routing` |
| `tmux-and-hook-preflight` | `preflight-and-tmux`, `capsule-extensions-and-hook-cwd` |
| `minor-findings-and-check-timing` | `review-policy` |
| `dead-hooks-removal` | `hook-subtractions`, `cli-consolidation` |

The smaller plan's `integration-verify` and `knowledge-distill` have no source stage.

## agent-roles-and-spawn-guard

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `dead-hooks-removal`: `loom/src/assets/tests.rs`, `loom-hooks/tests/run-all.sh`
- `retry-bounds`: `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`
- `signal-defects`: `loom/src/orchestrator/signals/tests_cache.rs`
- `small-live-bugs`: `loom-hooks/tests/run-all.sh`
- `subagent-handback-consumers`: `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`

## approve-and-reachable-dispute

Source here: `approve-and-reachable-dispute` (item 4), same design without Fix 1.

- **Delivered.** `human-review --approve` writes `tally.approved` baselines that release every dispute budget and the amendment cap (`human_review_budgets.rs`), refuses while a native worker is admitted and cancels the host job; a failing `reachable` entry has a `[reachable n]` label, a block-guard route, a `DisputeField::Reachable`, an adjudicator briefing (`criterion_reachable.rs`) and an amend-or-delete verdict.
- **Done differently.** The plan-writer sentences (`reachable` in the `--field` list, the `[reachable n]` label, the zero-test guard row in `v2-contracts.md`) were written by the smaller plan's `retry-bounds`.
- **Remains.** Fix 1, contract `own-package-import-resolves-to-its-library` (a Rust path that starts with a Cargo package name resolves into that package's library), and the operator amend line for gap-labelled failures.
- **Criteria and contracts.** The other six contracts are satisfied; the `before_stage` check on `human_review_budgets.rs` now fails at base.

Files both plans edit (smaller-plan stage: files):

- `approve-and-reachable-dispute`: `loom/src/models/dispute_criterion.rs`, `loom/src/cli/types_stage_disputes.rs`, `loom/src/models/stage/dispute_budgets.rs`, `loom/src/commands/stage/human_review.rs`, `loom/src/commands/stage/human_review_budgets.rs`, `loom/src/commands/stage/human_review_tests.rs`, `loom/src/commands/stage/human_review_approve_contract_tests.rs`, `loom/src/commands/stage/mod.rs`, `loom/src/plan/amendment.rs`, `loom/src/plan/amendment/apply.rs`, and 35 more
- `retry-bounds`: `loom/src/stage_service/control_block_gaps.rs`, `loom/src/models/stage/dispute_budgets.rs`, `loom/src/stage_service/dispute_kinds.rs`, `loom/src/stage_service/dispute.rs`, `loom/src/host_verify/child_complete.rs`, `loom/src/commands/stage/human_review_budgets.rs`, `loom/src/daemon/server/dispute_kinds_tests.rs`, `loom/src/commands/stage/human_review_tests.rs`

## audit-harness

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `dead-hooks-removal`: `loom/src/commands/mod.rs`, `loom/src/cli/types.rs`, `loom/src/cli/dispatch.rs`
- `subagent-handback-consumers`: `loom/src/orchestrator/signals/mod.rs`

## brittle-checks

Source here: `brittle-checks` (item 9), same contract ids.

- **Delivered.** The shared lexer (`verify/lexical/`), the stub check and the assertion-statement scanner on top of it, each adapter language's placeholder idiom, and the README and skill sentences.
- **Remains.** Nothing of this stage's design; the `before_stage` check on `verify/lexical/mod.rs` fails at base. Drop the stage unless the re-scope finds a gap.

Files both plans edit (smaller-plan stage: files):

- `brittle-checks`: `loom/src/verify/mod.rs`, `loom/src/verify/lexical/mod.rs`, `loom/src/verify/lexical/literals.rs`, `loom/src/verify/lexical/syntaxes.rs`, `loom/src/verify/lexical/tests.rs`, `loom/src/verify/lexical/tests_languages.rs`, `loom/src/verify/integrity/statements.rs`, `loom/src/verify/integrity/edits.rs`, `loom/src/verify/integrity/statements_tests.rs`, `loom/src/verify/integrity/tests_statements.rs`, and 5 more

## capsule-extensions-and-hook-cwd

Source here: the hook working-directory rule of `tmux-and-hook-preflight`.

- **Delivered.** `hook_commands/session_cwd.rs`: a cwd-directed resolver whose working directory is session-writable is refused at `loom run` (contracts `cwd-directed-resolver-in-session-cwd-refused`, `literal-cd-to-a-fixed-directory-moves-the-cwd`, `run-preflight-refuses-session-cwd-resolver`).
- **Remains.** Plugin disabling in every capsule and planner session, the old-Claude refusal, scanning settings commands and front-matter hooks (`settings-commands-and-frontmatter-hooks-are-scanned`).
- **Criteria and contracts.** `cwd-directed-hook-refused-in-a-stage-worktree` restates the delivered rule; reconcile it with the three delivered contracts. The artifact `session_cwd.rs` already exists.

Files both plans edit (smaller-plan stage: files):

- `dead-hooks-removal`: `loom/src/sandbox/config/preflight/tests_hook_arguments.rs`
- `foreground-timeout`: `loom/src/claude.rs`, `loom/src/commands/pressure/spawn.rs`
- `outer-wall-closures`: `loom/src/orchestrator/terminal/launch/session_settings/contents.rs`
- `tmux-and-hook-preflight`: `loom/src/sandbox/config/preflight.rs`, `loom/src/sandbox/config/preflight/hook_commands.rs`, `loom/src/sandbox/config/preflight/hook_commands/paths.rs`, `loom/src/sandbox/config/preflight/hook_commands/session_cwd.rs`, `loom/src/sandbox/config/preflight/exec_wrappers.rs`, `loom/src/sandbox/config/preflight/tests_hook_arguments.rs`, `loom/src/sandbox/config/preflight/hook_trust_contract_tests.rs`, `loom/src/commands/run/confinement.rs`

## capsule-hardening

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `dead-hooks-removal`: `loom/src/cli/dispatch.rs`, `loom/src/orchestrator/terminal/launch/tests_capsule_contents.rs`
- `outer-wall-closures`: `loom/src/orchestrator/terminal/launch/session_settings/contents.rs`, `loom/src/sandbox/settings.rs`, `loom/src/sandbox/settings/policy.rs`, `loom/src/sandbox/config/tests.rs`, `loom/src/orchestrator/terminal/launch/tests_capsule_routes.rs`
- `tmux-and-hook-preflight`: `loom/src/sandbox/config/preflight.rs`, `loom/src/commands/run/confinement.rs`

## cli-consolidation

Source here: the `loom context` deletion of `dead-hooks-removal`.

- **Delivered.** `loom context` is deleted (contract `removed-commands-are-unknown`).
- **Remains.** Everything else. The smaller plan added text that names today's spellings: the dispute cap lines and approve copy (`retry-bounds`, `approve-and-reachable-dispute`), the doctrine of `subagent-handback-consumers`. The cutover must move those too, and `removed-spellings-absent-from-printed-text` must cover them.

Files both plans edit (smaller-plan stage: files):

- `approve-and-reachable-dispute`: `loom/src/models/dispute_criterion.rs`, `loom/src/cli/types_stage_disputes.rs`, `loom/src/cli/types_stage.rs`, `loom/src/commands/stage/human_review.rs`, `loom/src/stage_service/control_block.rs`, `loom/src/stage_service/control_block_gaps.rs`, `loom/src/stage_service/control_block_gap_route_tests.rs`, `loom/src/verify/goal_backward/mod.rs`, `loom/src/verify/completion/guidance.rs`, `loom/src/verify/completion/guidance_tests.rs`, and 1 more
- `bash-guard-parse-interest`: `loom/src/hooks/guard/discipline/poll_guard/tests.rs`
- `brittle-checks`: `skills/loom-plan-writer/references/v2-contracts.md`
- `dead-hooks-removal`: `loom/src/commands/mod.rs`, `loom/src/commands/context/mod.rs`, `loom/src/commands/context/record_edit.rs`, `loom/src/commands/context/tests_record_edit.rs`, `loom/src/cli/types.rs`, `loom/src/cli/types_ops.rs`, `loom/src/cli/dispatch.rs`, `loom/src/main.rs`, `loom-hooks/post-tool-use.sh`, `scripts/check-hook-syntax.sh`
- `minor-findings-and-check-timing`: `loom/src/commands/verify_timing.rs`, `loom/src/orchestrator/signals/v2_section_review.rs`, `loom/src/orchestrator/signals/v2_section_tests.rs`, `loom/src/verify/review/gate_tests.rs`, `skills/loom-orchestration/SKILL.md`, `skills/loom-plan-writer/references/v2-contracts.md`
- `outer-wall-closures`: `skills/loom-plan-writer/SKILL.md`
- `retry-bounds`: `loom/src/stage_service/control_block_agent_tests.rs`, `loom/src/stage_service/control_block_gaps.rs`, `skills/loom-orchestration/SKILL.md`, `skills/loom-plan-writer/references/v2-contracts.md`, `skills/loom-plan-writer/SKILL.md`, `loom/src/orchestrator/signals/tests_size.rs`, `loom/src/verify/criteria/output.rs`, `loom/src/commands/stage/dispute_transport.rs`, `loom/src/commands/stage/dispute_next_step.rs`, `loom/src/commands/stage/dispute_next_step_tests.rs`
- `signal-defects`: `loom/src/orchestrator/signals/section_formatters.rs`, `loom/src/orchestrator/signals/format/sections/recitation.rs`, `loom/src/orchestrator/signals/format/sections/semi_stable.rs`, `loom/src/orchestrator/signals/tests_cache.rs`, `loom/src/orchestrator/signals/tests_size.rs`
- `small-live-bugs`: `loom/src/verify/contracts/completion_tests.rs`
- `subagent-handback-consumers`: `loom/src/commands/verify_timing.rs`, `loom/src/commands/subagents/wait/mod.rs`, `CLAUDE.md.template`, `skills/loom-orchestration/SKILL.md`, `skills/loom-orchestration/references/logic-probe.md`, `loom/src/orchestrator/signals/tests_doctrine_waiting.rs`, `loom/src/orchestrator/signals/tests_guidance_manifest.rs`, `loom/src/orchestrator/signals/tests_size.rs`

## context-ladder

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `dead-hooks-removal`: `loom/src/orchestrator/terminal/launch/wrapper.rs`, `loom-hooks/tests/run-all.sh`
- `foreground-timeout`: `loom/src/user_config/keys.rs`, `loom/src/user_config/tests.rs`
- `small-live-bugs`: `loom-hooks/tests/run-all.sh`
- `subagent-handback-consumers`: `loom/src/commands/hook/mod.rs`

## doctrine-prose-alignment

Source here: the `/pressure` text part of `small-live-bugs` (bug #3).

- **Delivered.** Item 4 of `commands/pressure.md` and `codex/skills/pressure/SKILL.md` states the live gate policy; contract `pressure-checklist-states-the-gate-policy` (`loom/tests/pressure_gate_policy_contracts.rs`) keeps both copies equal.
- **Remains.** Everything else, including `pressure-checklist-matches-the-gate-policy`, which must say the single-standard-stage exemption only once `review-policy` adds it. The smaller plan's `knowledge-distill` rewrote README sentences for fifteen fixes; `readme-states-the-current-cli` starts from that README.

Files both plans edit (smaller-plan stage: files):

- `approve-and-reachable-dispute`: `skills/loom-plan-writer/references/verification-rules.md`
- `brittle-checks`: `skills/loom-plan-writer/references/v2-contracts.md`
- `minor-findings-and-check-timing`: `skills/loom-plan-writer/references/v2-contracts.md`, `skills/loom-code-review/SKILL.md`
- `outer-wall-closures`: `skills/loom-plan-writer/SKILL.md`, `skills/loom-plan-writer/references/sandbox.md`
- `retry-bounds`: `skills/loom-plan-writer/references/v2-contracts.md`, `skills/loom-plan-writer/SKILL.md`, `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`
- `small-live-bugs`: `commands/pressure.md`, `codex/skills/pressure/SKILL.md`
- `subagent-handback-consumers`: `skills/loom-plan-writer/references/stage-sizing.md`, `skills/loom-plan-writer/references/codex-implementers.md`, `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`

## doctrine-template-diet

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `dead-hooks-removal`: `loom/src/assets/tests.rs`, `loom/src/orchestrator/signals/tests_commit_timing.rs`
- `minor-findings-and-check-timing`: `agents/loom-code-reviewer.md`, `skills/loom-orchestration/SKILL.md`
- `retry-bounds`: `skills/loom-orchestration/SKILL.md`, `loom/src/orchestrator/signals/tests_size.rs`, `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`
- `signal-defects`: `loom/src/orchestrator/signals/merge.rs`, `loom/src/orchestrator/signals/contract.rs`, `loom/src/orchestrator/signals/tests_size.rs`
- `subagent-handback-consumers`: `loom/src/orchestrator/signals/mod.rs`, `CLAUDE.md.template`, `skills/loom-orchestration/SKILL.md`, `skills/loom-orchestration/references/logic-probe.md`, `loom/src/orchestrator/signals/tests_doctrine_waiting.rs`, `loom/src/orchestrator/signals/tests_guidance_manifest.rs`, `loom/src/orchestrator/signals/tests_size.rs`, `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`

## entrypoint-confinement

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `dead-hooks-removal`: `loom/src/cli/types_ops.rs`, `loom/src/cli/dispatch.rs`
- `foreground-timeout`: `loom/src/commands/pressure/spawn.rs`, `loom/src/pressure/codex_run.rs`, `loom/src/plan_server/pressure/install.rs`, `loom/src/plan_server/pressure/tests.rs`
- `outer-wall-closures`: `loom/src/sandbox/mod.rs`
- `subagent-handback-consumers`: `loom/src/commands/hook/mod.rs`

## file-tool-guard-port

Sources here: `credential-guard-reads` (bug #1 a, b, c) and the skill-files part of `small-live-bugs` (bug #14).

- **Delivered.** `loom-hooks/credential-guard.sh` reads a single-slash `denyRead` entry as absolute and as project-relative, judges an omitted or relative `Grep`/`Glob` path from the payload `cwd`, and blocks a relative `Glob` pattern that can reach a state-root secret (`**/*.terminal`, `*.token`). `loom-hooks/worktree-file-guard.sh` admits Read, Glob and Grep of a uid-owned, single-link, regular file anywhere under an installed skill's directory, so `<skill>/references/*.md` reads from a worktree. New contract files: `loom/tests/credential_guard_read_contracts.rs`, `loom/tests/skill_reference_read_contracts.rs`; new script `loom-hooks/tests/worktree-file-guard-skill-files.sh`; new cases in the five `credential-guard-*.sh` scripts.
- **Done differently.** The fixes live in the shell hooks; no Rust port. A `/p` entry denies under both readings, where this stage reads it as absolute only. No `allowRead` handling and no typo note. The skill exemption keeps both existing roots (`loom-skill-catalog`, `skills`); no `~/.codex/skills` root.
- **Remains.** The whole `loom hook pre-file-tool` port: physical resolution, the `apply_patch` single call, `allow-read-innermost`, the terminal-stage Bash counterpart, and deleting the five shell hooks and the bridge.
- **Criteria and contracts.** `deny-entry-absolute-spellings` conflicts with the dual reading now live: decide which reading the port keeps, and rewrite `credential_guard_read_contracts.rs` accordingly. `state-root-walk-cwd-and-relative-globs` and `skill-references-readable` restate behaviour the shell hooks already have; the port must keep it, and the two new contract files and `worktree-file-guard-skill-files.sh` must be ported or deleted with the shell hooks (`test ! -e loom-hooks/credential-guard.sh` stays a valid end state). The `credential-guard-*.sh` criterion must account for the new cases, and its `mktemp` shim (which appends a template to every call) must change: the five scripts now call `mktemp -d "${TMPDIR:-/tmp}/loom-hooktest.XXXXXX"`, and BSD `mktemp` given two templates creates two directories.

Files both plans edit (smaller-plan stage: files):

- `bash-guard-parse-interest`: `loom/src/hooks/guard/registry.rs`
- `credential-guard-reads`: `loom-hooks/credential-guard.sh`, `loom-hooks/tests/credential-guard-deny-read.sh`, `loom-hooks/tests/credential-guard-terminal-history.sh`, `loom-hooks/tests/credential-guard-session-policy.sh`, `loom-hooks/tests/credential-guard-tokens.sh`, `loom-hooks/tests/credential-guard-dotdot.sh`
- `dead-hooks-removal`: `loom/src/fs/permissions/hooks/config.rs`, `loom/src/fs/permissions/hooks.rs`, `loom/src/fs/permissions/codex_hooks.rs`, `loom/src/fs/permissions/constants.rs`, `loom/src/fs/permissions/hooks/registration_tests.rs`, `loom/src/fs/permissions/codex_hooks_tests.rs`, `loom/src/fs/permissions/tests/hooks_tests.rs`, `loom/src/fs/permissions/tests/install_tests.rs`, `loom/src/cli/types_ops.rs`, `loom/src/cli/dispatch.rs`, and 5 more
- `small-live-bugs`: `loom-hooks/worktree-file-guard.sh`, `loom-hooks/tests/worktree-file-guard-scratchpad.sh`, `loom-hooks/tests/run-all.sh`
- `subagent-handback-consumers`: `loom/src/commands/hook/mod.rs`

## git-hardening

Source here: `commit-path-and-target-guard` (item 2).

- **Delivered.** The Target Guard's knowledge-only carve-out is deleted in the hook (`knowledge_only`, the `allow` line) and in the evaluation; any unattested gap (`rev-list --count at..end > 0`) holds; control paths are judged on the net endpoint diff. `loom stage commit` refuses a session without scratch, and the in-process path needs the operator's `user.token` (`loom/src/commands/stage/commit/operator_proof.rs`). `loom docs move` loses the `allow` rewrite.
- **Done differently.** The operator proof accepts the token only (no `MergeLock`) and resolves the state root through `main_project_root()`. The contract `attested-control-touch-and-revert-clear` became phase 1 of `revert-pair-held-attested-pair-clear`. New contract files are `loom/tests/target_guard_gap_contracts.rs` and `loom/tests/commit_gate_contracts.rs`, with a contract `hook-flag-session-needs-token`.
- **Remains.** The Committer's refusal of planted operation state (`MERGE_HEAD`, `rebase-merge`, `CHERRY_PICK_HEAD`, `index.lock`) and the `MERGE_HEAD` attribution: contracts `operation-marker-scoped-to-the-commit-scope` and `planted-merge-head-is-unattributed`.
- **Criteria and contracts.** Satisfied by the merged tree: `target-guard-knowledge-gap-held`, `no-scratch-commit-refused`, `operator-commit-needs-token`, `target-guard-revert-pair-held`, `attested-control-touch-and-revert-clear`. The artifact `operator_proof.rs` already exists. The renamed tests in `target_guard_contracts.rs` and `target_ref_hook_contracts.rs` (`..._is_held`, `..._is_refused`) are the merged state; this stage's pinned-test edits of those files are stale.

Files both plans edit (smaller-plan stage: files):

- `commit-path-and-target-guard`: `loom-hooks/git-reference-transaction-hook.sh`, `loom/src/git/target_guard/evaluate.rs`, `loom/src/git/target_guard/record.rs`, `loom/src/git/target_guard/evaluate_tests.rs`, `loom/src/git/target_guard/tests.rs`, `loom/src/commands/stage/commit.rs`, `loom/src/commands/stage/commit/operator_proof.rs`, `loom/src/commands/stage/commit/tests.rs`, `loom/src/relay/emit.rs`, `loom/tests/target_guard_contracts.rs`, and 3 more
- `host-git-routing`: `loom/src/commands/stage/commit.rs`

## git-object-ref-quarantine

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `dead-hooks-removal`: `loom/src/main.rs`, `loom/src/orchestrator/terminal/launch/tests_capsule_contents.rs`
- `host-git-routing`: `loom/src/git/runner/stream.rs`, `loom/src/git/runner/host_git_guard_tests.rs`, `loom/src/git/worktree/pinned.rs`

## guard-dispatch-and-relaxations

Source here: `bash-guard-parse-interest` (bug #7).

- **Delivered.** Per-guard parse interest inside today's per-guard registrations (`hooks/guard/registry/interest.rs`, the unparsed-needle rule in `hooks/guard/entry.rs`), raised splice limits (`parser/shell_lex/splice.rs`), `=~` tracking, fewer lexer refusals; contract file `loom/tests/bash_guard_parse_interest_contracts.rs` (`unparsed-needle-rule`, `fail-open-guards`, `lexer-limits-and-conditionals`).
- **Done differently.** No single `loom hook pre-bash` dispatcher; settings keep `hook run <name>` rows. `commit-filter` carries one extra needle, `commit`.
- **Remains.** The dispatcher and registration change, the verdict algebra, the ledger rows, the isolation and control relaxations, the commit-msg hook (all contracts except the parse-interest and lexer ones).
- **Criteria and contracts.** `pre-bash-parse-interest` and `lexer-agrees-with-bash` restate delivered behaviour and must be re-pointed at the dispatcher; the artifacts `interest.rs` and `splice.rs` already exist.

Files both plans edit (smaller-plan stage: files):

- `bash-guard-parse-interest`: `loom/src/hooks/guard/entry.rs`, `loom/src/hooks/guard/registry.rs`, `loom/src/hooks/guard/registry/interest.rs`, `loom/src/hooks/guard/tests/registry.rs`, `loom/src/hooks/guard/tests/entry.rs`, `loom/src/hooks/guard/verify/matchers/mod.rs`, `loom/src/hooks/guard/verify/matchers/tests.rs`, `loom/src/hooks/guard/discipline/poll_guard/tests.rs`, `loom/src/parser/shell_lex.rs`, `loom/src/parser/shell_lex/parse.rs`, and 8 more
- `dead-hooks-removal`: `loom/src/fs/permissions/hooks/config.rs`, `loom/src/fs/permissions/codex_hooks.rs`, `loom/src/fs/permissions/hooks/registration_tests.rs`, `loom/src/fs/permissions/codex_hooks_tests.rs`, `loom/src/fs/permissions/tests/hooks_tests.rs`, `loom/src/cli/types_ops.rs`, `loom/src/cli/dispatch.rs`, `loom/src/orchestrator/terminal/launch/tests_capsule_contents.rs`
- `outer-wall-closures`: `loom/src/orchestrator/terminal/launch/session_settings/contents.rs`
- `subagent-handback-consumers`: `loom/src/commands/hook/mod.rs`

## hook-subtractions

Source here: `dead-hooks-removal` (item 15).

- **Delivered.** Deleted `commit-guard.sh` (its contract-writer check moved to `loom hook idle-stop`, `idle_stop_writer.rs`), `learning-validator.sh`, the two invisible post-tool-use notices and the dead Codex `apply_patch` post registration; `RETIRED_HOOK_ASSETS` (`commit-guard.sh`, `learning-validator.sh`) is pruned on install. The keyword-trigger hook is kept and its ordering bug (bug #10) is fixed: `skill-trigger.sh` asks `_read_discipline.sh` for its ledger only when a skill qualifies, and a failed lookup (including a non-UTF-8 path) no longer suppresses the suggestion; proof `loom-hooks/tests/skill-trigger-ledger-order.sh`. Trigger Option B (owner A2 item 9): `loom hook project-types` and the ledger lookup run only when a keyword hits or a skill qualifies; a single word never qualifies a skill alone (phrase, two hits, or one name hit plus the skill's own repository marker); 165 everyday trigger words purged from 52 skills' frontmatter; one hint line per skill with its installed SKILL.md path, never "read ... in full". Proof `loom/tests/skill_trigger_precision_contracts.rs`.
- **Done differently.** Owner decision: the skills mechanism stays whole. `skill-trigger.sh`, `_skill_tokens.py`, `_bounded_input.py`, the keyword index, `loom skill-index`, `loom hook project-types`, the capsule's Python interpreter wrapping, every skill, the `loom-skills` loader and the catalog root stay, with their registrations and tests; Claude and Codex `UserPromptSubmit` keep two handlers each. Counts recomputed from the base tree; `ownership.rs` untouched; `prefer-modern-tools`, `no-preexisting-failures`, `read-guard` and the poll counters are kept; the tier-aware main-edit advisory dropped.
- **Remains.** Revised to keep the skills mechanism; it no longer touches `skill-trigger.sh`, the index, the two commands or the Python wrapping. Otherwise: the read gate in both forms (`read-gate-is-gone`), subagent lint and format (`subagent-lints-but-does-not-rewrite-the-tree`), the remaining hook deletions and the advisory silencing.
- **Criteria and contracts.** `retired-registrations-leave-on-install` is satisfied; registration counts and `RETIRED_GUARD_NAMES` must be recomputed from the merged tree; the `before_stage` check on `idle_stop_writer.rs` fails at base.

Files both plans edit (smaller-plan stage: files):

- `bash-guard-parse-interest`: `loom/src/hooks/guard/verify/matchers/mod.rs`, `loom/src/hooks/guard/verify/matchers/tests.rs`, `loom/src/hooks/guard/discipline/poll_guard/tests.rs`, `loom-hooks/tests/prefer-modern-tools-quoted-payload.sh`, `loom-hooks/tests/worktree-isolation-quoted-payload.sh`
- `credential-guard-reads`: `loom-hooks/tests/credential-guard-deny-read.sh`, `loom-hooks/tests/credential-guard-terminal-history.sh`, `loom-hooks/tests/credential-guard-session-policy.sh`, `loom-hooks/tests/credential-guard-tokens.sh`, `loom-hooks/tests/credential-guard-dotdot.sh`
- `dead-hooks-removal`: `loom/src/fs/permissions/hooks/config.rs`, `loom/src/fs/permissions/codex_hooks.rs`, `loom/src/fs/permissions/constants.rs`, `loom/src/fs/permissions/settings.rs`, `loom/src/fs/permissions/hooks/registration_tests.rs`, `loom/src/fs/permissions/codex_hooks_tests.rs`, `loom/src/fs/permissions/tests/hooks_tests.rs`, `loom/src/fs/permissions/tests/settings_tests.rs`, `loom/src/fs/permissions/tests/install_tests.rs`, `loom/src/fs/permissions/drift/tests.rs`, and 35 more
- `outer-wall-closures`: `loom/src/orchestrator/terminal/launch/session_settings/contents.rs`, `loom/src/orchestrator/terminal/launch/prepare.rs`, `loom/src/orchestrator/terminal/launch/tests_launch_capsule.rs`, `loom/src/orchestrator/terminal/launch/tests_capsule_routes.rs`
- `small-live-bugs`: `loom-hooks/tests/worktree-file-guard-skill-files.sh`, `loom-hooks/tests/worktree-file-guard-scratchpad.sh`, `loom-hooks/tests/run-all.sh`
- `subagent-handback-consumers`: `loom/src/commands/hook/mod.rs`, `loom-hooks/tests/subagent-start-ledger.sh`
- `tmux-and-hook-preflight`: `loom/src/sandbox/config/preflight.rs`

## host-git-routing

Source here: `host-git-routing` (item 12).

- **Delivered.** Every host-side git call pinned to its repository identity (`git/worktree/routing.rs`), in-place pin for the operator checkout, runner defaults that neutralise config-driven programs, the source-scan guard (`host_git_guard_tests.rs`); contracts `host-git-ignores-planted-git-dir`, `host-git-refuses-planted-commondir`, plus `repository-creating-git-is-not-pinned`.
- **Done differently.** Both git-side hooks stay in shell; `textconv` and `ext-diff` are neutralised by option.
- **Remains.** Nothing of this stage's design; the `before_stage` check on `routing.rs` fails at base. Drop the stage unless the re-scope finds a gap.

Files both plans edit (smaller-plan stage: files):

- `commit-path-and-target-guard`: `loom/src/commands/stage/commit.rs`
- `host-git-routing`: `loom/src/git/runner.rs`, `loom/src/git/runner/pinned.rs`, `loom/src/git/runner/stream.rs`, `loom/src/git/runner/cat_file.rs`, `loom/src/git/runner/global_option_tests.rs`, `loom/src/git/runner/host_git_guard_tests.rs`, `loom/src/git/worktree/mod.rs`, `loom/src/git/worktree/routing.rs`, `loom/src/git/worktree/routing_tests.rs`, `loom/src/git/worktree/pinned.rs`, and 11 more

## kept-pass-adapters

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `small-live-bugs`: `loom/src/verify/criteria/zero_tests.rs`, `loom/src/verify/impact_tests/runs.rs`, `loom/src/verify/impact_tests/runs_tests.rs`, `loom/src/verify/impact_tests_tests.rs`

## kept-pass-nextest

Source here: the cache part of `small-live-bugs` (bug #15).

- **Delivered.** A certified pass-cache hit keeps the passed test names (`CachedRun.passed`, a 12 KiB byte budget on the names), so it vouches like a fresh run; contract `cached-pass-vouches-the-same-files-as-a-fresh-run` (same id as here), plus `cache-record-keeps-names-within-the-size-cap` and `a-record-written-before-the-names-is-not-a-hit`.
- **Done differently.** A byte budget replaces the 4,096-name cap.
- **Remains.** cargo-nextest as a kept-pass runner and the impact-gate runner check (`nextest-equivalence-is-lib-only`, `kept-pass-requires-the-gate-to-run-the-criterions-adapter`).

Files both plans edit (smaller-plan stage: files):

- `retry-bounds`: `loom/src/host_verify/mod.rs`
- `small-live-bugs`: `loom/src/verify/criteria/cache_contract.rs`, `loom/src/verify/criteria/zero_tests.rs`, `loom/src/verify/criteria/criterion_eval.rs`, `loom/src/verify/criteria/result.rs`, `loom/src/verify/criteria/probe.rs`, `loom/src/verify/criteria/runner.rs`, `loom/src/verify/impact_tests/runs.rs`, `loom/src/verify/impact_tests/runs_tests.rs`, `loom/src/verify/impact_tests/runs_contract_tests.rs`, `loom/src/verify/criteria/tests/cache_contract_tests.rs`

## logic-probe-opt-in

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `approve-and-reachable-dispute`: `loom/src/cli/types_stage.rs`, `loom/src/commands/stage/mod.rs`
- `minor-findings-and-check-timing`: `loom/src/orchestrator/signals/v2_section_review.rs`, `loom/src/orchestrator/signals/v2_section_tests.rs`
- `subagent-handback-consumers`: `loom/src/orchestrator/signals/mod.rs`, `skills/loom-orchestration/references/logic-probe.md`

## outer-wall-closures

Source here: `outer-wall-closures` (item 3), same design, same six contract ids.

- **Delivered.** Bypass-permissions disabled in every generated session; `WebFetch`/`WebSearch` denied unless the plan opts in per host inside its network grant (`web_tools`); knowledge writes only from knowledge stages and merge resolvers; completion rejects a knowledge diff (`knowledge_scope.rs`, `grant_hint.rs`, `web_tools.rs`).
- **Done differently.** The README sentences were applied by the smaller plan's `knowledge-distill`.
- **Remains.** Nothing of this stage's design. Keep the stage only if the re-scope finds a gap; otherwise drop it and its dependency edges.
- **Criteria and contracts.** Every contract and criterion is satisfied by the merged tree; the `before_stage` check `test -e loom/src/verify/completion/knowledge_scope.rs` (exit 1) now fails at base.

Files both plans edit (smaller-plan stage: files):

- `outer-wall-closures`: `loom/src/models/stage/sandbox_config.rs`, `loom/src/sandbox/settings/tests.rs`, `loom/src/orchestrator/terminal/launch/session_settings/contents.rs`, `loom/src/orchestrator/terminal/launch/session_settings/contents/web_tools.rs`, `loom/src/plan/schema/validation/sandbox_rules.rs`, `loom/src/sandbox/config.rs`, `loom/src/sandbox/mod.rs`, `loom/src/sandbox/merge_resolver.rs`, `loom/src/sandbox/settings.rs`, `loom/src/sandbox/settings/policy.rs`, and 16 more

## package-cache-isolation

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `outer-wall-closures`: `loom/src/sandbox/settings/tests.rs`, `loom/src/sandbox/mod.rs`, `loom/src/sandbox/settings/policy.rs`, `loom/src/orchestrator/terminal/launch/prepare.rs`
- `signal-defects`: `loom/src/orchestrator/signals/format/helpers.rs`
- `subagent-handback-consumers`: `loom/src/orchestrator/signals/format/helpers.rs`

## preflight-and-tmux

Source here: `tmux-and-hook-preflight` (item 13), same eight contract ids.

- **Delivered.** Operator hooks warn when unverifiable (`hook_commands/trust.rs`); a resolver that would run from a session-writable directory is refused; tmux spawn judged by exit code plus `has-session` (`tmux/spawn_check.rs`); the dry run names `sandbox.network.allow_local_binding`.
- **Remains.** Nothing of this stage's design; the `before_stage` check on `trust.rs` fails at base.

Files both plans edit (smaller-plan stage: files):

- `dead-hooks-removal`: `loom/src/sandbox/config/preflight/tests_hook_registrations.rs`, `loom/src/sandbox/config/preflight/tests_hook_arguments.rs`
- `tmux-and-hook-preflight`: `loom/src/sandbox/config/preflight.rs`, `loom/src/sandbox/config/preflight/hook_commands.rs`, `loom/src/sandbox/config/preflight/hook_commands/paths.rs`, `loom/src/sandbox/config/preflight/hook_commands/trust.rs`, `loom/src/sandbox/config/preflight/exec_wrappers.rs`, `loom/src/sandbox/config/preflight/tests_hook_commands.rs`, `loom/src/sandbox/config/preflight/tests_hook_arguments.rs`, `loom/src/sandbox/config/preflight/tests_hook_registrations.rs`, `loom/src/sandbox/config/preflight/hook_trust_contract_tests.rs`, `loom/src/orchestrator/terminal/tmux/mod.rs`, and 10 more

## pressure-bounds

Source here: `foreground-timeout` (bug #13).

- **Delivered.** The no-progress bound inside `claude::run_foreground` (covers `loom pressure` and `loom knowledge bootstrap`), the Codex runner bound, the planner pressure wait; key `pressure.step_timeout_secs` (default 1800 s, zero refused); artifacts `claude/idle.rs`, `claude/session/bound.rs`, `pressure/codex_run/idle.rs`, `plan_server/pressure/driver/step/idle.rs`; contract file `loom/tests/foreground_timeout_contracts.rs`.
- **Done differently.** One bound inside `run_attempts` used by the CLI and the planner server; `run_foreground` reads the key itself.
- **Remains.** The single-pass default and `--cross-model` / `pressure.cross_model` (contracts `loom-pressure-is-single-pass-by-default`, `the-cross-model-key-restores-the-three-session-round`), the `/address` effort default, and the dry-run step-bound line.
- **Criteria and contracts.** The five bound contracts are satisfied; the `before_stage` check on `claude/idle.rs` fails at base.

Files both plans edit (smaller-plan stage: files):

- `foreground-timeout`: `loom/src/claude.rs`, `loom/src/claude/idle.rs`, `loom/src/claude/idle/tests.rs`, `loom/src/claude/session.rs`, `loom/src/claude/session/bound.rs`, `loom/src/claude/session/stall_tests.rs`, `loom/src/commands/pressure/spawn.rs`, `loom/src/pressure/codex_run.rs`, `loom/src/pressure/codex_run/idle.rs`, `loom/src/pressure/models.rs`, and 18 more

## problem-reporting

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `dead-hooks-removal`: `loom/src/commands/mod.rs`, `loom/src/cli/types.rs`, `loom/src/cli/dispatch.rs`, `loom-hooks/_common.sh`, `scripts/check-hook-syntax.sh`

## relay-call-nonce

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `commit-path-and-target-guard`: `loom/src/relay/emit.rs`

## retry-bounds

Source here: `retry-bounds` (item 5), same design and contract ids.

- **Delivered.** `MAX_FAILED_RUNS = 8`, four counted full-change review rounds with a finding open, six agent-filed disputes summed over the five kinds, full rejection diagnostics with head-and-tail excerpts, the held flag, the truthful freeze give-up marker and the per-tick retry fix. It also raised `ORCHESTRATION_SKILL_MAX_BYTES` and `ORCHESTRATION_SKILL_CAP` to the measured skill size and wrote `approve-and-reachable-dispute`'s plan-writer sentences.
- **Remains.** Nothing of this stage's design.
- **Criteria and contracts.** All ten contracts and the artifacts (`retry_bounds.rs`, `run_fingerprint.rs`, `excerpt.rs`, the two `churn.rs`, `review_churn_watch.rs`, `no_progress.rs`) exist; the `before_stage` check on `retry_bounds.rs` fails at base. Drop the stage unless the re-scope finds a gap.

Files both plans edit (smaller-plan stage: files):

- `approve-and-reachable-dispute`: `loom/src/models/stage/dispute_budgets.rs`, `loom/src/commands/stage/human_review_budgets.rs`, `loom/src/commands/stage/human_review_tests.rs`, `loom/src/stage_service/dispute.rs`, `loom/src/stage_service/dispute_kinds.rs`, `loom/src/daemon/server/dispute_kinds_tests.rs`, `loom/src/stage_service/control_block_gaps.rs`, `loom/src/host_verify/child_complete.rs`
- `outer-wall-closures`: `loom/src/models/stage/mod.rs`
- `retry-bounds`: `loom/src/handoff/schema/completion.rs`, `loom/src/handoff/schema/completion_validate.rs`, `loom/src/handoff/completion/schema_tests.rs`, `loom/src/handoff/completion/shared_tests.rs`, `loom/src/handoff/completion/attest_tests.rs`, `loom/src/handoff/completion/checkpoint_tests.rs`, `loom/src/handoff/completion/conflict_tests.rs`, `loom/src/handoff/generator/lookup_tests.rs`, `loom/src/handoff/generator/tests.rs`, `loom/src/handoff/generator/merge_tests.rs`, and 59 more
- `subagent-handback-consumers`: `loom/src/commands/stage/complete_relay.rs`

## review-policy

Source here: `minor-findings-and-check-timing` (item 14).

- **Delivered.** A finding marked exactly `minor` becomes a `[minor]` suggestion at parse time; unknown severities block; the round reads of `loom check` fail closed in both stage kinds; minor-only rounds never exhaust the review cap; the integration-verify rule ignores suggestions.
- **Done differently.** Demotion happens at parse time, not by a `blocks_completion` predicate at each consumer; selections stay refused while a worker is out.
- **Remains.** Optional contracts, optional integration-verify for a one-standard-stage plan (`one-standard-stage-plan-omits-integration-verify`), `contract-risk-note-not-finding`, the narrowing of integration-verify, removing `code_review`, and the writer-guard relaxation.
- **Criteria and contracts.** `minor-finding-becomes-a-suggestion`, `unknown-severity-blocks`, `full-check-timing-fails-closed` are satisfied.

Files both plans edit (smaller-plan stage: files):

- `minor-findings-and-check-timing`: `loom/src/verify/review/report.rs`, `loom/src/verify/review/report_tests.rs`, `loom/src/commands/verify_timing.rs`, `loom/src/commands/verify_timing_tests.rs`, `loom/src/commands/verify_timing_iv_tests.rs`, `loom/src/orchestrator/signals/v2_section_review.rs`, `loom/src/orchestrator/signals/v2_section_tests.rs`, `loom/src/commands/hook/review_harvest_tests.rs`, `loom/src/verify/review/gate_tests.rs`, `loom/tests/review_severity_contracts.rs`, and 1 more
- `outer-wall-closures`: `loom/src/models/stage/kinds.rs`
- `retry-bounds`: `loom/src/models/stage/types.rs`, `loom/src/models/stage/defaults.rs`
- `signal-defects`: `loom/src/orchestrator/signals/generate.rs`, `loom/src/orchestrator/signals/recovery_signal_tests.rs`
- `subagent-handback-consumers`: `loom/src/commands/verify_timing.rs`, `loom/src/commands/verify_timing_tests.rs`

## run-evidence

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `foreground-timeout`: `web/dist/**`

## session-clock-and-context

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `dead-hooks-removal`: `loom/src/fs/permissions/constants.rs`, `loom/src/fs/permissions/tests/hooks_tests.rs`, `loom/src/cli/types.rs`, `loom/src/cli/types_ops.rs`, `loom/src/cli/dispatch.rs`, `loom-hooks/post-tool-use.sh`, `loom-hooks/tests/run-all.sh`
- `small-live-bugs`: `loom-hooks/tests/run-all.sh`
- `subagent-handback-consumers`: `loom/src/commands/hook/mod.rs`, `loom/src/commands/subagents/wait/mod.rs`
- `subagent-handback`: `loom/src/agent_state/transcript_tail.rs`, `loom/src/commands/subagents/classify.rs`

## signal-defects-and-prefix

Source here: `signal-defects` (bugs #2, #4, #9).

- **Delivered.** The budget copy reads the monitor's constants; the merge-signal contradictions are gone; one memory section, and the empty-memory warning only when resumed (`EmbeddedContext.recovered`); no memory nag for knowledge stages; the feedback file is cleared at freeze (`freeze_with_reports`). Section digests and the floor ceiling were re-recorded.
- **Done differently.** The dispute gate keeps its five counters and clears the notice at the handover instead of adding `freeze_refusal_disputes`. New contract file `loom/tests/signal_defects_contracts.rs`.
- **Remains.** Removing the five ASCII boxes and the repository paths from every signal example, on top of `signal-prefix-cuts`.
- **Criteria and contracts.** `one-memory-section-warning-only-when-resumed` and `budget-copy-numbers-come-from-the-monitor` are satisfied; the digest pins and `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES` this stage sets must be re-measured from the merged tree.

Files both plans edit (smaller-plan stage: files):

- `retry-bounds`: `loom/src/orchestrator/signals/tests_size.rs`
- `signal-defects`: `loom/src/orchestrator/signals/format/helpers.rs`, `loom/src/orchestrator/signals/section_formatters.rs`, `loom/src/orchestrator/signals/merge.rs`, `loom/src/orchestrator/signals/tests_merge.rs`, `loom/src/orchestrator/signals/generate.rs`, `loom/src/orchestrator/signals/generate_feedback_tests.rs`, `loom/src/stage_service/contracts.rs`, `loom/src/stage_service/contracts_choices_tests.rs`, `loom/src/orchestrator/signals/types.rs`, `loom/src/orchestrator/signals/format/sections/recitation.rs`, and 7 more
- `subagent-handback-consumers`: `loom/src/orchestrator/signals/format/helpers.rs`, `loom/src/orchestrator/signals/format/sections_contract_tests.rs`, `loom/src/orchestrator/signals/tests_size.rs`

## signal-prefix-cuts

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `dead-hooks-removal`: `loom/src/orchestrator/signals/tests_commit_timing.rs`
- `retry-bounds`: `loom/src/orchestrator/signals/tests_size.rs`
- `signal-defects`: `loom/src/orchestrator/signals/format/sections/semi_stable.rs`, `loom/src/orchestrator/signals/tests_cache.rs`, `loom/src/orchestrator/signals/tests_size.rs`
- `subagent-handback-consumers`: `loom/src/orchestrator/signals/tests_size.rs`

## skill-delivery

No smaller-plan stage was carved from this stage. Delivered by the smaller plan and read in the merged tree here: bug #14 (`small-live-bugs`: a stage session reads an installed skill's `references/**`) and trigger precision with a one-line hint that carries the skill path (`dead-hooks-removal`); the two files below are edited by other smaller-plan stages, so this stage's line anchors, quoted text and pinned-test names for them are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it: the one-hop `Read` form, the declared and detected block texts, `format_codex_skill_paths`, `detected_skill_lines` in the worker brief and `installed_skill_roots`.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure the ceilings of `tests_size.rs` and the size caps of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, which the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `retry-bounds`: `loom/src/orchestrator/signals/tests_size.rs`
- `signal-defects`: `loom/src/orchestrator/signals/contract.rs`, `loom/src/orchestrator/signals/format/sections/semi_stable.rs`, `loom/src/orchestrator/signals/tests_size.rs`
- `subagent-handback-consumers`: `loom/src/orchestrator/signals/mod.rs`, `loom/src/orchestrator/signals/tests_size.rs`

## skill-directives-and-detect-contracts

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `dead-hooks-removal`: `loom/src/cli/types.rs`, `loom/src/cli/dispatch.rs`
- `signal-defects`: `loom/src/orchestrator/signals/generate.rs`, `loom/src/orchestrator/signals/contract.rs`

## skill-repairs-and-adapter-pointers

Delivered by the smaller plan: bug #14 (small-live-bugs) and trigger precision with the ordering fix (dead-hooks-removal); this stage does not touch the guard or the trigger.

- **Remains.** All of this stage's design.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `approve-and-reachable-dispute`: `skills/loom-plan-writer/references/verification-rules.md`
- `brittle-checks`: `skills/loom-wiring-test/SKILL.md`, `skills/loom-plan-writer/references/v2-contracts.md`
- `dead-hooks-removal`: `loom/src/assets/tests.rs`, `skills/loom-concurrency/SKILL.md`, `skills/loom-dart/SKILL.md`, `skills/loom-elixir/SKILL.md`, `skills/loom-error-handling/SKILL.md`, `skills/loom-java/SKILL.md`, `skills/loom-kotlin/SKILL.md`, `skills/loom-prompt-engineering/SKILL.md`, `skills/loom-python/SKILL.md`, `skills/loom-rust/SKILL.md`, `skills/loom-scala/SKILL.md`, `skills/loom-wiring-test/SKILL.md`
- `minor-findings-and-check-timing`: `skills/loom-plan-writer/references/v2-contracts.md`
- `outer-wall-closures`: `skills/loom-plan-writer/SKILL.md`, `skills/loom-plan-writer/references/sandbox.md`
- `retry-bounds`: `skills/loom-plan-writer/references/v2-contracts.md`, `skills/loom-plan-writer/SKILL.md`
- `subagent-handback-consumers`: `skills/loom-plan-writer/references/stage-sizing.md`, `skills/loom-plan-writer/references/codex-implementers.md`

## skill-split-and-edit

No smaller-plan stage was carved from this stage. `dead-hooks-removal` purges everyday single-word triggers from the frontmatter of 52 `skills/loom-*/SKILL.md` files (its trigger-precision decision), so those files are edited by both plans.

- **Delivered.** The trigger purge in those frontmatter blocks; bug #14 (`references/**` readable in a worktree), which the split relies on.
- **Remains.** All of this stage's design. Its captured baseline (`capture.json`, frontmatter and every line of text) is taken at freeze, after `skill-repairs-and-adapter-pointers` and after the smaller plan's trigger purge, so `frontmatter-unchanged` compares against the purged blocks; a capture taken earlier would call the purge a regression.
- **Criteria and contracts.** `frontmatter-unchanged` and the text-loss contract read the capture and need no edit; re-measure which `SKILL.md` files still pass 400 lines in the merged tree and re-check the unit table of the stage against it.

Files both plans edit (smaller-plan stage: files):

- `dead-hooks-removal`: `loom/src/assets/tests.rs`, `skills/loom-accessibility/SKILL.md`, `skills/loom-api-design/SKILL.md`, `skills/loom-argocd/SKILL.md`, `skills/loom-caching/SKILL.md`, `skills/loom-ci-cd/SKILL.md`, `skills/loom-code-migration/SKILL.md`, `skills/loom-concurrency/SKILL.md`, `skills/loom-crossplane/SKILL.md`, `skills/loom-dart/SKILL.md`, and 41 more

## subagent-handback

Source here: `subagent-handback` (item 6, recognizer half).

- **Delivered.** `loom/src/agent_state/handback.rs`: a recorded `SubagentHandback` ends the watch with success; the three contracts of this stage.
- **Done differently.** The waiting doctrine (template bullet, the orchestration skill's "Checking on subagents" block, three skill references) was written by the smaller plan's `subagent-handback-consumers`, which also set both caps of both capped files to their measured sizes.
- **Remains.** Nothing of this stage's design; the `before_stage` check on `handback.rs` fails at base.

Files both plans edit (smaller-plan stage: files):

- `subagent-handback-consumers`: `loom/src/commands/subagents/wait/evidence.rs`
- `subagent-handback`: `loom/src/agent_state/handback.rs`, `loom/src/agent_state/handback_tests.rs`, `loom/src/agent_state/mod.rs`, `loom/src/agent_state/transcript_tail.rs`, `loom/src/commands/hook/review_transcript.rs`, `loom/src/commands/subagents/wait/stall.rs`, `loom/src/commands/subagents/wait/stall_tests.rs`, `loom/src/commands/subagents/wait/engine_tests.rs`, `loom/src/commands/subagents/wait/evidence.rs`, `loom/src/commands/subagents/classify.rs`, and 2 more

## subagent-handback-consumers

Source here: `subagent-handback-consumers` (item 6, consumers half).

- **Delivered.** A handed-back worker is returned for `loom check`, the verdict wait and the stall kill; a growing transcript holds the kill; a handed-back reviewer's round is harvested by `review_harvest_sweep.rs`; the start row carries `worker_transcript_path`; the waiting doctrine names foreground parallel `Agent` calls; the budget copy names the subagent hold.
- **Done differently.** The sweep runs in client processes (`loom check`, the watch, `complete_relay`), never in the daemon. The extra contract `budget-copy-names-the-subagent-hold` and the doctrine pins in `routing_guidance_contracts` are new. The four size constants in `tests_size.rs` and `delegation_doctrine_contract_tests.rs` hold measured sizes.
- **Remains.** Nothing of this stage's design; the `before_stage` check on `review_harvest_sweep.rs` fails at base. `doctrine-template-diet` and `skill-split-and-edit` start from the raised caps.

Files both plans edit (smaller-plan stage: files):

- `minor-findings-and-check-timing`: `loom/src/commands/verify_timing.rs`, `loom/src/commands/verify_timing_tests.rs`
- `subagent-handback-consumers`: `loom/src/subagent_lifecycle/claude_running.rs`, `loom/src/subagent_lifecycle/claude_running_tests.rs`, `loom/src/orchestrator/core/event_handler/recover_hung_forward.rs`, `loom/src/orchestrator/core/event_handler/recover_hung_subagent_contract_tests.rs`, `loom/src/commands/verify_timing.rs`, `loom/src/commands/verify_timing_tests.rs`, `loom/src/commands/stage/verdict_wait/tests.rs`, `loom/src/commands/hook/review_harvest.rs`, `loom/src/commands/hook/review_harvest_sweep.rs`, `loom/src/commands/hook/review_harvest_sweep_contract_tests.rs`, and 4 more
- `subagent-handback`: `loom/src/commands/subagents/wait/evidence.rs`

## terminal-history-relocation

No smaller-plan stage was carved from this stage. Every file below is edited by the named smaller-plan stage, so this stage's line anchors, quoted text, pinned-test names and size measurements for those files are stale; its own design is unchanged.

- **Delivered.** Nothing of this stage's design.
- **Remains.** All of it.
- **Criteria and contracts.** None satisfied or conflicting by design. Re-read each listed file in the merged tree before decomposing; re-measure any size cap of `CLAUDE.md.template` and `skills/loom-orchestration/SKILL.md`, whose caps the smaller plan set to measured sizes.

Files both plans edit (smaller-plan stage: files):

- `dead-hooks-removal`: `loom/src/orchestrator/terminal/launch/tests_capsule_contents.rs`
- `foreground-timeout`: `web/dist/**`
- `outer-wall-closures`: `loom/src/orchestrator/terminal/launch/session_settings/contents.rs`
- `tmux-and-hook-preflight`: `loom/src/orchestrator/terminal/tmux/mod.rs`
