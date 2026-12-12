# Brief: knowledge-access

Stage `outer-wall-closures`, plan `PLAN-loom-priority-fixes` (Bug #5: the knowledge write ban). You are a Codex worker (astra, algorithmically hard). This is a permission decision: which sessions may write the curated knowledge directory. Start after row `web-grammar` returned, together with the sibling row `knowledge-emitters` (it writes `sandbox/settings.rs` and `sandbox/settings/policy.rs`, the two emitters that call `grants_knowledge_write`).

## Rules you must follow (you cannot open CLAUDE.md or any skill)

- Do not run `git` in any form, do not run `loom`, do not touch `.loom/`. Finish inside 1500 seconds.
- Touch only the files under "Files you own". Production files stay under 400 lines, every function under 50 lines. No placeholder, stub or `todo!()`. Every `pub` item gets a `///` doc comment, and no doc comment may hold a broken intra-doc link (docs build with `-D warnings`). Comment only non-obvious constraints. No emoji. Never mention an AI system in code or comments. Never write `doc/loom/knowledge` as a literal in production code: the docs root is configurable (`DocsRoot::knowledge()`, `knowledge_prefix()`).
- Run no test that builds git fixtures. Compile with the commands under "Check commands".

## Files you own (write)

- `loom/src/sandbox/config.rs`
- `loom/src/sandbox/mod.rs`
- `loom/src/sandbox/merge_resolver.rs` (production code; its inline `#[cfg(test)] mod tests` must keep compiling after your signature changes: edit it only as far as compiling needs)
- `loom/src/orchestrator/terminal/launch/prepare.rs`

## Read-only

Everything else. Frozen contract `loom/tests/knowledge_grant_contracts.rs` (make its symbols exist; never edit it; it is an external test crate, so it does not compile until you finish). Do not touch `loom/src/sandbox/settings.rs` and `loom/src/sandbox/settings/policy.rs` (row `knowledge-emitters`), `loom/src/models/stage/sandbox_config.rs` or `loom/src/plan/schema/validation/sandbox_rules.rs` (other rows own them), `loom/src/fs/docs_root.rs` (`DocsRoot`, `names_knowledge_dir`), `loom/src/sandbox/settings/inheritance.rs` (inherited knowledge denies stay scrubbed), or any test file: the pinned tests that now change belong to the `converge` row. Leave every package-cache line (`PACKAGE_MANAGER_CACHE_WRITE_PATHS`, `allow_write_settings`) as it is.

## The defect

`apply_knowledge_write_grant` (`sandbox/config.rs`, called from `merge_config`) strips every knowledge-directory `deny_write` entry and adds `<root>/loom/knowledge/**` to `allow_write` for every stage type and session kind. Both emitters then drop every knowledge deny (`names_knowledge_dir`). The plan-writer skill and a comment say `worktree-file-guard.sh` blocks knowledge writes; it does not. Standard and integration-verify stage signals already forbid `loom knowledge` writes, so the grant has no legitimate user there. A merge resolver does need it: `orchestrator/signals/merge/task.rs` tells it to run `loom knowledge sync --structural-only` and stage `INDEX.md`.

## Interfaces pinned (the converge row, other rows and the frozen contract call these)

```text
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum KnowledgeAccess { Write, ReadOnly }
pub fn knowledge_access(stage_type: StageType, kind: SessionType) -> KnowledgeAccess
pub fn merge_config_for(plan_config: &SandboxConfig, stage_config: &StageSandboxConfig, stage_type: StageType, kind: SessionType, docs_root: &DocsRoot) -> MergedSandboxConfig
pub fn merge_config(plan_config, stage_config, stage_type, docs_root)   // signature unchanged; calls merge_config_for with SessionType::Stage
pub(crate) fn grants_knowledge_write(config: &MergedSandboxConfig) -> bool
pub(crate) fn stage_sandbox_for(work_dir: &Path, stage: &Stage, kind: SessionType) -> MergedSandboxConfig   // merge_resolver.rs
```

`SessionType` is `crate::models::session::SessionType`. In `sandbox/mod.rs` re-export `KnowledgeAccess`, `knowledge_access` and `merge_config_for` publicly beside `merge_config` (`sandbox::config` is a private module; in-crate importers write `crate::sandbox::{knowledge_access, KnowledgeAccess}`), and `stage_sandbox_for` beside `stage_sandbox`.

## Shared interface (pinned in both briefs; the two rows compile only together)

```text
// loom/src/sandbox/config.rs, written by you (row knowledge-access), called by row knowledge-emitters
pub(crate) fn grants_knowledge_write(config: &MergedSandboxConfig) -> bool
```

`MergedSandboxConfig` is the struct at `loom/src/sandbox/config.rs` (line 40 at HEAD). The emitters call it as `super::config::grants_knowledge_write` / `crate::sandbox::config::grants_knowledge_write`. Both rows start together after `web-grammar`; a compile error that names only `grants_knowledge_write` (in the emitters) or only a missing caller of it is expected until both rows return: do not edit the sibling's files to silence it, list it in your report.

## Steps

1. `sandbox/config.rs` foundation.
   - `knowledge_access`: `SessionType::Merge` gives `Write` for every stage type. `SessionType::Stage` or `SessionType::Knowledge` with `StageType::Knowledge` or `StageType::KnowledgeDistill` gives `Write`. Everything else gives `ReadOnly` (`Standard`, `IntegrationVerify`, every `Adjudication` and `Contract` session).
   - `merge_config_for` holds today's `merge_config` body (keep it under 50 lines); the last step calls `apply_knowledge_access(&mut merged, docs_root, knowledge_access(stage_type, kind))`. `merge_config` delegates. Do not change the roughly 25 existing `merge_config` callers.
   - `fn apply_knowledge_access(config, root, access)` replaces `apply_knowledge_write_grant`. Matching is by path component, not by string prefix: an entry (trimmed, a leading `./` ignored) is "at or beneath the directory" when it equals the directory (`root.knowledge()` displayed) or starts with it followed by `/`.
     - `Write`: today's behaviour: remove every `deny_write` entry at or beneath the directory; push `knowledge_write_glob(root)` when no `allow_write` entry is at or beneath it.
     - `ReadOnly`: remove every `allow_write` entry at or beneath the directory; remove every `deny_write` entry at or beneath it; then push one `deny_write` entry, `root.knowledge().display().to_string()` (the directory with no glob), unless a remaining authored `deny_write` entry with no glob character (`*`, `?`, `[`) equals the directory or one of its ancestors (after trimming a trailing `/`): then a directory deny is already emitted above it, and a deny beneath another emitted deny directory aborts bubblewrap. An ancestor spelled as a glob (`doc/**`) is skipped by bubblewrap and does not count, so the directory entry is still pushed.
   - `pub(crate) fn grants_knowledge_write(config)`: true when any trimmed `allow_write` entry is at or beneath the directory under any docs root, using `crate::fs::docs_root::names_knowledge_dir(path.trim())`.
   - Rewrite the doc comments of `knowledge_write_glob` and the new function: they must no longer say the grant is unconditional or that every stage records knowledge through `loom knowledge update`; state the (stage type, session kind) rule.
   - INVARIANT in one merged config: the knowledge directory is in `allow_write` or in `deny_write`, never both.
   Acceptance: `cargo check --lib` compiles.
2. `sandbox/mod.rs` exports (above). `sandbox/merge_resolver.rs`: `merged(..)` takes the session kind; add `stage_sandbox_for(work_dir, stage, kind)`; `stage_sandbox(work_dir, stage)` calls it with `SessionType::Stage`; `worktree_write_denies` merges with `SessionType::Merge`, so the guarded globs never include the knowledge directory (the resolver must regenerate `INDEX.md`; its two callers are merge commits: `orchestrator/core/inbox_drain/commit.rs` `guarded_paths` and `orchestrator/signals/merge.rs`). `launch/prepare.rs::session_sandbox(work_dir, stage, kind)` calls `crate::sandbox::stage_sandbox_for(work_dir, stage, kind)`; its `release_worktree_write_denies` step for `Merge` stays.
3. The emitters (`sandbox/settings.rs`, `sandbox/settings/policy.rs`) belong to row `knowledge-emitters`: they drop a knowledge-directory deny only when `grants_knowledge_write(config)`, which you provide. Do not edit them.
4. Run the check commands.

## Patterns

- `sandbox/merge_resolver.rs` `release_worktree_write_denies` for a session-kind-specific adjustment of a merged config. Do not copy its prefix test `names_worktree_path`.
- `fs/docs_root.rs` `names_knowledge_dir` for a root-agnostic match; the configured root comes from `DocsRoot`.

## Traps

- `worktree_write_denies` must not fail for a `Standard` stage: it feeds a merge commit's guarded paths.
- Reads stay open: add no `deny_read` for the knowledge directory.
- `loom memory` is unaffected (tickets go to the session scratch directory); do not touch the relay.
- `sandbox/config.rs` stays under 400 lines, every function under 50. `merge_config_for` is the old `merge_config` body plus one parameter: keep it under 50 lines (move the field merging to a helper if needed).
- Do not edit any test. Expected failures until `converge` runs: the tests listed in the plan prose "Planned edits of pinned tests".

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --all-targets
rustfmt --edition 2021 loom/src/sandbox/config.rs loom/src/sandbox/mod.rs loom/src/sandbox/merge_resolver.rs loom/src/orchestrator/terminal/launch/prepare.rs
```

After both rows returned `--all-targets` must compile everything, including `loom/tests/knowledge_grant_contracts.rs`; until then an error naming only the sibling's emitters is expected. Format only your own files; never `cargo fmt --all`.

## Report

Files changed; check results; the existing tests you expect to fail because they pin the old grant (file and name); surprises; anything unresolved. Under 250 words.
