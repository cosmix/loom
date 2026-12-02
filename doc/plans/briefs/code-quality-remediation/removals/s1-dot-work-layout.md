# removals / S1: remove the `.work` state layout

Tier: opus. Wave 2, beside C1, C3a, C3b, C3c, C4a and C4b. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

## Goal

`.work/` is no longer a loom state directory anywhere: discovery never adopts it, no code creates, links, repairs, denies or allows it, and no shell hook resolves it. The only state root is `.loom/work`. A repository whose only state directory is `.work/` behaves exactly like one with none.

## Files owned

Directories: `loom/src/fs/work_dir/**`, `loom/src/fs/work_integrity/**`, `loom/src/sandbox/**`, `loom/src/commands/repair/**`, `loom-hooks/**` (scripts and `loom-hooks/tests/`).

Files:

- `loom/src/fs/work_dir.rs`, `loom/src/fs/work_integrity.rs`, `loom/src/utils.rs`
- `loom/src/fs/permissions/state_root.rs`, `constants.rs`, `approved.rs`, `sync/tests.rs`, `tests/constants_tests.rs`, `tests/sync_read_deny_tests.rs`
- `loom/src/fs/knowledge/catalog/prose.rs`, `chunker/references.rs`, `tests/chunker.rs`
- `loom/src/git/worktree/settings.rs`, `main_identity.rs`, `main_identity_tests.rs`, `operations.rs`, `tests_settings.rs`; `loom/src/git/cleanup/worktree.rs`, `tests_cleanup_ownership.rs`; `loom/src/git/hooks/tests.rs`; `loom/src/git/stage_commit/checks.rs`
- `loom/src/commands/init/execute.rs`, `plan_setup.rs`; `loom/src/commands/clean/mod.rs`; `loom/src/commands/common/mod.rs`; `loom/src/commands/hook/relay.rs`, `tests_pre_compact.rs`; `loom/src/commands/memory/handlers/work_dir.rs`
- `loom/src/cli/dispatch_admin.rs`; `loom/src/completions/dynamic/sessions.rs`, `stages.rs`
- `loom/src/context/refresh/source_graph.rs`; `loom/src/skills/project/scan.rs`; `loom/src/plan_session/guard/search.rs`; `loom/src/verify/criteria/confine_protected.rs`; `loom/src/plan/amendment.rs`
- `loom/src/plan/schema/validation/v2_lints/sandbox_capability.rs`; `loom/src/models/stage/sandbox_config.rs`
- `loom/src/handoff/completion/content.rs`, `content_tests.rs`
- `loom/src/native_worker/prompt.rs`, `protocol/wire.rs`, `protocol/wire_tests.rs`
- `loom/src/orchestrator/adjudication/prompt/execution_site.rs`, `sources.rs`; `loom/src/orchestrator/terminal/tmux/viewer.rs`
- `loom/src/orchestrator/core/{coherence_tests,session_adoption_tests,verdict_apply_tests,verdict_apply_held_tests,provision_gate_pin_tests}.rs`, `core/event_handler/stalled_judge_tests.rs`, `core/verdict_completion/tests.rs`
- `loom/tests/integration/hooks_git_add_guard.rs`, `hooks_poll_guard.rs`
- `agents/loom-codex-forwarder.md`, `scripts/retrieval-ab`, `.gitignore`, `loom/.gitignore`

Find the sites with the command below. Work until it prints only the allowed hits listed under Done when.

```bash
rg -n --pcre2 '(?<![A-Za-z_])\.work(?!trees|space|flow|er|s\b)(?![A-Za-z0-9_-])' loom/src loom/tests loom-hooks agents scripts CLAUDE.md.template AGENTS.md.template
```

Not yours, because a wave-mate edits them (the greps still hit them until it finishes):

- `loom/src/fs/permissions/{write_rules.rs,tests/write_rules_tests.rs,settings/tests.rs}` and the rest of `fs/permissions/hooks/`, `trust*.rs` (the permissions unit; it also removes the two `.work` rows of `settings/tests.rs`).
- `loom/src/daemon/server/orchestrator.rs` (a `.work` comment; the dead-code unit) and `loom/src/orchestrator/continuation/context.rs` (a `.work` comment; the handoff unit).
- `AGENTS.md.template` and `CONTRIBUTING.md` (the size-gate unit, wave 1).
- `loom/tests/removals_contracts.rs`, `loom/tests/maintainability/**`, `loom/tests/fixtures/ask_eval/docs/` (recorded input data, leave it).

Hits that are not the layout and stay: method chains `.work` (a struct field) in `tests/codex_evidence/*`, `subagent_lifecycle/store_append_tests.rs`, `orchestrator/core/loop_recovery/park_tests.rs`, `orchestrator/core/event_handler/freeze_refusal_tests.rs`, `commands/knowledge/bootstrap/prompt.rs`; and the assertion `!caller_cwd.path().join(".work").exists()` in `tests/integration/plan_verify.rs:640` (keep it).

## Read only

`loom/tests/removals_contracts.rs` (frozen; its `legacy-dot-work-is-ignored` scenario runs `loom status` in two temporary repositories). `loom/src/fs/work_dir/tests.rs` helper `plant_workspace`.

## Start from

`WorkDir::new` and `workspace_at` (`fs/work_dir/discovery.rs:16-50`): a directory is a workspace when `.loom/work/config.toml` (or `.work/config.toml`) exists. `state_dir` in `fs/work_integrity.rs:33`. `link_state_root` in `git/worktree/settings.rs:50-75`. `CONTROL_COMPONENTS` in `sandbox/control_surfaces.rs:37`. `resolve_state_root` and `LEGACY_LAYOUT` in `fs/permissions/state_root.rs:88-140`.

## Steps

1. Remove the type, not just the branch: delete `enum Layout`, the `layout` field and `WorkDir::layout()`, `LEGACY_WORK_DIR`, the `Legacy` arms, and every `match` that chose a spelling or hop count by layout (`fs/work_dir.rs`, `fs/work_dir/discovery.rs`: `workspace_at`, `base_names_state_root`, `repo_root_of`; `commands/repair/workspace.rs`; `git/worktree/settings.rs`). `repo_root_of` becomes `root.parent()?.parent()` (state root is `<repo>/.loom/work`). `work_integrity::state_dir` returns `PathBuf` only; its callers drop the tuple. Fix every caller the compiler names.
2. `resolve_state_root` (`fs/permissions/state_root.rs`) and `link_state_root` look at `.loom/work` only; `LEGACY_LAYOUT` and the second element of the layout list at `state_root.rs:139` go. A worktree that has only `.work` yields `None` and gets no symlink or permissions. In `state_root.rs`, `sync/tests.rs`, `tests/sync_read_deny_tests.rs` and `tests/constants_tests.rs` remove the `.work` rows from the input and expected lists of tests (`every_token_deny_spelling_loom_ever_wrote_is_still_recognized`, the `Edit(.work/handoffs/**)` element of the loop at `constants_tests.rs:117`, the `Edit(.work/memory/**)` entry of the fold-back test); the `.loom/work` rows stay.
3. Sandbox and permission rules: delete every `.work` spelling from deny and allow lists, protected-path lists, scan-exclusion lists and the `sandbox_capability` lint (`.work` is then an ordinary directory name, accepted by the lint like any other path). A rule that existed once for `.work` and once for `.loom/work` keeps only the second. `CONTROL_COMPONENTS` goes from six names to five; fix every array length and test that pins six. `git/stage_commit/checks.rs` `STATE_DIRS` becomes two names. Sites: `sandbox/control_surfaces.rs:37`, `control_surfaces/session_denies.rs:83-85`, `sandbox/settings.rs:61,339`, `sandbox/config.rs:607`, `config/preflight/local_settings.rs:179-184`, `models/stage/sandbox_config.rs:169`, `sandbox_capability.rs:127-129,273`, `fs/permissions/constants.rs:309-313`, `approved.rs:237`, `handoff/completion/content.rs:127`, `skills/project/scan.rs:13`, `context/refresh/source_graph.rs:82`, `fs/knowledge/chunker/references.rs:116`, `fs/knowledge/catalog/prose.rs:167`, `native_worker/prompt.rs:36`, `native_worker/protocol/wire.rs:7` (the string `DEVELOPER_INSTRUCTIONS` is pinned byte for byte by `wire_tests.rs:264`: change both together), `plan_session/guard/search.rs:74`, `git/cleanup/worktree.rs:102,155-156`.
4. `commands/init/execute.rs`: remove `.work` from the two state lists (`:69,:106`) and delete the import and the call block of `migrate_legacy_trust` (`:5,186-189`, including its eprintln); the permissions unit deletes the function. `handoff/completion/content_tests.rs:342`: the scaffold test symlinks `.loom/work` (create `.loom` first) and asserts `completion_scaffold(".loom/work", ..)`.
5. Shell hooks. Delete the legacy branch from each resolver: `_stage_lookup.sh:67`, `_containment.sh:234`, `commit-guard.sh:198`, `loom-control-complete.sh:329-332` (also reword the comment at `:324` from "Merge, base-conflict and adjudication sessions" to "Merge and adjudication sessions": the base-conflict session type is deleted by another unit), `user-prompt-context.sh:63`, `worktree-file-guard.sh:302-320` (`WORK_LINK` is `.loom/work` only), `credential-guard.sh:285,317,328`, `_progress-classification.sh:38`, `git-pre-commit-hook.sh:24-25,65`, and `ask-user-pre.sh:70-73` and `ask-user-post.sh:71-74`, whose `case "$LOOM_WORK_DIR"` has a `*)` arm that resolves a one-level state directory (`cd "$(dirname "$LOOM_WORK_DIR")"`): replace each `case` by `cd "$(dirname "$(dirname "$LOOM_WORK_DIR")")" 2>/dev/null || exit 0` and replace the comment block above it (`ask-user-pre.sh:64-68`, `ask-user-post.sh:65-69`) by the one line `# Change to the project root: the state directory is <root>/.loom/work.` `loom-hooks/tests/ask-user-hooks.sh` sets `LOOM_WORK_DIR="$fixture/work"` (lines 34, 49, 77, 159, 181-182, 200): change the fixture to `$fixture/.loom/work` (`mkdir -p "$fixture_dir/.loom/work"` and every `$fixture/work` path, including `events.jsonl`). In `git-add-guard.sh` delete Pattern 3 (`git add .work`), the `.work` condition at line 173 and the matching message text; Pattern 4 for `.loom/work` stays. Reword every comment that says "legacy `.work`" (the ask-user, session, pre-compact, subagent-start, learning-validator and spawn-guard headers, `worktree-isolation.sh:112,136`, `codex-forward.sh:93`) to name `.loom/work` only. Hook tests: in `tests/loom-control-complete.sh:101` the loop `knowledge merge base-conflict` becomes `knowledge merge`; port each `.work` block case to the `.loom/work` spelling where one does not exist already; `.work` allow cases (`.workspace`, `.working`, `.workdir`) stay and gain `git add .work` as an allowed command. The `.work` lines of `tests/credential-guard-tokens.sh`, `git-add-guard-quoting.sh`, `stage-terminal-guard.sh`, `stage-terminal-guard-multiedit.sh`, `user-prompt-context-no-workdir.sh` and `worktree-file-guard-multiedit.sh` follow the same rule: a case that asserts `.work` is blocked or resolved as a state directory is ported to `.loom/work` (or deleted where the `.loom/work` case exists), and a case that shows `.work` is an ordinary directory stays. In `tests/credential-guard-terminal-history.sh` delete the `LEGACY` cases; in `worktree-file-guard-scratchpad.sh:131-136` delete the `mv ... .work` block. In `tests/integration/hooks_git_add_guard.rs:100-105` the two `.work` block assertions become allow assertions (`git add .work` exits 0) and the comment is reworded.
6. Rust tests: delete tests whose subject is the legacy layout (`fs/work_dir/tests.rs` legacy discovery cases at about 228, 554-590, 694, 729-732, 762; the `.work` cases of `fs/work_integrity/tests.rs`, `commands/repair/tests.rs`, `state_root.rs`, `session_denies`, `sandbox/settings/tests*.rs` and `git/worktree/tests_settings.rs`); change tests that only used `.work` as a convenient directory name (`orchestrator/core/*_tests.rs`, `commands/hook/tests_pre_compact.rs`, `git/hooks/tests.rs`) to `.loom/work` or, where the code under test takes any directory, a neutral name such as `state`. Add one test in `fs/work_dir/tests.rs`: a directory holding `.work/config.toml` and no `.loom/work` is not a workspace.
7. Comments and docs that explain a hop count or a spelling by "legacy `.work`" (`utils.rs:123`, `commands/common/mod.rs:42`, `commands/clean/mod.rs:43,216`, `cli/dispatch_admin.rs:22`, `completions/dynamic/{sessions,stages}.rs`, `commands/init/plan_setup.rs:298`, `commands/hook/relay.rs:98`, `commands/memory/handlers/work_dir.rs:33`, `orchestrator/terminal/tmux/viewer.rs:55`, `orchestrator/adjudication/prompt/{sources,execution_site}.rs`, `verify/criteria/confine_protected.rs:64`, `fs/work_dir/context_config.rs`, `fs/work_integrity.rs`, `hooks_poll_guard.rs:133`) say `.loom/work` only. `plan/amendment.rs:190-194` (the doc of the function that resolves the main project root): replace "applying the correct hop count for either state-directory layout" by "applying the hop count of the `.loom/work` state root" and keep the sentence about `WorkDir::main_project_root`. In the two `.gitignore` files delete the `.work/` and `.work` entries and the comment lines that explain them (`.gitignore` lines 55-62 hold the "keeps the legacy .work forever" comment and both entries; keep `.loom`; `loom/.gitignore` has a lone `.work` line).
8. `scripts/retrieval-ab`: build the mirror with `.loom/work` only and drop the `.work/context` fallback at line 230. `agents/loom-codex-forwarder.md:35`: name `.loom/work` only.
9. Record, without editing, the docs outside your files that still describe `.work`, one `loom memory note "stale-knowledge: <file>:<line or heading> describes the .work state layout; the tree reads only .loom/work. Correction: name .loom/work only"` per file, so the knowledge-distill stage receives them: `README.md`, `skills/loom-usage/SKILL.md` (around line 481), `skills/loom-git-workflow/SKILL.md` (around line 75), `skills/loom-rust/SKILL.md` (around line 384), `skills/loom-plan-writer/references/verification-rules.md` (around line 22), `skills/loom-plan-writer/references/sandbox.md` (around lines 26 and 50), `skills/loom-plan-writer/references/codex-implementers.md` (around lines 173-175), `doc/RETRIEVAL-AB-METHOD.md` (around lines 75-76, 113 and 235-236, which describe the `.work/` marker that step 8 removes from `scripts/retrieval-ab`) and `doc/loom/knowledge/**` (file and heading). Confirm each location with `rg -n '\.work\b' <file>` first.

## Traps

- `workspace_at` keys on `config.toml`: a `.work/` without it is already ignored today. With it, today's `loom status` adopts the directory; the contract scenario relies on your deletion for that.
- `.worktrees`, `.workspace`, `.working` and `.workdir` are different names; your searches must not touch them.
- A deny rule removed for `.work` must not take the `.loom/work` rule with it: each rule list has tests pinning the `.loom/work` entries; keep them passing.
- Hook scripts are installed by `include_str!` from `loom-hooks/`; `loom/tests/integration/hooks_*.rs` run them. Run `bash -n` on each edited script. Some shell guards (`git-add-guard.sh`, `worktree-isolation.sh`, `loom-control-complete.sh`, `credential-guard.sh`) are rewritten by a later stage: change only the `.work` lines.
- `sandbox/settings/tests.rs`, `fs/work_dir/tests.rs` and `commands/repair/tests.rs` carry ledger rows: do not lengthen a function that has a row. `fs/permissions/state_root.rs` and `tests/integration/hooks_git_add_guard.rs` have none.
- `fs/permissions/state_root.rs` also holds `is_loom_written_read_deny`; it keeps recognising the `.loom/work` spellings, and only the `.work` spelling goes.

## Done when

- The `rg` command above prints only: the files listed as a wave-mate's, the method-chain and `plan_verify.rs` hits listed above, `.workspace`-style names, `loom/tests/fixtures/ask_eval/docs/`, comments that explain why `.work` is ignored, and the hook-test lines and Rust assertions that assert `.work` is an ordinary directory (`git add .work` allowed, a read of `.work` not specially guarded).
- `legacy-dot-work-is-ignored` (`loom/tests/removals_contracts.rs`) passes.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib fs::work_dir
cargo test --manifest-path loom/Cargo.toml --lib fs::work_integrity
cargo test --manifest-path loom/Cargo.toml --lib sandbox::
cargo test --manifest-path loom/Cargo.toml --lib git::worktree
cargo test --manifest-path loom/Cargo.toml --lib commands::repair
cargo test --manifest-path loom/Cargo.toml --test integration hooks_
cargo test --manifest-path loom/Cargo.toml --test removals_contracts
for f in loom-hooks/*.sh loom-hooks/tests/*.sh; do bash -n "$f" || echo "syntax: $f"; done
```
