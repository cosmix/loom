---
---

# Filesystem And Integration Modules

>

## Git Modules

- `git/worktree/operations.rs` - Create/remove worktrees at `.worktrees/{stage-id}/`
- `git/worktree/config_worktree.rs` - `worktree_admin_dirs` (the real directories under `<common>/worktrees`, listed at spawn), `partition_admin_dirs` / `AdminDirs` (split them into the session's `own` entry and its `siblings`; an unclaimed or doubly claimed worktree is an error, so the spawn is refused), `snapshot_worktree_config` (copies `config.worktree` for one pinned command and refuses unexpected keys) and `worktree_config_enabled`
- `git/worktree/pinned.rs` - `WorktreeGit` (`pinned`, `pinned_main`, `discovered`); `scratch_admin.rs` - the private `GIT_DIR` of one pinned command, under `<state root>/pinned-git`; `pinned_settings.rs` - the identity passed explicitly, since an `includeIf "gitdir:"` does not match the private path
- `git/hooks.rs` - `install_pre_commit_hook`; `git/hooks/location.rs` - where git runs hooks from and whether loom may write there; `git/hooks/reference_transaction.rs` - the target guard's hook
- `git/worktree/base.rs` - Base branch resolution for dependencies
- `git/worktree/settings.rs` - Worktree symlinks (.loom/work, .claude/CLAUDE.md, CLAUDE.md)
- `git/merge/mod.rs` - `merge_stage`: `merge-tree` + `commit-tree`, never git in the operator's checkout; `MergeResult`, `MergeBlock`
- `git/merge/tree.rs` - `merge_tree`, `commit_merge`, `advance_target`; `checkout_apply.rs` (`advance_in_checkout`) and `checkout_state.rs` (`classify`) guard the fast-forward into the operator's checkout, which never stashes or resets tracked work (a tracked overlap is refused as `UncommittedOverlap`)
- `git/merge/resolved.rs` - `check_resolved_worktree`: validates a resolver's worktree before landing; `inputs.rs` - `blocked_merge_inputs` fingerprint for the blocked retry
- `git/merge/control_paths.rs` - `MergeGate::{Enforce, Bypass}` and the control-path check (`git diff -z`, case-insensitive) that `merge_stage` runs under the lock
- `git/merge/checkout_files.rs` - `DiskProbe`: ignored local files at paths a merge adds; `checkout_files/displace.rs` - `displace_files` moves identical untracked files into the `<git dir>/loom-displaced/<stage>-<nanos>/` quarantine and `Displaced::discard`/`restore` settle it; `checkout_files/held.rs` - `held_block` refuses a merge while that quarantine exists; `fast_forward.rs` - the refused-fast-forward typing; `operation.rs` - operator operations in R (`sequencer/` included)
- `git/merge/in_progress.rs` - Single source of truth for `MERGE_HEAD` detection (handles `.git`-as-file, relative gitdirs, octopus merges)
- `git/merge/lock.rs` - Stable-inode OS lock that serializes concurrent merges without stale-file reclamation races
- `git/merge/status.rs` - `check_merge_state` (Merged | Pending | Conflict | BranchMissing | Unknown)
- `git/cleanup/removal.rs` - `require_stage_contained`, the one predicate that gates destroying a stage's worktree and branches; `orchestrator/merge_lifecycle/containment.rs` calls it, and `merge_lifecycle/orphans.rs` cleans orphaned worktrees against the accepted tip. Remnant repair (`git/worktree/operations.rs`) never runs `git worktree prune`: it is repository-wide
- `git/branch/mod.rs` - Branch creation, deletion, ancestry checks (module root; re-exports from `operations.rs`, `cleanup.rs`, `ancestry.rs`, `status.rs`, `naming.rs`, `info.rs`); `branch_ref` qualifies a branch name as `refs/heads/<name>` for every proof and guard

## File System State

- `fs/work_dir.rs` - `.loom/work/` directory management (initialize, load, main_project_root)
- `fs/stage_files.rs` - Stage file naming (`{depth}-{stage-id}.md`)
- `fs/session_files.rs` - Session file operations
- `fs/knowledge/dir.rs` - Knowledge directory operations (`KnowledgeDir`; module root `fs/knowledge/mod.rs`)
- `fs/memory/mod.rs` - Session memory operations (module root; re-exports from `persistence.rs`, `query.rs`, `spool.rs`, `storage.rs`, `archive.rs`, `export.rs`, `types.rs`)
- `fs/verifications.rs` - Goal-backward verification results

## Handoff Modules

- `commands/handoff/create.rs` - CLI `loom handoff create` implementation
- `orchestrator/monitor/handoff_watch.rs` - `HandoffWatch::needs_handoff_from_document` recovers a handoff from the handoff DOCUMENT (not the stage file) for a session running sandboxed without write access to `.loom/work/stages`; caches per filename so no document is parsed twice.
- `handoff/generator/mod.rs` - Handoff file generation
- `handoff/schema/mod.rs` - HandoffV2 structured format (module root; struct defined in `handoff/schema/v2.rs`)

## Sandbox

- `sandbox/config.rs` - MergedSandboxConfig, merge_config(), expand_paths()
- `sandbox/settings.rs` - generate_settings_json(), build_settings() (builds the settings document and writes nothing; the per-session capsule file is written by `write_session_capsule` in `orchestrator/terminal/launch/session_settings.rs`, contents from `capsule_settings`); `target_is_worktree` decides whether a capsule is worktree-rooted
- `sandbox/settings/policy.rs` — `mandatory_deny_read()` supplies the credential directories, nine credential files and `~/.codex/auth.json` for every capsule.
- `sandbox/control_surfaces/session_denies.rs` - `session_denies`: the capsule's write denies, including the whole-directory sibling administrative denies (`deny_worktree_admin_dirs`)
- `orchestrator/terminal/launch/session_settings/contents.rs` - `capsule_deny_rules`: the Edit rules plus the tool-route denies (`SESSION_TOOL_DENIES`, and `Workflow` unless `workflow_licensed`)
- `orchestrator/terminal/launch/tests_capsule_bwrap.rs` - the bubblewrap probe of the emitted capsule (`tests_capsule_denies::bwrap`); `process/sandbox_probe.rs` holds its skip helpers
- `orchestrator/core/manual_start.rs` - the pure builders for the `To start:` command lines `loom run --manual` prints, each followed by a `Confinement: none.` notice
- `doc/sandbox-release-checklist.md` - the fifteen-row manual canary a person runs against a live Claude Code session before a release that touches the capsule

## Remote Control Module

- `loom/src/remote_control.rs` - `resolve_invocation(work_dir, name)` per-spawn gate (layers a `--help` probe over `resolve()`, now called only by the crash handler), `preflight(path)`, `disable_for_this_process(reason)` (in-memory, process-lifetime; replaces the removed `write_unsupported_marker`), `run_startup_preflight(path, work_dir)`, `RemoteControlInvocation` / `RemoteControlConfig` / `RemoteControlMode` types

## Other Modules

- `src/claude.rs` - Shared find_claude_path() utility
- `completions/generator.rs` - Custom shell script generation (bash/zsh/fish)
- `completions/dynamic/mod.rs` - Context-aware dynamic completion engine
- `completions/dynamic/commands.rs` - Per-command completion definitions
- `completions/scripts/` - Shell-specific completion script templates
- `completions/install.rs` - Auto-install for shell completions
- `commands/status/ui/tui/mod.rs` - TUI dashboard entry (run_tui)
- `commands/self_update/mod.rs` - Installation, update, skill download
- `process/mod.rs` - bounded subprocess execution and structured timeout errors
- `process/identity.rs` - PID plus start-time identity verification and fail-closed signaling
- `process/environment.rs` - minimal allowlisted environment reconstruction for stage processes
- `skills/` - SkillIndex, SkillMatch, SkillMetadata (index.rs, matcher.rs, types.rs)
- `loom map` is three read-only view flags (`--outline`, `--find-all`, `--impact`) defined in `map/mod.rs` — see entry-points/cli-and-plan-pipeline.md § New CLI Surface.

## WorkDir Directory Helpers (Existing vs. Missing)

The state root is `<repo>/.loom/work`. It is the only state location: `fs/work_dir/discovery.rs::workspace_at` looks for `.loom/work`, and a `.work` directory is ordinary content.

`WorkDir` in `fs/work_dir.rs` — existing helpers:

- `signals_dir()` → `.loom/work/signals/`
- `handoffs_dir()` → `.loom/work/handoffs/`
- `archive_dir()` → `.loom/work/archive/`
- `stages_dir()` → `.loom/work/stages/`
- `sessions_dir()` → `.loom/work/sessions/`
- `crashes_dir()` → `.loom/work/crashes/`
- `knowledge_dir()` → `.loom/work/knowledge/`
- `ensure_dir(&self, name: &str) -> Result<PathBuf>` — create any subdir on demand

**Both helpers are now implemented:** `disputes_dir()` → `.loom/work/disputes/` and `plan_versions_dir()` → `.loom/work/plan_versions/`, both on `WorkDir` in `fs/work_dir.rs`

Two more subdirectories, resolved by their own modules rather than a `WorkDir` helper:

- `acceptance-cache/` — cached acceptance passes, `<sha256>.json`, keyed by the criterion's contract digest plus the input fingerprint (content manifest and branch name, environment, executables, containment; `verify/criteria/cache.rs`)
- `capsules/` — per-session generated Claude Code settings files (`<session-id>.settings.json`) for judge sessions, written at spawn and removed on close (`terminal/launch/session_settings.rs`)

## Sandbox Settings — ANTHROPIC_API_KEY

`ANTHROPIC_API_KEY` never reaches an agent session through the environment: the session wrapper rebuilds the child environment from a minimal host allowlist (`orchestrator/terminal/launch/wrapper/script_text.rs::env_allowlist`), so ambient credentials and token-shaped variables are not inherited. `sandbox/settings.rs` has no env filter.

- This is env hygiene only and has nothing to do with adjudication, which runs as an interactive loom session through the `TerminalBackend` with no API key and no `claude -p` — see conventions/dispute-and-adjudication.md § Adjudicator Transport Convention.

## HTTP Client Pattern — self_update/client.rs

`commands/self_update/client.rs` — a private `client_builder()` holds the shared settings (`connect_timeout(10s)`, `timeout(120s)`, `user_agent("loom-self-update")`, `https_only(true)`) behind two constructors:

- `create_http_client() -> Result<Client>` — follows redirects under a bounded (10 hops), https-only policy; used for asset downloads, which GitHub redirects to a CDN.
- `create_no_redirect_client() -> Result<Client>` — `Policy::none()`; used by `get_latest_release` to read a redirect's `Location` header.
- `validate_response_status(&response, context)` — checks `is_success()`, returns descriptive HTTP errors
- Streaming download with size limit enforcement (buffer size 8192)
- Error propagation: `.context("Failed to ...")` pattern throughout

**Never call `api.github.com` from the updater.** Anonymous REST calls share a 60 requests/hour budget per public IP with every other anonymous client behind the same router, so `loom update` fails with `HTTP 403 - Forbidden` once that budget is spent. `get_latest_release` (`commands/self_update/mod.rs`) resolves the tag from the `github.com/<repo>/releases/latest` redirect (`tag_from_release_location` parses the `/releases/tag/<tag>` segment) and `update_binary` builds `releases/download/<tag>/<asset>` URLs from the tag; neither carries that limit. The update check receives `commands::self_update::latest_version` from `main.rs` and so uses the same lookup.

This is the pattern for loom's HTTP consumers (self-update). The adjudicator is not one of them: it spawns an interactive loom session (`orchestrator/adjudication/session.rs::start_pending_adjudications`) and makes no HTTP call — see conventions/dispute-and-adjudication.md § Adjudicator Transport Convention.

## Installation Asset Roots

`assets::install::default_paths` (`assets/install/resolve.rs`) is the one resolver for installation roots: canonical `<home>/.claude`, `<home>/.codex` and `<home>/.gemini` (`canonical_or_lexical`, so a symlinked `~/.claude` matches the shell guards' `pwd -P` spelling and the sandbox denies cover the real path). A missing or relative `$HOME` is an error; `require_default_roots` (`orchestrator/terminal/launch/prepare/host.rs`) turns it into a refused spawn and a refused `loom run`, and `fs/permissions/approved.rs` refuses the approved-list fold-back. `loom install-assets` takes no root flags and honours no root env var; tests isolate it by pointing `HOME` at a temp dir (`assets/install/test_env.rs` `InstallRootsEnv` pins `HOME` and `LOOM_HOOKS_DIR`).

Every reader of an installed asset uses those roots: the hooks dir (`hooks::generator::find_hooks_dir`, via `claude_hooks_dir`), hook registration and drift, the skill index, `loom skill-index`/`repair`/`init`, and the shell hooks, which resolve everything from `$HOME`. `skill-trigger.sh` alone reads its own location, to tell its `~/.claude` copy from its `~/.codex` copy. agy (the Google Antigravity CLI) reads global rules from `~/.gemini/GEMINI.md` and global skills from `~/.gemini/config/skills/<name>/SKILL.md`, keeping only names and descriptions in context. The installer writes the `AGENTS.md.template` text to the first, the core skills, agy's `loom-skills` loader and the command skills to the second (`InstallPaths::agy_skills_dir`), and the domain skills to `~/.gemini/loom-skill-catalog/`. agy gets no hooks and no keyword index. `ensure_distinct_dirs` refuses an install whose roots coincide or where a link joins two clients' skills directories. `install/doctrine.rs::check_destinations` runs before anything is placed and refuses a dangling doctrine destination, or two destinations that are one file but receive different bodies. `sandbox/control_surfaces.rs::HOME_SURFACES` denies sessions writes to agy's global rules and skill locations, the whole `~/.gemini/config` tree (hooks, MCP servers, permission grants, sidecars, workflows, skills, plugins) and `antigravity-cli/settings.json`; the rest of `~/.gemini`, agy's runtime state, is unnamed.

These are the directories the three clients read for their defaults, which is why no other location is offered: see "A relocated Claude root never reached stage sessions" in [computed-values-and-hidden-couplings](../mistakes/computed-values-and-hidden-couplings.md) and "Loom Assets Outside ~/.claude Need a Plugin" in [guidance-channels-and-plugin-scope](../conventions/guidance-channels-and-plugin-scope.md).

## Tiered Knowledge Base

| Path                                 | Role                                                                                                                                                  |
| ------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| `loom/src/fs/knowledge/types.rs`     | `KnowledgeFile`, `KnowledgeTarget`, tier-1 alias table                                                                             |
| `loom/src/fs/knowledge/dir.rs`       | `KnowledgeDir` — initialize, append, index refresh; `replace_section`/`replace_section_target` delegate the actual splicing to `splice.rs`         |
| `loom/src/fs/knowledge/splice.rs`    | `splice_section` — level-agnostic (`##` through `######`) section splicer; returns `SectionOutcome`                                                   |
| `loom/src/fs/knowledge/index.rs`     | `scan_topics`, `generate_index`, `write_index`                                                                                                        |
| `loom/src/fs/knowledge/templates.rs` | tier-1/tier-2 scaffolds                                                                                                                               |
| `loom/src/commands/knowledge/mod.rs` | command implementations including `update` (append), `replace-section` (overwrite the section body at any heading level `##` to `######`), `context`, `sync` |
| `loom/src/cli/types_memory.rs`       | clap definitions for the knowledge subcommands                                                                                                        |

Creating a new knowledge directory scaffolds an index, every write refreshes it, and `loom knowledge sync` rebuilds it. See [Knowledge Hierarchy](../architecture/knowledge-hierarchy.md).
